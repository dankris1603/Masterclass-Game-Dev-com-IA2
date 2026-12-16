#![allow(dead_code)]

use glam::{Mat4, Vec3};
use rapier3d::prelude::*;

use crate::item::{Inventory, ItemCategory, ItemType};
use crate::physics_layers::PhysicsWorld;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerAnimState {
    Idle,
    Walk,
    Run,
    Jump,
    Attack,
}

pub struct PlayerObject {
    pub body_handle: RigidBodyHandle,
    pub collider_handle: ColliderHandle,
    pub move_speed: f32,
    pub jump_speed: f32,
    pub facing_yaw: f32,
    pub anim_state: PlayerAnimState,
    pub anim_time: f32,
    pub prev_anim_state: PlayerAnimState,
    pub prev_anim_time: f32,
    pub anim_blend: f32,
    pub is_grounded: bool,
    pub god_mode: bool,
    pub collision_enabled: bool,

    pub hp: f32,
    pub max_hp: f32,
    pub xp: f32,
    pub xp_to_next: f32,
    pub level: u32,
    pub coins: u32,
    pub attack_timer: f32,
    pub attack_hit_pending: bool,
    pub death_respawn_timer: f32,
    pub inventory: Inventory,
}

impl PlayerObject {
    pub fn spawn(physics: &mut PhysicsWorld, position: Vec3) -> Self {
        let rigid_body = RigidBodyBuilder::dynamic()
            .translation(vector![position.x, position.y, position.z])
            .lock_rotations()
            .linear_damping(0.5)
            .build();
        let body_handle = physics.rigid_body_set.insert(rigid_body);

        let collider = ColliderBuilder::capsule_y(0.45, 0.45)
            .friction(0.05)
            .restitution(0.0)
            .build();
        let collider_handle = physics
            .collider_set
            .insert_with_parent(collider, body_handle, &mut physics.rigid_body_set);

        let mut inventory = Inventory::new();
        inventory.equipped_armor = Some(crate::item::ItemType::PeasantArmor);

        Self {
            body_handle,
            collider_handle,
            move_speed: 8.5,
            jump_speed: 9.0,
            facing_yaw: 0.0,
            anim_state: PlayerAnimState::Idle,
            anim_time: 0.0,
            prev_anim_state: PlayerAnimState::Idle,
            prev_anim_time: 0.0,
            anim_blend: 1.0,
            is_grounded: false,
            god_mode: false,
            collision_enabled: true,
            hp: 100.0,
            max_hp: 100.0,
            xp: 0.0,
            xp_to_next: 100.0,
            level: 1,
            coins: 0,
            attack_timer: 0.0,
            attack_hit_pending: false,
            death_respawn_timer: 0.0,
            inventory,
        }
    }

    pub fn position(&self, physics: &PhysicsWorld) -> Vec3 {
        let pos = physics.rigid_body_set[self.body_handle].translation();
        Vec3::new(pos.x, pos.y, pos.z)
    }

    pub fn set_collision_enabled(&mut self, physics: &mut PhysicsWorld, enabled: bool) {
        self.collision_enabled = enabled;
        if let Some(col) = physics.collider_set.get_mut(self.collider_handle) {
            col.set_enabled(enabled);
        }
        if let Some(body) = physics.rigid_body_set.get_mut(self.body_handle) {
            body.set_gravity_scale(if enabled { 1.0 } else { 0.0 }, true);
            if !enabled {
                let mut vel = *body.linvel();
                vel.y = 0.0;
                body.set_linvel(vel, true);
            }
        }
    }

    pub fn teleport(&mut self, physics: &mut PhysicsWorld, pos: Vec3) {
        if let Some(body) = physics.rigid_body_set.get_mut(self.body_handle) {
            body.set_translation(vector![pos.x, pos.y, pos.z], true);
            body.set_linvel(vector![0.0, 0.0, 0.0], true);
        }
    }

