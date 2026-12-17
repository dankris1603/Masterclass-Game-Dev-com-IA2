use glam::{Mat4, Vec3};
use rapier3d::prelude::*;

use crate::pbr_model_asset::{PbrAssetMeta, PbrModelAsset};
use crate::physics_layers::PhysicsWorld;

pub struct PbrObject {
    pub model_id: String,
    pub model_index: usize,
    pub position: Vec3,
    pub yaw: f32,
    pub scale: f32,
    pub collider_handle: Option<ColliderHandle>,
}

impl PbrObject {
    pub fn spawn(
        meta: &PbrAssetMeta,
        model_index: usize,
        position: Vec3,
        yaw: f32,
        scale: f32,
        mesh: Option<&PbrModelAsset>,
        physics: &mut PhysicsWorld,
    ) -> Self {
        let mut collider_handle = None;
        if let Some(m) = mesh {
            let col_opt = match meta.collider_kind.as_str() {
                "trunk" => {
                    let half_h = (m.half_extents[1] * scale * 0.6).max(0.8);
                    let r = (m.half_extents[0].min(m.half_extents[2]) * scale * 0.18).clamp(0.22, 0.75);
                    Some(
                        ColliderBuilder::cylinder(half_h, r)
                            .translation(vector![position.x, position.y + half_h, position.z])
                            .friction(0.6)
                            .build(),
                    )
                }
                "box" => {
                    let hx = (m.half_extents[0] * scale).max(0.12);
                    let hy = (m.half_extents[1] * scale).max(0.08);
                    let hz = (m.half_extents[2] * scale).max(0.08);
                    let cy = position.y + m.center_offset[1] * scale;
                    let iso = Isometry::new(vector![position.x, cy, position.z], vector![0.0, yaw, 0.0]);
                    Some(
                        ColliderBuilder::cuboid(hx, hy, hz)
                            .position(iso)
                            .friction(0.6)
                            .build(),
                    )
                }
                _ => None,
            };
            if let Some(col) = col_opt {
                collider_handle = Some(physics.collider_set.insert(col));
            }
        }

        Self {
            model_id: meta.slug.clone(),
            model_index,
            position,
            yaw,
            scale,
            collider_handle,
        }
    }

    pub fn model_matrix(&self) -> Mat4 {
        Mat4::from_translation(self.position)
            * Mat4::from_rotation_y(self.yaw)
            * Mat4::from_scale(Vec3::splat(self.scale))
    }

    pub fn despawn(&mut self, physics: &mut PhysicsWorld) {
        if let Some(h) = self.collider_handle.take() {
            physics.collider_set.remove(
                h,
                &mut physics.island_manager,
                &mut physics.rigid_body_set,
                true,
            );
        }
    }
}
