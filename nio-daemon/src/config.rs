use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use anyhow::Result;
use std::fs;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Config {
    pub device: DeviceConfig,
    pub sync:   SyncConfig,
    pub paths:  PathsConfig,
    pub peers:  Vec<Peer>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DeviceConfig {
    pub id:   String,
    pub name: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SyncConfig {
    pub archive_limit:  usize,
    pub push_on_change: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PathsConfig {
    pub tracked: Vec<PathBuf>,
}

// اسم موحَّد — كان PeerConfig في النسخة القديمة
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Peer {
    pub name:      String,
    pub device_id: String,
    pub pubkey:    String,
    pub transport: String,
}

impl Config {
    pub fn load(path: PathBuf) -> Result<Self> {
        if !path.exists() {
            // أنشئ config افتراضي إذا لم يكن موجوداً
            let default = Config {
                device: DeviceConfig {
                    id:   hex::encode(nio_core::crypto::generate_device_id()),
                    name: hostname::get()
                              .map(|h| h.to_string_lossy().into_owned())
                              .unwrap_or_else(|_| "nio-device".to_string()),
                },
                sync:  SyncConfig { archive_limit: 5, push_on_change: true },
                paths: PathsConfig { tracked: vec![] },
                peers: vec![],
            };
            default.save(path.clone())?;
            return Ok(default);
        }
        let content = fs::read_to_string(path)?;
        let config: Config = toml::from_str(&content)?;
        Ok(config)
    }

    pub fn save(&self, path: PathBuf) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let content = toml::to_string_pretty(self)?;
        fs::write(path, content)?;
        Ok(())
    }

    pub fn default_path() -> PathBuf {
        dirs::config_dir()
            .map(|d| d.join("nio").join("config.toml"))
            .unwrap_or_else(|| PathBuf::from("config.toml"))
    }

    pub fn shadow_root() -> PathBuf {
        dirs::home_dir()
            .map(|h| h.join(".numinoneStwo"))
            .unwrap_or_else(|| PathBuf::from(".numinoneStwo"))
    }

    pub fn incoming_root() -> PathBuf {
        dirs::home_dir()
            .map(|h| h.join(".numinoneSone"))
            .unwrap_or_else(|| PathBuf::from(".numinoneSone"))
    }

    pub fn archive_root() -> PathBuf {
        dirs::data_dir()
            .map(|d| d.join("nio").join("archive"))
            .unwrap_or_else(|| PathBuf::from(".nio_archive"))
    }
}
