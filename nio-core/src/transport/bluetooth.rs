use super::{Connection, Listener, Peer, Transport};
use async_trait::async_trait;
use anyhow::{Result, anyhow};

pub struct BluetoothTransport {
    priority: u8,
}

impl BluetoothTransport {
    pub fn new() -> Self {
        Self { priority: 2 } // Priority 2 as per Section 5.2
    }
}

#[async_trait]
impl Transport for BluetoothTransport {
    fn name(&self) -> &str {
        "bluetooth"
    }

    async fn connect(&self, _peer: &Peer) -> Result<Box<dyn Connection>> {
        // Placeholder for BlueZ RFCOMM connection logic
        Err(anyhow!("Bluetooth RFCOMM connection not implemented (requires BlueZ stack)"))
    }

    async fn listen(&self) -> Result<Box<dyn Listener>> {
        Err(anyhow!("Bluetooth listening not implemented"))
    }

    fn priority(&self) -> u8 {
        self.priority
    }

    fn is_available(&self) -> bool {
        // Normally would check if a BT adapter is powered on
        false
    }
}
