use super::{Connection, Listener, Peer, Transport};
use async_trait::async_trait;
use anyhow::{Result, anyhow};

pub struct UsbTransport {
    priority: u8,
}

impl UsbTransport {
    pub fn new() -> Self {
        Self { priority: 3 } // Priority 3 as per Section 5.2
    }
}

#[async_trait]
impl Transport for UsbTransport {
    fn name(&self) -> &str {
        "usb"
    }

    async fn connect(&self, _peer: &Peer) -> Result<Box<dyn Connection>> {
        // Placeholder for ADB pipe connection logic
        Err(anyhow!("USB ADB transport connection not implemented"))
    }

    async fn listen(&self) -> Result<Box<dyn Listener>> {
        Err(anyhow!("USB ADB transport listening not implemented"))
    }

    fn priority(&self) -> u8 {
        self.priority
    }

    fn is_available(&self) -> bool {
        // In a real implementation, we'd check for ADB devices
        false
    }
}
