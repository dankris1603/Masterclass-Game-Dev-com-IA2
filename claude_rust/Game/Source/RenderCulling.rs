#![allow(dead_code)]

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct Aabb {
    pub min: [f32; 3],
    pub _pad0: f32,
    pub max: [f32; 3],
    pub _pad1: f32,
}

impl Aabb {
    pub fn from_min_max(min: Vec3, max: Vec3) -> Self {
        Self {
            min: min.to_array(),
            _pad0: 0.0,
            max: max.to_array(),
            _pad1: 0.0,
        }
    }
}

/// Configurações de otimização em tempo real para comparação de desempenho (F7).
#[derive(Debug, Clone, Copy)]
pub struct OptConfig {
    pub frustum_culling: bool,
    pub distance_culling: bool,
    pub prop_cull_dist: f32,
    pub cull_dist: f32,
    pub mob_cull_dist: f32,
    pub gpu_instancing: bool,
    pub shadow_cascades: bool,
    pub shadow_smart_culling: bool,
    pub cpu_anim_culling: bool,
    pub grass_compute: bool,
    pub billboards: bool,
    pub billboard_dist: f32,
    pub mipmaps: bool,
    pub wind_speed: f32,
    pub pbr_reflections: bool,
}

impl Default for OptConfig {
    fn default() -> Self {
        Self {
            frustum_culling: true,
            distance_culling: true,
            prop_cull_dist: 65.0,
            cull_dist: 150.0,
            mob_cull_dist: 200.0,
            gpu_instancing: true,
            shadow_cascades: true,
            shadow_smart_culling: true,
            cpu_anim_culling: true,
            grass_compute: true,
            billboards: true,
            billboard_dist: 52.0,
            mipmaps: true,
            wind_speed: 1.0,
            pbr_reflections: false,
        }
    }
}

impl OptConfig {
    pub fn set_all(&mut self, enabled: bool) {
        self.frustum_culling = enabled;
        self.distance_culling = enabled;
        self.gpu_instancing = enabled;
        self.shadow_cascades = enabled;
        self.shadow_smart_culling = enabled;
        self.cpu_anim_culling = enabled;
        self.grass_compute = enabled;
        self.billboards = enabled;
        self.mipmaps = enabled;
    }
}

/// Métricas de renderização do último frame para exibir no PerfMonitor (F3).
#[derive(Debug, Clone, Copy, Default)]
pub struct RenderStats {
    pub draw_calls: usize,
    pub nature_visible: usize,
    pub nature_total: usize,
    pub billboard_count: usize,
    pub enemies_visible: usize,
    pub enemies_total: usize,
    pub items_visible: usize,
    pub items_total: usize,
    pub shadow_cascades: [usize; 3],
}

/// Frustum de câmera/luz extraído da matriz view_proj (Gribb-Hartmann, NDC z em 0..1 do wgpu).
pub struct Frustum {
    pub planes: [Vec4; 6],
}

impl Frustum {
    pub fn from_view_proj(m: Mat4) -> Self {
        let r0 = m.row(0);
        let r1 = m.row(1);
        let r2 = m.row(2);
        let r3 = m.row(3);

        let raw = [
            r3 + r0, // Left
            r3 - r0, // Right
            r3 + r1, // Bottom
            r3 - r1, // Top
            r2,      // Near (wgpu NDC z in 0..1)
            r3 - r2, // Far
        ];

        let planes = raw.map(|p| {
            let len = p.truncate().length();
            if len > 1e-6 {
                p / len
            } else {
                p
            }
        });

        Self { planes }
    }

    pub fn intersects_aabb(&self, aabb: &Aabb) -> bool {
        for plane in &self.planes {
            let n = plane.truncate();
            let px = if n.x >= 0.0 { aabb.max[0] } else { aabb.min[0] };
            let py = if n.y >= 0.0 { aabb.max[1] } else { aabb.min[1] };
            let pz = if n.z >= 0.0 { aabb.max[2] } else { aabb.min[2] };
            if n.dot(Vec3::new(px, py, pz)) + plane.w < 0.0 {
                return false;
            }
        }
        true
    }

    pub fn intersects_sphere(&self, center: Vec3, radius: f32) -> bool {
        for plane in &self.planes {
            if plane.truncate().dot(center) + plane.w < -radius {
                return false;
            }
        }
        true
    }
}
