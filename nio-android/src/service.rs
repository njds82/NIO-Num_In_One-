use std::path::PathBuf;
use anyhow::Result;
use nio_core::transport::protocol::{DeltaPacket, SyncRequest};
use std::fs;
use tokio::sync::oneshot;
use tokio::runtime::Runtime;
use std::sync::Mutex;
use lazy_static::lazy_static;

lazy_static! {
    static ref RELAY_HANDLE: Mutex<Option<oneshot::Sender<()>>> = Mutex::new(None);
}

pub struct RelayHub {
    storage_root: PathBuf,
}

impl RelayHub {
    pub fn new(root: PathBuf) -> Self {
        Self { storage_root: root }
    }

    pub fn handle_delta(&self, packet: DeltaPacket) -> Result<()> {
        let objects_dir = self.storage_root.join("objects");
        if !objects_dir.exists() {
            fs::create_dir_all(&objects_dir)?;
        }

        for chunk in &packet.chunks {
            let hash_hex = hex::encode(chunk.hash);
            let dir = objects_dir.join(&hash_hex[..2]);
            let file = dir.join(&hash_hex[2..]);
            if !dir.exists() {
                fs::create_dir_all(&dir)?;
            }
            if !chunk.data.is_empty() {
                fs::write(file, &chunk.data)?;
            }
        }

        let delta_meta = self.storage_root.join("deltas");
        if !delta_meta.exists() {
            fs::create_dir_all(&delta_meta)?;
        }
        let path_hash = blake3::hash(packet.target_path.as_bytes()).to_hex();
        let meta_file = delta_meta.join(format!("{}_{}.msgpack", packet.timestamp, path_hash));
        let data = rmp_serde::to_vec(&packet)?;
        fs::write(meta_file, data)?;

        Ok(())
    }

    pub fn process_sync_request(&self, _request: SyncRequest) -> Result<Vec<DeltaPacket>> {
        Ok(vec![])
    }
}

pub fn start_relay_hub(storage_path: String) -> Result<()> {
    let (tx, rx) = oneshot::channel();
    {
        let mut handle = RELAY_HANDLE.lock().unwrap();
        if handle.is_some() {
            return Err(anyhow::anyhow!("Relay already running"));
        }
        *handle = Some(tx);
    }
    std::thread::spawn(move || {
        let rt = Runtime::new().unwrap();
        rt.block_on(async {
            let hub = RelayHub::new(PathBuf::from(storage_path));
            tracing::info!("Relay Hub started at {:?}", hub.storage_root);
            let _ = rx.await;
            tracing::info!("Relay Hub stopped");
        });
    });
    Ok(())
}

pub fn stop_relay_hub() -> Result<()> {
    let mut handle = RELAY_HANDLE.lock().unwrap();
    if let Some(tx) = handle.take() {
        let _ = tx.send(());
    }
    Ok(())
}
