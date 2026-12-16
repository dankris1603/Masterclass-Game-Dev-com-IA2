#![allow(dead_code)]

use glam::{Mat4, Vec3};

use crate::item::ItemType;

pub struct ItemObject {
    pub item_type: ItemType,
    pub position: Vec3,
    pub rotation_y: f32,
}

impl ItemObject {
    pub fn new(item_type: ItemType, position: Vec3) -> Self {
        Self {
            item_type,
            position,
            rotation_y: 0.0,
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.rotation_y += dt * 1.4;
    }

    pub fn model_matrix(&self) -> Mat4 {
        let bob = (self.rotation_y * 1.5).sin() * 0.08 + 0.15;
        Mat4::from_translation(self.position + Vec3::new(0.0, bob, 0.0))
            * Mat4::from_rotation_y(self.rotation_y)
    }
}
