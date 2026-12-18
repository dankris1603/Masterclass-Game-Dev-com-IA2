#![allow(dead_code)]

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use egui::{Align2, Color32, Pos2, Rect, RichText, Sense, Vec2};
use glam::{Mat4, Vec3, Vec4};

use crate::game_objects::enemy_object::{EnemyArchetype, EnemyConfig, EnemyObject};
use crate::game_objects::item_object::ItemObject;
use crate::game_objects::nature_object::{NatureKind, NatureObject};
use crate::game_objects::npc_object::{NPCObject, NpcKind};
use crate::game_objects::terrain_object::BrushMode;
use crate::item::ItemType;
use crate::scene::{EditorPreview, EditorPreviewKind, Scene};
use crate::static_model_asset::StaticModelAsset;
use crate::user_interface::{UiAssets, uistyle};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorTool {
    Terrain,
    Props,
    Enemies,
    Items,
    Npcs,
}

pub struct LevelEditor {
    pub active: bool,
    pub tool: EditorTool,

    // Free Camera (igual à referência)
    pub cam_pos: Vec3,
    pub cam_yaw: f32,
    pub cam_pitch: f32,
    pub right_mouse_held: bool,

    // Terrain brush & procedural params
    pub brush_mode: BrushMode,
    pub brush_radius: f32,
    pub brush_strength: f32,
    pub flatten_height: Option<f32>,
    pub proc_seed: f32,
    pub proc_amplitude: f32,
    pub proc_frequency: f32,
    pub proc_octaves: f32,
    pub proc_erosion_passes: f32,

    // Selection states
    pub selected_prop: NatureKind,
    pub prop_scale: f32,
    pub tree_distribute_count: f32,
    pub selected_enemy: EnemyArchetype,
    pub enemy_level: u32,
    pub mob_distribute_count: f32,
    pub selected_item: ItemType,
    pub selected_npc: NpcKind,
    pub preview_yaw_deg: f32,

    // Input / Hover
    pub mouse_down: bool,
    pub ctrl_held: bool,
    pub cursor_pos: [f32; 2],
    pub screen_size: [f32; 2],
    pub hover_hit: Option<Vec3>,
    pub status_msg: String,
    pub status_timer: f32,
    pub terrain_dirty: bool,
    rng: u32,
}

impl Default for LevelEditor {
    fn default() -> Self {
        Self {
            active: false,
            tool: EditorTool::Terrain,
            cam_pos: Vec3::new(0.0, 18.0, 24.0),
            cam_yaw: 0.0,
            cam_pitch: -0.5,
            right_mouse_held: false,
            brush_mode: BrushMode::Raise,
            brush_radius: 10.0,
            brush_strength: 0.45,
            flatten_height: None,
            proc_seed: 42.0,
            proc_amplitude: 4.5,
            proc_frequency: 0.032,
            proc_octaves: 4.0,
            proc_erosion_passes: 14.0,
            selected_prop: NatureKind::Pine1,
            prop_scale: 1.0,
            tree_distribute_count: 85.0,
            selected_enemy: EnemyArchetype::Blob,
            enemy_level: 1,
            mob_distribute_count: 20.0,
            selected_item: ItemType::HealthPotion,
            selected_npc: NpcKind::Lyra,
            preview_yaw_deg: 0.0,
            mouse_down: false,
            ctrl_held: false,
            cursor_pos: [640.0, 360.0],
            screen_size: [1280.0, 720.0],
            hover_hit: None,
            status_msg: String::new(),
            status_timer: 0.0,
            terrain_dirty: false,
            rng: 98765,
        }
    }
}

impl LevelEditor {
    pub fn toggle(&mut self, scene: &mut Scene, player_pos: Vec3) {
        if self.active {
            let path = Self::level_file_path();
            if let Err(e) = Self::save_level(scene, &path) {
                log::error!("Erro ao salvar level: {}", e);
            } else {
                log::info!("Level salvo automaticamente em {:?}", path);
            }
            self.active = false;
            self.mouse_down = false;
            self.right_mouse_held = false;
            self.flatten_height = None;
        } else {
            self.active = true;
            self.cam_pos = player_pos + Vec3::new(0.0, 14.0, 18.0);
            self.cam_yaw = 0.0;
            self.cam_pitch = -0.55;
            self.set_status("Editor F1 ativo (salva automaticamente ao sair)");
        }
    }

    pub fn set_status(&mut self, msg: &str) {
        self.status_msg = msg.to_string();
        self.status_timer = 3.5;
    }

    pub fn rotate_preview(&mut self, delta_deg: f32) {
        self.preview_yaw_deg = (self.preview_yaw_deg + delta_deg).rem_euclid(360.0);
        self.set_status(&format!("Rotação prévia: {:.0}°", self.preview_yaw_deg));
    }

    pub fn current_preview(&self) -> Option<EditorPreview> {
        if !self.active || self.ctrl_held || self.tool == EditorTool::Terrain {
            return None;
        }
        let pos = self.hover_hit?;
        let (kind, scale) = match self.tool {
            EditorTool::Terrain => return None,
            EditorTool::Props => (EditorPreviewKind::Nature(self.selected_prop), self.prop_scale),
            EditorTool::Enemies => (EditorPreviewKind::Enemy(self.selected_enemy), 1.0),
            EditorTool::Items => (EditorPreviewKind::Item(self.selected_item), 1.0),
            EditorTool::Npcs => (EditorPreviewKind::Npc(self.selected_npc), 1.0),
        };
        Some(EditorPreview {
            kind,
            position: pos,
            yaw_rad: self.preview_yaw_deg.to_radians(),
            scale,
        })
    }

