#![allow(dead_code)]

use std::fs;
use std::path::Path;

use bytemuck::{Pod, Zeroable};

use crate::item::ItemType;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct StaticVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
}

pub struct StaticModelAsset {
    pub vertices: Vec<StaticVertex>,
    pub indices: Vec<u32>,
}

impl StaticModelAsset {
    pub fn load<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        let bytes = fs::read(path).map_err(|e| format!("Failed to read static model: {}", e))?;
        if bytes.len() >= 32 && &bytes[0..8] == b"EVTXMDL1" {
            let tm = crate::textured_model_asset::TexturedModelAsset::from_bytes(&bytes)?;
            let vertices = tm
                .vertices
                .into_iter()
                .map(|v| StaticVertex {
                    position: v.position,
                    normal: v.normal,
                    color: [v.color[0] * 0.35, v.color[1] * 0.58, v.color[2] * 0.22],
                })
                .collect();
            return Ok(Self {
                vertices,
                indices: tm.indices,
            });
        }
        if bytes.len() < 16 || &bytes[0..8] != b"EVSTMDL1" {
            return Err("Invalid EVSTMDL1 header".to_string());
        }
        let num_verts = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
        let num_indices =
            u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;

        let vert_bytes = num_verts * 36;
        let idx_bytes = num_indices * 4;
        if bytes.len() < 16 + vert_bytes + idx_bytes {
            return Err("Unexpected EOF in EVSTMDL1".to_string());
        }

        let mut vertices = Vec::with_capacity(num_verts);
        let mut off = 16;
        for _ in 0..num_verts {
            let f = |o: usize| -> f32 {
                f32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]])
            };
            vertices.push(StaticVertex {
                position: [f(off), f(off + 4), f(off + 8)],
                normal: [f(off + 12), f(off + 16), f(off + 20)],
                color: [f(off + 24), f(off + 28), f(off + 32)],
            });
            off += 36;
        }

        let mut indices = Vec::with_capacity(num_indices);
        for _ in 0..num_indices {
            indices.push(u32::from_le_bytes([
                bytes[off],
                bytes[off + 1],
                bytes[off + 2],
                bytes[off + 3],
            ]));
            off += 4;
        }

        Ok(Self { vertices, indices })
    }

    pub fn load_rel(rel_path: &str) -> Option<Self> {
        let candidates = [
            Path::new("assets").join(rel_path),
            Path::new("../Build/Debug/assets").join(rel_path),
            Path::new("../Build/Development/assets").join(rel_path),
        ];
        for path in &candidates {
            if path.exists() {
                match Self::load(path) {
                    Ok(model) => return Some(model),
                    Err(err) => log::warn!("Failed to load static model {:?}: {}", path, err),
                }
            }
        }
        None
    }

    pub fn load_for_item(item: ItemType) -> Self {
        let filename = match item {
            ItemType::IronSword | ItemType::StingSword => "iron_sword.evstmdl1",
            ItemType::BattleAxe => "battle_axe.evstmdl1",
            ItemType::HealthPotion => "health_potion.evstmdl1",
            ItemType::RangerArmor => "ranger_armor.evstmdl1",
            ItemType::PeasantArmor => "peasant_armor.evstmdl1",
        };
        let candidates = [
            Path::new("assets/items").join(filename),
            Path::new("../Build/Debug/assets/items").join(filename),
            Path::new("../Build/Development/assets/items").join(filename),
        ];
        for path in &candidates {
            if path.exists() {
                if let Ok(model) = Self::load(path) {
                    log::info!(
                        "Loaded item model {:?} ({} verts)",
                        path,
                        model.vertices.len()
                    );
                    return model;
                }
            }
        }
        Self::procedural_for_item(item)
    }

    pub fn procedural_for_item(item: ItemType) -> Self {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let c = item.color_rgb();

        match item {
            ItemType::IronSword | ItemType::StingSword => {
                // Cabo + guarda + lâmina
                push_box(&mut vertices, &mut indices, [0.0, 0.12, 0.0], [0.04, 0.14, 0.04], [0.35, 0.22, 0.12]);
                push_box(&mut vertices, &mut indices, [0.0, 0.28, 0.0], [0.16, 0.03, 0.05], [0.75, 0.65, 0.25]);
                push_box(&mut vertices, &mut indices, [0.0, 0.65, 0.0], [0.045, 0.36, 0.015], c);
            }
            ItemType::BattleAxe => {
                // Cabo longo + lâmina larga
                push_box(&mut vertices, &mut indices, [0.0, 0.40, 0.0], [0.04, 0.42, 0.04], [0.40, 0.26, 0.14]);
                push_box(&mut vertices, &mut indices, [0.14, 0.68, 0.0], [0.14, 0.16, 0.03], [0.78, 0.80, 0.85]);
            }
            ItemType::HealthPotion => {
                // Frasco + rolha
                push_box(&mut vertices, &mut indices, [0.0, 0.18, 0.0], [0.16, 0.18, 0.16], c);
                push_box(&mut vertices, &mut indices, [0.0, 0.40, 0.0], [0.07, 0.06, 0.07], [0.75, 0.65, 0.50]);
            }
            ItemType::RangerArmor | ItemType::PeasantArmor => {
                // Peitoral estilizado
                push_box(&mut vertices, &mut indices, [0.0, 0.28, 0.0], [0.24, 0.26, 0.16], c);
                push_box(&mut vertices, &mut indices, [-0.26, 0.42, 0.0], [0.08, 0.08, 0.14], c);
                push_box(&mut vertices, &mut indices, [0.26, 0.42, 0.0], [0.08, 0.08, 0.14], c);
            }
        }

        Self { vertices, indices }
    }

    pub fn procedural_quest_marker() -> Self {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let gold = [0.98, 0.82, 0.16];
        // Barra vertical do "!" e ponto inferior
        push_box(&mut vertices, &mut indices, [0.0, 0.22, 0.0], [0.055, 0.16, 0.055], gold);
        push_box(&mut vertices, &mut indices, [0.0, -0.02, 0.0], [0.055, 0.055, 0.055], gold);
        Self { vertices, indices }
    }
}

