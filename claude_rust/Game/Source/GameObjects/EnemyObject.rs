#![allow(dead_code)]

use glam::{Mat4, Vec3};

use crate::character_asset::{CharacterAsset, MAX_BONES};
use crate::game_objects::terrain_object::TerrainObject;
use crate::item::ItemType;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EnemyArchetype {
    Blob,
    Flying,
    Big,
    Spider,
    BlackDragon,
}

impl EnemyArchetype {
    pub fn index(self) -> usize {
        match self {
            EnemyArchetype::Blob => 0,
            EnemyArchetype::Flying => 1,
            EnemyArchetype::Big => 2,
            EnemyArchetype::Spider => 3,
            EnemyArchetype::BlackDragon => 4,
        }
    }

    pub fn filename(self) -> &'static str {
        match self {
            EnemyArchetype::Blob => "mob_blob.evch",
            EnemyArchetype::Flying => "mob_flying.evch",
            EnemyArchetype::Big => "mob_big.evch",
            EnemyArchetype::Spider => "mob_spider.evch",
            EnemyArchetype::BlackDragon => "mob_black_dragon.evch",
        }
    }

    pub fn scale(self) -> f32 {
        match self {
            EnemyArchetype::Blob => 0.0058,
            EnemyArchetype::Flying => 0.0072,
            EnemyArchetype::Big => 0.0065,
            EnemyArchetype::Spider => 0.018,
            EnemyArchetype::BlackDragon => 0.00035,
        }
    }

    pub fn y_offset(self) -> f32 {
        match self {
            EnemyArchetype::Blob => 0.0,
            EnemyArchetype::Flying => 0.35,
            EnemyArchetype::Big => 0.0,
            EnemyArchetype::Spider => 0.0,
            EnemyArchetype::BlackDragon => 0.25,
        }
    }

    pub fn yaw_offset(self) -> f32 {
        match self {
            EnemyArchetype::Spider => std::f32::consts::PI,
            _ => 0.0,
        }
    }

    pub fn body_radius(self) -> f32 {
        match self {
            EnemyArchetype::Blob => 0.65,
            EnemyArchetype::Flying => 0.95,
            EnemyArchetype::Big => 1.00,
            EnemyArchetype::Spider => 1.25,
            EnemyArchetype::BlackDragon => 1.65,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemyAnimState {
    Idle,
    Move,
    Attack,
    Hit,
    Death,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemyAiState {
    Patrol,
    Chase,
    Attack,
    Flee,
    Dead,
}

pub struct EnemyClipSet {
    pub idle: Option<usize>,
    pub move_clip: Option<usize>,
    pub attack: Option<usize>,
    pub hit: Option<usize>,
    pub death: Option<usize>,
}

impl EnemyClipSet {
    pub fn from_asset(asset: &CharacterAsset) -> Self {
        Self {
            idle: asset.find_clip(&["|flying_idle", "|idle", "idle", "warte_pose", "idel_new"]),
            move_clip: asset.find_clip(&["run_ani_vor", "walk_ani_vor", "|run", "|fast_flying", "|walk", "fly_new", "run_new", "walk_new", "run", "walk", "flying"]),
            attack: asset.find_clip(&["|weapon", "|bite_front", "|headbutt", "|punch", "|attack", "run_new", "attack", "bite", "punch"]),
            hit: asset.find_clip(&["|hitreact", "|hitrecieve", "hit"]),
            death: asset.find_clip(&["|death", "|die", "death", "die"]),
        }
    }

    pub fn clip_for(&self, state: EnemyAnimState) -> Option<usize> {
        match state {
            EnemyAnimState::Idle => self.idle,
            EnemyAnimState::Move => self.move_clip.or(self.idle),
            EnemyAnimState::Attack => self.attack.or(self.idle),
            EnemyAnimState::Hit => self.hit.or(self.idle),
            EnemyAnimState::Death => self.death.or(self.idle),
        }
    }
}

pub struct EnemyConfig {
    pub archetype: EnemyArchetype,
    pub name: &'static str,
    pub level: u32,
    pub max_hp: f32,
    pub damage: f32,
    pub move_speed: f32,
    pub aggro_chance: f32,
    pub detect_radius: f32,
    pub attack_range: f32,
    pub patrol_radius: f32,
    pub xp_reward: f32,
    pub coin_reward: u32,
    pub drop_item: Option<ItemType>,
    pub spawn_pos: Vec3,
}

pub struct EnemyUpdateResult {
    pub damage_to_player: f32,
    pub died_now: bool,
}

pub struct EnemyObject {
    pub archetype: EnemyArchetype,
    pub name: &'static str,
    pub level: u32,
    pub hp: f32,
    pub max_hp: f32,
    pub damage: f32,
    pub move_speed: f32,
    pub is_aggressive: bool,
    pub provoked: bool,
    pub detect_radius: f32,
    pub attack_range: f32,
    pub patrol_radius: f32,
    pub xp_reward: f32,
    pub coin_reward: u32,
    pub drop_item: Option<ItemType>,

    pub spawn_pos: Vec3,
    pub position: Vec3,
    pub facing_yaw: f32,
    pub ai_state: EnemyAiState,
    pub patrol_target: Vec3,
    pub patrol_wait: f32,

    pub attack_cooldown: f32,
    pub attack_anim_timer: f32,
    pub hit_timer: f32,
    pub death_timer: f32,
    pub respawn_timer: f32,
    pub has_given_reward: bool,

    pub anim_state: EnemyAnimState,
    pub anim_time: f32,
    pub prev_anim_state: EnemyAnimState,
    pub prev_anim_time: f32,
    pub anim_blend: f32,
    pub bone_matrices: [Mat4; MAX_BONES],

    rng_state: u32,
}

impl EnemyObject {
    pub fn spawn(cfg: EnemyConfig, seed: u32) -> Self {
        let mut rng = seed ^ 0x9E37_79B9;
        let roll = next_rand_f32(&mut rng);
        let is_aggressive = roll < cfg.aggro_chance;

        let mut pos = cfg.spawn_pos;
        pos.y = TerrainObject::height_at(pos.x, pos.z) + cfg.archetype.y_offset();

        Self {
            archetype: cfg.archetype,
            name: cfg.name,
            level: cfg.level,
            hp: cfg.max_hp,
            max_hp: cfg.max_hp,
            damage: cfg.damage,
            move_speed: cfg.move_speed,
            is_aggressive,
            provoked: false,
            detect_radius: cfg.detect_radius,
            attack_range: cfg.attack_range.max(cfg.archetype.body_radius() + 0.65),
            patrol_radius: cfg.patrol_radius,
            xp_reward: cfg.xp_reward,
            coin_reward: cfg.coin_reward,
            drop_item: cfg.drop_item,
            spawn_pos: pos,
            position: pos,
            facing_yaw: roll * std::f32::consts::TAU,
            ai_state: EnemyAiState::Patrol,
            patrol_target: pos,
            patrol_wait: 0.8,
            attack_cooldown: 0.0,
            attack_anim_timer: 0.0,
            hit_timer: 0.0,
            death_timer: 0.0,
            respawn_timer: 0.0,
            has_given_reward: false,
            anim_state: EnemyAnimState::Idle,
            anim_time: 0.0,
            prev_anim_state: EnemyAnimState::Idle,
            prev_anim_time: 0.0,
            anim_blend: 1.0,
            bone_matrices: [Mat4::IDENTITY; MAX_BONES],
            rng_state: rng,
        }
    }

    pub fn is_alive(&self) -> bool {
        self.hp > 0.0 && self.ai_state != EnemyAiState::Dead
    }

    pub fn is_visible(&self) -> bool {
        self.is_alive() || self.death_timer > 0.0
    }

    pub fn model_matrix(&self) -> Mat4 {
        let s = self.archetype.scale();
        Mat4::from_translation(self.position)
            * Mat4::from_rotation_y(self.facing_yaw + self.archetype.yaw_offset())
            * Mat4::from_scale(Vec3::splat(s))
    }

    pub fn head_world_pos(&self) -> Vec3 {
        let h = match self.archetype {
            EnemyArchetype::Blob => 1.35,
            EnemyArchetype::Flying => 2.15,
            EnemyArchetype::Big => 2.25,
            EnemyArchetype::Spider => 1.15,
            EnemyArchetype::BlackDragon => 2.40,
        };
        self.position + Vec3::new(0.0, h, 0.0)
    }

    pub fn take_damage(&mut self, amount: f32, knockback_dir: Vec3, terrain: &TerrainObject) -> bool {
        if !self.is_alive() {
            return false;
        }
        self.hp = (self.hp - amount).max(0.0);
        self.provoked = true;
        self.position += knockback_dir * 0.45;
        self.position.y = terrain.sample_height(self.position.x, self.position.z)
            + self.archetype.y_offset();

        if self.hp <= 0.0 {
            self.ai_state = EnemyAiState::Dead;
            self.death_timer = 1.8;
            self.respawn_timer = 18.0;
            self.set_anim_state(EnemyAnimState::Death);
            return true;
        } else {
            self.hit_timer = 0.28;
            self.set_anim_state(EnemyAnimState::Hit);
            return false;
        }
    }

    pub fn update(
        &mut self,
        dt: f32,
        player_pos: Vec3,
        player_level: u32,
        player_alive: bool,
        terrain: &TerrainObject,
        asset_and_clips: Option<(&CharacterAsset, &EnemyClipSet)>,
    ) -> EnemyUpdateResult {
        let mut result = EnemyUpdateResult {
            damage_to_player: 0.0,
            died_now: false,
        };

        if self.ai_state == EnemyAiState::Dead {
            if !self.has_given_reward {
                self.has_given_reward = true;
                result.died_now = true;
            }
            if self.death_timer > 0.0 {
                self.death_timer = (self.death_timer - dt).max(0.0);
            }
            self.respawn_timer -= dt;
            if self.respawn_timer <= 0.0 {
                self.respawn(terrain);
            } else {
                self.advance_anim(dt, asset_and_clips, false);
            }
            return result;
        }

        if self.attack_cooldown > 0.0 {
            self.attack_cooldown = (self.attack_cooldown - dt).max(0.0);
        }
        if self.attack_anim_timer > 0.0 {
            self.attack_anim_timer = (self.attack_anim_timer - dt).max(0.0);
        }
        if self.hit_timer > 0.0 {
            self.hit_timer = (self.hit_timer - dt).max(0.0);
        }

        let to_player = Vec3::new(
            player_pos.x - self.position.x,
            0.0,
            player_pos.z - self.position.z,
        );
        let dist_to_player = to_player.length();
        let level_overwhelmed = player_level >= self.level + 5;

        let in_engage_zone = if matches!(
            self.ai_state,
            EnemyAiState::Chase | EnemyAiState::Attack | EnemyAiState::Flee
        ) {
            dist_to_player <= self.detect_radius + 3.5
        } else {
            dist_to_player <= self.detect_radius
        };

        let prev_state = self.ai_state;
        if !player_alive {
            self.provoked = false;
            self.ai_state = EnemyAiState::Patrol;
        } else if in_engage_zone {
            if level_overwhelmed && !self.provoked {
                self.ai_state = EnemyAiState::Flee;
            } else if self.is_aggressive || self.provoked {
                let exit_attack_range = if self.ai_state == EnemyAiState::Attack {
                    self.attack_range + 0.35
                } else {
                    self.attack_range
                };
                if dist_to_player <= exit_attack_range {
                    self.ai_state = EnemyAiState::Attack;
                } else {
                    self.ai_state = EnemyAiState::Chase;
                }
            } else {
                self.ai_state = EnemyAiState::Patrol;
            }
        } else {
            if dist_to_player > self.detect_radius * 1.4 {
                self.provoked = false;
            }
            if prev_state == EnemyAiState::Flee {
                self.patrol_target = self.position;
                self.patrol_wait = 1.5;
            }
            self.ai_state = EnemyAiState::Patrol;
        }

        let mut move_vec = Vec3::ZERO;
        match self.ai_state {
            EnemyAiState::Patrol => {
                let to_patrol = Vec3::new(
                    self.patrol_target.x - self.position.x,
                    0.0,
                    self.patrol_target.z - self.position.z,
                );
                let stop_dist = (self.move_speed * 0.55 * dt).max(0.75);
                if to_patrol.length() < stop_dist {
                    self.patrol_wait -= dt;
                    if self.patrol_wait <= 0.0 {
                        let angle = next_rand_f32(&mut self.rng_state) * std::f32::consts::TAU;
                        let rad = (0.3 + 0.7 * next_rand_f32(&mut self.rng_state)) * self.patrol_radius;
                        self.patrol_target = Vec3::new(
                            self.spawn_pos.x + angle.cos() * rad,
                            0.0,
                            self.spawn_pos.z + angle.sin() * rad,
                        );
                        self.patrol_wait = 1.2 + next_rand_f32(&mut self.rng_state) * 2.2;
                    }
                } else {
                    move_vec = to_patrol.normalize() * (self.move_speed * 0.55);
                }
            }
            EnemyAiState::Chase => {
                let contact_dist = self.archetype.body_radius() + 0.52;
                if dist_to_player > contact_dist && dist_to_player > 0.01 {
                    move_vec = (to_player / dist_to_player) * self.move_speed;
                }
            }
            EnemyAiState::Attack => {
                if dist_to_player > 0.15 {
                    let target_yaw = to_player.x.atan2(to_player.z);
                    self.turn_towards(target_yaw, dt * 7.5);
                }
                if self.attack_cooldown <= 0.0 && self.hit_timer <= 0.0 {
                    self.attack_cooldown = 1.45;
                    self.attack_anim_timer = 0.55;
                    result.damage_to_player = self.damage;
                }
            }
            EnemyAiState::Flee => {
                if dist_to_player > 0.01 {
                    move_vec = -(to_player / dist_to_player) * (self.move_speed * 1.15);
                }
            }
            EnemyAiState::Dead => {}
        }

        if move_vec.length_squared() > 0.001 && self.hit_timer <= 0.0 && self.attack_anim_timer <= 0.0 {
            self.position.x = (self.position.x + move_vec.x * dt).clamp(-90.0, 90.0);
            self.position.z = (self.position.z + move_vec.z * dt).clamp(-90.0, 90.0);
            let target_yaw = move_vec.x.atan2(move_vec.z);
            self.turn_towards(target_yaw, dt * 6.5);
        }
        self.position.y = terrain.sample_height(self.position.x, self.position.z)
            + self.archetype.y_offset();

        let desired_anim = if self.hit_timer > 0.0 {
            EnemyAnimState::Hit
        } else if self.attack_anim_timer > 0.0 {
            EnemyAnimState::Attack
        } else if move_vec.length_squared() > 0.01 {
            EnemyAnimState::Move
        } else {
            EnemyAnimState::Idle
        };
        self.set_anim_state(desired_anim);
        self.advance_anim(dt, asset_and_clips, true);

        result
    }

    fn respawn(&mut self, terrain: &TerrainObject) {
        self.hp = self.max_hp;
        self.spawn_pos.y = terrain.sample_height(self.spawn_pos.x, self.spawn_pos.z)
            + self.archetype.y_offset();
        self.position = self.spawn_pos;
        self.provoked = false;
        self.ai_state = EnemyAiState::Patrol;
        self.has_given_reward = false;
        self.death_timer = 0.0;
        self.hit_timer = 0.0;
        self.attack_anim_timer = 0.0;
        self.attack_cooldown = 0.0;
        self.set_anim_state(EnemyAnimState::Idle);
        self.anim_blend = 1.0;
    }

    fn turn_towards(&mut self, target_yaw: f32, max_step_or_alpha: f32) {
        let mut diff = (target_yaw - self.facing_yaw).rem_euclid(std::f32::consts::TAU);
        if diff > std::f32::consts::PI {
            diff -= std::f32::consts::TAU;
        }
        if diff.abs() < 0.015 {
            self.facing_yaw = target_yaw.rem_euclid(std::f32::consts::TAU);
            return;
        }
        let step = diff * max_step_or_alpha.clamp(0.0, 0.35);
        self.facing_yaw = (self.facing_yaw + step).rem_euclid(std::f32::consts::TAU);
    }

    fn set_anim_state(&mut self, next: EnemyAnimState) {
        if next != self.anim_state {
            self.prev_anim_state = self.anim_state;
            self.prev_anim_time = self.anim_time;
            self.anim_state = next;
            self.anim_time = 0.0;
            self.anim_blend = 0.0;
        }
    }

    fn advance_anim(
        &mut self,
        dt: f32,
        asset_and_clips: Option<(&CharacterAsset, &EnemyClipSet)>,
        looping: bool,
    ) {
        if looping {
            self.anim_time += dt;
        } else {
            self.anim_time = (self.anim_time + dt).min(1.2);
        }
        if self.anim_blend < 1.0 {
            self.prev_anim_time += dt;
            self.anim_blend = (self.anim_blend + dt / 0.16).min(1.0);
        }

        if let Some((asset, clips)) = asset_and_clips {
            let cur_clip = clips.clip_for(self.anim_state);
            let prev_clip = clips.clip_for(self.prev_anim_state);
            asset.sample_pose_blended(
                prev_clip,
                self.prev_anim_time,
                cur_clip,
                self.anim_time,
                self.anim_blend,
                &mut self.bone_matrices,
            );
        }
    }
}

fn next_rand_f32(state: &mut u32) -> f32 {
    *state = state.wrapping_mul(1664525).wrapping_add(1013904223);
    ((*state >> 8) as f32) / ((1u32 << 24) as f32)
}