    pub fn set_level_clamped(&mut self, new_level: u32) {
        let lvl = new_level.clamp(1, 99);
        self.level = lvl;
        self.max_hp = 100.0 + (lvl - 1) as f32 * 20.0;
        self.hp = self.hp.min(self.max_hp);
        let mut req = 100.0_f32;
        for _ in 1..lvl {
            req = (req * 1.35).round();
        }
        self.xp_to_next = req;
        self.xp = self.xp.min((self.xp_to_next - 1.0).max(0.0));
    }

    pub fn model_matrix(&self, physics: &PhysicsWorld) -> Mat4 {
        let pos = self.position(physics) - Vec3::new(0.0, 0.9, 0.0);
        Mat4::from_translation(pos) * Mat4::from_rotation_y(self.facing_yaw + std::f32::consts::PI)
    }

    pub fn weapon_model_matrix(&self, physics: &PhysicsWorld, right_hand_local: Option<Mat4>) -> Mat4 {
        let model = self.model_matrix(physics);
        if let Some(hand_mat) = right_hand_local {
            let (_, hand_rot, hand_pos) = hand_mat.to_scale_rotation_translation();
            let hand_no_scale = Mat4::from_rotation_translation(hand_rot, hand_pos);
            return model
                * hand_no_scale
                * Mat4::from_translation(Vec3::new(0.0, 0.04, 0.05))
                * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2);
        }

