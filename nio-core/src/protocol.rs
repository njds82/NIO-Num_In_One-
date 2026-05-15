use crate::crypto::{self, SessionKey, DeviceId};
use crate::{MessageType, NioPacket};
use anyhow::Result;
use serde::{Deserialize, Serialize};

pub struct ProtocolHandler {
    session_key: SessionKey,
    device_id:   DeviceId,
}

impl ProtocolHandler {
    pub fn new(session_key: SessionKey, device_id: DeviceId) -> Self {
        Self { session_key, device_id }
    }

    pub fn seal<T: Serialize>(&self, msg_type: MessageType, payload: &T) -> Result<NioPacket> {
        let serialized = rmp_serde::to_vec(payload)?;
        let (nonce, ciphertext, tag) = crypto::encrypt_with_tag(&self.session_key, &serialized)?;
        Ok(NioPacket {
            version: 1,
            msg_type,
            device_id: self.device_id,
            nonce,
            ciphertext,
            tag,
        })
    }

    pub fn open<T: for<'a> Deserialize<'a>>(&self, packet: &NioPacket) -> Result<T> {
        let plaintext = crypto::decrypt_with_tag(
            &self.session_key,
            &packet.nonce,
            &packet.ciphertext,
            &packet.tag,
        )?;
        Ok(rmp_serde::from_slice(&plaintext)?)
    }
}
