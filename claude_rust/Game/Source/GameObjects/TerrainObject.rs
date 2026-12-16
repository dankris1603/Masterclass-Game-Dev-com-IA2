#![allow(dead_code)]

use glam::Vec3;
use rapier3d::prelude::*;

use crate::physics_layers::PhysicsWorld;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrushMode {
    Raise,
    Lower,
    Smooth,
    Flatten,
}

pub struct TerrainMeshData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
}

pub struct TerrainObject {
    pub grid_size: usize,
    pub half_extent: f32,
    pub heights: Vec<f32>,
    pub collider_handle: ColliderHandle,
    pub mesh: TerrainMeshData,
}

impl TerrainObject {
    pub fn height_at(x: f32, z: f32) -> f32 {
        (x * 0.08).sin() * 1.2 + (z * 0.08).cos() * 1.2 + ((x + z) * 0.03).sin() * 0.8
    }

    /// Centro X da trilha principal em função de Z (para z >= 2.0).
    pub fn path_center_x(z: f32) -> f32 {
        2.5 + (z * 0.12).sin() * 4.5 + (z - 2.0) * 0.38
    }

    /// Fator [0..1] indicando o quão próximo (x, z) está da trilha de terra batida.
    pub fn path_factor(x: f32, z: f32) -> f32 {
        if !(-2.0..=58.0).contains(&z) {
            return 0.0;
        }
        let cx = Self::path_center_x(z);
        let dist = (x - cx).abs();
        let end_fade = ((z + 2.0) / 4.0).clamp(0.0, 1.0) * ((58.0 - z) / 5.0).clamp(0.0, 1.0);
        let width = 2.6;
        (1.0 - (dist / width)).clamp(0.0, 1.0) * end_fade
    }

    pub fn create_and_register(physics: &mut PhysicsWorld) -> Self {
        let grid_size: usize = 96;
        let half_extent: f32 = 64.0;
        let step = (half_extent * 2.0) / grid_size as f32;
        let side = grid_size + 1;

        let mut heights = Vec::with_capacity(side * side);
        for gz in 0..side {
            for gx in 0..side {
                let x = -half_extent + gx as f32 * step;
                let z = -half_extent + gz as f32 * step;
                heights.push(Self::height_at(x, z));
            }
        }

        let mut indices = Vec::with_capacity(grid_size * grid_size * 6);
        let stride = side as u32;
        for gz in 0..grid_size as u32 {
            for gx in 0..grid_size as u32 {
                let i0 = gz * stride + gx;
                let i1 = i0 + 1;
                let i2 = i0 + stride;
                let i3 = i2 + 1;
                indices.extend_from_slice(&[i0, i2, i1, i1, i2, i3]);
            }
        }

        let (positions, normals, colors) = Self::build_vertex_attributes(grid_size, half_extent, &heights);
        let collider_handle = Self::insert_collider(physics, &positions, &indices);

        Self {
            grid_size,
            half_extent,
            heights,
            collider_handle,
            mesh: TerrainMeshData {
                positions,
                normals,
                colors,
                indices,
            },
        }
    }

    pub fn sample_height(&self, x: f32, z: f32) -> f32 {
        let side = self.grid_size + 1;
        let step = (self.half_extent * 2.0) / self.grid_size as f32;
        let fx = ((x + self.half_extent) / step).clamp(0.0, self.grid_size as f32);
        let fz = ((z + self.half_extent) / step).clamp(0.0, self.grid_size as f32);

        let gx0 = (fx.floor() as usize).min(self.grid_size - 1);
        let gz0 = (fz.floor() as usize).min(self.grid_size - 1);
        let gx1 = gx0 + 1;
        let gz1 = gz0 + 1;
        let tx = fx - gx0 as f32;
        let tz = fz - gz0 as f32;

        let h00 = self.heights[gz0 * side + gx0];
        let h10 = self.heights[gz0 * side + gx1];
        let h01 = self.heights[gz1 * side + gx0];
        let h11 = self.heights[gz1 * side + gx1];

        let h0 = h00 + (h10 - h00) * tx;
        let h1 = h01 + (h11 - h01) * tx;
        h0 + (h1 - h0) * tz
    }

