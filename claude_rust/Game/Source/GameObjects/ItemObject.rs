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
        let speed = if self.item_type == ItemType::StingSword { 0.75 } else { 1.4 };
        self.rotation_y += dt * speed;
    }

    pub fn model_matrix(&self) -> Mat4 {
        if self.item_type == ItemType::StingSword {
            // Na vertical com a ponta (-Z -> +Y) para cima, flutuando suavemente
            // e girando lentamente no sentido horário (-rotation_y visto de cima).
            let bob = (self.rotation_y * 1.4).sin() * 0.07 + 0.72;
            return Mat4::from_translation(self.position + Vec3::new(0.0, bob, 0.0))
                * Mat4::from_rotation_y(-self.rotation_y)
                * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2);
        }
        let bob = (self.rotation_y * 1.5).sin() * 0.08 + 0.15;
        Mat4::from_translation(self.position + Vec3::new(0.0, bob, 0.0))
            * Mat4::from_rotation_y(self.rotation_y)
    }

    /// Ajuste local para encaixar o cabo da StingSword na mão direita do personagem.
    pub fn sting_hand_local_matrix() -> Mat4 {
        Mat4::from_translation(Vec3::new(0.0, 0.36, 0.0))
            * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2)
    }
}