        let swing = if self.attack_timer > 0.0 {
            (self.attack_timer * 14.0).sin() * 1.1
        } else {
            0.0
        };
        model
            * Mat4::from_translation(Vec3::new(-0.38, 0.95, 0.25))
            * Mat4::from_rotation_x(0.4 + swing)
    }

    pub fn attack_damage(&self) -> f32 {
        let base = 10.0 + (self.level as f32 - 1.0) * 3.0;
        let weapon = self
            .inventory
            .equipped_weapon
            .map(|w| w.attack_bonus())
            .unwrap_or(0.0);
        base + weapon
    }

    pub fn is_alive(&self) -> bool {
        self.hp > 0.0 && self.death_respawn_timer <= 0.0
    }

    pub fn take_damage(&mut self, raw_damage: f32) {
        if self.god_mode || !self.is_alive() {
            return;
        }
        let mitigated = (raw_damage - self.defense() * 0.5).max(1.0);
        self.hp = (self.hp - mitigated).max(0.0);
        if self.hp <= 0.0 {
            self.death_respawn_timer = 2.2;
            self.attack_timer = 0.0;
            self.attack_hit_pending = false;
        }
    }

    pub fn defense(&self) -> f32 {
        self.inventory
            .equipped_armor
            .map(|a| a.defense_bonus())
            .unwrap_or(0.0)
    }

    pub fn gain_xp(&mut self, amount: f32) {
        self.xp += amount;
        while self.xp >= self.xp_to_next {
            self.xp -= self.xp_to_next;
            self.level += 1;
            self.max_hp += 20.0;
            self.hp = self.max_hp;
            self.xp_to_next = (self.xp_to_next * 1.35).round();
        }
    }

    pub fn heal(&mut self, amount: f32) {
        self.hp = (self.hp + amount).min(self.max_hp);
    }

    pub fn use_or_equip_slot(&mut self, idx: usize) {
        let Some(slot) = self.inventory.slots.get(idx).and_then(|s| *s) else {
            return;
        };
        match slot.item.category() {
            ItemCategory::Consumable => {
                if self.hp < self.max_hp && self.inventory.take_one(idx).is_some() {
                    self.heal(40.0);
                }
            }
            ItemCategory::Weapon => {
                let prev = self.inventory.equipped_weapon.replace(slot.item);
                self.inventory.slots[idx] = prev.map(|item| crate::item::InventorySlot {
                    item,
                    quantity: 1,
                });
            }
            ItemCategory::Armor => {
                let prev = self.inventory.equipped_armor.replace(slot.item);
                self.inventory.slots[idx] = prev.map(|item| crate::item::InventorySlot {
                    item,
                    quantity: 1,
                });
            }
        }
    }

    pub fn armor_tint(&self) -> [f32; 3] {
        match self.inventory.equipped_armor {
            Some(ItemType::RangerArmor) => [0.28, 0.62, 0.36],
            Some(ItemType::PeasantArmor) => [0.64, 0.48, 0.30],
            _ => [0.78, 0.74, 0.70],
        }
    }

    pub fn update(
        &mut self,
        physics: &mut PhysicsWorld,
        dt: f32,
        move_dir: Vec3,
        jump_pressed: bool,
        attack_held: bool,
    ) {
        if self.death_respawn_timer > 0.0 {
            self.death_respawn_timer = (self.death_respawn_timer - dt).max(0.0);
            if self.death_respawn_timer <= 0.0 {
                self.hp = self.max_hp;
                if let Some(body) = physics.rigid_body_set.get_mut(self.body_handle) {
                    body.set_translation(vector![0.0, 5.0, 0.0], true);
                    body.set_linvel(vector![0.0, 0.0, 0.0], true);
                }
            }
            return;
        }

        let pos = self.position(physics);
        let probe_offsets = [
            Vec3::ZERO,
            Vec3::new(0.36, 0.0, 0.0),
            Vec3::new(-0.36, 0.0, 0.0),
            Vec3::new(0.0, 0.0, 0.36),
            Vec3::new(0.0, 0.0, -0.36),
        ];
        self.is_grounded = if !self.collision_enabled {
            true
        } else {
            probe_offsets.iter().any(|&off| {
                physics
                    .cast_ray(pos + off, Vec3::NEG_Y, 1.20, Some(self.body_handle))
                    .is_some()
            })
        };

        if self.attack_timer > 0.0 {
            self.attack_timer = (self.attack_timer - dt).max(0.0);
        } else if attack_held {
            self.attack_timer = 0.45;
            self.attack_hit_pending = true;
        }

        if move_dir.length_squared() > 0.01 {
            let target_yaw = move_dir.x.atan2(move_dir.z);
            let mut diff = (target_yaw - self.facing_yaw) % std::f32::consts::TAU;
            if diff > std::f32::consts::PI {
                diff -= std::f32::consts::TAU;
            } else if diff < -std::f32::consts::PI {
                diff += std::f32::consts::TAU;
            }
            let turn_alpha = (dt * 14.0).clamp(0.0, 1.0);
            self.facing_yaw += diff * turn_alpha;
        }

        if let Some(body) = physics.rigid_body_set.get_mut(self.body_handle) {
            let mut vel = *body.linvel();
            vel.x = move_dir.x * self.move_speed;
            vel.z = move_dir.z * self.move_speed;

            if !self.collision_enabled {
                let ground_y = crate::game_objects::terrain_object::TerrainObject::height_at(
                    pos.x, pos.z,
                ) + 0.9;
                if jump_pressed {
                    vel.y = self.jump_speed;
                } else {
                    vel.y = 0.0;
                    let mut tr = *body.translation();
                    tr.y = ground_y;
                    body.set_translation(tr, true);
                }
            } else if jump_pressed && self.is_grounded {
                vel.y = self.jump_speed;
            }
            body.set_linvel(vel, true);
        }

        let next_state = if self.attack_timer > 0.0 {
            PlayerAnimState::Attack
        } else if !self.is_grounded {
            PlayerAnimState::Jump
        } else if move_dir.length_squared() > 0.01 {
            PlayerAnimState::Run
        } else {
            PlayerAnimState::Idle
        };

        if next_state != self.anim_state {
            self.prev_anim_state = self.anim_state;
            self.prev_anim_time = self.anim_time;
            self.anim_state = next_state;
            self.anim_time = 0.0;
            self.anim_blend = 0.0;
        } else {
            self.anim_time += dt;
        }
        if self.anim_blend < 1.0 {
            self.prev_anim_time += dt;
            self.anim_blend = (self.anim_blend + dt / 0.16).min(1.0);
        }
    }
}