    pub fn apply_brush(
        &mut self,
        cx: f32,
        cz: f32,
        radius: f32,
        strength: f32,
        mode: BrushMode,
        flatten_target: f32,
    ) -> bool {
        let side = self.grid_size + 1;
        let step = (self.half_extent * 2.0) / self.grid_size as f32;
        let r2 = radius * radius;
        let old_heights = if mode == BrushMode::Smooth {
            Some(self.heights.clone())
        } else {
            None
        };

        let mut modified = false;
        for gz in 0..side {
            for gx in 0..side {
                let x = -self.half_extent + gx as f32 * step;
                let z = -self.half_extent + gz as f32 * step;
                let dx = x - cx;
                let dz = z - cz;
                let d2 = dx * dx + dz * dz;
                if d2 > r2 {
                    continue;
                }
                let falloff = (1.0 - (d2.sqrt() / radius)).powi(2);
                let idx = gz * side + gx;
                match mode {
                    BrushMode::Raise => {
                        self.heights[idx] = (self.heights[idx] + strength * falloff).clamp(-15.0, 35.0);
                    }
                    BrushMode::Lower => {
                        self.heights[idx] = (self.heights[idx] - strength * falloff).clamp(-15.0, 35.0);
                    }
                    BrushMode::Flatten => {
                        let t = (strength * 0.35 * falloff).clamp(0.0, 1.0);
                        self.heights[idx] += (flatten_target - self.heights[idx]) * t;
                    }
                    BrushMode::Smooth => {
                        if let Some(ref src) = old_heights {
                            let mut sum: f32 = 0.0;
                            let mut count: f32 = 0.0;
                            for oz in -1isize..=1 {
                                for ox in -1isize..=1 {
                                    let nx = gx as isize + ox;
                                    let nz = gz as isize + oz;
                                    if nx >= 0 && nx < side as isize && nz >= 0 && nz < side as isize {
                                        sum += src[nz as usize * side + nx as usize];
                                        count += 1.0;
                                    }
                                }
                            }
                            let avg = sum / count.max(1.0);
                            let t = (strength * 0.45 * falloff).clamp(0.0, 1.0);
                            self.heights[idx] += (avg - self.heights[idx]) * t;
                        }
                    }
                }
                modified = true;
            }
        }
        modified
    }

    /// Erosão hidráulica por gotas de chuva sobre o heightmap.
    pub fn apply_erosion(&mut self, passes: usize) {
        let droplets = (passes.max(1) * 400).min(24000);
        let n = self.grid_size + 1;
        let max_coord = (n - 2) as f32;
        let mut rng: u32 = 987654321;

        let mut next_rand = || -> f32 {
            rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
            ((rng >> 8) as f32) / ((u32::MAX >> 8) as f32)
        };

        let inertia = 0.15_f32;
        let sediment_capacity_factor = 4.0_f32;
        let min_sediment_capacity = 0.01_f32;
        let erode_speed = 0.30_f32;
        let deposit_speed = 0.30_f32;
        let evaporate_speed = 0.02_f32;
        let gravity = 4.0_f32;
        let max_steps = 32;

        for _ in 0..droplets {
            let mut px = 1.0 + next_rand() * (max_coord - 1.0);
            let mut pz = 1.0 + next_rand() * (max_coord - 1.0);
            let mut dir_x = 0.0_f32;
            let mut dir_z = 0.0_f32;
            let mut speed = 1.0_f32;
            let mut water = 1.0_f32;
            let mut sediment = 0.0_f32;

            for _ in 0..max_steps {
                let gx = (px as usize).min(n - 2);
                let gz = (pz as usize).min(n - 2);
                let u = px - gx as f32;
                let v = pz - gz as f32;

                let i00 = gz * n + gx;
                let i10 = i00 + 1;
                let i01 = i00 + n;
                let i11 = i01 + 1;

                let h00 = self.heights[i00];
                let h10 = self.heights[i10];
                let h01 = self.heights[i01];
                let h11 = self.heights[i11];

                let grad_x = (h10 - h00) * (1.0 - v) + (h11 - h01) * v;
                let grad_z = (h01 - h00) * (1.0 - u) + (h11 - h10) * u;
                let height = h00 * (1.0 - u) * (1.0 - v)
                    + h10 * u * (1.0 - v)
                    + h01 * (1.0 - u) * v
                    + h11 * u * v;

                dir_x = dir_x * inertia - grad_x * (1.0 - inertia);
                dir_z = dir_z * inertia - grad_z * (1.0 - inertia);
                let len = (dir_x * dir_x + dir_z * dir_z).sqrt();
                if len > 1e-5 {
                    dir_x /= len;
                    dir_z /= len;
                } else {
                    let ang = next_rand() * std::f32::consts::TAU;
                    dir_x = ang.cos();
                    dir_z = ang.sin();
                }

                let new_px = px + dir_x;
                let new_pz = pz + dir_z;
                if new_px < 1.0 || new_px >= max_coord || new_pz < 1.0 || new_pz >= max_coord {
                    break;
                }

                let ngx = new_px as usize;
                let ngz = new_pz as usize;
                let nu = new_px - ngx as f32;
                let nv = new_pz - ngz as f32;
                let ni00 = ngz * n + ngx;
                let new_height = self.heights[ni00] * (1.0 - nu) * (1.0 - nv)
                    + self.heights[ni00 + 1] * nu * (1.0 - nv)
                    + self.heights[ni00 + n] * (1.0 - nu) * nv
                    + self.heights[ni00 + n + 1] * nu * nv;

                let delta_h = new_height - height;
                let capacity = (-delta_h * speed * water * sediment_capacity_factor)
                    .max(min_sediment_capacity);

                if sediment > capacity || delta_h > 0.0 {
                    let amount = if delta_h > 0.0 {
                        delta_h.min(sediment)
                    } else {
                        (sediment - capacity) * deposit_speed
                    };
                    sediment -= amount;
                    self.heights[i00] += amount * (1.0 - u) * (1.0 - v);
                    self.heights[i10] += amount * u * (1.0 - v);
                    self.heights[i01] += amount * (1.0 - u) * v;
                    self.heights[i11] += amount * u * v;
                } else {
                    let amount = ((capacity - sediment) * erode_speed).min(-delta_h.min(0.0) + 0.08);
                    sediment += amount;
                    self.heights[i00] -= amount * (1.0 - u) * (1.0 - v);
                    self.heights[i10] -= amount * u * (1.0 - v);
                    self.heights[i01] -= amount * (1.0 - u) * v;
                    self.heights[i11] -= amount * u * v;
                }

                speed = (speed * speed + (-delta_h) * gravity).max(0.05).sqrt();
                water *= 1.0 - evaporate_speed;
                px = new_px;
                pz = new_pz;
            }
        }
    }

