# num-in-one (NIO) — Software Architecture Specification
**Version:** 0.1-draft  
**Language:** Rust (primary)  
**Targets:** Arch Linux (x86_64) · Android (aarch64, API 26+)  
**License:** MIT

---

## 1. Project Overview

NIO is a zero-server, decentralized file synchronization tool. No data ever touches a third-party server. All transfers happen over direct peer-to-peer links using a multi-transport abstraction layer.

```
Arch Linux (Client)  ←──── P2P Link ────→  Android (Relay Hub)
  .numinoneSone           TCP/BT/USB          numinoneSnum/
  .numinoneStwo
  config.toml
```

---

## 2. Repository Layout

```
nio/
├── Cargo.toml                   # workspace root
├── nio-core/                    # shared types, crypto, delta engine
│   ├── src/
│   │   ├── lib.rs
│   │   ├── crypto.rs            # AES-256-GCM, Ed25519, key derivation
│   │   ├── delta.rs             # BLAKE3 diff + binary patch
│   │   ├── proto/               # .proto schemas (prost codegen)
│   │   │   └── nio.proto
│   │   └── transport/
│   │       ├── mod.rs           # TransportLayer trait
│   │       ├── tcp.rs           # libp2p / WebRTC
│   │       ├── bluetooth.rs     # BlueZ RFCOMM
│   │       └── usb.rs           # ADB pipe
├── nio-daemon/                  # Arch Linux daemon + CLI
│   ├── src/
│   │   ├── main.rs
│   │   ├── daemon.rs            # event loop, systemd notify
│   │   ├── watcher.rs           # notify crate — FS events
│   │   ├── archive.rs           # rotation logic (tar)
│   │   ├── cli.rs               # clap commands
│   │   └── config.rs            # config.toml parser
├── nio-android/                 # Android Foreground Service (Rust JNI + Kotlin shell)
│   ├── src/
│   │   ├── lib.rs               # JNI entry point
│   │   ├── service.rs           # relay hub logic
│   │   └── otp.rs               # 5-char OTP generator
│   └── android/
│       ├── NioService.kt
│       └── MainActivity.kt
└── deploy/
    ├── nio-daemon.service        # systemd unit
    └── install.sh
```

---

## 3. Storage Layout

### 3.1 Arch Linux

| Path | Purpose |
|---|---|
| `~/.numinoneSone/` | Incoming files from Android — staging area before applying |
| `~/.numinoneStwo/` | Shadow mirror — content-addressable objects (Git-like) |
| `~/.config/nio/config.toml` | Tracked paths, peer registry, archive limit |
| `~/.local/share/nio/archive/` | Rotated versions: `1.tar`, `2.tar`, … up to limit |

### 3.2 Android

| Path | Purpose |
|---|---|
| `/sdcard/Android/data/io.nio.app/files/.numinoneSnum/` | Hidden relay store — all incoming deltas |
| `numinoneSnum/objects/` | Content-addressable delta objects |
| `numinoneSnum/peers/` | Per-peer metadata: last seen, trusted keys |

### 3.3 Shadow Mirror Format (`.numinoneStwo`)

Inspired by Git's object store. Each tracked file is broken into chunks:

```
.numinoneStwo/
  objects/
    ab/cdef1234...  ← BLAKE3(chunk content), 2+38 hex split
  index/
    <device_id>/    ← one index per tracked path
      <path_hash>   ← MessagePack: {path, mtime, size, chunk_ids[]}
```

This means `.numinoneStwo` never stores full file copies — only changed chunks are kept, similar to binary diffing.

---

## 4. Configuration — `config.toml`

```toml
[device]
id = ""                   # auto-generated on first run from HW UUID hash
name = "loid-vrontara"

[sync]
archive_limit = 5         # max rotated versions per file
push_on_change = true     # auto-push when FS watcher fires

[paths]
tracked = [
  "/home/loid/Documents/notes",
  "/home/loid/projects/rorocode",
]

[[peers]]
name        = "phone"
device_id   = ""          # filled after first handshake
pubkey      = ""          # Ed25519 public key (base64)
transport   = "auto"      # auto | tcp | bluetooth | usb
```

---

## 5. Networking & Transport Layer

### 5.1 Transport Trait

