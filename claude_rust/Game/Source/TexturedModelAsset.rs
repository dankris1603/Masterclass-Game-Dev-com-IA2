#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};

use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct TexturedVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub color: [f32; 3],
    pub tex_layer: u32,
}

pub struct TexturedModelAsset {
    pub vertices: Vec<TexturedVertex>,
    pub indices: Vec<u32>,
    pub bounding_radius: f32,
    pub center_offset: [f32; 3],
}

#[derive(Clone, Debug)]
pub struct VillageAssetMeta {
    pub slug: String,
    pub subcat: String,
    pub display_name: String,
}

pub struct VillageTextureArray {
    pub num_layers: u32,
    pub width: u32,
    pub height: u32,
    pub layers_rgba: Vec<Vec<u8>>,
}

fn find_village_dir() -> Option<PathBuf> {
    let candidates = [
        Path::new("assets/village"),
        Path::new("../Build/Development/assets/village"),
        Path::new("../Build/Debug/assets/village"),
        Path::new("../Build/Release/assets/village"),
    ];
    for c in candidates {
        if c.join("catalog.tsv").exists() {
            return Some(c.to_path_buf());
        }
    }
    None
}

impl VillageTextureArray {
    pub fn load_default() -> Option<Self> {
        let dir = find_village_dir()?;
        Self::load(dir.join("textures.evtxarr1")).ok()
    }

    pub fn load_rel(rel_path: &str) -> Option<Self> {
        let candidates = [
            Path::new("assets").join(rel_path),
            Path::new("../Build/Development/assets").join(rel_path),
            Path::new("../Build/Debug/assets").join(rel_path),
            Path::new("../Build/Release/assets").join(rel_path),
        ];
        for p in candidates {
            if p.exists() {
                if let Ok(arr) = Self::load(p) {
                    return Some(arr);
                }
            }
        }
        None
    }

    pub fn load<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        let bytes = fs::read(path).map_err(|e| format!("Failed to read EVTXARR1: {}", e))?;
        if bytes.len() < 20 || &bytes[0..8] != b"EVTXARR1" {
            return Err("Invalid EVTXARR1 header".to_string());
        }
        let u32_le = |o: usize| u32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]);
        let num_layers = u32_le(8) as usize;
        let width = u32_le(12);
        let height = u32_le(16);

        let mut off = 20usize;
        let mut layers_rgba = Vec::with_capacity(num_layers);
        for _ in 0..num_layers {
            if off + 4 > bytes.len() {
                return Err("Unexpected EOF in EVTXARR1 layer length".to_string());
            }
            let qlen = u32_le(off) as usize;
            off += 4;
            if off + qlen > bytes.len() {
                return Err("Unexpected EOF in EVTXARR1 QOI payload".to_string());
            }
            let (_hdr, rgba) = qoi::decode_to_vec(&bytes[off..off + qlen])
                .map_err(|e| format!("QOI decode error in EVTXARR1: {:?}", e))?;
            off += qlen;
            layers_rgba.push(rgba);
        }

        Ok(Self {
            num_layers: num_layers as u32,
            width,
            height,
            layers_rgba,
        })
    }

    pub fn sample_rgba(&self, layer: u32, u: f32, v: f32) -> [u8; 4] {
        let Some(px) = self.layers_rgba.get(layer as usize) else {
            return [200, 200, 200, 255];
        };
        let w = self.width.max(1) as usize;
        let h = self.height.max(1) as usize;
        let uu = u.rem_euclid(1.0);
        let vv = v.rem_euclid(1.0);
        let ix = ((uu * (w - 1) as f32) as usize).min(w - 1);
        let iy = ((vv * (h - 1) as f32) as usize).min(h - 1);
        let idx = (iy * w + ix) * 4;
        if idx + 3 < px.len() {
            [px[idx], px[idx + 1], px[idx + 2], px[idx + 3]]
        } else {
            [200, 200, 200, 255]
        }
    }
}

impl TexturedModelAsset {
    pub fn load<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        let bytes = fs::read(path).map_err(|e| format!("Failed to read EVTXMDL1: {}", e))?;
        Self::from_bytes(&bytes)
    }

    pub fn load_rel(rel_path: &str) -> Option<Self> {
        let candidates = [
            Path::new("assets").join(rel_path),
            Path::new("../Build/Development/assets").join(rel_path),
            Path::new("../Build/Debug/assets").join(rel_path),
            Path::new("../Build/Release/assets").join(rel_path),
        ];
        for p in candidates {
            if p.exists() {
                if let Ok(m) = Self::load(p) {
                    return Some(m);
                }
            }
        }
        None
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 32 || &bytes[0..8] != b"EVTXMDL1" {
            return Err("Invalid EVTXMDL1 header".to_string());
        }
        let u32_le = |o: usize| u32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]);
        let f32_le = |o: usize| f32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]);

        let num_verts = u32_le(8) as usize;
        let num_indices = u32_le(12) as usize;
        let bounding_radius = f32_le(16);
        let center_offset = [f32_le(20), f32_le(24), f32_le(28)];

        let vert_bytes = num_verts * 48;
        let idx_bytes = num_indices * 4;
        if bytes.len() < 32 + vert_bytes + idx_bytes {
            return Err("Unexpected EOF in EVTXMDL1".to_string());
        }

        let mut vertices = Vec::with_capacity(num_verts);
        let mut off = 32usize;
        for _ in 0..num_verts {
            vertices.push(TexturedVertex {
                position: [f32_le(off), f32_le(off + 4), f32_le(off + 8)],
                normal: [f32_le(off + 12), f32_le(off + 16), f32_le(off + 20)],
                uv: [f32_le(off + 24), f32_le(off + 28)],
                color: [f32_le(off + 32), f32_le(off + 36), f32_le(off + 40)],
                tex_layer: u32_le(off + 44),
            });
            off += 48;
        }

        let mut indices = Vec::with_capacity(num_indices);
        for _ in 0..num_indices {
            indices.push(u32_le(off));
            off += 4;
        }

        Ok(Self {
            vertices,
            indices,
            bounding_radius,
            center_offset,
        })
    }

    pub fn load_village_catalog() -> (Vec<VillageAssetMeta>, Vec<TexturedModelAsset>) {
        let Some(dir) = find_village_dir() else {
            log::warn!("Pasta assets/village não encontrada; catálogo medieval vazio.");
            return (Vec::new(), Vec::new());
        };
        let Ok(tsv) = fs::read_to_string(dir.join("catalog.tsv")) else {
            return (Vec::new(), Vec::new());
        };

        let mut metas = Vec::new();
        let mut models = Vec::new();
        for line in tsv.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() < 3 {
                continue;
            }
            let slug = parts[0].trim();
            let subcat = parts[1].trim();
            let display_name = parts[2].trim();
            let mdl_path = dir.join(format!("{}.evtxmdl1", slug));
            if let Ok(model) = Self::load(&mdl_path) {
                metas.push(VillageAssetMeta {
                    slug: slug.to_string(),
                    subcat: subcat.to_string(),
                    display_name: display_name.to_string(),
                });
                models.push(model);
            }
        }
        log::info!("Catálogo Medieval Village carregado: {} peças.", metas.len());
        (metas, models)
    }
}
