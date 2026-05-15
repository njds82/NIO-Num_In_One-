use crate::config::Config;
use crate::watcher::FsWatcher;
use tokio::sync::mpsc;
use std::path::PathBuf;
use std::collections::HashSet;
use anyhow::Result;
use tracing::{info, warn, error};

pub async fn run_daemon(config_path: PathBuf) -> Result<()> {
    let config = Config::load(config_path.clone())?;
    let (tx, mut rx) = mpsc::channel(100);

    let mut watcher = FsWatcher::new(tx)?;
    let mut transport_manager = nio_core::transport::manager::TransportManager::new();
    transport_manager.register_transport(std::sync::Arc::new(
        nio_core::transport::tcp::TcpTransport::new(),
    ));
    transport_manager.register_transport(std::sync::Arc::new(
        nio_core::transport::bluetooth::BluetoothTransport::new(),
    ));
    transport_manager.register_transport(std::sync::Arc::new(
        nio_core::transport::usb::UsbTransport::new(),
    ));

    for path in &config.paths.tracked {
        info!("Watching: {:?}", path);
        watcher.watch(path.clone())?;
    }

    // إشعار systemd بأن الـ daemon جاهز
    if sd_notify::booted().is_ok() {
        let _ = sd_notify::notify(true, &[sd_notify::NotifyState::Ready]);
        info!("Sent READY to systemd");
        tokio::spawn(async {
            loop {
                let _ = sd_notify::notify(true, &[sd_notify::NotifyState::Watchdog]);
                tokio::time::sleep(std::time::Duration::from_secs(15)).await;
            }
        });
    }

    info!("NIO daemon running. Waiting for changes...");

    let shadow_store = nio_core::storage::ShadowStore::new(Config::shadow_root());
    let archive_root = Config::archive_root();

    while let Some(path) = rx.recv().await {
        // تجاهل ملفات .nio_tmp (التي ننشئها نحن عند الـ reconstruct)
        if path.extension().map_or(false, |e| e == "nio_tmp") {
            continue;
        }

        info!("Change detected: {:?}", path);

        // ── الخطوة 1: دوّر النسخة القديمة قبل أي شيء ──────────────────────
        let path_hash = blake3::hash(path.to_string_lossy().as_bytes()).to_hex();
        let file_archive_dir = archive_root.join(path_hash.as_str());
        if path.exists() {
            if let Err(e) = crate::archive::rotate_file(&path, &file_archive_dir, config.sync.archive_limit) {
                warn!("Archive rotation failed for {:?}: {}", path, e);
            }
        }

        // ── الخطوة 2: احسب الـ index الجديد ────────────────────────────────
        let new_index = match nio_core::delta::index_file(&path) {
            Ok(idx) => idx,
            Err(e) => { error!("Failed to index {:?}: {}", path, e); continue; }
        };

        // ── الخطوة 3: اجلب الـ index القديم من الـ shadow store ─────────────
        //    هذا هو الإصلاح الجوهري — نقارن بالحالة المعروفة السابقة
        let known_hashes: HashSet<[u8; 32]> = shadow_store
            .get_index(&config.device.id, &path)
            .unwrap_or(None)
            .map(|old| old.chunks.iter().map(|c| c.hash).collect())
            .unwrap_or_default();

        // ── الخطوة 4: احسب الـ delta (الـ chunks المتغيّرة فقط) ─────────────
        let changed_chunks = nio_core::delta::diff(&known_hashes, &new_index);

        if changed_chunks.is_empty() {
            info!("No delta for {:?} — skipping push", path);
            // حدّث الـ index في الـ shadow store على أي حال
            let _ = shadow_store.save_index(&config.device.id, &new_index);
            continue;
        }

        info!(
            "{:?} — {} chunk(s) changed out of {}",
            path,
            changed_chunks.len(),
            new_index.chunks.len()
        );

        // ── الخطوة 5: خزّن الـ chunks الجديدة في الـ shadow store ───────────
        let file_data = match std::fs::read(&path) {
            Ok(d) => d,
            Err(e) => { error!("Failed to read {:?}: {}", path, e); continue; }
        };

        for chunk in &changed_chunks {
            let start = chunk.offset as usize;
            let end = (start + nio_core::delta::CHUNK_SIZE).min(file_data.len());
            if let Err(e) = shadow_store.store_chunk(chunk.hash, &file_data[start..end]) {
                warn!("Failed to store chunk {:?}: {}", hex::encode(chunk.hash), e);
            }
        }
        let _ = shadow_store.save_index(&config.device.id, &new_index);

        // ── الخطوة 6: أرسل الـ delta للـ peers إذا push_on_change ─────────
        if !config.sync.push_on_change || config.peers.is_empty() {
            continue;
        }

        // حوّل config::Peer إلى transport::Peer
        let transport_peers: Vec<nio_core::transport::Peer> = config.peers.iter()
            .filter_map(|p| {
                // device_id في الـ config مخزون كـ hex string
                let id_bytes = hex::decode(&p.device_id).ok()?;
                let mut id = [0u8; 32];
                id.copy_from_slice(&id_bytes);
                Some(nio_core::transport::Peer {
                    name:      p.name.clone(),
                    device_id: id,
                    pubkey:    p.pubkey.clone(),
                    transport: p.transport.clone(),
                })
            })
            .collect();

        // بناء الـ DeltaPacket بالـ chunks المتغيّرة فقط
        let delta = nio_core::DeltaPacket {
            target_path: path.to_string_lossy().to_string(),
            timestamp:   new_index.mtime,
            chunks: changed_chunks.iter().map(|c| {
                let start = c.offset as usize;
                let end   = (start + nio_core::delta::CHUNK_SIZE).min(file_data.len());
                nio_core::Chunk {
                    offset: c.offset,
                    hash:   c.hash,
                    data:   Some(file_data[start..end].to_vec()),
                }
            }).collect(),
        };

        let serialized = match rmp_serde::to_vec(&delta) {
            Ok(b) => b,
            Err(e) => { error!("Serialization failed: {}", e); continue; }
        };

        for peer in &transport_peers {
            match transport_manager.connect_best(peer).await {
                Ok(mut conn) => {
                    if let Err(e) = conn.send(&serialized).await {
                        error!("Push to {} failed: {}", peer.name, e);
                    } else {
                        info!("Delta pushed to {} ({} bytes)", peer.name, serialized.len());
                    }
                }
                Err(e) => {
                    warn!("Peer {} unreachable ({}). Will retry on next change.", peer.name, e);
                    // TODO: queue للـ retry — المشار إليه في القسم 11
                }
            }
        }
    }

    Ok(())
}
