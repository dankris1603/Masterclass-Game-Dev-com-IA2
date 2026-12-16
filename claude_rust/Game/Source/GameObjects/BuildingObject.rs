use glam::{Mat4, Vec3};
use rapier3d::prelude::*;

use crate::physics_layers::PhysicsWorld;
use crate::textured_model_asset::TexturedModelAsset;

pub struct BuildingObject {
    pub model_id: String,
    pub model_index: usize,
    pub position: Vec3,
    pub yaw: f32,
    pub scale: f32,
    pub collider_handle: Option<ColliderHandle>,
}

impl BuildingObject {
    pub fn spawn_with_mesh(
        model_id: String,
        model_index: usize,
        position: Vec3,
        yaw: f32,
        scale: f32,
        mesh: Option<&TexturedModelAsset>,
        physics: &mut PhysicsWorld,
    ) -> Self {
        let mut collider_handle = None;
        if let Some(m) = mesh {
            let verts: Vec<Point<Real>> = m
                .vertices
                .iter()
                .map(|v| Point::new(v.position[0] * scale, v.position[1] * scale, v.position[2] * scale))
                .collect();
            let tris: Vec<[u32; 3]> = m
                .indices
                .chunks_exact(3)
                .map(|c| [c[0], c[1], c[2]])
                .collect();
            if !verts.is_empty() && !tris.is_empty() {
                if let Ok(shape) = ColliderBuilder::trimesh(verts, tris) {
                    let iso = Isometry::new(
                        vector![position.x, position.y, position.z],
                        vector![0.0, yaw, 0.0],
                    );
                    let col = shape
                        .position(iso)
                        .friction(0.75)
                        .build();
                    collider_handle = Some(physics.collider_set.insert(col));
                }
            }
        }

        Self {
            model_id,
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
