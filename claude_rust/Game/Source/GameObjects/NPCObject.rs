#![allow(dead_code)]

use glam::{Mat4, Quat, Vec3};
use rapier3d::prelude::*;

use crate::character_asset::{CharacterAsset, MAX_BONES};
use crate::game_objects::enemy_object::EnemyArchetype;
use crate::physics_layers::PhysicsWorld;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum NpcKind {
    Lyra = 0,
    Seraphina = 1,
    Kaelen = 2,
    Mira = 3,
    Thalor = 4,
}

impl NpcKind {
    pub const ALL: [NpcKind; 5] = [
        NpcKind::Lyra,
        NpcKind::Seraphina,
        NpcKind::Kaelen,
        NpcKind::Mira,
        NpcKind::Thalor,
    ];

    pub fn from_u8(v: u8) -> Option<Self> {
        Self::ALL.get(v as usize).copied()
    }

    pub fn default_name(self) -> &'static str {
        match self {
            NpcKind::Lyra => "Lyra (Guia)",
            NpcKind::Seraphina => "Seraphina (Alquimista)",
            NpcKind::Kaelen => "Kaelen (Capitao)",
            NpcKind::Mira => "Mira (Exploradora)",
            NpcKind::Thalor => "Thalor (Ferreiro)",
        }
    }

    pub fn greeting(self) -> &'static str {
        match self {
            NpcKind::Lyra => "As trilhas estao agitadas ultimamente. Pode me ajudar?",
            NpcKind::Seraphina => "Preciso de ingredientes frescos da regiao para minhas pocoes.",
            NpcKind::Kaelen => "Nossas patrulhas precisam de reforco contra as criaturas!",
            NpcKind::Mira => "Avistei monstros rondando as colinas proximas.",
            NpcKind::Thalor => "Enquanto eu forjo novas laminas, limpe o caminho la fora!",
        }
    }

    /// Cor principal do traje (usada para distinguir visualmente os NPCs na cena e no editor).
    pub fn outfit_color(self) -> [f32; 3] {
        match self {
            NpcKind::Lyra => [0.22, 0.54, 0.85],
            NpcKind::Seraphina => [0.58, 0.28, 0.78],
            NpcKind::Kaelen => [0.76, 0.22, 0.24],
            NpcKind::Mira => [0.24, 0.62, 0.34],
            NpcKind::Thalor => [0.78, 0.52, 0.20],
        }
    }

    pub fn preview_color(self) -> [u8; 3] {
        let [r, g, b] = self.outfit_color();
        [(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8]
    }
}

#[derive(Clone, Debug)]
pub struct QuestData {
    pub npc_index: usize,
    pub npc_name: String,
    pub target_archetype: EnemyArchetype,
    pub target_level: u32,
    pub required_kills: u32,
    pub current_kills: u32,
    pub reward_xp: f32,
    pub reward_gold: u32,
    pub target_spawn_pos: Option<Vec3>,
}

impl QuestData {
    pub fn is_completed(&self) -> bool {
        self.current_kills >= self.required_kills
    }

    pub fn enemy_label(&self) -> &'static str {
        match self.target_archetype {
            EnemyArchetype::Blob => "Slimes",
            EnemyArchetype::Flying => "Dragoes",
            EnemyArchetype::Big => "Orcs",
            EnemyArchetype::Spider => "Aranhas",
            EnemyArchetype::BlackDragon => "Dragoes Negros",
        }
    }
}

#[derive(Clone)]
pub struct NPCObject {
    pub kind: NpcKind,
    pub name: String,
    pub pos: Vec3,
    pub yaw: f32,
    pub collider_handle: Option<ColliderHandle>,
    pub bone_matrices: [Mat4; MAX_BONES],
}

impl NPCObject {
    pub fn spawn(kind: NpcKind, pos: Vec3, yaw: f32, physics: &mut PhysicsWorld) -> Self {
        let collider = ColliderBuilder::cylinder(0.9, 0.42)
            .translation(vector![pos.x, pos.y + 0.9, pos.z])
            .friction(0.5)
            .build();
        let collider_handle = Some(physics.collider_set.insert(collider));
        Self {
            kind,
            name: kind.default_name().to_string(),
            pos,
            yaw,
            collider_handle,
            bone_matrices: [Mat4::IDENTITY; MAX_BONES],
        }
    }

    pub fn despawn(&mut self, physics: &mut PhysicsWorld) {
        if let Some(handle) = self.collider_handle.take() {
            physics.collider_set.remove(
                handle,
                &mut physics.island_manager,
                &mut physics.rigid_body_set,
                true,
            );
        }
    }

    pub fn sync_collider(&self, physics: &mut PhysicsWorld) {
        if let Some(handle) = self.collider_handle {
            if let Some(col) = physics.collider_set.get_mut(handle) {
                col.set_translation(vector![self.pos.x, self.pos.y + 0.9, self.pos.z]);
            }
        }
    }

    pub fn head_world_pos(&self) -> Vec3 {
        self.pos + Vec3::new(0.0, 2.15, 0.0)
    }

    pub fn model_matrix(&self) -> Mat4 {
        Mat4::from_translation(self.pos)
            * Mat4::from_rotation_y(self.yaw + std::f32::consts::PI)
    }

    pub fn marker_model_matrix(&self, time: f32) -> Mat4 {
        let bob = (time * 3.0 + self.kind as u8 as f32).sin() * 0.08 + 2.38;
        Mat4::from_scale_rotation_translation(
            Vec3::ONE,
            Quat::from_rotation_y(time * 2.0),
            self.pos + Vec3::new(0.0, bob, 0.0),
        )
    }

    pub fn update_pose(&mut self, asset: &CharacterAsset, clip_idle: usize, time: f32) {
        let phase = (self.kind as u8 as f32) * 0.73;
        asset.sample_pose(Some(clip_idle), time + phase, &mut self.bone_matrices);
    }
}
