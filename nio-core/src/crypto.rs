use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use hkdf::Hkdf;
use sha2::Sha256;
use std::fs;
use x25519_dalek::{PublicKey as XPublicKey, StaticSecret};
use ed25519_dalek::{SigningKey, VerifyingKey, Signature, Signer, Verifier};
use rand::RngCore;
use anyhow::Result;

pub type DeviceId = [u8; 32];
pub type SessionKey = [u8; 32];

/// Section 6.4 — DeviceID
pub fn generate_device_id() -> DeviceId {
    let mut hasher = blake3::Hasher::new();

    #[cfg(target_os = "linux")]
    {
        if let Ok(id) = fs::read_to_string("/etc/machine-id") {
            hasher.update(id.trim().as_bytes());
        } else if let Ok(id) = fs::read_to_string("/var/lib/dbus/machine-id") {
            hasher.update(id.trim().as_bytes());
        }
    }

    if let Ok(hostname) = std::env::var("HOSTNAME") {
        hasher.update(hostname.as_bytes());
    } else if let Ok(output) = std::process::Command::new("hostname").output() {
        hasher.update(&output.stdout);
    }

    hasher.update(b"nio-device-v2-production-salt");
    *hasher.finalize().as_bytes()
}

/// Section 6.2 — Key Derivation
pub fn derive_session_key(
    shared_secret: &[u8; 32],
    device_id_a: &DeviceId,
    device_id_b: &DeviceId,
) -> SessionKey {
    let hk = Hkdf::<Sha256>::new(None, shared_secret);
    let mut info = Vec::with_capacity(64);

    // ترتيب ثابت بغض النظر عن من بدأ الاتصال
    let mut ids = [*device_id_a, *device_id_b];
    ids.sort();
    info.extend_from_slice(&ids[0]);
    info.extend_from_slice(&ids[1]);

    let mut okm = [0u8; 32];
    hk.expand(&info, &mut okm).expect("HKDF expand failed");
    okm
}

/// AES-256-GCM تشفير
pub fn encrypt_with_tag(
    key: &SessionKey,
    plaintext: &[u8],
) -> Result<([u8; 12], Vec<u8>, [u8; 16])> {
    let cipher = Aes256Gcm::new(key.into());
    let mut nonce_bytes = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let ct = cipher
        .encrypt(nonce, plaintext)
        .map_err(|e| anyhow::anyhow!("Encryption failed: {}", e))?;

    if ct.len() < 16 {
        return Err(anyhow::anyhow!("Ciphertext too short"));
    }

    let tag_pos = ct.len() - 16;
    let ciphertext = ct[..tag_pos].to_vec();
    let mut tag = [0u8; 16];
    tag.copy_from_slice(&ct[tag_pos..]);

    Ok((nonce_bytes, ciphertext, tag))
}

/// AES-256-GCM فك تشفير
pub fn decrypt_with_tag(
    key: &SessionKey,
    nonce_bytes: &[u8; 12],
    ciphertext: &[u8],
    tag_bytes: &[u8; 16],
) -> Result<Vec<u8>> {
    let cipher = Aes256Gcm::new(key.into());
    let nonce = Nonce::from_slice(nonce_bytes);

    let mut input = Vec::with_capacity(ciphertext.len() + 16);
    input.extend_from_slice(ciphertext);
    input.extend_from_slice(tag_bytes);

    cipher
        .decrypt(nonce, input.as_slice())
        .map_err(|e| anyhow::anyhow!("Decryption failed: {}", e))
}

/// X25519 ECDH
pub struct DiffieHellmanKeyPair {
    pub secret: StaticSecret,
    pub public: XPublicKey,
}

impl DiffieHellmanKeyPair {
    pub fn new() -> Self {
        let secret = StaticSecret::random_from_rng(rand::thread_rng());
        let public = XPublicKey::from(&secret);
        Self { secret, public }
    }

    pub fn diffie_hellman(&self, other_public: &XPublicKey) -> [u8; 32] {
        self.secret.diffie_hellman(other_public).to_bytes()
    }
}

/// Ed25519 توقيع
pub struct AuthKeyPair {
    pub signing_key: SigningKey,
}

impl AuthKeyPair {
    pub fn new() -> Self {
        let mut bytes = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut bytes);
        Self { signing_key: SigningKey::from_bytes(&bytes) }
    }

    pub fn verifying_key(&self) -> VerifyingKey {
        self.signing_key.verifying_key()
    }

    pub fn sign(&self, message: &[u8]) -> Signature {
        self.signing_key.sign(message)
    }
}

pub fn verify_signature(
    verifying_key: &VerifyingKey,
    message: &[u8],
    signature: &Signature,
) -> Result<()> {
    verifying_key
        .verify(message, signature)
        .map_err(|e| anyhow::anyhow!("Signature verification failed: {}", e))
}

/// Stateful cipher wrapper
pub struct Cipher {
    key: SessionKey,
}

impl Cipher {
    pub fn new(key: SessionKey) -> Self {
        Self { key }
    }

    // إصلاح: Result<T> → anyhow::Result<T>
    pub fn seal(&self, plaintext: &[u8]) -> Result<([u8; 12], Vec<u8>, [u8; 16])> {
        encrypt_with_tag(&self.key, plaintext)
    }

    pub fn open(&self, nonce: &[u8; 12], ciphertext: &[u8], tag: &[u8; 16]) -> Result<Vec<u8>> {
        decrypt_with_tag(&self.key, nonce, ciphertext, tag)
    }
}

/// Section 6.3 — OTP (نسخة الـ core — Android لها نسختها في otp.rs)
pub fn generate_otp() -> String {
    const CHARSET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut rng = rand::thread_rng();
    (0..5)
        .map(|_| CHARSET[(rng.next_u32() as usize) % CHARSET.len()] as char)
        .collect()
}

/// Handshake structs
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct HandshakeRequest {
    pub device_id:           DeviceId,
    pub device_name:         String,
    pub otp:                 String,
    pub ephemeral_public_key: [u8; 32],  // X25519
    pub auth_public_key:      [u8; 32],  // Ed25519
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct HandshakeResponse {
    pub device_id:            DeviceId,
    pub device_name:          String,
    pub ephemeral_public_key: [u8; 32],  // X25519
    pub auth_public_key:      [u8; 32],  // Ed25519
    // إصلاح: [u8; 64] لا تدعم serde — نستخدم Vec<u8>
    pub signature:            Vec<u8>,
}

impl HandshakeResponse {
    pub fn generate_signing_payload(
        request_dh_pub: &[u8; 32],
        response_dh_pub: &[u8; 32],
        otp: &str,
    ) -> Vec<u8> {
        let mut p = Vec::new();
        p.extend_from_slice(request_dh_pub);
        p.extend_from_slice(response_dh_pub);
        p.extend_from_slice(otp.as_bytes());
        p
    }

    pub fn verify(
        &self,
        request: &HandshakeRequest,
        verifying_key: &VerifyingKey,
    ) -> Result<()> {
        let payload = Self::generate_signing_payload(
            &request.ephemeral_public_key,
            &self.ephemeral_public_key,
            &request.otp,
        );
        // إصلاح: from_bytes تُعيد Signature مباشرة (ليست Result في ed25519-dalek 2.x)
        if self.signature.len() != 64 {
            return Err(anyhow::anyhow!("Invalid signature length"));
        }
        let sig_bytes: [u8; 64] = self.signature.as_slice().try_into()
            .map_err(|_| anyhow::anyhow!("Signature slice error"))?;
        let signature = Signature::from_bytes(&sig_bytes);
        verify_signature(verifying_key, &payload, &signature)
    }
}
