#![allow(dead_code)]

use std::path::Path;

use glam::{Mat4, Vec3};
use rayon::prelude::*;

use crate::audio_system::AudioCue;
use crate::camera::Camera;
use crate::character_asset::{CharacterAsset, MAX_BONES};
use crate::game_objects::building_object::BuildingObject;
use crate::game_objects::pbr_object::PbrObject;
use crate::game_objects::enemy_object::{EnemyArchetype, EnemyClipSet, EnemyConfig, EnemyObject};
use crate::game_objects::item_object::ItemObject;
use crate::game_objects::nature_object::{NatureKind, NatureObject};
use crate::game_objects::npc_object::{NPCObject, NpcKind, QuestData};
use crate::game_objects::player_object::{PlayerAnimState, PlayerObject};
use crate::game_objects::prop_object::PropObject;
use crate::game_objects::terrain_object::TerrainObject;
use crate::item::ItemType;
use crate::pbr_model_asset::{PbrAssetMeta, PbrModelAsset, PbrTextureSet};
use crate::physics_layers::PhysicsWorld;
use crate::static_model_asset::StaticModelAsset;
use crate::textured_model_asset::{TexturedModelAsset, VillageAssetMeta, VillageTextureArray};

#[derive(Clone, Copy)]
pub struct InputState {
    pub forward: bool,
    pub backward: bool,
    pub left: bool,
    pub right: bool,
    pub jump: bool,
    pub attack_held: bool,
}

