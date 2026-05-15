use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "nio")]
#[command(about = "Num-In-One: Zero-server P2P file sync", long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,

    /// Show verbose output
    #[arg(short, long)]
    pub verbose: bool,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Register a file or directory for tracking
    Add {
        /// Path to track
        path: PathBuf,
    },
    /// Compute deltas and push to Android hub
    Push {
        /// Show what would be transferred without sending
        #[arg(long)]
        dry_run: bool,
    },
    /// Pull missing deltas from Android hub
    Update,
    /// Wipe all local .tar archive history
    Purge,
    /// Show tracked paths, last sync time, and peer connection
    Status,
    /// Start pairing wizard (enter OTP, exchange keys)
    Pair {
        /// OTP from peer device
        otp: String,
    },
    /// Remove a trusted peer
    Unpair {
        /// Peer name
        name: String,
    },
}
