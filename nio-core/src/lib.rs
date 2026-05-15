use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub mod crypto;
pub mod delta;
pub mod transport;
pub mod storage;
pub mod protocol;

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
pub enum MessageType {
    HandshakeRequest = 1,
    HandshakeResponse = 2,
    SyncRequest = 3,
    DeltaPacket = 4,
    SyncAck = 5,
    Error = 6,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct NioPacket {
    pub version: u8,
    pub msg_type: MessageType,
    pub device_id: crypto::DeviceId,
    pub nonce: [u8; 12],
    pub ciphertext: Vec<u8>,
    pub tag: [u8; 16],
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SyncRequest {
    pub device_id: crypto::DeviceId,
    /// Map of relative file paths to their last known mtime/hash
    pub path_states: HashMap<String, FileState>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct FileState {
    pub mtime: u64,
    pub size: u64,
    pub root_hash: [u8; 32],
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DeltaPacket {
    pub target_path: String,
    pub timestamp: u64,
    pub chunks: Vec<Chunk>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Chunk {
    pub offset: u64,
    pub hash: [u8; 32],
    pub data: Option<Vec<u8>>, // None if the peer should already have it in shadow store
}

pub use crypto::*;
pub use delta::*;
pub use transport::*;
pub use storage::*;
