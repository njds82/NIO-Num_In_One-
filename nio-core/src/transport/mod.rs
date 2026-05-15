use async_trait::async_trait;
use anyhow::Result;
use serde::{Deserialize, Serialize};

pub mod protocol;
pub mod tcp;
pub mod usb;
pub mod bluetooth;
pub mod manager;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Peer {
    pub name: String,
    pub device_id: [u8; 32],
    pub pubkey: String,
    pub transport: String,
}

#[async_trait]
pub trait Transport: Send + Sync {
    fn name(&self) -> &str;
    async fn connect(&self, peer: &Peer) -> Result<Box<dyn Connection>>;
    async fn listen(&self) -> Result<Box<dyn Listener>>;
    fn priority(&self) -> u8;   // lower = preferred
    fn is_available(&self) -> bool;
}

#[async_trait]
pub trait Connection: Send + Sync {
    async fn send(&mut self, data: &[u8]) -> Result<()>;
    async fn recv(&mut self) -> Result<Vec<u8>>;
    async fn close(self: Box<Self>) -> Result<()>;
}

#[async_trait]
pub trait Listener: Send + Sync {
    async fn accept(&mut self) -> Result<Box<dyn Connection>>;
}
