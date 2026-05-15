use serde::{Deserialize, Serialize};
use crate::crypto::DeviceId;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum MessageType {
    Handshake = 1,
    SyncRequest = 2,
    DeltaPacket = 3,
    SyncAck = 4,
    Error = 5,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NioPacket {
    pub version: u8,
    pub msg_type: MessageType,
    pub device_id: DeviceId,
    pub payload: Vec<u8>,     // MessagePack-encoded inner struct
    pub nonce: [u8; 12],    // AES-GCM nonce
    pub tag: [u8; 16],      // AES-GCM auth tag
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeltaPacket {
    pub target_path: String,
    pub timestamp: u64,
    pub chunks: Vec<Chunk>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chunk {
    pub offset: u64,
    pub hash: [u8; 32],   // BLAKE3
    pub data: Vec<u8>,    // raw bytes (may be empty if chunk already in shadow)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Handshake {
    pub device_id: DeviceId,
    pub pubkey: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncRequest {
    pub device_id: DeviceId,
    pub path_timestamps: std::collections::HashMap<String, u64>,
}