    pub fn reset_procedural(&mut self) {
        let side = self.grid_size + 1;
        let step = (self.half_extent * 2.0) / self.grid_size as f32;
        for gz in 0..side {
            for gx in 0..side {
                let x = -self.half_extent + gx as f32 * step;
                let z = -self.half_extent + gz as f32 * step;
                self.heights[gz * side + gx] = Self::height_at(x, z);
            }
        }
    }

    pub fn reset_flat(&mut self) {
        for h in &mut self.heights {
            *h = 0.0;
        }
    }

    pub fn generate_procedural(
        &mut self,
        seed: u32,
        amplitude: f32,
        frequency: f32,
        octaves: u32,
        erosion_passes: usize,
    ) {
        let hash2 = |ix: i32, iz: i32, s: u32| -> f32 {
            let mut n = (ix as u32)
                .wrapping_mul(374761393)
                .wrapping_add((iz as u32).wrapping_mul(668265263))
                .wrapping_add(s.wrapping_mul(1442695041));
            n = (n ^ (n >> 13)).wrapping_mul(1274126177);
            ((n ^ (n >> 16)) & 0x00FF_FFFF) as f32 / 16777215.0
        };
        let value_noise = |x: f32, z: f32, s: u32| -> f32 {
            let ix = x.floor() as i32;
            let iz = z.floor() as i32;
            let fx = x - ix as f32;
            let fz = z - iz as f32;
            let ux = fx * fx * (3.0 - 2.0 * fx);
            let uz = fz * fz * (3.0 - 2.0 * fz);
            let a = hash2(ix, iz, s);
            let b = hash2(ix + 1, iz, s);
            let c = hash2(ix, iz + 1, s);
            let d = hash2(ix + 1, iz + 1, s);
            let ab = a + (b - a) * ux;
            let cd = c + (d - c) * ux;
            (ab + (cd - ab) * uz) * 2.0 - 1.0
        };

        let side = self.grid_size + 1;
        let step = (self.half_extent * 2.0) / self.grid_size as f32;
        let octs = octaves.clamp(1, 7);

        for gz in 0..side {
            for gx in 0..side {
                let x = -self.half_extent + gx as f32 * step;
                let z = -self.half_extent + gz as f32 * step;
                let mut total = 0.0_f32;
                let mut amp = amplitude;
                let mut freq = frequency;
                let mut norm = 0.0_f32;
                for o in 0..octs {
                    total += value_noise(x * freq, z * freq, seed.wrapping_add(o * 97)) * amp;
                    norm += amp;
                    amp *= 0.5;
                    freq *= 2.05;
                }
                let h = if norm > 0.0 {
                    (total / norm) * amplitude
                } else {
                    0.0
                };
                self.heights[gz * side + gx] = h;
            }
        }
        if erosion_passes > 0 {
            self.apply_erosion(erosion_passes);
        }
    }

