use glam::{Mat4, Vec3};
use rapier3d::prelude::*;

use crate::physics_layers::PhysicsWorld;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropKind {
    StoneMarker,
    CampRock,
}

pub struct PropObject {
    pub kind: PropKind,
    pub position: Vec3,
    pub yaw: f32,
    pub scale: f32,
    pub model_matrix: Mat4,
    pub collider_handle: Option<ColliderHandle>,
}

impl PropObject {
    pub fn spawn(
        kind: PropKind,
        position: Vec3,
        yaw: f32,
        scale: f32,
        physics: &mut PhysicsWorld,
    ) -> Self {
        let model_matrix = Mat4::from_translation(position)
            * Mat4::from_rotation_y(yaw)
            * Mat4::from_scale(Vec3::splat(scale));

        let collider_handle = match kind {
            PropKind::StoneMarker => Some(
                physics.collider_set.insert(
                    ColliderBuilder::cylinder(0.8 * scale, 0.45 * scale)
                        .translation(vector![position.x, position.y + 0.8 * scale, position.z])
                        .friction(0.6)
                        .build(),
                ),
            ),
            PropKind::CampRock => Some(
                physics.collider_set.insert(
                    ColliderBuilder::ball(0.75 * scale)
                        .translation(vector![position.x, position.y + 0.4 * scale, position.z])
                        .friction(0.6)
                        .build(),
                ),
            ),
        };

        Self {
            kind,
            position,
            yaw,
            scale,
            model_matrix,
            collider_handle,
        }
    }
}
