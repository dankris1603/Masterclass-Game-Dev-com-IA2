#![allow(dead_code)]

use serde::{Deserialize, Serialize};

use crate::system_info::ShadowQuality;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameSettings {
    pub fullscreen: bool,
    pub vsync: bool,
    pub window_width: u32,
    pub window_height: u32,
    pub shadow_quality: u8,
    pub grass_distance: f32,
    pub mouse_sensitivity: f32,
    pub master_volume: f32,
}

impl Default for GameSettings {
    fn default() -> Self {
        Self {
            fullscreen: true,
            vsync: true,
            window_width: 1280,
            window_height: 720,
            shadow_quality: 1,
            grass_distance: 80.0,
            mouse_sensitivity: 0.15,
            master_volume: 0.8,
        }
    }
}

impl GameSettings {
    pub fn apply_recommended_shadows(&mut self, quality: ShadowQuality) {
        self.shadow_quality = match quality {
            ShadowQuality::Low => 0,
            ShadowQuality::Medium => 1,
            ShadowQuality::High => 2,
        };
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, bincode::Error> {
        bincode::serialize(self)
    }
}