    pub fn rebuild_mesh_and_collider(&mut self, physics: &mut PhysicsWorld) {
        let (positions, normals, colors) =
            Self::build_vertex_attributes(self.grid_size, self.half_extent, &self.heights);
        self.mesh.positions = positions;
        self.mesh.normals = normals;
        self.mesh.colors = colors;

        physics.collider_set.remove(
            self.collider_handle,
            &mut physics.island_manager,
            &mut physics.rigid_body_set,
            true,
        );
        self.collider_handle =
            Self::insert_collider(physics, &self.mesh.positions, &self.mesh.indices);
    }

    fn insert_collider(
        physics: &mut PhysicsWorld,
        positions: &[[f32; 3]],
        indices: &[u32],
    ) -> ColliderHandle {
        let rapier_vertices: Vec<Point<Real>> = positions
            .iter()
            .map(|p| point![p[0], p[1], p[2]])
            .collect();
        let rapier_indices: Vec<[u32; 3]> = indices
            .chunks_exact(3)
            .map(|c| [c[0], c[1], c[2]])
            .collect();

        let collider = ColliderBuilder::trimesh(rapier_vertices, rapier_indices)
            .expect("Failed to build terrain trimesh collider")
            .friction(0.6)
            .build();
        physics.collider_set.insert(collider)
    }

    fn build_vertex_attributes(
        grid_size: usize,
        half_extent: f32,
        heights: &[f32],
    ) -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 3]>) {
        let side = grid_size + 1;
        let step = (half_extent * 2.0) / grid_size as f32;
        let mut positions = Vec::with_capacity(side * side);
        let mut normals = Vec::with_capacity(side * side);
        let mut colors = Vec::with_capacity(side * side);

        let h_at = |gx: usize, gz: usize| -> f32 {
            heights[gz.min(grid_size) * side + gx.min(grid_size)]
        };

        for gz in 0..side {
            for gx in 0..side {
                let x = -half_extent + gx as f32 * step;
                let z = -half_extent + gz as f32 * step;
                let y = h_at(gx, gz);
                positions.push([x, y, z]);

                let h_l = h_at(gx.saturating_sub(1), gz);
                let h_r = h_at((gx + 1).min(grid_size), gz);
                let h_d = h_at(gx, gz.saturating_sub(1));
                let h_u = h_at(gx, (gz + 1).min(grid_size));
                let n = Vec3::new(h_l - h_r, 2.0 * step, h_d - h_u).normalize();
                normals.push(n.to_array());

                let t = ((y + 2.5) / 5.0).clamp(0.0, 1.0);
                let patch = ((x * 0.09).sin() * (z * 0.09).cos() * 0.5 + 0.5).clamp(0.0, 1.0);
                let dry_zone = (((x + 38.0).hypot(z + 36.0) - 18.0) / -14.0).clamp(0.0, 1.0);

                let mut r = 0.21 + 0.13 * patch + 0.05 * t;
                let mut g = 0.47 + 0.06 * t - 0.03 * patch;
                let mut b = 0.16 + 0.02 * patch;

                r = r * (1.0 - dry_zone * 0.65) + 0.56 * (dry_zone * 0.65);
                g = g * (1.0 - dry_zone * 0.65) + 0.48 * (dry_zone * 0.65);
                b = b * (1.0 - dry_zone * 0.65) + 0.27 * (dry_zone * 0.65);

                let pf = Self::path_factor(x, z);
                r = r * (1.0 - pf) + 0.49 * pf;
                g = g * (1.0 - pf) + 0.41 * pf;
                b = b * (1.0 - pf) + 0.24 * pf;

                // Declives íngremes ganham cor de rocha/penhasco automaticamente
                let slope = ((0.82 - n.y) / 0.25).clamp(0.0, 1.0);
                r = r * (1.0 - slope) + 0.44 * slope;
                g = g * (1.0 - slope) + 0.43 * slope;
                b = b * (1.0 - slope) + 0.42 * slope;

                colors.push([r.powf(2.2), g.powf(2.2), b.powf(2.2)]);
            }
        }

        (positions, normals, colors)
    }
}
