#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};

use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct PbrVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub tangent: [f32; 4],
    pub uv: [f32; 2],
    pub flags: u32,
}

#[derive(Clone, Debug)]
pub struct PbrAssetMeta {
    pub slug: String,
    pub display_name: String,
    pub collider_kind: String,
}

pub struct PbrTextureSet {
    pub width: u32,
    pub height: u32,
    pub albedo_rgba: Vec<u8>,
    pub normal_rgba: Vec<u8>,
    pub arm_rgba: Vec<u8>,
}

pub struct PbrModelAsset {
    pub vertices: Vec<PbrVertex>,
    pub indices: Vec<u32>,
    pub bounding_radius: f32,
    pub center_offset: [f32; 3],
    pub half_extents: [f32; 3],
}

fn find_pbr_dir() -> Option<PathBuf> {
    let candidates = [
        Path::new("assets/pbr"),
        Path::new("../Build/Development/assets/pbr"),
        Path::new("../Build/Debug/assets/pbr"),
        Path::new("../Build/Release/assets/pbr"),
    ];
    for c in candidates {
        if c.join("catalog.tsv").exists() {
            return Some(c.to_path_buf());
        }
    }
    None
}

impl PbrTextureSet {
    pub fn load<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        let bytes = fs::read(path).map_err(|e| format!("Failed to read EVPBRT01: {}", e))?;
        if bytes.len() < 16 || &bytes[0..8] != b"EVPBRT01" {
            return Err("Invalid EVPBRT01 header".to_string());
        }
        let u32_le = |o: usize| u32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]);
        let width = u32_le(8);
        let height = u32_le(12);
        let mut off = 16usize;
        let mut maps = Vec::with_capacity(3);
        for _ in 0..3 {
            if off + 4 > bytes.len() {
                return Err("Unexpected EOF in EVPBRT01".to_string());
            }
            let qlen = u32_le(off) as usize;
            off += 4;
            if off + qlen > bytes.len() {
                return Err("Unexpected EOF in EVPBRT01 payload".to_string());
            }
            let (_hdr, rgba) = qoi::decode_to_vec(&bytes[off..off + qlen])
                .map_err(|e| format!("QOI decode error in EVPBRT01: {:?}", e))?;
            off += qlen;
            maps.push(rgba);
        }
        let arm_rgba = maps.pop().unwrap_or_default();
        let normal_rgba = maps.pop().unwrap_or_default();
        let albedo_rgba = maps.pop().unwrap_or_default();
        Ok(Self {
            width,
            height,
            albedo_rgba,
            normal_rgba,
            arm_rgba,
        })
    }

    pub fn sample_albedo(&self, u: f32, v: f32) -> [u8; 4] {
        let w = self.width.max(1) as usize;
        let h = self.height.max(1) as usize;
        let uu = u.rem_euclid(1.0);
        let vv = v.rem_euclid(1.0);
        let ix = ((uu * (w - 1) as f32) as usize).min(w - 1);
        let iy = ((vv * (h - 1) as f32) as usize).min(h - 1);
        let idx = (iy * w + ix) * 4;
        if idx + 3 < self.albedo_rgba.len() {
            [
                self.albedo_rgba[idx],
                self.albedo_rgba[idx + 1],
                self.albedo_rgba[idx + 2],
                self.albedo_rgba[idx + 3],
            ]
        } else {
            [200, 200, 200, 255]
        }
    }
}

impl PbrModelAsset {
    pub fn load<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        let bytes = fs::read(path).map_err(|e| format!("Failed to read EVPBRM01: {}", e))?;
        if bytes.len() < 44 || &bytes[0..8] != b"EVPBRM01" {
            return Err("Invalid EVPBRM01 header".to_string());
        }
        let u32_le = |o: usize| u32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]);
        let f32_le = |o: usize| f32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]);

        let num_verts = u32_le(8) as usize;
        let num_indices = u32_le(12) as usize;
        let bounding_radius = f32_le(16);
        let center_offset = [f32_le(20), f32_le(24), f32_le(28)];
        let half_extents = [f32_le(32), f32_le(36), f32_le(40)];

        let vert_bytes = num_verts * 52;
        let idx_bytes = num_indices * 4;
        if bytes.len() < 44 + vert_bytes + idx_bytes {
            return Err("Unexpected EOF in EVPBRM01".to_string());
        }

        let mut vertices = Vec::with_capacity(num_verts);
        let mut off = 44usize;
        for _ in 0..num_verts {
            vertices.push(PbrVertex {
                position: [f32_le(off), f32_le(off + 4), f32_le(off + 8)],
                normal: [f32_le(off + 12), f32_le(off + 16), f32_le(off + 20)],
                tangent: [f32_le(off + 24), f32_le(off + 28), f32_le(off + 32), f32_le(off + 36)],
                uv: [f32_le(off + 40), f32_le(off + 44)],
                flags: u32_le(off + 48),
            });
            off += 52;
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
            half_extents,
        })
    }

    pub fn load_pbr_catalog() -> (Vec<PbrAssetMeta>, Vec<PbrModelAsset>, Vec<PbrTextureSet>) {
        let Some(dir) = find_pbr_dir() else {
            return (Vec::new(), Vec::new(), Vec::new());
        };
        let Ok(tsv) = fs::read_to_string(dir.join("catalog.tsv")) else {
            return (Vec::new(), Vec::new(), Vec::new());
        };
        let mut metas = Vec::new();
        let mut models = Vec::new();
        let mut tex_sets = Vec::new();
        for line in tsv.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() < 3 {
                continue;
            }
            let slug = parts[0].trim();
            let display_name = parts[1].trim();
            let collider_kind = parts[2].trim();
            if let (Ok(m), Ok(t)) = (
                Self::load(dir.join(format!("{}.evpbrm01", slug))),
                PbrTextureSet::load(dir.join(format!("{}.evpbrt01", slug))),
            ) {
                metas.push(PbrAssetMeta {
                    slug: slug.to_string(),
                    display_name: display_name.to_string(),
                    collider_kind: collider_kind.to_string(),
                });
                models.push(m);
                tex_sets.push(t);
            }
        }
        log::info!("Catálogo PBR carregado: {} assets.", metas.len());
        (metas, models, tex_sets)
    }
}
