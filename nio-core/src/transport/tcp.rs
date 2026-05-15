use super::{Connection, Listener, Peer, Transport};
use async_trait::async_trait;
use anyhow::{Result, anyhow};

pub struct TcpTransport {
    priority: u8,
}

impl TcpTransport {
    pub fn new() -> Self {
        Self { priority: 1 }
    }
}

#[async_trait]
impl Transport for TcpTransport {
    fn name(&self) -> &str { "tcp" }

    async fn connect(&self, _peer: &Peer) -> Result<Box<dyn Connection>> {
        Err(anyhow!("TCP transport not yet implemented (v0.3)"))
    }

    async fn listen(&self) -> Result<Box<dyn Listener>> {
        Err(anyhow!("TCP transport not yet implemented (v0.3)"))
    }

    fn priority(&self) -> u8 { self.priority }

    fn is_available(&self) -> bool { true }
}

pub struct TcpConnection;

#[async_trait]
impl Connection for TcpConnection {
    async fn send(&mut self, _data: &[u8]) -> Result<()> { unimplemented!() }
    async fn recv(&mut self) -> Result<Vec<u8>> { unimplemented!() }
    async fn close(self: Box<Self>) -> Result<()> { Ok(()) }
}
