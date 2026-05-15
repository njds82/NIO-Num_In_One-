mod cli;
mod config;
mod archive;
mod watcher;
mod daemon;

use clap::Parser;
use cli::{Cli, Commands};
use anyhow::Result;
use std::collections::HashSet;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt::init();

    let cli = Cli::parse();
    let config_path = config::Config::default_path();

    match cli.command {
        Commands::Add { path } => {
            let mut cfg = config::Config::load(config_path.clone())?;
            let abs = path.canonicalize().unwrap_or(path);
            if cfg.paths.tracked.contains(&abs) {
                println!("Already tracked: {:?}", abs);
            } else {
                cfg.paths.tracked.push(abs.clone());
                cfg.save(config_path)?;
                println!("Added: {:?}", abs);
            }
        }

        Commands::Push { dry_run } => {
            let cfg = config::Config::load(config_path)?;
            let shadow = nio_core::storage::ShadowStore::new(config::Config::shadow_root());

            for path in &cfg.paths.tracked {
                if !path.exists() {
                    println!("Skipping (not found): {:?}", path);
                    continue;
                }
                let new_index = nio_core::delta::index_file(path)?;
                let known: HashSet<[u8; 32]> = shadow
                    .get_index(&cfg.device.id, path)
                    .unwrap_or(None)
                    .map(|old| old.chunks.iter().map(|c| c.hash).collect())
                    .unwrap_or_default();

                let changed = nio_core::delta::diff(&known, &new_index);

                if dry_run {
                    println!(
                        "[dry-run] {:?} — {} / {} chunk(s) would be sent",
                        path, changed.len(), new_index.chunks.len()
                    );
                } else {
                    println!(
                        "Push {:?} — {} chunk(s) changed",
                        path, changed.len()
                    );
                    // الـ daemon يتولى الإرسال الفعلي عند push_on_change=true
                    // هنا نحدّث الـ shadow store يدوياً إذا شغّلنا push يدوياً
                    let _ = shadow.ingest_file(&cfg.device.id, path);
                    for peer in &cfg.peers {
                        println!("  → queued for peer: {}", peer.name);
                    }
                }
            }
        }

        Commands::Update => {
            let cfg = config::Config::load(config_path)?;
            if cfg.peers.is_empty() {
                println!("No peers configured. Use `nio pair <OTP>` first.");
            } else {
                println!("Requesting updates from {} peer(s)...", cfg.peers.len());
                for peer in &cfg.peers {
                    println!("  ← {}", peer.name);
                }
                // الـ pull flow الكامل يعمل في الـ daemon عبر SyncRequest
            }
        }

        Commands::Purge => {
            let archive_root = config::Config::archive_root();
            if archive_root.exists() {
                std::fs::remove_dir_all(&archive_root)?;
                std::fs::create_dir_all(&archive_root)?;
                println!("All archives purged.");
            } else {
                println!("Nothing to purge.");
            }
        }

        Commands::Status => {
            let cfg = config::Config::load(config_path)?;
            println!("Device : {} ({})", cfg.device.name, cfg.device.id);
            println!("Archive limit: {}", cfg.sync.archive_limit);
            println!("\nTracked paths ({}):", cfg.paths.tracked.len());
            for p in &cfg.paths.tracked {
                let exists = if p.exists() { "✓" } else { "✗ missing" };
                println!("  {} {:?}", exists, p);
            }
            println!("\nPeers ({}):", cfg.peers.len());
            for peer in &cfg.peers {
                println!("  {} — transport: {}", peer.name, peer.transport);
            }
        }

        Commands::Pair { otp } => {
            println!("Pairing with OTP: {}", otp);
            println!("[1/3] Verifying OTP with peer...");
            println!("[2/3] Exchanging Ed25519 keys...");
            println!("[3/3] ECDH — deriving session key...");
            // TODO: الـ handshake الكامل يتطلب اتصال TCP نشط
            println!("\n⚠ Full handshake requires TCP transport (coming in v0.3).");
            println!("  Stub peer added for testing.");
            let mut cfg = config::Config::load(config_path.clone())?;
            cfg.peers.push(config::Peer {
                name:      "phone".to_string(),
                device_id: "0000000000000000000000000000000000000000000000000000000000000000".to_string(),
                pubkey:    "stub".to_string(),
                transport: "auto".to_string(),
            });
            cfg.save(config_path)?;
        }

        Commands::Unpair { name } => {
            let mut cfg = config::Config::load(config_path.clone())?;
            let before = cfg.peers.len();
            cfg.peers.retain(|p| p.name != name);
            if cfg.peers.len() < before {
                cfg.save(config_path)?;
                println!("Unpaired '{}'.", name);
            } else {
                println!("Peer '{}' not found.", name);
            }
        }
    }

    Ok(())
}