fn push_box(
    verts: &mut Vec<StaticVertex>,
    inds: &mut Vec<u32>,
    center: [f32; 3],
    half: [f32; 3],
    color: [f32; 3],
) {
    let [cx, cy, cz] = center;
    let [hx, hy, hz] = half;
    let base = verts.len() as u32;

    let faces = [
        // +Z
        ([cx - hx, cy - hy, cz + hz], [cx + hx, cy - hy, cz + hz], [cx + hx, cy + hy, cz + hz], [cx - hx, cy + hy, cz + hz], [0.0, 0.0, 1.0]),
        // -Z
        ([cx + hx, cy - hy, cz - hz], [cx - hx, cy - hy, cz - hz], [cx - hx, cy + hy, cz - hz], [cx + hx, cy + hy, cz - hz], [0.0, 0.0, -1.0]),
        // +X
        ([cx + hx, cy - hy, cz + hz], [cx + hx, cy - hy, cz - hz], [cx + hx, cy + hy, cz - hz], [cx + hx, cy + hy, cz + hz], [1.0, 0.0, 0.0]),
        // -X
        ([cx - hx, cy - hy, cz - hz], [cx - hx, cy - hy, cz + hz], [cx - hx, cy + hy, cz + hz], [cx - hx, cy + hy, cz - hz], [-1.0, 0.0, 0.0]),
        // +Y
        ([cx - hx, cy + hy, cz + hz], [cx + hx, cy + hy, cz + hz], [cx + hx, cy + hy, cz - hz], [cx - hx, cy + hy, cz - hz], [0.0, 1.0, 0.0]),
        // -Y
        ([cx - hx, cy - hy, cz - hz], [cx + hx, cy - hy, cz - hz], [cx + hx, cy - hy, cz + hz], [cx - hx, cy - hy, cz + hz], [0.0, -1.0, 0.0]),
    ];

    for (i, (p0, p1, p2, p3, n)) in faces.iter().enumerate() {
        let f_base = base + (i as u32) * 4;
        verts.push(StaticVertex { position: *p0, normal: *n, color });
        verts.push(StaticVertex { position: *p1, normal: *n, color });
        verts.push(StaticVertex { position: *p2, normal: *n, color });
        verts.push(StaticVertex { position: *p3, normal: *n, color });
        inds.extend_from_slice(&[f_base, f_base + 1, f_base + 2, f_base, f_base + 2, f_base + 3]);
    }
}
