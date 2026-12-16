#![allow(dead_code)]

use glam::{Mat4, Vec3};

pub struct Camera {
    pub position: Vec3,
    pub target: Vec3,
    pub up: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub fov_radians: f32,
    pub aspect_ratio: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            position: Vec3::new(0.0, 4.0, -8.0),
            target: Vec3::ZERO,
            up: Vec3::Y,
            yaw: 0.0,
            pitch: 0.35,
            distance: 7.5,
            fov_radians: 60.0_f32.to_radians(),
            aspect_ratio: 16.0 / 9.0,
        }
    }
}

impl Camera {
    pub fn add_look(&mut self, dx: f32, dy: f32, sensitivity: f32) {
        self.yaw -= dx * sensitivity * 0.01;
        self.pitch = (self.pitch + dy * sensitivity * 0.01).clamp(-1.2, 1.35);
    }

    pub fn add_zoom(&mut self, scroll_y: f32) {
        self.distance = (self.distance - scroll_y * 0.9).clamp(2.2, 24.0);
    }

    pub fn forward_xz(&self) -> Vec3 {
        let dir = Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos());
        dir.normalize_or_zero()
    }

    pub fn right_xz(&self) -> Vec3 {
        let fwd = self.forward_xz();
        Vec3::new(-fwd.z, 0.0, fwd.x).normalize_or_zero()
    }

    pub fn desired_offset(&self) -> Vec3 {
        let cos_p = self.pitch.cos();
        let sin_p = self.pitch.sin();
        let sin_y = self.yaw.sin();
        let cos_y = self.yaw.cos();
        Vec3::new(-sin_y * cos_p, sin_p, -cos_y * cos_p) * self.distance
    }

    pub fn view_matrix(&self) -> Mat4 {
        Mat4::look_at_rh(self.position, self.target, self.up)
    }

    pub fn projection_matrix(&self) -> Mat4 {
        Mat4::perspective_rh(self.fov_radians, self.aspect_ratio.max(0.1), 0.1, 500.0)
    }

    pub fn view_proj_matrix(&self) -> Mat4 {
        self.projection_matrix() * self.view_matrix()
    }
}