impl Default for InputState {
    fn default() -> Self {
        Self {
            forward: false,
            backward: false,
            left: false,
            right: false,
            jump: false,
            attack_held: false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum EditorPreviewKind {
    Pbr(usize),
    Nature(NatureKind),
    Village(usize),
    Item(ItemType),
    Enemy(EnemyArchetype),
    Npc(NpcKind),
}

#[derive(Debug, Clone, Copy)]
pub struct EditorPreview {
    pub kind: EditorPreviewKind,
    pub position: Vec3,
    pub yaw_rad: f32,
    pub scale: f32,
}

pub struct Scene {
    pub physics: PhysicsWorld,
    pub camera: Camera,
    pub player: PlayerObject,
    pub terrain: TerrainObject,
    pub world_items: Vec<ItemObject>,
    pub enemies: Vec<EnemyObject>,
    pub nature_objects: Vec<NatureObject>,
    pub buildings: Vec<BuildingObject>,
    pub pbr_objects: Vec<PbrObject>,
    pub pbr_catalog: Vec<PbrAssetMeta>,
    pub pbr_models: Vec<PbrModelAsset>,
    pub pbr_textures: Vec<PbrTextureSet>,
    pub village_catalog: Vec<VillageAssetMeta>,
    pub village_models: Vec<TexturedModelAsset>,
    pub village_textures: Option<VillageTextureArray>,
    pub nature_textures: Option<VillageTextureArray>,
    pub char_textures: Option<VillageTextureArray>,
    pub prop_objects: Vec<PropObject>,
    pub npcs: Vec<NPCObject>,
    pub active_quest: Option<QuestData>,
    pub elapsed_time: f32,
    pub sun_direction: Vec3,
    pub player_asset: Option<CharacterAsset>,
    pub npc_female_asset: Option<CharacterAsset>,
    pub bone_matrices: [Mat4; MAX_BONES],
    pub right_hand_local: Option<Mat4>,
    pub enemy_assets: [Option<CharacterAsset>; 5],
    pub enemy_clips: [Option<EnemyClipSet>; 5],
    pub editor_preview: Option<EditorPreview>,
    clip_idle: Option<usize>,
    female_clip_idle: Option<usize>,
    clip_walk: Option<usize>,
    clip_run: Option<usize>,
    clip_jump: Option<usize>,
    clip_attack: Option<usize>,
    pub frame_counter: u64,
    pub pending_audio: Vec<AudioCue>,
    footstep_timer: f32,
    was_grounded_audio: bool,
}

impl Scene {
    pub fn new() -> Self {
        let mut physics = PhysicsWorld::new();
        let terrain = TerrainObject::create_and_register(&mut physics);
        let player = PlayerObject::spawn(&mut physics, Vec3::new(0.0, 5.0, 0.0));

        let player_asset = Self::try_load_player_asset();
        let (clip_idle, clip_walk, clip_run, clip_jump, clip_attack) =
            if let Some(ref asset) = player_asset {
                (
                    asset.find_clip(&["|idle_loop", "idle_loop", "idle"]),
                    asset.find_clip(&["|walk_loop", "walk_loop", "walk"]),
                    asset.find_clip(&["|sprint_loop", "|run_loop", "sprint", "run"]),
                    asset.find_clip(&["|jump_loop", "jump_loop", "jump"]),
                    asset.find_clip(&["|sword_attack", "|punch", "attack", "slash"]),
                )
                } else {
                    (None, None, None, None, None)
                };
        let npc_female_asset = Self::try_load_character_asset("npc_female.evch");
        let female_clip_idle = npc_female_asset
            .as_ref()
            .and_then(|a| a.find_clip(&["|idle_loop", "idle_loop", "idle"]));

        let spawn_items = [
            (ItemType::IronSword, 3.0, 4.0),
            (ItemType::BattleAxe, -3.5, 5.0),
            (ItemType::HealthPotion, 1.5, -3.5),
            (ItemType::HealthPotion, -2.0, -4.0),
            (ItemType::RangerArmor, 5.0, -1.5),
        ];
        let world_items = spawn_items
            .into_iter()
            .map(|(item, x, z)| {
                let y = TerrainObject::height_at(x, z);
                ItemObject::new(item, Vec3::new(x, y, z))
            })
            .collect();

        let enemy_assets = [
            Self::try_load_character_asset(EnemyArchetype::Blob.filename()),
            Self::try_load_character_asset(EnemyArchetype::Flying.filename()),
            Self::try_load_character_asset(EnemyArchetype::Big.filename()),
            Self::try_load_character_asset(EnemyArchetype::Spider.filename()),
            Self::try_load_character_asset(EnemyArchetype::BlackDragon.filename()),
        ];
        let enemy_clips = [
            enemy_assets[0].as_ref().map(EnemyClipSet::from_asset),
            enemy_assets[1].as_ref().map(EnemyClipSet::from_asset),
            enemy_assets[2].as_ref().map(EnemyClipSet::from_asset),
            enemy_assets[3].as_ref().map(EnemyClipSet::from_asset),
            enemy_assets[4].as_ref().map(EnemyClipSet::from_asset),
        ];

        let enemy_configs = [
            (EnemyArchetype::Blob, "Slime Rosa", 1, 45.0, 7.0, 3.2, 0.50, 22.0, 5, Some(ItemType::HealthPotion), 9.0, 10.0),
            (EnemyArchetype::Blob, "Slime Rosa", 2, 55.0, 8.0, 3.4, 0.70, 28.0, 7, None, -11.0, 8.5),
            (EnemyArchetype::Blob, "Slime Saltador", 2, 55.0, 9.0, 3.6, 0.65, 30.0, 8, Some(ItemType::HealthPotion), 12.0, -9.0),
            (EnemyArchetype::Flying, "Dragão Jovem", 3, 85.0, 13.0, 4.6, 0.85, 50.0, 14, Some(ItemType::IronSword), -14.0, -12.0),
            (EnemyArchetype::Flying, "Dragão Alado", 4, 100.0, 15.0, 4.8, 1.00, 60.0, 18, Some(ItemType::HealthPotion), 18.0, 15.0),
            (EnemyArchetype::Big, "Orc Guerreiro", 4, 120.0, 16.0, 3.8, 0.80, 75.0, 22, Some(ItemType::BattleAxe), -18.0, 14.0),
            (EnemyArchetype::Big, "Orc Chefe", 6, 175.0, 22.0, 4.1, 1.00, 120.0, 40, Some(ItemType::RangerArmor), 4.0, 22.0),
            (EnemyArchetype::Spider, "Aranha Gigante", 3, 95.0, 14.0, 4.4, 0.85, 55.0, 16, Some(ItemType::HealthPotion), 14.0, 4.0),
            (EnemyArchetype::Spider, "Aranha Sombria", 5, 135.0, 18.0, 4.7, 1.00, 80.0, 24, Some(ItemType::IronSword), -12.0, -4.0),
            (EnemyArchetype::BlackDragon, "Dragão Negro", 8, 260.0, 28.0, 5.0, 1.00, 180.0, 60, Some(ItemType::RangerArmor), 20.0, -18.0),
        ];

        let enemies = enemy_configs
            .into_iter()
            .enumerate()
            .map(|(idx, (arch, name, lvl, hp, dmg, spd, aggro, xp, coins, drop, x, z))| {
                EnemyObject::spawn(
                    EnemyConfig {
                        archetype: arch,
                        name,
                        level: lvl,
                        max_hp: hp,
                        damage: dmg,
                        move_speed: spd,
                        aggro_chance: aggro,
                        detect_radius: 13.0,
                        attack_range: if arch == EnemyArchetype::Big { 2.4 } else { 2.0 },
                        patrol_radius: 6.5,
                        xp_reward: xp,
                        coin_reward: coins,
                        drop_item: drop,
                        spawn_pos: Vec3::new(x, 0.0, z),
                    },
                    (idx as u32) + 101,
                )
            })
            .collect();

        let nature_objects = Self::populate_nature(&mut physics);
        let (village_catalog, village_models) = TexturedModelAsset::load_village_catalog();
        let (pbr_catalog, pbr_models, pbr_textures) = PbrModelAsset::load_pbr_catalog();
        let pbr_objects = Vec::new();
        let village_textures = VillageTextureArray::load_default();
        let nature_textures = VillageTextureArray::load_rel("nature/textures.evtxarr1");
        let char_textures = VillageTextureArray::load_rel("characters/textures.evtxarr1");
        let buildings = Vec::new();
        let prop_objects = Vec::new();
        let npcs = Self::default_npcs(&terrain, &mut physics);

        let mut scene = Self {
            physics,
            camera: Camera::default(),
            player,
            terrain,
            world_items,
            enemies,
            nature_objects,
            buildings,
            pbr_objects,
            pbr_catalog,
            pbr_models,
            pbr_textures,
            village_catalog,
            village_models,
            village_textures,
            nature_textures,
            char_textures,
            prop_objects,
            npcs,
            active_quest: None,
            elapsed_time: 0.0,
            sun_direction: Vec3::new(-0.45, -0.8, -0.35).normalize(),
            player_asset,
            npc_female_asset,
            bone_matrices: [Mat4::IDENTITY; MAX_BONES],
            right_hand_local: None,
            enemy_assets,
            enemy_clips,
            editor_preview: None,
            clip_idle,
            female_clip_idle,
            clip_walk,
            clip_run,
            clip_jump,
            clip_attack,
            frame_counter: 0,
            pending_audio: Vec::with_capacity(16),
            footstep_timer: 0.0,
            was_grounded_audio: true,
        };
        if crate::level_editor::LevelEditor::try_load_default_level(&mut scene) {
            scene.resnap_world_heights();
        }
        scene
    }

    pub fn resnap_world_heights(&mut self) {
        for item in &mut self.world_items {
            item.position.y = self.terrain.sample_height(item.position.x, item.position.z);
        }
        for obj in &mut self.nature_objects {
            let y = self.terrain.sample_height(obj.position.x, obj.position.z);
            let dy = y - obj.position.y;
            if dy.abs() > 0.01 {
                obj.position.y = y;
                obj.model_matrix = Mat4::from_translation(obj.position)
                    * Mat4::from_rotation_y(obj.yaw)
                    * Mat4::from_scale(Vec3::splat(obj.scale));
                if let Some(handle) = obj.collider_handle {
                    if let Some(col) = self.physics.collider_set.get_mut(handle) {
                        let mut tr = *col.position();
                        tr.translation.y += dy;
                        col.set_position(tr);
                    }
                }
            }
        }
        for b in &mut self.buildings {
            let y = self.terrain.sample_height(b.position.x, b.position.z);
            let dy = y - b.position.y;
            if dy.abs() > 0.01 {
                b.position.y = y;
                if let Some(handle) = b.collider_handle {
                    if let Some(col) = self.physics.collider_set.get_mut(handle) {
                        let mut tr = *col.position();
                        tr.translation.y += dy;
                        col.set_position(tr);
                    }
                }
            }
        }
        for enemy in &mut self.enemies {
            let y_off = enemy.archetype.y_offset();
            enemy.spawn_pos.y = self.terrain.sample_height(enemy.spawn_pos.x, enemy.spawn_pos.z) + y_off;
            enemy.position.y = self.terrain.sample_height(enemy.position.x, enemy.position.z) + y_off;
        }
        for npc in &mut self.npcs {
            npc.pos.y = self.terrain.sample_height(npc.pos.x, npc.pos.z);
            npc.sync_collider(&mut self.physics);
        }
        let p_pos = self.player.position(&self.physics);
        let ground_y = self.terrain.sample_height(p_pos.x, p_pos.z);
        if p_pos.y < ground_y + 0.95 {
            self.player
                .teleport(&mut self.physics, Vec3::new(p_pos.x, ground_y + 1.15, p_pos.z));
        }
    }

    pub fn find_pbr_model_index(&self, slug: &str) -> Option<usize> {
        self.pbr_catalog.iter().position(|m| m.slug == slug)
    }

    pub fn spawn_pbr_object(&mut self, model_index: usize, pos: Vec3, yaw: f32, scale: f32) -> bool {
        let Some(meta) = self.pbr_catalog.get(model_index) else {
            return false;
        };
        let mesh = self.pbr_models.get(model_index);
        self.pbr_objects.push(PbrObject::spawn(
            meta,
            model_index,
            pos,
            yaw,
            scale,
            mesh,
            &mut self.physics,
        ));
        true
    }

    pub fn find_village_model_index(&self, slug: &str) -> Option<usize> {
        self.village_catalog.iter().position(|m| m.slug == slug)
    }

    pub fn spawn_building(&mut self, model_index: usize, pos: Vec3, yaw: f32, scale: f32) -> bool {
        let Some(meta) = self.village_catalog.get(model_index) else {
            return false;
        };
        let mesh = self.village_models.get(model_index);
        self.buildings.push(BuildingObject::spawn_with_mesh(
            meta.slug.clone(),
            model_index,
            pos,
            yaw,
            scale,
            mesh,
            &mut self.physics,
        ));
        true
    }

    pub fn default_npcs(terrain: &TerrainObject, physics: &mut PhysicsWorld) -> Vec<NPCObject> {
        let defs = [
            (NpcKind::Lyra, 4.5, 4.5, -2.3),
            (NpcKind::Seraphina, -5.0, 4.0, 2.2),
            (NpcKind::Kaelen, 6.0, -4.5, -0.7),
            (NpcKind::Mira, -6.0, -5.0, 0.8),
            (NpcKind::Thalor, 0.0, -6.5, 0.0),
        ];
        defs.into_iter()
            .map(|(kind, x, z, yaw)| {
                let y = terrain.sample_height(x, z);
                NPCObject::spawn(kind, Vec3::new(x, y, z), yaw, physics)
            })
            .collect()
    }

    pub fn nearest_npc(&self) -> Option<usize> {
        let p_pos = self.player.position(&self.physics);
        let mut best: Option<(usize, f32)> = None;
        for (i, npc) in self.npcs.iter().enumerate() {
            let d = npc.pos.distance(p_pos);
            if d <= 3.2 && best.map_or(true, |(_, bd)| d < bd) {
                best = Some((i, d));
            }
        }
        best.map(|(idx, _)| idx)
    }

    pub fn generate_quest_for_npc(&self, npc_idx: usize) -> QuestData {
        let npc_name = self
            .npcs
            .get(npc_idx)
            .map(|n| n.name.clone())
            .unwrap_or_else(|| "Guia".to_string());
        let p_pos = self.player.position(&self.physics);
        let target_level = self.player.level;

        // Gera escolha determinística variada pelo frame_counter + índice do NPC
        let seed = self
            .frame_counter
            .wrapping_mul(6364136223846793005)
            .wrapping_add((npc_idx as u64 + 1) * 1442695040888963407);
        let cats = [
            EnemyArchetype::Blob,
            EnemyArchetype::Flying,
            EnemyArchetype::Big,
            EnemyArchetype::Spider,
        ];
        let target_archetype = cats[((seed >> 16) as usize) % cats.len()];
        let required_kills = 3 + (((seed >> 24) as u32) % 5);

        let target_spawn_pos = self
            .enemies
            .iter()
            .filter(|e| e.is_alive() && e.archetype == target_archetype)
            .min_by(|a, b| {
                a.spawn_pos
                    .distance_squared(p_pos)
                    .partial_cmp(&b.spawn_pos.distance_squared(p_pos))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|e| e.spawn_pos);

        let reward_xp = (required_kills as f32) * (35.0 + target_level as f32 * 12.0);
        let reward_gold = required_kills * (12 + target_level * 5);

        QuestData {
            npc_index: npc_idx,
            npc_name,
            target_archetype,
            target_level,
            required_kills,
            current_kills: 0,
            reward_xp,
            reward_gold,
            target_spawn_pos,
        }
    }

    pub fn accept_quest(&mut self, quest: QuestData) {
        self.active_quest = Some(quest);
    }

    pub fn complete_active_quest(&mut self) -> bool {
        let Some(q) = self.active_quest.take() else {
            return false;
        };
        if !q.is_completed() {
            self.active_quest = Some(q);
            return false;
        }
        self.player.gain_xp(q.reward_xp);
        self.player.coins += q.reward_gold;
        self.pending_audio.push(AudioCue::QuestComplete);
        true
    }

    fn populate_nature(physics: &mut PhysicsWorld) -> Vec<NatureObject> {
        let mut objects = Vec::with_capacity(640);
        let mut rng: u64 = 0x5A17_2026_1440_0007;
        let next_f32 = |state: &mut u64| -> f32 {
            *state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((*state >> 32) as u32) as f32 / (u32::MAX as f32)
        };

        let common_trees = [
            NatureKind::CommonTree1,
            NatureKind::CommonTree2,
            NatureKind::CommonTree3,
        ];
        let pine_trees = [NatureKind::Pine1, NatureKind::Pine2];
        let rock_kinds = [
            NatureKind::RockMedium1,
            NatureKind::RockMedium2,
            NatureKind::RockMedium3,
        ];

        // 1. Trilha sinuosa contínua de pedras acompanhando o solo de terra batida
        for i in 0..28 {
            let z = 2.0 + i as f32 * 1.9;
            let x = TerrainObject::path_center_x(z) + (next_f32(&mut rng) - 0.5) * 0.7;
            let y = TerrainObject::height_at(x, z);
            objects.push(NatureObject::spawn(
                NatureKind::RockPath1,
                Vec3::new(x, y, z),
                next_f32(&mut rng) * std::f32::consts::TAU,
                0.85 + next_f32(&mut rng) * 0.45,
                physics,
            ));

            // Pedrinhas e tufos de grama na borda da trilha
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let bx = TerrainObject::path_center_x(z) + side * (1.8 + next_f32(&mut rng) * 1.1);
            let bz = z + (next_f32(&mut rng) - 0.5) * 0.8;
            let by = TerrainObject::height_at(bx, bz);
            let edge_kind = match i % 3 {
                0 => NatureKind::GrassShort,
                1 => NatureKind::Clover1,
                _ => NatureKind::PebbleRound1,
            };
            objects.push(NatureObject::spawn(
                edge_kind,
                Vec3::new(bx, by, bz),
                next_f32(&mut rng) * std::f32::consts::TAU,
                0.85 + next_f32(&mut rng) * 0.45,
                physics,
            ));
        }

        // 2. Árvores organizadas por bioma/região (preservando clareira inicial e trilha)
        let mut placed_trees = 0;
        let mut attempts = 0;
        while placed_trees < 90 && attempts < 600 {
            attempts += 1;
            let x = (next_f32(&mut rng) * 2.0 - 1.0) * 60.0;
            let z = (next_f32(&mut rng) * 2.0 - 1.0) * 60.0;
            if (x * x + z * z).sqrt() < 10.0 || TerrainObject::path_factor(x, z) > 0.08 {
                continue;
            }

            let dry_dist = (x + 38.0).hypot(z + 36.0);
            let kind = if dry_dist < 19.0 {
                NatureKind::DeadTree1
            } else if x > 22.0 && z > -20.0 && z < 28.0 {
                // Bosque outonal ao leste (estilo Preview_1)
                NatureKind::TwistedTree1
            } else if z < -8.0 && x > -18.0 {
                // Bosque de pinheiros ao sul/sudeste (estilo Preview_2)
                pine_trees[(next_f32(&mut rng) * pine_trees.len() as f32) as usize % pine_trees.len()]
            } else if x < -15.0 && z > 10.0 {
                pine_trees[(next_f32(&mut rng) * pine_trees.len() as f32) as usize % pine_trees.len()]
            } else {
                common_trees[(next_f32(&mut rng) * common_trees.len() as f32) as usize % common_trees.len()]
            };

            let y = TerrainObject::height_at(x, z);
            let scale = 0.88 + next_f32(&mut rng) * 0.48;
            let yaw = next_f32(&mut rng) * std::f32::consts::TAU;
            objects.push(NatureObject::spawn(kind, Vec3::new(x, y, z), yaw, scale, physics));
            placed_trees += 1;

            // Micro-ecossistema na base da árvore (samambaia, cogumelo, grama ou trevo)
            let detail_count = if dry_dist < 19.0 { 1 } else { 2 };
            for d in 0..detail_count {
                let ang = next_f32(&mut rng) * std::f32::consts::TAU;
                let dist = 1.4 + next_f32(&mut rng) * 2.2;
                let dx = x + ang.cos() * dist;
                let dz = z + ang.sin() * dist;
                let dy = TerrainObject::height_at(dx, dz);
                let det_kind = if dry_dist < 19.0 {
                    NatureKind::PebbleRound1
                } else {
                    match (placed_trees + d) % 4 {
                        0 => NatureKind::Fern1,
                        1 => NatureKind::MushroomCommon,
                        2 => NatureKind::GrassShort,
                        _ => NatureKind::Clover1,
                    }
                };
                objects.push(NatureObject::spawn(
                    det_kind,
                    Vec3::new(dx, dy, dz),
                    next_f32(&mut rng) * std::f32::consts::TAU,
                    0.85 + next_f32(&mut rng) * 0.45,
                    physics,
                ));
            }
        }

        // 3. Afloramentos rochosos (rochas grandes/médias + pedrinhas + arbustos/flores ao redor)
        let rock_meshes: Vec<Option<StaticModelAsset>> = rock_kinds
            .iter()
            .map(|k| StaticModelAsset::load_rel(k.asset_rel_path()))
            .collect();
        for i in 0..24 {
            let x = (next_f32(&mut rng) * 2.0 - 1.0) * 58.0;
            let z = (next_f32(&mut rng) * 2.0 - 1.0) * 58.0;
            if (x * x + z * z).sqrt() < 9.0 || TerrainObject::path_factor(x, z) > 0.1 {
                continue;
            }
            let y = TerrainObject::height_at(x, z);
            let rock_idx = i % rock_kinds.len();
            let rock_kind = rock_kinds[rock_idx];
            let rock_scale = if i % 4 == 0 {
                1.65 + next_f32(&mut rng) * 0.75 // Rochas grandes para senso de escala
            } else {
                0.85 + next_f32(&mut rng) * 0.65
            };
            objects.push(NatureObject::spawn_with_mesh(
                rock_kind,
                Vec3::new(x, y, z),
                next_f32(&mut rng) * std::f32::consts::TAU,
                rock_scale,
                rock_meshes[rock_idx].as_ref(),
                physics,
            ));

            // 2-3 pedrinhas e um arbusto/flor junto à rocha
            for k in 0..3 {
                let ang = next_f32(&mut rng) * std::f32::consts::TAU;
                let dist = 1.2 * rock_scale + next_f32(&mut rng) * 1.4;
                let px = x + ang.cos() * dist;
                let pz = z + ang.sin() * dist;
                let py = TerrainObject::height_at(px, pz);
                let sub_kind = if k < 2 {
                    NatureKind::PebbleRound1
                } else if i % 2 == 0 {
                    NatureKind::BushFlowers
                } else {
                    NatureKind::Plant1
                };
                objects.push(NatureObject::spawn(
                    sub_kind,
                    Vec3::new(px, py, pz),
                    next_f32(&mut rng) * std::f32::consts::TAU,
                    0.85 + next_f32(&mut rng) * 0.45,
                    physics,
                ));
            }
        }

        // 4. Touceiras de grama, trevos, plantas e flores espalhadas em grupos pelo campo
        for i in 0..70 {
            let cx = (next_f32(&mut rng) * 2.0 - 1.0) * 56.0;
            let cz = (next_f32(&mut rng) * 2.0 - 1.0) * 56.0;
            if (cx * cx + cz * cz).sqrt() < 5.0 || TerrainObject::path_factor(cx, cz) > 0.25 {
                continue;
            }
            let cluster_size = 3;
            for j in 0..cluster_size {
                let ox = cx + (next_f32(&mut rng) - 0.5) * 3.0;
                let oz = cz + (next_f32(&mut rng) - 0.5) * 3.0;
                let oy = TerrainObject::height_at(ox, oz);
                let kind = match (i + j) % 6 {
                    0 | 1 => NatureKind::GrassShort,
                    2 => NatureKind::Clover1,
                    3 => NatureKind::FlowerGroup,
                    4 => NatureKind::Flower4Group,
                    _ => {
                        if i % 3 == 0 {
                            NatureKind::BushCommon
                        } else {
                            NatureKind::Plant1
                        }
                    }
                };
                objects.push(NatureObject::spawn(
                    kind,
                    Vec3::new(ox, oy, oz),
                    next_f32(&mut rng) * std::f32::consts::TAU,
                    0.85 + next_f32(&mut rng) * 0.5,
                    physics,
                ));
            }
        }

        objects
    }

    fn try_load_player_asset() -> Option<CharacterAsset> {
        Self::try_load_character_asset("player.evch")
    }

    pub fn try_load_character_asset(filename: &str) -> Option<CharacterAsset> {
        let candidates = [
            Path::new("assets/characters").join(filename),
            Path::new("../Build/Debug/assets/characters").join(filename),
            Path::new("../Build/Development/assets/characters").join(filename),
        ];
        for path in &candidates {
            if path.exists() {
                match CharacterAsset::load(path) {
                    Ok(asset) => {
                        log::info!(
                            "Loaded player character: {} verts, {} bones, {} clips",
                            asset.vertices.len(),
                            asset.bones.len(),
                            asset.clips.len()
                        );
                        return Some(asset);
                    }
                    Err(err) => {
                        log::warn!("Failed to load {:?}: {}", path, err);
                    }
                }
            }
        }
        None
    }

    pub fn nearby_item_index(&self) -> Option<usize> {
        let p_pos = self.player.position(&self.physics);
        self.world_items
            .iter()
            .enumerate()
            .filter_map(|(i, item)| {
                let d = item.position.distance(p_pos);
                (d <= 2.6).then_some((i, d))
            })
            .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(i, _)| i)
    }

    pub fn pickup_nearby_item(&mut self) {
        if let Some(idx) = self.nearby_item_index() {
            let item_type = self.world_items[idx].item_type;
            if self.player.inventory.add_item(item_type, 1) {
                self.world_items.remove(idx);
                self.pending_audio.push(AudioCue::ItemPickup);
            }
        }
    }

    pub fn drop_item(&mut self, item: ItemType) {
        let p_pos = self.player.position(&self.physics);
        let fwd = Vec3::new(self.player.facing_yaw.sin(), 0.0, self.player.facing_yaw.cos());
        let drop_pos = p_pos + fwd * 1.4;
        let y = self.terrain.sample_height(drop_pos.x, drop_pos.z);
        self.world_items
            .push(ItemObject::new(item, Vec3::new(drop_pos.x, y, drop_pos.z)));
    }

    pub fn update(&mut self, dt: f32, input: &InputState, cpu_anim_culling: bool) {
        self.elapsed_time += dt;
        let mut move_dir = Vec3::ZERO;
        let fwd = self.camera.forward_xz();
        let right = self.camera.right_xz();

        if input.forward {
            move_dir += fwd;
        }
        if input.backward {
            move_dir -= fwd;
        }
        if input.right {
            move_dir += right;
        }
        if input.left {
            move_dir -= right;
        }
        move_dir = move_dir.normalize_or_zero();

        let prev_level = self.player.level;
        let was_alive = self.player.is_alive();
        self.player
            .update(&mut self.physics, dt, move_dir, input.jump, input.attack_held);
        self.physics.step(dt);

        if self.was_grounded_audio && !self.player.is_grounded && self.player.anim_state == PlayerAnimState::Jump {
            self.pending_audio.push(AudioCue::Jump);
        }
        self.was_grounded_audio = self.player.is_grounded;

        if self.player.anim_state == PlayerAnimState::Run && self.player.is_grounded {
            self.footstep_timer -= dt;
            if self.footstep_timer <= 0.0 {
                self.footstep_timer = 0.34;
                self.pending_audio.push(AudioCue::Footstep);
            }
        } else {
            self.footstep_timer = 0.08;
        }

        for item in &mut self.world_items {
            item.update(dt);
        }

        if let Some(ref asset) = self.player_asset {
            let map_clip = |state: PlayerAnimState| match state {
                PlayerAnimState::Idle => self.clip_idle,
                PlayerAnimState::Walk => self.clip_walk,
                PlayerAnimState::Run => self.clip_run,
                PlayerAnimState::Jump => self.clip_jump,
                PlayerAnimState::Attack => self.clip_attack,
            };
            let cur_clip = map_clip(self.player.anim_state);
            let prev_clip = map_clip(self.player.prev_anim_state);
            self.right_hand_local = asset.sample_pose_blended(
                prev_clip,
                self.player.prev_anim_time,
                cur_clip,
                self.player.anim_time,
                self.player.anim_blend,
                &mut self.bone_matrices,
            );

            let p_pos_npc = self.player.position(&self.physics);
            for npc in &mut self.npcs {
                if npc.pos.distance_squared(p_pos_npc) > 120.0 * 120.0 {
                    continue;
                }
                let is_female = matches!(npc.kind, NpcKind::Lyra | NpcKind::Seraphina | NpcKind::Mira);
                if is_female {
                    if let (Some(f_asset), Some(f_clip)) = (&self.npc_female_asset, self.female_clip_idle) {
                        npc.update_pose(f_asset, f_clip, self.elapsed_time);
                        continue;
                    }
                }
                if let Some(idle_clip) = self.clip_idle {
                    npc.update_pose(asset, idle_clip, self.elapsed_time);
                }
            }
        }

        // Combate: ataque do jogador nos inimigos no alcance frontal
        let player_pos_before = self.player.position(&self.physics);
        if self.player.attack_hit_pending {
            self.player.attack_hit_pending = false;
            self.pending_audio.push(AudioCue::Attack);
            let mut hit_any = false;
            let dmg = self.player.attack_damage();
            let fwd_p = Vec3::new(
                self.player.facing_yaw.sin(),
                0.0,
                self.player.facing_yaw.cos(),
            );
            for enemy in &mut self.enemies {
                if !enemy.is_alive() {
                    continue;
                }
                let to_enemy = Vec3::new(
                    enemy.position.x - player_pos_before.x,
                    0.0,
                    enemy.position.z - player_pos_before.z,
                );
                let dist = to_enemy.length();
                if dist <= 3.1 {
                    let dir = if dist > 0.01 { to_enemy / dist } else { fwd_p };
                    if dist <= 1.45 || fwd_p.dot(dir) >= 0.1 {
                        enemy.take_damage(dmg, dir, &self.terrain);
                        hit_any = true;
                    }
                }
            }
            if hit_any {
                self.pending_audio.push(AudioCue::Hit);
            }
        }

        // Atualiza inimigos e aplica dano/recompensas
        self.frame_counter = self.frame_counter.wrapping_add(1);
        let p_pos_now = self.player.position(&self.physics);
        let p_level = self.player.level;
        let p_alive = self.player.is_alive();
        if cpu_anim_culling {
            let terrain = &self.terrain;
            let enemy_assets = &self.enemy_assets;
            let enemy_clips = &self.enemy_clips;
            let frame = self.frame_counter;
            let near_anim_sq = 28.0_f32 * 28.0_f32;
            let mid_anim_sq = 48.0_f32 * 48.0_f32;
            let mid_ai_sq = 30.0_f32 * 30.0_f32;
            let far_ai_sq = 65.0_f32 * 65.0_f32;
            let events: Vec<(f32, bool, EnemyArchetype, f32, u32, Option<ItemType>, Vec3)> = self
                .enemies
                .par_iter_mut()
                .enumerate()
                .filter_map(|(idx, enemy)| {
                    let dist_sq = enemy.position.distance_squared(p_pos_now);
                    // Time-slicing escalonado de IA: <=30m todo frame, 30..65m 1/4, >65m 1/8
                    let step_dt = if dist_sq > far_ai_sq && enemy.is_alive() {
                        if (idx as u64 + frame) % 8 != 0 {
                            return None;
                        }
                        dt * 8.0
                    } else if dist_sq > mid_ai_sq && enemy.is_alive() {
                        if (idx as u64 + frame) % 4 != 0 {
                            return None;
                        }
                        dt * 4.0
                    } else {
                        dt
                    };

                    let a_idx = enemy.archetype.index();
                    // Time-slicing de ossos: 100% até 28m; 1/3 entre 28m..48m; 0% além de 48m
                    let need_anim = enemy.is_visible()
                        && (dist_sq <= near_anim_sq
                            || (dist_sq <= mid_anim_sq && (idx as u64 + frame) % 3 == 0));
                    let pair = if need_anim {
                        match (&enemy_assets[a_idx], &enemy_clips[a_idx]) {
                            (Some(a), Some(c)) => Some((a, c)),
                            _ => None,
                        }
                    } else {
                        None
                    };
                    let res = enemy.update(step_dt, p_pos_now, p_level, p_alive, terrain, pair);
                    if res.damage_to_player > 0.0 || res.died_now {
                        Some((
                            res.damage_to_player,
                            res.died_now,
                            enemy.archetype,
                            enemy.xp_reward,
                            enemy.coin_reward,
                            enemy.drop_item,
                            enemy.position,
                        ))
                    } else {
                        None
                    }
                })
                .collect();

            for (dmg, died, arch, xp, coins, drop_item, e_pos) in events {
                if dmg > 0.0 {
                    self.player.take_damage(dmg);
                    self.pending_audio.push(AudioCue::PlayerHit);
                }
                if died {
                    self.pending_audio.push(AudioCue::EnemyDeath);
                    self.player.gain_xp(xp);
                    self.player.coins += coins;
                    if let Some(q) = &mut self.active_quest {
                        if q.target_archetype == arch && !q.is_completed() {
                            q.current_kills += 1;
                        }
                    }
                    if let Some(drop) = drop_item {
                        let y = self.terrain.sample_height(e_pos.x, e_pos.z);
                        self.world_items
                            .push(ItemObject::new(drop, Vec3::new(e_pos.x, y, e_pos.z)));
                    }
                }
            }
        } else {
            for enemy in &mut self.enemies {
                let a_idx = enemy.archetype.index();
                let pair = match (&self.enemy_assets[a_idx], &self.enemy_clips[a_idx]) {
                    (Some(a), Some(c)) => Some((a, c)),
                    _ => None,
                };
                let res = enemy.update(dt, p_pos_now, p_level, p_alive, &self.terrain, pair);
                if res.damage_to_player > 0.0 {
                    self.player.take_damage(res.damage_to_player);
                    self.pending_audio.push(AudioCue::PlayerHit);
                }
                if res.died_now {
                    self.pending_audio.push(AudioCue::EnemyDeath);
                    self.player.gain_xp(enemy.xp_reward);
                    self.player.coins += enemy.coin_reward;
                    if let Some(q) = &mut self.active_quest {
                        if q.target_archetype == enemy.archetype && !q.is_completed() {
                            q.current_kills += 1;
                        }
                    }
                    if let Some(drop) = enemy.drop_item {
                        let y = self.terrain.sample_height(enemy.position.x, enemy.position.z);
                        self.world_items.push(ItemObject::new(
                            drop,
                            Vec3::new(enemy.position.x, y, enemy.position.z),
                        ));
                    }
                }
            }
        }

        self.resolve_enemy_separation(p_pos_now, p_alive);

        if self.player.level > prev_level {
            self.pending_audio.push(AudioCue::LevelUp);
        }
        if was_alive && !self.player.is_alive() {
            self.pending_audio.push(AudioCue::PlayerDeath);
        }

        // Update 3rd-person camera with raycast collision against terrain
        let player_pos = self.player.position(&self.physics);
        let target = player_pos + Vec3::new(0.0, 0.9, 0.0);
        let desired_offset = self.camera.desired_offset();
        let dist = desired_offset.length().max(0.001);
        let dir = desired_offset / dist;

        let hit_dist = self
            .physics
            .cast_ray(target, dir, dist, Some(self.player.body_handle))
            .map(|toi| (toi - 0.25).max(0.6))
            .unwrap_or(dist);

        self.camera.target = target;
        self.camera.position = target + dir * hit_dist;
    }

    fn resolve_enemy_separation(&mut self, player_pos: Vec3, player_alive: bool) {
        let count = self.enemies.len();
        if count == 0 {
            return;
        }
        const GRID_DIM: usize = 64;
        const CELL_SIZE: f32 = 2.0;
        const HALF_WORLD: f32 = 64.0;

        let mut head = [-1_i32; GRID_DIM * GRID_DIM];
        let mut next = vec![-1_i32; count];

        let cell_coord = |v: f32| -> usize {
            (((v + HALF_WORLD) / CELL_SIZE).floor() as i32).clamp(0, (GRID_DIM as i32) - 1) as usize
        };

        for (i, e) in self.enemies.iter().enumerate() {
            if !e.is_alive() {
                continue;
            }
            let cx = cell_coord(e.position.x);
            let cz = cell_coord(e.position.z);
            let cell = cz * GRID_DIM + cx;
            next[i] = head[cell];
            head[cell] = i as i32;
        }

        let player_r = 0.55_f32;
        let max_bound = self.terrain.half_extent - 2.0;
        let mut moved = vec![false; count];

        for i in 0..count {
            if !self.enemies[i].is_alive() {
                continue;
            }
            let pos_i = self.enemies[i].position;
            let r_i = self.enemies[i].archetype.body_radius();
            let cx = cell_coord(pos_i.x) as i32;
            let cz = cell_coord(pos_i.z) as i32;

            for dz in -1..=1 {
                let nz = cz + dz;
                if nz < 0 || nz >= GRID_DIM as i32 {
                    continue;
                }
                for dx in -1..=1 {
                    let nx = cx + dx;
                    if nx < 0 || nx >= GRID_DIM as i32 {
                        continue;
                    }
                    let mut j_opt = head[(nz as usize) * GRID_DIM + (nx as usize)];
                    while j_opt >= 0 {
                        let j = j_opt as usize;
                        j_opt = next[j];
                        if j <= i {
                            continue;
                        }
                        let pos_j = self.enemies[j].position;
                        let r_j = self.enemies[j].archetype.body_radius();
                        let min_d = r_i + r_j;
                        let vx = pos_j.x - self.enemies[i].position.x;
                        let vz = pos_j.z - self.enemies[i].position.z;
                        let d2 = vx * vx + vz * vz;
                        if d2 < min_d * min_d {
                            let (nx_d, nz_d, dist) = if d2 > 1e-5 {
                                let d = d2.sqrt();
                                (vx / d, vz / d, d)
                            } else {
                                let ang = (i as f32) * 2.39996;
                                (ang.cos(), ang.sin(), 0.0)
                            };
                            let overlap = min_d - dist;
                            if overlap > 0.04 {
                                let push = (overlap * 0.20).min(0.07);
                                self.enemies[i].position.x -= nx_d * push;
                                self.enemies[i].position.z -= nz_d * push;
                                self.enemies[j].position.x += nx_d * push;
                                self.enemies[j].position.z += nz_d * push;
                                moved[i] = true;
                                moved[j] = true;
                            }
                        }
                    }
                }
            }

            if player_alive {
                let vx = self.enemies[i].position.x - player_pos.x;
                let vz = self.enemies[i].position.z - player_pos.z;
                let min_d = r_i + player_r;
                let d2 = vx * vx + vz * vz;
                if d2 < min_d * min_d {
                    let (nx_d, nz_d, dist) = if d2 > 1e-5 {
                        let d = d2.sqrt();
                        (vx / d, vz / d, d)
                    } else {
                        (1.0, 0.0, 0.0)
                    };
                    let overlap = min_d - dist;
                    if overlap > 0.03 {
                        let push = (overlap * 0.35).min(0.12);
                        self.enemies[i].position.x += nx_d * push;
                        self.enemies[i].position.z += nz_d * push;
                        moved[i] = true;
                    }
                }
            }
        }

        for i in 0..count {
            if moved[i] {
                let x = self.enemies[i].position.x.clamp(-max_bound, max_bound);
                let z = self.enemies[i].position.z.clamp(-max_bound, max_bound);
                self.enemies[i].position.x = x;
                self.enemies[i].position.z = z;
                self.enemies[i].position.y =
                    self.terrain.sample_height(x, z) + self.enemies[i].archetype.y_offset();
            }
        }
    }

    pub fn player_model_matrix(&self) -> Mat4 {
        self.player.model_matrix(&self.physics)
    }
}