```rust
// nio-core/src/transport/mod.rs

pub trait Transport: Send + Sync {
    async fn connect(&self, peer: &Peer) -> Result<Box<dyn Connection>>;
    async fn listen(&self) -> Result<Box<dyn Listener>>;
    fn priority(&self) -> u8;   // lower = preferred
    fn is_available(&self) -> bool;
}

pub trait Connection: Send + Sync {
    async fn send(&mut self, data: &[u8]) -> Result<()>;
    async fn recv(&mut self) -> Result<Vec<u8>>;
    async fn close(self) -> Result<()>;
}
```

### 5.2 Transport Priority

| Priority | Transport | Crate / API | Condition |
|---|---|---|---|
| 1 | TCP/Internet | `libp2p` + NAT hole-punch | Remote IP reachable |
| 2 | Bluetooth | `bluer` (BlueZ async) | BT adapter present + paired |
| 3 | USB / ADB | `adb-client` crate | ADB device listed |
| 4 | Local LAN | UDP multicast discovery | Same subnet |

The `TransportManager` tries each in order, returns the first that succeeds, and falls back automatically on failure.

### 5.3 NAT Hole-Punching

Uses `libp2p` with the `dcutr` (Direct Connection Upgrade Through Relay) protocol. No relay server is used permanently — it's only used during the hole-punch negotiation, then the connection goes direct.

### 5.4 Wire Protocol

All messages are serialized with **MessagePack** (via `rmp-serde`). Every packet is encrypted with AES-256-GCM before sending (see Section 6).

```protobuf
// Logical schema (implemented as Rust structs + serde)

enum MessageType {
  Handshake       = 1,
  SyncRequest     = 2,
  DeltaPacket     = 3,
  SyncAck         = 4,
  Error           = 5,
}

struct NioPacket {
  version:  u8,
  msg_type: MessageType,
  device_id: [u8; 32],
  payload:  Vec<u8>,     // MessagePack-encoded inner struct
  nonce:    [u8; 12],    // AES-GCM nonce
  tag:      [u8; 16],    // AES-GCM auth tag
}

struct DeltaPacket {
  target_path: String,
  timestamp:   u64,
  chunks:      Vec<Chunk>,
}

struct Chunk {
  offset: u64,
  hash:   [u8; 32],   // BLAKE3
  data:   Vec<u8>,    // raw bytes (may be empty if chunk already in shadow)
}
```

---

## 6. Security & Authentication

### 6.1 Handshake Flow

```
Android                          Arch Linux
   │                                 │
   │ ── generates 5-char OTP ──────→ (display in app UI)
   │                                 │
   │ ←── DeviceID + OTP ────────────│  (user types OTP on Arch CLI)
   │                                 │
   │ ── verify OTP ─────────────────│
   │ ── exchange Ed25519 pubkeys ───→│
   │ ←── Ed25519 pubkeys ───────────│
   │                                 │
   │ ── ECDH → shared secret ───────│  (both sides derive same key)
   │ ── HKDF → AES-256-GCM key ────│
   │                                 │
   │  All subsequent traffic: AES-256-GCM encrypted + MAC verified
```

### 6.2 Key Derivation

```rust
// nio-core/src/crypto.rs

use hkdf::Hkdf;
use sha2::Sha256;

pub fn derive_session_key(
    shared_secret: &[u8; 32],  // from ECDH
    device_id_a: &[u8; 32],
    device_id_b: &[u8; 32],
) -> [u8; 32] {
    let hk = Hkdf::<Sha256>::new(None, shared_secret);
    let info = [device_id_a, device_id_b].concat();
    let mut okm = [0u8; 32];
    hk.expand(&info, &mut okm).expect("HKDF expand failed");
    okm
}
```

### 6.3 OTP Generation (Android)

```kotlin
// OTP is generated once and stored in EncryptedSharedPreferences
// It persists across reboots until the user resets pairing

fun generateOtp(): String {
    val chars = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789" // no ambiguous chars
    return (1..5).map { chars.random() }.joinToString("")
}
```

### 6.4 DeviceID Generation

```rust
// Combine multiple hardware identifiers, hash with BLAKE3
// On Linux: machine-id + first NIC MAC + CPU serial
// On Android: ANDROID_ID + Build.SERIAL (if available)

pub fn generate_device_id() -> [u8; 32] {
    let mut input = String::new();
    // read /etc/machine-id
    if let Ok(id) = std::fs::read_to_string("/etc/machine-id") {
        input.push_str(id.trim());
    }
    // read first non-loopback MAC
    input.push_str(&read_mac_address());
    blake3::hash(input.as_bytes()).into()
}
```

