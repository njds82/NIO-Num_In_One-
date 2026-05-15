use super::{Connection, Peer, Transport};
use anyhow::{anyhow, Result};
use std::sync::Arc;
use tracing::{info, error};

pub struct TransportManager {
    transports: Vec<Arc<dyn Transport>>,
}

impl TransportManager {
    pub fn new() -> Self {
        Self {
            transports: Vec::new(),
        }
    }

    pub fn register_transport(&mut self, transport: Arc<dyn Transport>) {
        self.transports.push(transport);
        // Keep sorted by priority (lower is better)
        self.transports.sort_by_key(|t| t.priority());
    }

    /// Section 5.2: Tries each available transport in order of priority.
    /// If peer.transport is not "auto", it filters to that specific transport type.
    pub async fn connect_best(&self, peer: &Peer) -> Result<Box<dyn Connection>> {
        let requested_transport = peer.transport.to_lowercase();
        
        for transport in &self.transports {
            // Check if this transport matches the user's preference if set
            if requested_transport != "auto" && transport.name() != requested_transport {
                continue;
            }

            if transport.is_available() {
                match transport.connect(peer).await {
                    Ok(conn) => {
                        info!("Connected to {} via {}", peer.name, transport.name());
                        return Ok(conn);
                    },
                    Err(e) => {
                        error!(
                            "Failed to connect via {} transport (priority {}): {}",
                            transport.name(),
                            transport.priority(),
                            e
                        );
                        continue;
                    }
                }
            }
        }
        Err(anyhow!("All transports failed to connect to peer {}", peer.name))
    }
}
