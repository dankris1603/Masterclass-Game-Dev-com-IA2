#![allow(dead_code)]

pub const MAGIC_EVTXQOI1: &[u8; 8] = b"EVTXQOI1";

pub struct TextureAsset {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl TextureAsset {
    pub fn decode_evtxqoi(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 8 || &bytes[..8] != MAGIC_EVTXQOI1 {
            return Err("Invalid EVTXQOI1 header".to_string());
        }
        let (header, rgba) =
            qoi::decode_to_vec(&bytes[8..]).map_err(|e| format!("QOI decode error: {:?}", e))?;
        Ok(Self {
            width: header.width,
            height: header.height,
            rgba,
        })
    }
}