---

## 7. Delta Sync Algorithm

### 7.1 Push Flow (Arch → Android)

```
1. FS watcher (notify) fires: path changed
2. Read file → split into 4KB chunks → BLAKE3 each chunk
3. Compare chunk hashes against .numinoneStwo index
4. Identify changed/added chunks
5. Package DeltaPacket { target_path, timestamp, chunks: [changed only] }
6. Serialize with MessagePack
7. Encrypt with session key (AES-256-GCM)
8. Send via TransportManager (best available link)
9. On SyncAck received: update .numinoneStwo index
10. Rotate old version to archive/ as N.tar
```

### 7.2 Pull Flow (Android → Arch)

```
1. Arch sends SyncRequest { device_id, path_timestamps: HashMap<String, u64> }
2. Android compares timestamps with numinoneSnum records
3. Android sends back missing DeltaPackets for each stale path
4. Arch receives into .numinoneSone/
5. Arch reconstructs full file from shadow + new chunks
6. Arch writes to original target path (atomic rename)
7. Arch updates .numinoneStwo index
```

### 7.3 BLAKE3 Chunking

```rust
// nio-core/src/delta.rs

const CHUNK_SIZE: usize = 4096; // 4KB fixed-size chunks

pub struct FileIndex {
    pub path:      PathBuf,
    pub mtime:     u64,
    pub size:      u64,
    pub chunks:    Vec<ChunkMeta>,
}

pub struct ChunkMeta {
    pub offset:    u64,
    pub hash:      [u8; 32],
}

pub fn index_file(path: &Path) -> Result<FileIndex> {
    let data = std::fs::read(path)?;
    let meta = std::fs::metadata(path)?;
    let chunks = data
        .chunks(CHUNK_SIZE)
        .enumerate()
        .map(|(i, chunk)| ChunkMeta {
            offset: (i * CHUNK_SIZE) as u64,
            hash:   *blake3::hash(chunk).as_bytes(),
        })
        .collect();
    Ok(FileIndex {
        path:   path.to_owned(),
        mtime:  meta.modified()?.duration_since(UNIX_EPOCH)?.as_secs(),
        size:   meta.len(),
        chunks,
    })
}

pub fn diff(old: &FileIndex, new: &FileIndex) -> Vec<ChunkMeta> {
    let old_set: HashSet<[u8; 32]> = old.chunks.iter().map(|c| c.hash).collect();
    new.chunks.iter()
       .filter(|c| !old_set.contains(&c.hash))
       .cloned()
       .collect()
}
```

---

## 8. File Rotation & Recovery

```rust
// nio-daemon/src/archive.rs

pub fn rotate_file(path: &Path, archive_dir: &Path, limit: usize) -> Result<()> {
    // Shift existing archives: limit.tar → deleted, (n).tar → (n+1).tar
    for i in (1..limit).rev() {
        let old = archive_dir.join(format!("{}.tar", i));
        let new = archive_dir.join(format!("{}.tar", i + 1));
        if old.exists() {
            if i + 1 > limit {
                std::fs::remove_file(&old)?;
            } else {
                std::fs::rename(&old, &new)?;
            }
        }
    }
    // Move current file to 1.tar
    let dest = archive_dir.join("1.tar");
    let mut ar = tar::Builder::new(File::create(&dest)?);
    ar.append_path_with_name(path, path.file_name().unwrap())?;
    ar.finish()?;
    Ok(())
}
```

---

## 9. CLI Commands

```
USAGE:
    nio <COMMAND>

COMMANDS:
    add <path>     Register a file or directory for tracking
    push           Compute deltas and push to Android hub
    update         Pull missing deltas from Android hub
    purge          Wipe all local .tar archive history
    status         Show tracked paths, last sync time, peer connection
    pair           Start pairing wizard (enter OTP, exchange keys)
    unpair         Remove a trusted peer

OPTIONS:
    -v, --verbose  Show delta details and transfer stats
    -q, --quiet    Suppress all output except errors
        --dry-run  Show what would be transferred without sending
```

### CLI Usage Examples

```bash
# Add a directory to tracking
nio add ~/projects/rorocode

# Check what will be sent (dry run)
nio push --dry-run

# Push all changes to Android
nio push

# Pull updates from Android
nio update

# Wipe all local archives
nio purge

# See current state
nio status
```