    fn next_rand(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.rng >> 8) as f32) / ((u32::MAX >> 8) as f32)
    }

    pub fn forward(&self) -> Vec3 {
        let cp = self.cam_pitch.cos();
        Vec3::new(
            -self.cam_yaw.sin() * cp,
            self.cam_pitch.sin(),
            -self.cam_yaw.cos() * cp,
        )
        .normalize_or_zero()
    }

    pub fn right(&self) -> Vec3 {
        Vec3::new(self.cam_yaw.cos(), 0.0, -self.cam_yaw.sin()).normalize_or_zero()
    }

    pub fn update_free_cam(&mut self, dt: f32, fwd: f32, right: f32, up: f32, fast: bool) {
        if self.status_timer > 0.0 {
            self.status_timer = (self.status_timer - dt).max(0.0);
        }
        let speed = if fast { 48.0 } else { 22.0 };
        let move_vec = self.forward() * fwd + self.right() * right + Vec3::Y * up;
        if move_vec.length_squared() > 0.001 {
            self.cam_pos += move_vec.normalize() * speed * dt;
            self.cam_pos.y = self.cam_pos.y.clamp(-10.0, 160.0);
        }
    }

    pub fn rotate_free_cam(&mut self, dx: f32, dy: f32, sensitivity: f32) {
        self.cam_yaw -= dx * sensitivity * 0.012;
        self.cam_pitch = (self.cam_pitch - dy * sensitivity * 0.012).clamp(-1.45, 1.45);
    }

    pub fn view_proj_matrix(&self, aspect: f32) -> Mat4 {
        let view = Mat4::look_at_rh(self.cam_pos, self.cam_pos + self.forward(), Vec3::Y);
        let proj = Mat4::perspective_rh(60.0_f32.to_radians(), aspect.max(0.1), 0.2, 600.0);
        proj * view
    }

    pub fn level_file_path() -> PathBuf {
        let local = Path::new("assets/levels/world.evlvl1");
        let build_dbg = Path::new("../Build/Debug/assets/levels/world.evlvl1");
        if Path::new("../Build/Debug/assets").exists() && !Path::new("assets").exists() {
            build_dbg.to_path_buf()
        } else {
            local.to_path_buf()
        }
    }

    pub fn try_load_default_level(scene: &mut Scene) -> bool {
        let candidates = [
            Path::new("assets/levels/world.evlvl1"),
            Path::new("../Build/Debug/assets/levels/world.evlvl1"),
            Path::new("../Build/Development/assets/levels/world.evlvl1"),
        ];
        for path in &candidates {
            if path.exists() && Self::load_level(scene, path).is_ok() {
                log::info!("Loaded custom level from {:?}", path);
                return true;
            }
        }
        false
    }

    pub fn save_level(scene: &Scene, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut buf = Vec::with_capacity(
            64 + scene.terrain.heights.len() * 4 + scene.nature_objects.len() * 22,
        );
        buf.extend_from_slice(b"EVLVL1");
        buf.extend_from_slice(&(scene.terrain.heights.len() as u32).to_le_bytes());
        for &h in &scene.terrain.heights {
            buf.extend_from_slice(&h.to_le_bytes());
        }
        buf.extend_from_slice(&(scene.nature_objects.len() as u32).to_le_bytes());
        for obj in &scene.nature_objects {
            buf.extend_from_slice(&(obj.kind.index() as u16).to_le_bytes());
            buf.extend_from_slice(&obj.position.x.to_le_bytes());
            buf.extend_from_slice(&obj.position.y.to_le_bytes());
            buf.extend_from_slice(&obj.position.z.to_le_bytes());
            buf.extend_from_slice(&obj.yaw.to_le_bytes());
            buf.extend_from_slice(&obj.scale.to_le_bytes());
        }
        buf.extend_from_slice(&(scene.npcs.len() as u32).to_le_bytes());
        for npc in &scene.npcs {
            buf.push(npc.kind as u8);
            buf.extend_from_slice(&npc.pos.x.to_le_bytes());
            buf.extend_from_slice(&npc.pos.y.to_le_bytes());
            buf.extend_from_slice(&npc.pos.z.to_le_bytes());
            buf.extend_from_slice(&npc.yaw.to_le_bytes());
        }
        buf.extend_from_slice(b"EVBLDG01");
        buf.extend_from_slice(&(scene.buildings.len() as u32).to_le_bytes());
        for b in &scene.buildings {
            let id_bytes = b.model_id.as_bytes();
            buf.extend_from_slice(&(id_bytes.len() as u16).to_le_bytes());
            buf.extend_from_slice(id_bytes);
            buf.extend_from_slice(&b.position.x.to_le_bytes());
            buf.extend_from_slice(&b.position.y.to_le_bytes());
            buf.extend_from_slice(&b.position.z.to_le_bytes());
            buf.extend_from_slice(&b.yaw.to_le_bytes());
            buf.extend_from_slice(&b.scale.to_le_bytes());
        }
        buf.extend_from_slice(b"EVPBRO01");
        buf.extend_from_slice(&(scene.pbr_objects.len() as u32).to_le_bytes());
        for p in &scene.pbr_objects {
            let id_bytes = p.model_id.as_bytes();
            buf.extend_from_slice(&(id_bytes.len() as u16).to_le_bytes());
            buf.extend_from_slice(id_bytes);
            buf.extend_from_slice(&p.position.x.to_le_bytes());
            buf.extend_from_slice(&p.position.y.to_le_bytes());
            buf.extend_from_slice(&p.position.z.to_le_bytes());
            buf.extend_from_slice(&p.yaw.to_le_bytes());
            buf.extend_from_slice(&p.scale.to_le_bytes());
        }
        fs::write(path, buf)
    }

    pub fn load_level(scene: &mut Scene, path: &Path) -> io::Result<()> {
        let data = fs::read(path)?;
        if data.len() < 14 || &data[0..6] != b"EVLVL1" {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "Invalid EVLVL1 header"));
        }
        let mut off = 6;
        let read_u32 = |buf: &[u8], o: &mut usize| -> io::Result<u32> {
            if *o + 4 > buf.len() {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "EOF u32"));
            }
            let v = u32::from_le_bytes(buf[*o..*o + 4].try_into().unwrap());
            *o += 4;
            Ok(v)
        };
        let read_u16 = |buf: &[u8], o: &mut usize| -> io::Result<u16> {
            if *o + 2 > buf.len() {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "EOF u16"));
            }
            let v = u16::from_le_bytes(buf[*o..*o + 2].try_into().unwrap());
            *o += 2;
            Ok(v)
        };
        let read_f32 = |buf: &[u8], o: &mut usize| -> io::Result<f32> {
            if *o + 4 > buf.len() {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "EOF f32"));
            }
            let v = f32::from_le_bytes(buf[*o..*o + 4].try_into().unwrap());
            *o += 4;
            Ok(v)
        };

        let h_count = read_u32(&data, &mut off)? as usize;
        if h_count != scene.terrain.heights.len() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "Heightmap grid mismatch"));
        }
        for i in 0..h_count {
            scene.terrain.heights[i] = read_f32(&data, &mut off)?;
        }
        scene.terrain.rebuild_mesh_and_collider(&mut scene.physics);

        for obj in scene.nature_objects.drain(..) {
            if let Some(handle) = obj.collider_handle {
                scene.physics.collider_set.remove(
                    handle,
                    &mut scene.physics.island_manager,
                    &mut scene.physics.rigid_body_set,
                    true,
                );
            }
        }

        let rock_meshes: [Option<StaticModelAsset>; 3] = [
            StaticModelAsset::load_rel(NatureKind::RockMedium1.asset_rel_path()),
            StaticModelAsset::load_rel(NatureKind::RockMedium2.asset_rel_path()),
            StaticModelAsset::load_rel(NatureKind::RockMedium3.asset_rel_path()),
        ];

        let obj_count = read_u32(&data, &mut off)? as usize;
        for _ in 0..obj_count {
            let kind_idx = read_u16(&data, &mut off)? as usize;
            let x = read_f32(&data, &mut off)?;
            let y = read_f32(&data, &mut off)?;
            let z = read_f32(&data, &mut off)?;
            let yaw = read_f32(&data, &mut off)?;
            let scale = read_f32(&data, &mut off)?;
            if let Some(kind) = NatureKind::from_index(kind_idx) {
                let rock_mesh = match kind {
                    NatureKind::RockMedium1 => rock_meshes[0].as_ref(),
                    NatureKind::RockMedium2 => rock_meshes[1].as_ref(),
                    NatureKind::RockMedium3 => rock_meshes[2].as_ref(),
                    _ => None,
                };
                scene.nature_objects.push(NatureObject::spawn_with_mesh(
                    kind,
                    Vec3::new(x, y, z),
                    yaw,
                    scale,
                    rock_mesh,
                    &mut scene.physics,
                ));
            }
        }

        // NPCs (opcional para retrocompatibilidade com níveis salvos antes da Milestone 12)
        if off + 4 <= data.len() {
            let npc_count = read_u32(&data, &mut off)? as usize;
            let mut loaded_npcs = Vec::with_capacity(npc_count);
            for _ in 0..npc_count {
                if off + 17 > data.len() {
                    break;
                }
                let kind_u8 = data[off];
                off += 1;
                let x = read_f32(&data, &mut off)?;
                let y = read_f32(&data, &mut off)?;
                let z = read_f32(&data, &mut off)?;
                let yaw = read_f32(&data, &mut off)?;
                let kind = NpcKind::from_u8(kind_u8).unwrap_or(NpcKind::Lyra);
                loaded_npcs.push(NPCObject::spawn(kind, Vec3::new(x, y, z), yaw, &mut scene.physics));
            }
            if !loaded_npcs.is_empty() {
                for mut old in scene.npcs.drain(..) {
                    old.despawn(&mut scene.physics);
                }
                scene.npcs = loaded_npcs;
            }
        }

        // Construções da Vila (opcional para retrocompatibilidade)
        if off + 12 <= data.len() && &data[off..off + 8] == b"EVBLDG01" {
            off += 8;
            let b_count = read_u32(&data, &mut off)? as usize;
            for mut old in scene.buildings.drain(..) {
                old.despawn(&mut scene.physics);
            }
            for _ in 0..b_count {
                let id_len = read_u16(&data, &mut off)? as usize;
                if off + id_len + 20 > data.len() {
                    break;
                }
                let slug = String::from_utf8_lossy(&data[off..off + id_len]).into_owned();
                off += id_len;
                let x = read_f32(&data, &mut off)?;
                let y = read_f32(&data, &mut off)?;
                let z = read_f32(&data, &mut off)?;
                let yaw = read_f32(&data, &mut off)?;
                let scale = read_f32(&data, &mut off)?;
                if let Some(idx) = scene.find_village_model_index(&slug) {
                    scene.spawn_building(idx, Vec3::new(x, y, z), yaw, scale);
                }
            }
        }

        // Assets Realistas PBR (opcional para retrocompatibilidade)
        if off + 12 <= data.len() && &data[off..off + 8] == b"EVPBRO01" {
            off += 8;
            let p_count = read_u32(&data, &mut off)? as usize;
            for mut old in scene.pbr_objects.drain(..) {
                old.despawn(&mut scene.physics);
            }
            for _ in 0..p_count {
                let id_len = read_u16(&data, &mut off)? as usize;
                if off + id_len + 20 > data.len() {
                    break;
                }
                let slug = String::from_utf8_lossy(&data[off..off + id_len]).into_owned();
                off += id_len;
                let x = read_f32(&data, &mut off)?;
                let y = read_f32(&data, &mut off)?;
                let z = read_f32(&data, &mut off)?;
                let yaw = read_f32(&data, &mut off)?;
                let scale = read_f32(&data, &mut off)?;
                if let Some(idx) = scene.find_pbr_model_index(&slug) {
                    scene.spawn_pbr_object(idx, Vec3::new(x, y, z), yaw, scale);
                }
            }
        }
        Ok(())
    }

    pub fn update_hover(&mut self, scene: &Scene, aspect: f32) {
        if !self.active {
            self.hover_hit = None;
            return;
        }
        let w = self.screen_size[0].max(1.0);
        let h = self.screen_size[1].max(1.0);
        let ndc_x = (self.cursor_pos[0] / w) * 2.0 - 1.0;
        let ndc_y = 1.0 - (self.cursor_pos[1] / h) * 2.0;
        let inv = self.view_proj_matrix(aspect).inverse();
        let near = inv * Vec4::new(ndc_x, ndc_y, 0.0, 1.0);
        let far = inv * Vec4::new(ndc_x, ndc_y, 1.0, 1.0);
        let near_p = near.truncate() / near.w.max(1e-5);
        let far_p = far.truncate() / far.w.max(1e-5);
        let dir = (far_p - near_p).normalize_or_zero();
        if dir.length_squared() < 0.1 {
            self.hover_hit = None;
            return;
        }
        let mut t = 1.0_f32;
        while t <= 240.0 {
            let p = near_p + dir * t;
            let th = scene.terrain.sample_height(p.x, p.z);
            if p.y <= th {
                let mut lo = (t - 1.0).max(0.0);
                let mut hi = t;
                for _ in 0..6 {
                    let mid = 0.5 * (lo + hi);
                    let mp = near_p + dir * mid;
                    if mp.y <= scene.terrain.sample_height(mp.x, mp.z) {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
                let hit = near_p + dir * hi;
                self.hover_hit = Some(Vec3::new(
                    hit.x,
                    scene.terrain.sample_height(hit.x, hit.z),
                    hit.z,
                ));
                return;
            }
            t += 1.0;
        }
        self.hover_hit = None;
    }

    pub fn apply_continuous_brush(&mut self, scene: &mut Scene, dt: f32) {
        if !self.active || !self.mouse_down || self.tool != EditorTool::Terrain {
            return;
        }
        let Some(hit) = self.hover_hit else {
            return;
        };
        let mode = if self.ctrl_held && self.brush_mode == BrushMode::Raise {
            BrushMode::Lower
        } else {
            self.brush_mode
        };
        let target_h = *self.flatten_height.get_or_insert(hit.y);
        let amount = self.brush_strength * (dt * 18.0).clamp(0.15, 1.5);
        if scene
            .terrain
            .apply_brush(hit.x, hit.z, self.brush_radius, amount, mode, target_h)
        {
            scene.terrain.rebuild_mesh_and_collider(&mut scene.physics);
            scene.resnap_world_heights();
            self.terrain_dirty = true;
        }
    }

    pub fn handle_left_click(&mut self, scene: &mut Scene) {
        if !self.active {
            return;
        }
        let Some(hit) = self.hover_hit else {
            return;
        };

        match self.tool {
            EditorTool::Terrain => {
                self.flatten_height = Some(hit.y);
            }
            EditorTool::Props => {
                if self.ctrl_held {
                    if let Some((idx, _)) = scene
                        .nature_objects
                        .iter()
                        .enumerate()
                        .filter(|(_, o)| {
                            Vec3::new(o.position.x - hit.x, 0.0, o.position.z - hit.z).length() <= 3.5
                        })
                        .min_by(|(_, a), (_, b)| {
                            a.position
                                .distance_squared(hit)
                                .partial_cmp(&b.position.distance_squared(hit))
                                .unwrap_or(std::cmp::Ordering::Equal)
                        })
                    {
                        let removed = scene.nature_objects.remove(idx);
                        if let Some(handle) = removed.collider_handle {
                            scene.physics.collider_set.remove(
                                handle,
                                &mut scene.physics.island_manager,
                                &mut scene.physics.rigid_body_set,
                                true,
                            );
                        }
                        self.set_status(&format!("Removido: {}", removed.kind.display_name()));
                    }
                } else {
                    let yaw = self.preview_yaw_deg.to_radians();
                    let mesh = if self.selected_prop.is_rock() {
                        StaticModelAsset::load_rel(self.selected_prop.asset_rel_path())
                    } else {
                        None
                    };
                    scene.nature_objects.push(NatureObject::spawn_with_mesh(
                        self.selected_prop,
                        hit,
                        yaw,
                        self.prop_scale,
                        mesh.as_ref(),
                        &mut scene.physics,
                    ));
                    self.set_status(&format!("Adicionado: {}", self.selected_prop.display_name()));
                }
            }
            EditorTool::Enemies => {
                if self.ctrl_held {
                    if let Some((idx, _)) = scene
                        .enemies
                        .iter()
                        .enumerate()
                        .filter(|(_, e)| {
                            Vec3::new(e.spawn_pos.x - hit.x, 0.0, e.spawn_pos.z - hit.z).length() <= 4.0
                        })
                        .min_by(|(_, a), (_, b)| {
                            a.spawn_pos
                                .distance_squared(hit)
                                .partial_cmp(&b.spawn_pos.distance_squared(hit))
                                .unwrap_or(std::cmp::Ordering::Equal)
                        })
                    {
                        scene.enemies.remove(idx);
                        self.set_status("Spawn de inimigo removido");
                    }
                } else {
                    let lvl = self.enemy_level.clamp(1, 30);
                    let seed = self.rng;
                    self.next_rand();
                    let (name, hp, dmg, spd, xp, coins, drop) = match self.selected_enemy {
                        EnemyArchetype::Blob => (
                            "Slime Editado",
                            40.0 + lvl as f32 * 10.0,
                            6.0 + lvl as f32 * 1.5,
                            3.2,
                            22.0 + lvl as f32 * 4.0,
                            5 + lvl * 2,
                            Some(ItemType::HealthPotion),
                        ),
                        EnemyArchetype::Flying => (
                            "Dragão Editado",
                            70.0 + lvl as f32 * 16.0,
                            11.0 + lvl as f32 * 2.2,
                            4.5,
                            40.0 + lvl as f32 * 8.0,
                            12 + lvl * 3,
                            Some(ItemType::IronSword),
                        ),
                        EnemyArchetype::Big => (
                            "Orc Editado",
                            110.0 + lvl as f32 * 22.0,
                            15.0 + lvl as f32 * 3.0,
                            3.6,
                            65.0 + lvl as f32 * 12.0,
                            20 + lvl * 5,
                            Some(ItemType::BattleAxe),
                        ),
                        EnemyArchetype::Spider => (
                            "Aranha Editada",
                            90.0 + lvl as f32 * 16.0,
                            13.0 + lvl as f32 * 2.4,
                            4.4,
                            55.0 + lvl as f32 * 10.0,
                            15 + lvl * 4,
                            Some(ItemType::HealthPotion),
                        ),
                        EnemyArchetype::BlackDragon => (
                            "Dragão Negro Editado",
                            200.0 + lvl as f32 * 28.0,
                            22.0 + lvl as f32 * 3.5,
                            5.0,
                            140.0 + lvl as f32 * 18.0,
                            40 + lvl * 8,
                            Some(ItemType::RangerArmor),
                        ),
                    };
                    let mut enemy = EnemyObject::spawn(
                        EnemyConfig {
                            archetype: self.selected_enemy,
                            name,
                            level: lvl,
                            max_hp: hp,
                            damage: dmg,
                            move_speed: spd,
                            aggro_chance: 0.65,
                            detect_radius: 13.0,
                            attack_range: if self.selected_enemy == EnemyArchetype::Big {
                                2.4
                            } else {
                                2.0
                            },
                            patrol_radius: 6.5,
                            xp_reward: xp,
                            coin_reward: coins,
                            drop_item: drop,
                            spawn_pos: hit,
                        },
                        seed,
                    );
                    enemy.facing_yaw = self.preview_yaw_deg.to_radians();
                    scene.enemies.push(enemy);
                    self.set_status(&format!("Spawn adicionado: {} [Nv.{}]", name, lvl));
                }
            }
            EditorTool::Items => {
                if self.ctrl_held {
                    if let Some((idx, _)) = scene
                        .world_items
                        .iter()
                        .enumerate()
                        .filter(|(_, it)| {
                            Vec3::new(it.position.x - hit.x, 0.0, it.position.z - hit.z).length() <= 3.0
                        })
                        .min_by(|(_, a), (_, b)| {
                            a.position
                                .distance_squared(hit)
                                .partial_cmp(&b.position.distance_squared(hit))
                                .unwrap_or(std::cmp::Ordering::Equal)
                        })
                    {
                        scene.world_items.remove(idx);
                        self.set_status("Item removido");
                    }
                } else {
                    let mut it = ItemObject::new(self.selected_item, hit);
                    it.rotation_y = self.preview_yaw_deg.to_radians();
                    scene.world_items.push(it);
                    self.set_status(&format!("Item adicionado: {}", self.selected_item.name()));
                }
            }
            EditorTool::Npcs => {
                if self.ctrl_held {
                    if let Some((idx, _)) = scene
                        .npcs
                        .iter()
                        .enumerate()
                        .filter(|(_, n)| {
                            Vec3::new(n.pos.x - hit.x, 0.0, n.pos.z - hit.z).length() <= 3.0
                        })
                        .min_by(|(_, a), (_, b)| {
                            a.pos
                                .distance_squared(hit)
                                .partial_cmp(&b.pos.distance_squared(hit))
                                .unwrap_or(std::cmp::Ordering::Equal)
                        })
                    {
                        let mut removed = scene.npcs.remove(idx);
                        removed.despawn(&mut scene.physics);
                        self.set_status("NPC removido");
                    }
                } else {
                    let yaw = self.preview_yaw_deg.to_radians();
                    scene.npcs.push(NPCObject::spawn(
                        self.selected_npc,
                        hit,
                        yaw,
                        &mut scene.physics,
                    ));
                    self.set_status(&format!("NPC adicionado: {}", self.selected_npc.default_name()));
                }
            }
        }
    }

    fn styled_btn(
        ui: &mut egui::Ui,
        ui_assets: &UiAssets,
        size: [f32; 2],
        label: &str,
        active: bool,
    ) -> bool {
        let (rect, response) = ui.allocate_exact_size(Vec2::from(size), Sense::click());
        let tint = if active {
            Color32::from_rgb(78, 142, 224)
        } else if response.is_pointer_button_down_on() {
            Color32::from_rgb(70, 130, 210)
        } else if response.hovered() {
            Color32::from_rgb(90, 118, 160)
        } else {
            Color32::from_rgb(50, 60, 82)
        };
        ui_assets.paint_nine_slice(ui, ui_assets.button_panel.as_ref(), rect, 10.0, 0.30, tint);
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(13.0),
            if active {
                Color32::WHITE
            } else {
                uistyle::TEXT_PRIMARY
            },
        );
        response.clicked()
    }

    fn styled_slider(
        ui: &mut egui::Ui,
        ui_assets: &UiAssets,
        label: &str,
        value: &mut f32,
        min: f32,
        max: f32,
    ) {
        ui.label(RichText::new(label).size(12.5).color(uistyle::TEXT_PRIMARY));
        let track_size = Vec2::new(290.0, 22.0);
        let (rect, response) = ui.allocate_exact_size(track_size, Sense::click_and_drag());
        if response.dragged() || response.clicked() {
            if let Some(pointer_pos) = response.interact_pointer_pos() {
                let pad = 8.0;
                let usable_w = (rect.width() - pad * 2.0).max(1.0);
                let t = ((pointer_pos.x - (rect.left() + pad)) / usable_w).clamp(0.0, 1.0);
                *value = min + t * (max - min);
            }
        }
        let track_tint = if response.hovered() || response.dragged() {
            Color32::from_rgb(65, 82, 112)
        } else {
            Color32::from_rgb(45, 54, 74)
        };
        ui_assets.paint_nine_slice(ui, ui_assets.button_panel.as_ref(), rect, 9.0, 0.30, track_tint);
        let frac = ((*value - min) / (max - min).max(1e-5)).clamp(0.0, 1.0);
        let inner = rect.shrink2(Vec2::new(7.0, 6.0));
        let fill_w = (inner.width() * frac).max(0.0);
        if fill_w > 1.0 {
            ui.painter().rect_filled(
                Rect::from_min_size(inner.min, Vec2::new(fill_w, inner.height())),
                3.0,
                Color32::from_rgb(84, 152, 236),
            );
        }
        let knob_x = inner.left() + inner.width() * frac;
        let knob_rect = Rect::from_center_size(Pos2::new(knob_x, rect.center().y), Vec2::new(14.0, 19.0));
        ui_assets.paint_nine_slice(
            ui,
            ui_assets.button_panel.as_ref(),
            knob_rect,
            5.0,
            0.30,
            Color32::from_rgb(95, 160, 240),
        );
        ui.add_space(3.0);
    }

    fn distribute_trees_across_map(&mut self, scene: &mut Scene, count: usize) {
        let tree_kinds = [
            NatureKind::CommonTree1,
            NatureKind::CommonTree2,
            NatureKind::CommonTree3,
            NatureKind::Pine1,
            NatureKind::Pine2,
            NatureKind::TwistedTree1,
        ];
        let mut placed = 0;
        let mut attempts = 0;
        while placed < count && attempts < count * 6 {
            attempts += 1;
            let x = (self.next_rand() * 2.0 - 1.0) * (scene.terrain.half_extent - 4.0);
            let z = (self.next_rand() * 2.0 - 1.0) * (scene.terrain.half_extent - 4.0);
            if (x * x + z * z).sqrt() < 8.0 {
                continue;
            }
            let y = scene.terrain.sample_height(x, z);
            let k = tree_kinds[(self.next_rand() * tree_kinds.len() as f32) as usize % tree_kinds.len()];
            let yaw = self.next_rand() * std::f32::consts::TAU;
            let scale = 0.85 + self.next_rand() * 0.45;
            scene.nature_objects.push(NatureObject::spawn(
                k,
                Vec3::new(x, y, z),
                yaw,
                scale,
                &mut scene.physics,
            ));
            placed += 1;
        }
    }

    fn distribute_mobs_across_map(&mut self, scene: &mut Scene, count: usize) {
        let mut placed = 0;
        let mut attempts = 0;
        while placed < count && attempts < count * 6 {
            attempts += 1;
            let x = (self.next_rand() * 2.0 - 1.0) * (scene.terrain.half_extent - 6.0);
            let z = (self.next_rand() * 2.0 - 1.0) * (scene.terrain.half_extent - 6.0);
            if (x * x + z * z).sqrt() < 10.0 {
                continue;
            }
            let y = scene.terrain.sample_height(x, z);
            let roll = self.next_rand();
            let arch = if roll < 0.40 {
                EnemyArchetype::Blob
            } else if roll < 0.65 {
                EnemyArchetype::Flying
            } else if roll < 0.85 {
                EnemyArchetype::Big
            } else {
                EnemyArchetype::Spider
            };
            let lvl = (self.enemy_level + (placed as u32 % 3)).clamp(1, 30);
            let (name, hp, dmg, spd, xp, coins, drop) = match arch {
                EnemyArchetype::Blob => (
                    "Slime Selvagem",
                    40.0 + lvl as f32 * 10.0,
                    6.0 + lvl as f32 * 1.5,
                    3.2,
                    22.0 + lvl as f32 * 4.0,
                    5 + lvl * 2,
                    Some(ItemType::HealthPotion),
                ),
                EnemyArchetype::Flying => (
                    "Dragão Errante",
                    70.0 + lvl as f32 * 16.0,
                    11.0 + lvl as f32 * 2.2,
                    4.5,
                    40.0 + lvl as f32 * 8.0,
                    12 + lvl * 3,
                    Some(ItemType::IronSword),
                ),
                EnemyArchetype::Big => (
                    "Orc Saqueador",
                    110.0 + lvl as f32 * 22.0,
                    15.0 + lvl as f32 * 3.0,
                    3.6,
                    65.0 + lvl as f32 * 12.0,
                    20 + lvl * 5,
                    Some(ItemType::BattleAxe),
                ),
                EnemyArchetype::Spider => (
                    "Aranha Errante",
                    90.0 + lvl as f32 * 14.0,
                    12.0 + lvl as f32 * 2.2,
                    4.4,
                    50.0 + lvl as f32 * 9.0,
                    14 + lvl * 3,
                    Some(ItemType::HealthPotion),
                ),
                EnemyArchetype::BlackDragon => (
                    "Dragão Negro",
                    200.0 + lvl as f32 * 25.0,
                    22.0 + lvl as f32 * 3.2,
                    5.0,
                    140.0 + lvl as f32 * 15.0,
                    40 + lvl * 6,
                    Some(ItemType::RangerArmor),
                ),
            };
            let seed = self.rng;
            self.next_rand();
            scene.enemies.push(EnemyObject::spawn(
                EnemyConfig {
                    archetype: arch,
                    name,
                    level: lvl,
                    max_hp: hp,
                    damage: dmg,
                    move_speed: spd,
                    aggro_chance: 0.55,
                    detect_radius: 13.0,
                    attack_range: if arch == EnemyArchetype::Big { 2.4 } else { 2.0 },
                    patrol_radius: 6.5,
                    xp_reward: xp,
                    coin_reward: coins,
                    drop_item: drop,
                    spawn_pos: Vec3::new(x, y, z),
                },
                seed,
            ));
            placed += 1;
        }
    }

    fn draw_brush_ring(&self, ctx: &egui::Context, scene: &Scene) {
        if !self.active || self.tool != EditorTool::Terrain {
            return;
        }
        let Some(hit) = self.hover_hit else {
            return;
        };
        let screen_rect = ctx.screen_rect();
        let w = screen_rect.width().max(1.0);
        let h = screen_rect.height().max(1.0);
        let aspect = w / h;
        let vp = self.view_proj_matrix(aspect);

        let project = |world: Vec3| -> Option<Pos2> {
            let clip = vp * Vec4::new(world.x, world.y, world.z, 1.0);
            if clip.w <= 0.05 {
                return None;
            }
            let ndc = clip.truncate() / clip.w;
            if ndc.z < 0.0 || ndc.z > 1.0 {
                return None;
            }
            let sx = (ndc.x * 0.5 + 0.5) * w;
            let sy = (1.0 - (ndc.y * 0.5 + 0.5)) * h;
            Some(Pos2::new(sx, sy))
        };

        let is_lower = self.brush_mode == BrushMode::Lower
            || (self.ctrl_held && self.brush_mode == BrushMode::Raise);
        let ring_color = if is_lower {
            Color32::from_rgba_unmultiplied(245, 95, 85, 230)
        } else {
            Color32::from_rgba_unmultiplied(80, 215, 255, 230)
        };
        let inner_color = if is_lower {
            Color32::from_rgba_unmultiplied(245, 95, 85, 90)
        } else {
            Color32::from_rgba_unmultiplied(80, 215, 255, 90)
        };

        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Background,
            egui::Id::new("editor_brush_ring"),
        ));

        let segments = 48usize;
        let mut pts: Vec<Option<Pos2>> = Vec::with_capacity(segments);
        for i in 0..segments {
            let ang = (i as f32 / segments as f32) * std::f32::consts::TAU;
            let wx = hit.x + ang.cos() * self.brush_radius;
            let wz = hit.z + ang.sin() * self.brush_radius;
            let wy = scene.terrain.sample_height(wx, wz) + 0.12;
            pts.push(project(Vec3::new(wx, wy, wz)));
        }

        for i in 0..segments {
            let next = (i + 1) % segments;
            if let (Some(p0), Some(p1)) = (pts[i], pts[next]) {
                painter.line_segment([p0, p1], egui::Stroke::new(2.5_f32, ring_color));
            }
        }

        // Anel interno sutil (50% do raio) + ponto central
        let mut inner_pts: Vec<Option<Pos2>> = Vec::with_capacity(segments);
        for i in 0..segments {
            let ang = (i as f32 / segments as f32) * std::f32::consts::TAU;
            let wx = hit.x + ang.cos() * (self.brush_radius * 0.5);
            let wz = hit.z + ang.sin() * (self.brush_radius * 0.5);
            let wy = scene.terrain.sample_height(wx, wz) + 0.12;
            inner_pts.push(project(Vec3::new(wx, wy, wz)));
        }
        for i in 0..segments {
            let next = (i + 1) % segments;
            if let (Some(p0), Some(p1)) = (inner_pts[i], inner_pts[next]) {
                painter.line_segment([p0, p1], egui::Stroke::new(1.2_f32, inner_color));
            }
        }

        if let Some(center_p) = project(hit + Vec3::new(0.0, 0.15, 0.0)) {
            painter.circle_filled(center_p, 4.0, ring_color);
        }
    }

    pub fn draw_ui(
        &mut self,
        ctx: &egui::Context,
        scene: &mut Scene,
        ui_assets: &UiAssets,
        asset_browser_open: &mut bool,
    ) {
        if !self.active {
            return;
        }
        self.draw_brush_ring(ctx, scene);

        egui::Window::new("level_editor_panel")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .frame(egui::Frame::NONE)
            .anchor(Align2::LEFT_TOP, [14.0, 14.0])
            .fixed_size([336.0, 648.0])
            .show(ctx, |ui| {
                ui_assets.paint_panel(ui, ui.max_rect(), Color32::from_rgb(36, 44, 60));

                egui::Frame::NONE
                    .inner_margin(egui::Margin::symmetric(20, 16))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("LEVEL EDITOR (F1)")
                                    .size(18.0)
                                    .strong()
                                    .color(uistyle::ACCENT),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if Self::styled_btn(
                                    ui,
                                    ui_assets,
                                    [96.0, 24.0],
                                    "Assets (F8)",
                                    *asset_browser_open,
                                ) {
                                    *asset_browser_open = !*asset_browser_open;
                                }
                            });
                        });
                        ui.label(
                            RichText::new("RMB+WASD: Voar | Ctrl: Remover/Baixar")
                                .size(11.5)
                                .color(uistyle::TEXT_MUTED),
                        );
                        ui.add_space(6.0);

                        ui.horizontal(|ui| {
                            if Self::styled_btn(ui, ui_assets, [96.0, 26.0], "Salvar Level", false) {
                                let path = Self::level_file_path();
                                match Self::save_level(scene, &path) {
                                    Ok(()) => self.set_status("Salvo em EVLVL1!"),
                                    Err(e) => self.set_status(&format!("Erro: {}", e)),
                                }
                            }
                            if Self::styled_btn(ui, ui_assets, [96.0, 26.0], "Recarregar", false) {
                                let path = Self::level_file_path();
                                match Self::load_level(scene, &path) {
                                    Ok(()) => {
                                        scene.resnap_world_heights();
                                        self.terrain_dirty = true;
                                        self.set_status("Level recarregado!");
                                    }
                                    Err(e) => self.set_status(&format!("Sem save: {}", e)),
                                }
                            }
                            if Self::styled_btn(ui, ui_assets, [88.0, 26.0], "Sair (F1)", false) {
                                let p_pos = scene.player.position(&scene.physics);
                                self.toggle(scene, p_pos);
                            }
                        });

                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let tabs = [
                                (EditorTool::Terrain, "Terr"),
                                (EditorTool::Props, "Props"),
                                (EditorTool::Enemies, "Mobs"),
                                (EditorTool::Items, "Itens"),
                                (EditorTool::Npcs, "NPCs"),
                            ];
                            for (t, label) in tabs {
                                if Self::styled_btn(ui, ui_assets, [55.0, 28.0], label, self.tool == t) {
                                    self.tool = t;
                                }
                            }
                        });

                        ui.add_space(6.0);
                        ui_assets.draw_divider(ui, 292.0);
                        ui.add_space(4.0);

                        if self.tool != EditorTool::Terrain {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 3.0;
                                ui.label(
                                    RichText::new(format!("Girar (R/Scroll): {:.0}°", self.preview_yaw_deg))
                                        .size(11.0)
                                        .color(uistyle::TEXT_MUTED),
                                );
                                for (lbl, d) in [("-90°", -90.0), ("-15°", -15.0), ("+15°", 15.0), ("+90°", 90.0)] {
                                    if Self::styled_btn(ui, ui_assets, [38.0, 20.0], lbl, false) {
                                        self.rotate_preview(d);
                                    }
                                }
                            });
                            ui.add_space(4.0);
                        }

                        match self.tool {
                            EditorTool::Terrain => {
                                ui.label(RichText::new("BRUSH (Ctrl = Rebaixar)").size(13.0).strong().color(uistyle::ACCENT));
                                ui.horizontal(|ui| {
                                    let modes = [
                                        ("Elevar", BrushMode::Raise),
                                        ("Baixar", BrushMode::Lower),
                                        ("Suave", BrushMode::Smooth),
                                        ("Plano", BrushMode::Flatten),
                                    ];
                                    for (label, m) in modes {
                                        if Self::styled_btn(ui, ui_assets, [68.0, 24.0], label, self.brush_mode == m) {
                                            self.brush_mode = m;
                                        }
                                    }
                                });
                                ui.add_space(4.0);
                                Self::styled_slider(
                                    ui,
                                    ui_assets,
                                    &format!("Raio: {:.1}m", self.brush_radius),
                                    &mut self.brush_radius,
                                    2.0,
                                    32.0,
                                );
                                Self::styled_slider(
                                    ui,
                                    ui_assets,
                                    &format!("Força: {:.2}", self.brush_strength),
                                    &mut self.brush_strength,
                                    0.05,
                                    1.50,
                                );

                                ui.add_space(4.0);
                                ui_assets.draw_divider(ui, 292.0);
                                ui.label(RichText::new("GERAÇÃO PROCEDURAL").size(13.0).strong().color(uistyle::ACCENT));

                                Self::styled_slider(
                                    ui,
                                    ui_assets,
                                    &format!("Seed: {:.0}", self.proc_seed),
                                    &mut self.proc_seed,
                                    1.0,
                                    999.0,
                                );
                                Self::styled_slider(
                                    ui,
                                    ui_assets,
                                    &format!("Amplitude: {:.1}m", self.proc_amplitude),
                                    &mut self.proc_amplitude,
                                    1.0,
                                    16.0,
                                );
                                Self::styled_slider(
                                    ui,
                                    ui_assets,
                                    &format!("Frequência: {:.3}", self.proc_frequency),
                                    &mut self.proc_frequency,
                                    0.010,
                                    0.080,
                                );
                                Self::styled_slider(
                                    ui,
                                    ui_assets,
                                    &format!("Oitavas: {:.0}", self.proc_octaves),
                                    &mut self.proc_octaves,
                                    1.0,
                                    7.0,
                                );
                                Self::styled_slider(
                                    ui,
                                    ui_assets,
                                    &format!("Erosão (Passos): {:.0}", self.proc_erosion_passes),
                                    &mut self.proc_erosion_passes,
                                    0.0,
                                    40.0,
                                );

                                ui.add_space(4.0);
                                if Self::styled_btn(ui, ui_assets, [292.0, 32.0], "GERAR TERRENO", false) {
                                    scene.terrain.generate_procedural(
                                        self.proc_seed as u32,
                                        self.proc_amplitude,
                                        self.proc_frequency,
                                        self.proc_octaves.round() as u32,
                                        self.proc_erosion_passes.round() as usize,
                                    );
                                    scene.terrain.rebuild_mesh_and_collider(&mut scene.physics);
                                    scene.resnap_world_heights();
                                    self.terrain_dirty = true;
                                    self.set_status("Terreno gerado + erodido!");
                                }
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    if Self::styled_btn(ui, ui_assets, [142.0, 26.0], "Aplicar Erosão", false) {
                                        scene.terrain.apply_erosion(self.proc_erosion_passes.round().max(4.0) as usize);
                                        scene.terrain.rebuild_mesh_and_collider(&mut scene.physics);
                                        scene.resnap_world_heights();
                                        self.terrain_dirty = true;
                                        self.set_status("Erosão aplicada!");
                                    }
                                    if Self::styled_btn(ui, ui_assets, [142.0, 26.0], "Reset Plano", false) {
                                        scene.terrain.reset_flat();
                                        scene.terrain.rebuild_mesh_and_collider(&mut scene.physics);
                                        scene.resnap_world_heights();
                                        self.terrain_dirty = true;
                                        self.set_status("Terreno plano!");
                                    }
                                });
                            }
                            EditorTool::Props => {
                                Self::styled_slider(
                                    ui,
                                    ui_assets,
                                    &format!("Escala: {:.2}x", self.prop_scale),
                                    &mut self.prop_scale,
                                    0.5,
                                    2.4,
                                );
                                egui::ScrollArea::vertical().max_height(330.0).show(ui, |ui| {
                                    for &kind in &NatureKind::ALL {
                                        let tag = if kind.collider_shape().is_some() { " [COL]" } else { "" };
                                        let label = format!("{}{}", kind.display_name(), tag);
                                        let [r, g, b] = kind.preview_color();
                                        ui.horizontal(|ui| {
                                            let (swatch, _) = ui.allocate_exact_size(Vec2::new(16.0, 16.0), Sense::hover());
                                            ui.painter().rect_filled(swatch, 3.0, Color32::from_rgb(r, g, b));
                                            if Self::styled_btn(
                                                ui,
                                                ui_assets,
                                                [254.0, 24.0],
                                                &label,
                                                self.selected_prop == kind,
                                            ) {
                                                self.selected_prop = kind;
                                            }
                                        });
                                    }
                                });

                                ui.add_space(4.0);
                                ui_assets.draw_divider(ui, 292.0);
                                Self::styled_slider(
                                    ui,
                                    ui_assets,
                                    &format!("Qtd Árvores: {:.0}", self.tree_distribute_count),
                                    &mut self.tree_distribute_count,
                                    10.0,
                                    200.0,
                                );
                                ui.horizontal(|ui| {
                                    if Self::styled_btn(ui, ui_assets, [182.0, 26.0], "Distribuir Árvores", false) {
                                        let count = self.tree_distribute_count.round() as usize;
                                        self.distribute_trees_across_map(scene, count);
                                        self.set_status(&format!("{} árvores distribuídas!", count));
                                    }
                                    if Self::styled_btn(ui, ui_assets, [102.0, 26.0], "Limpar", false) {
                                        for obj in &scene.nature_objects {
                                            if obj.kind.is_tree() {
                                                if let Some(h) = obj.collider_handle {
                                                    scene.physics.collider_set.remove(
                                                        h,
                                                        &mut scene.physics.island_manager,
                                                        &mut scene.physics.rigid_body_set,
                                                        true,
                                                    );
                                                }
                                            }
                                        }
                                        scene.nature_objects.retain(|o| !o.kind.is_tree());
                                        self.set_status("Árvores removidas!");
                                    }
                                });
                            }
                            EditorTool::Enemies => {
                                let mut lvl_f = self.enemy_level as f32;
                                Self::styled_slider(
                                    ui,
                                    ui_assets,
                                    &format!("Nível Spawn: {:.0}", lvl_f),
                                    &mut lvl_f,
                                    1.0,
                                    20.0,
                                );
                                self.enemy_level = lvl_f.round() as u32;

                                let cats = [
                                    (EnemyArchetype::Blob, "Slime Rosa (Blob)", [205, 88, 148]),
                                    (EnemyArchetype::Flying, "Dragão Jovem (Flying)", [195, 118, 52]),
                                    (EnemyArchetype::Big, "Orc Guerreiro (Big)", [102, 165, 78]),
                                    (EnemyArchetype::Spider, "Aranha Gigante (Spider)", [78, 62, 54]),
                                    (EnemyArchetype::BlackDragon, "Dragão Negro", [44, 42, 52]),
                                ];
                                for (cat, label, [r, g, b]) in cats {
                                    ui.horizontal(|ui| {
                                        let (swatch, _) = ui.allocate_exact_size(Vec2::new(16.0, 16.0), Sense::hover());
                                        ui.painter().rect_filled(swatch, 3.0, Color32::from_rgb(r, g, b));
                                        if Self::styled_btn(
                                            ui,
                                            ui_assets,
                                            [266.0, 28.0],
                                            label,
                                            self.selected_enemy == cat,
                                        ) {
                                            self.selected_enemy = cat;
                                        }
                                    });
                                }

                                ui.add_space(6.0);
                                ui_assets.draw_divider(ui, 292.0);
                                Self::styled_slider(
                                    ui,
                                    ui_assets,
                                    &format!("Qtd Mobs: {:.0}", self.mob_distribute_count),
                                    &mut self.mob_distribute_count,
                                    5.0,
                                    80.0,
                                );
                                ui.horizontal(|ui| {
                                    if Self::styled_btn(ui, ui_assets, [182.0, 26.0], "Distribuir Mobs", false) {
                                        let count = self.mob_distribute_count.round() as usize;
                                        self.distribute_mobs_across_map(scene, count);
                                        self.set_status(&format!("{} mobs distribuídos!", count));
                                    }
                                    if Self::styled_btn(ui, ui_assets, [102.0, 26.0], "Limpar", false) {
                                        scene.enemies.clear();
                                        self.set_status("Mobs removidos!");
                                    }
                                });
                            }
                            EditorTool::Items => {
                                let items = [
                                    (ItemType::HealthPotion, [215, 68, 76]),
                                    (ItemType::IronSword, [178, 192, 214]),
                                    (ItemType::StingSword, [155, 212, 255]),
                                    (ItemType::BattleAxe, [165, 128, 86]),
                                    (ItemType::RangerArmor, [68, 152, 86]),
                                    (ItemType::PeasantArmor, [148, 112, 74]),
                                ];
                                for (it, [r, g, b]) in items {
                                    ui.horizontal(|ui| {
                                        let (swatch, _) = ui.allocate_exact_size(Vec2::new(16.0, 16.0), Sense::hover());
                                        ui.painter().rect_filled(swatch, 3.0, Color32::from_rgb(r, g, b));
                                        if Self::styled_btn(
                                            ui,
                                            ui_assets,
                                            [266.0, 28.0],
                                            it.name(),
                                            self.selected_item == it,
                                        ) {
                                            self.selected_item = it;
                                        }
                                    });
                                }
                            }
                            EditorTool::Npcs => {
                                ui.label(RichText::new("Clique = Colocar | Ctrl+Clique = Remover").size(11.5).color(uistyle::TEXT_MUTED));
                                ui.add_space(4.0);
                                for kind in NpcKind::ALL {
                                    let [r, g, b] = kind.preview_color();
                                    ui.horizontal(|ui| {
                                        let (swatch, _) = ui.allocate_exact_size(Vec2::new(16.0, 16.0), Sense::hover());
                                        ui.painter().rect_filled(swatch, 3.0, Color32::from_rgb(r, g, b));
                                        if Self::styled_btn(
                                            ui,
                                            ui_assets,
                                            [266.0, 28.0],
                                            kind.default_name(),
                                            self.selected_npc == kind,
                                        ) {
                                            self.selected_npc = kind;
                                        }
                                    });
                                }
                            }
                        }

                        if self.status_timer > 0.0 && !self.status_msg.is_empty() {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(&self.status_msg)
                                    .size(12.0)
                                    .color(Color32::from_rgb(130, 225, 155)),
                            );
                        }
                    });
            });
    }
}