---

## 10. Daemon & Android Service

### 10.1 systemd Unit (`nio-daemon.service`)

```ini
[Unit]
Description=num-in-one sync daemon
After=network.target bluetooth.target

[Service]
Type=notify
ExecStart=/usr/local/bin/nio-daemon
Restart=on-failure
RestartSec=5
User=%i
Environment=RUST_LOG=info
WatchdogSec=30

[Install]
WantedBy=default.target
```

Enable per user:
```bash
systemctl --user enable --now nio-daemon.service
```

### 10.2 Android Foreground Service (Kotlin shell)

```kotlin
class NioService : Service() {
    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val notification = buildNotification("NIO syncing…")
        startForeground(NIO_NOTIF_ID, notification)
        // Delegate to Rust JNI
        NioCore.startRelay()
        return START_STICKY
    }
    override fun onDestroy() { NioCore.stopRelay() }
}
```

The Rust core is compiled as a shared library (`libnioc.so`) and called via JNI. This keeps the Android battery impact minimal — all heavy lifting is in Rust.

---

## 11. Error Handling & Resumption

| Scenario | Behavior |
|---|---|
| Transfer interrupted mid-chunk | Store received chunks in `.numinoneSone/partial/`, resume on next connect |
| Peer unreachable | Queue delta in `~/.local/share/nio/queue/`, retry with exponential backoff |
| Shadow index corrupt | Re-index all tracked paths, rebuild from source files |
| Archive disk full | Skip rotation, log warning, continue sync |
| OTP mismatch | Reject handshake, increment failed-attempt counter, lock after 5 fails |

---

## 12. Dependencies (`Cargo.toml`)

```toml
[workspace]
members = ["nio-core", "nio-daemon", "nio-android"]

# nio-core
blake3       = "1.5"
aes-gcm      = "0.10"
ed25519-dalek = "2.1"
x25519-dalek = "2.0"
hkdf         = "0.12"
sha2         = "0.10"
rmp-serde    = "1.3"      # MessagePack
libp2p       = { version = "0.54", features = ["tcp", "noise", "yamux", "dcutr", "relay"] }

# nio-daemon
clap         = { version = "4.5", features = ["derive"] }
notify       = "6.1"      # cross-platform FS watcher
tar          = "0.4"
tokio        = { version = "1", features = ["full"] }
tracing      = "0.1"
tracing-subscriber = "0.3"
serde        = { version = "1", features = ["derive"] }
toml         = "0.8"

# Bluetooth
bluer        = { version = "0.17", features = ["rfcomm"] }
```

---

## 13. Build & Install

### Arch Linux

```bash
# Clone
git clone https://github.com/rorocode/num-in-one.git
cd num-in-one

# Build release
cargo build --release -p nio-daemon

# Install
sudo cp target/release/nio-daemon /usr/local/bin/
sudo cp target/release/nio /usr/local/bin/
cp deploy/nio-daemon.service ~/.config/systemd/user/

systemctl --user daemon-reload
systemctl --user enable --now nio-daemon
```

### Android

```bash
# Cross-compile Rust core for aarch64-linux-android
rustup target add aarch64-linux-android
cargo build --release -p nio-android --target aarch64-linux-android

# Copy .so into Android project
cp target/aarch64-linux-android/release/libnioc.so \
   nio-android/android/app/src/main/jniLibs/arm64-v8a/

# Build APK
cd nio-android/android && ./gradlew assembleRelease
```

---

## 14. Performance Targets

| Metric | Target |
|---|---|
| CPU on Arch (idle watch) | < 0.5% average |
| CPU on Android (relay idle) | < 1% average |
| Memory on Android | < 20 MB RSS |
| 100 MB file sync (local WiFi) | < 12 seconds |
| Small file (< 1 KB) latency | < 200 ms |
| BLAKE3 throughput | > 1 GB/s on i3-1005G1 |

---

## 15. Roadmap

- [ ] v0.1 — Core delta engine + TCP transport + basic CLI
- [ ] v0.2 — Bluetooth transport + Android APK skeleton
- [ ] v0.3 — USB/ADB transport + full handshake
- [ ] v0.4 — File rotation + purge + status command
- [ ] v0.5 — Partial transfer resume + error recovery
- [ ] v1.0 — Stable wire format + stable config schema
