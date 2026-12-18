#![allow(dead_code)]

use std::collections::HashMap;

use egui::{Align2, Color32, ColorImage, Pos2, Rect, RichText, Sense, TextureHandle, TextureOptions, Vec2};
use glam::{Mat3, Mat4, Vec2 as GlamVec2, Vec3, Vec4};

use crate::audio_system::{AudioCue, AudioSystem};
use crate::character_asset::CharacterAsset;
use crate::game_objects::enemy_object::{EnemyArchetype, EnemyConfig, EnemyObject};
use crate::game_objects::item_object::ItemObject;
use crate::game_objects::nature_object::{NatureKind, NatureObject};
use crate::game_objects::npc_object::{NPCObject, NpcKind};
use crate::item::ItemType;
use crate::level_editor::{EditorTool, LevelEditor};
use crate::pbr_model_asset::{PbrModelAsset, PbrTextureSet};
use crate::scene::{EditorPreview, EditorPreviewKind, Scene};
use crate::static_model_asset::StaticModelAsset;
use crate::textured_model_asset::{TexturedModelAsset, VillageTextureArray};
use crate::user_interface::{UiAssets, uistyle};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetCategory {
    All,
    Pbr,
    Nature,
    Village,
    Enemies,
    Items,
    Npcs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AssetEntry {
    Pbr(usize),
    Nature(NatureKind),
    Village(usize),
    Enemy(EnemyArchetype),
    Item(ItemType),
    Npc(NpcKind),
}

impl AssetEntry {
    pub fn display_name<'a>(self, scene: &'a Scene) -> &'a str {
        match self {
            Self::Pbr(idx) => scene
                .pbr_catalog
                .get(idx)
                .map(|m| m.display_name.as_str())
                .unwrap_or("Asset PBR"),
            Self::Nature(k) => k.display_name(),
            Self::Village(idx) => scene
                .village_catalog
                .get(idx)
                .map(|m| m.display_name.as_str())
                .unwrap_or("Peça Vila"),
            Self::Enemy(EnemyArchetype::Blob) => "Slime Rosa",
            Self::Enemy(EnemyArchetype::Flying) => "Dragão Jovem",
            Self::Enemy(EnemyArchetype::Big) => "Orc Guerreiro",
            Self::Enemy(EnemyArchetype::Spider) => "Aranha Gigante",
            Self::Enemy(EnemyArchetype::BlackDragon) => "Dragão Negro",
            Self::Item(it) => it.name(),
            Self::Npc(n) => n.default_name(),
        }
    }

    pub fn category_tag<'a>(self, scene: &'a Scene) -> &'a str {
        match self {
            Self::Pbr(_) => "PBR",
            Self::Nature(k) => {
                if k.collider_shape().is_some() {
                    "PROP [COL]"
                } else {
                    "PROP"
                }
            }
            Self::Village(idx) => scene
                .village_catalog
                .get(idx)
                .map(|m| m.subcat.as_str())
                .unwrap_or("VILA"),
            Self::Enemy(_) => "INIMIGO",
            Self::Item(_) => "ITEM",
            Self::Npc(_) => "NPC",
        }
    }

    pub fn accent_color(self) -> Color32 {
        match self {
            Self::Pbr(_) => Color32::from_rgb(120, 224, 240),
            Self::Nature(k) => {
                let [r, g, b] = k.preview_color();
                Color32::from_rgb(r, g, b)
            }
            Self::Village(_) => Color32::from_rgb(218, 178, 112),
            Self::Enemy(EnemyArchetype::Blob) => Color32::from_rgb(205, 88, 148),
            Self::Enemy(EnemyArchetype::Flying) => Color32::from_rgb(195, 118, 52),
            Self::Enemy(EnemyArchetype::Big) => Color32::from_rgb(102, 165, 78),
            Self::Enemy(EnemyArchetype::Spider) => Color32::from_rgb(92, 74, 64),
            Self::Enemy(EnemyArchetype::BlackDragon) => Color32::from_rgb(64, 60, 74),
            Self::Item(it) => {
                let [r, g, b] = it.color_rgb();
                Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
            }
            Self::Npc(n) => {
                let [r, g, b] = n.preview_color();
                Color32::from_rgb(r, g, b)
            }
        }
    }

    pub fn matches_category(self, cat: AssetCategory) -> bool {
        match cat {
            AssetCategory::All => true,
            AssetCategory::Pbr => matches!(self, Self::Pbr(_)),
            AssetCategory::Nature => matches!(self, Self::Nature(_)),
            AssetCategory::Village => matches!(self, Self::Village(_)),
            AssetCategory::Enemies => matches!(self, Self::Enemy(_)),
            AssetCategory::Items => matches!(self, Self::Item(_)),
            AssetCategory::Npcs => matches!(self, Self::Npc(_)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PreviewTexKind {
    None,
    Nature,
    Village,
    Char,
    Pbr(usize),
}

struct MeshPreviewData {
    verts: Vec<ThumbVertex>,
    indices: Vec<u32>,
    tex_kind: PreviewTexKind,
    center: Vec3,
    inv_scale: f32,
}

struct AssetInspector {
    open: bool,
    entry: AssetEntry,
    yaw: f32,
    pitch: f32,
    target_zoom: f32,
    smooth_zoom: f32,
    auto_spin: bool,
    dirty: bool,
    mesh: Option<MeshPreviewData>,
    texture: Option<TextureHandle>,
}

impl Default for AssetInspector {
    fn default() -> Self {
        Self {
            open: false,
            entry: AssetEntry::Nature(NatureKind::CommonTree1),
            yaw: 0.58,
            pitch: -0.34,
            target_zoom: 1.0,
            smooth_zoom: 1.0,
            auto_spin: false,
            dirty: false,
            mesh: None,
            texture: None,
        }
    }
}

pub struct AssetBrowser {
    pub open: bool,
    pub category: AssetCategory,
    pub village_subcat: String,
    pub search: String,
    pub selected: AssetEntry,
    pub spawn_scale: f32,
    pub building_yaw_deg: f32,
    pub enemy_level: u32,
    pub left_mouse_held: bool,
    pub ctrl_held: bool,
    pub cursor_pos: [f32; 2],
    pub screen_size: [f32; 2],
    pub hover_hit: Option<Vec3>,
    pub status_msg: String,
    pub status_timer: f32,
    thumbnails: HashMap<AssetEntry, TextureHandle>,
    inspector: AssetInspector,
    rng: u32,
}

impl Default for AssetBrowser {
    fn default() -> Self {
        Self {
            open: false,
            category: AssetCategory::All,
            village_subcat: "Tudo".to_string(),
            search: String::new(),
            selected: AssetEntry::Nature(NatureKind::CommonTree1),
            spawn_scale: 1.0,
            building_yaw_deg: 0.0,
            enemy_level: 1,
            left_mouse_held: false,
            ctrl_held: false,
            cursor_pos: [640.0, 360.0],
            screen_size: [1280.0, 720.0],
            hover_hit: None,
            status_msg: String::new(),
            status_timer: 0.0,
            thumbnails: HashMap::new(),
            inspector: AssetInspector::default(),
            rng: 24681357,
        }
    }
}

impl AssetBrowser {
    pub fn toggle(&mut self) {
        self.open = !self.open;
        if !self.open {
            self.left_mouse_held = false;
            self.hover_hit = None;
            self.inspector.open = false;
        }
    }

    pub fn rotate_building(&mut self, delta_deg: f32) {
        self.building_yaw_deg = (self.building_yaw_deg + delta_deg).rem_euclid(360.0);
        self.set_status(&format!("Rotação Vila: {:.0}°", self.building_yaw_deg));
    }

    pub fn current_preview(&self) -> Option<EditorPreview> {
        if !self.open || self.ctrl_held {
            return None;
        }
        let pos = self.hover_hit?;
        let kind = match self.selected {
            AssetEntry::Pbr(idx) => EditorPreviewKind::Pbr(idx),
            AssetEntry::Nature(k) => EditorPreviewKind::Nature(k),
            AssetEntry::Village(idx) => EditorPreviewKind::Village(idx),
            AssetEntry::Item(it) => EditorPreviewKind::Item(it),
            AssetEntry::Enemy(arch) => EditorPreviewKind::Enemy(arch),
            AssetEntry::Npc(n) => EditorPreviewKind::Npc(n),
        };
        Some(EditorPreview {
            kind,
            position: pos,
            yaw_rad: self.building_yaw_deg.to_radians(),
            scale: self.spawn_scale,
        })
    }

    pub fn update(&mut self, dt: f32) {
        if self.status_timer > 0.0 {
            self.status_timer = (self.status_timer - dt).max(0.0);
        }
        if self.inspector.open {
            if self.inspector.auto_spin {
                self.inspector.yaw = (self.inspector.yaw + dt * 0.65).rem_euclid(std::f32::consts::TAU);
                self.inspector.dirty = true;
            }
            let diff = self.inspector.target_zoom - self.inspector.smooth_zoom;
            if diff.abs() > 0.0005 {
                let t = (dt * 7.5).min(1.0);
                self.inspector.smooth_zoom += diff * t;
                self.inspector.dirty = true;
            } else if self.inspector.smooth_zoom != self.inspector.target_zoom {
                self.inspector.smooth_zoom = self.inspector.target_zoom;
                self.inspector.dirty = true;
            }
        }
    }

    fn open_inspector(&mut self, entry: AssetEntry, scene: &Scene) {
        self.inspector.entry = entry;
        self.inspector.open = true;
        self.inspector.yaw = 0.58;
        self.inspector.pitch = -0.34;
        self.inspector.target_zoom = 1.0;
        self.inspector.smooth_zoom = 1.0;
        self.inspector.auto_spin = false;
        self.inspector.mesh = extract_entry_mesh(entry, scene);
        self.inspector.dirty = true;
    }

    fn next_rand(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.rng >> 8) as f32) / ((u32::MAX >> 8) as f32)
    }

    fn set_status(&mut self, msg: &str) {
        self.status_msg = msg.to_string();
        self.status_timer = 3.5;
    }

    fn all_entries(scene: &Scene) -> Vec<AssetEntry> {
        let mut list = Vec::with_capacity(34 + scene.pbr_catalog.len() + scene.village_catalog.len());
        for i in 0..scene.pbr_catalog.len() {
            list.push(AssetEntry::Pbr(i));
        }
        for &k in &NatureKind::ALL {
            list.push(AssetEntry::Nature(k));
        }
        for i in 0..scene.village_catalog.len() {
            list.push(AssetEntry::Village(i));
        }
        list.push(AssetEntry::Enemy(EnemyArchetype::Blob));
        list.push(AssetEntry::Enemy(EnemyArchetype::Flying));
        list.push(AssetEntry::Enemy(EnemyArchetype::Big));
        list.push(AssetEntry::Enemy(EnemyArchetype::Spider));
        list.push(AssetEntry::Enemy(EnemyArchetype::BlackDragon));
        for it in [
            ItemType::HealthPotion,
            ItemType::IronSword,
            ItemType::StingSword,
            ItemType::BattleAxe,
            ItemType::RangerArmor,
            ItemType::PeasantArmor,
        ] {
            list.push(AssetEntry::Item(it));
        }
        for n in NpcKind::ALL {
            list.push(AssetEntry::Npc(n));
        }
        list
    }

    pub fn update_hover(&mut self, scene: &Scene, view_proj: Mat4) {
        if !self.open {
            self.hover_hit = None;
            return;
        }
        let w = self.screen_size[0].max(1.0);
        let h = self.screen_size[1].max(1.0);
        let ndc_x = (self.cursor_pos[0] / w) * 2.0 - 1.0;
        let ndc_y = 1.0 - (self.cursor_pos[1] / h) * 2.0;
        let inv = view_proj.inverse();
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
        while t <= 220.0 {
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
                let x = hit.x.clamp(-60.0, 60.0);
                let z = hit.z.clamp(-60.0, 60.0);
                self.hover_hit = Some(Vec3::new(x, scene.terrain.sample_height(x, z), z));
                return;
            }
            t += 1.0;
        }
        self.hover_hit = None;
    }

    pub fn handle_right_click(&mut self, scene: &mut Scene, audio: &AudioSystem) {
        if !self.open {
            return;
        }
        let Some(hit) = self.hover_hit else {
            self.set_status("Aponte para o terreno para inserir!");
            return;
        };

        if self.ctrl_held {
            if self.try_remove_nearest(hit, scene) {
                audio.play(AudioCue::UiClick);
            }
            return;
        }

        let p_pos = scene.player.position(&scene.physics);
        let to_player = Vec3::new(p_pos.x - hit.x, 0.0, p_pos.z - hit.z);
        let yaw_facing = if to_player.length_squared() > 0.01 {
            to_player.x.atan2(to_player.z)
        } else {
            0.0
        };
        self.spawn_at(self.selected, hit, yaw_facing, scene, audio);
    }

    fn try_remove_nearest(&mut self, hit: Vec3, scene: &mut Scene) -> bool {
        if let Some((idx, _)) = scene
            .pbr_objects
            .iter()
            .enumerate()
            .filter(|(_, p)| Vec3::new(p.position.x - hit.x, 0.0, p.position.z - hit.z).length() <= 4.5)
            .min_by(|(_, a), (_, b)| {
                a.position
                    .distance_squared(hit)
                    .partial_cmp(&b.position.distance_squared(hit))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        {
            let mut removed = scene.pbr_objects.remove(idx);
            removed.despawn(&mut scene.physics);
            self.set_status(&format!("Removido PBR: {}", removed.model_id));
            return true;
        }

        if let Some((idx, _)) = scene
            .buildings
            .iter()
            .enumerate()
            .filter(|(_, b)| Vec3::new(b.position.x - hit.x, 0.0, b.position.z - hit.z).length() <= 4.5)
            .min_by(|(_, a), (_, b)| {
                a.position
                    .distance_squared(hit)
                    .partial_cmp(&b.position.distance_squared(hit))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        {
            let mut removed = scene.buildings.remove(idx);
            removed.despawn(&mut scene.physics);
            self.set_status(&format!("Removido: {}", removed.model_id));
            return true;
        }

        if let Some((idx, _)) = scene
            .nature_objects
            .iter()
            .enumerate()
            .filter(|(_, o)| Vec3::new(o.position.x - hit.x, 0.0, o.position.z - hit.z).length() <= 3.5)
            .min_by(|(_, a), (_, b)| {
                a.position
                    .distance_squared(hit)
                    .partial_cmp(&b.position.distance_squared(hit))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        {
            let removed = scene.nature_objects.remove(idx);
            if let Some(h) = removed.collider_handle {
                scene.physics.collider_set.remove(
                    h,
                    &mut scene.physics.island_manager,
                    &mut scene.physics.rigid_body_set,
                    true,
                );
            }
            self.set_status(&format!("Removido: {}", removed.kind.display_name()));
            return true;
        }

        self.set_status("Nada próximo para remover (Ctrl+RMB)");
        false
    }

    fn compute_front_spawn_pos(&self, scene: &Scene, editor: &LevelEditor) -> (Vec3, f32) {
        let (raw, yaw_facing) = if editor.active {
            if let Some(hit) = editor.hover_hit {
                (hit, 0.0)
            } else {
                let fwd = Vec3::new(editor.forward().x, 0.0, editor.forward().z).normalize_or_zero();
                (editor.cam_pos + fwd * 10.0, editor.cam_yaw)
            }
        } else {
            let p_pos = scene.player.position(&scene.physics);
            let fwd = Vec3::new(scene.player.facing_yaw.sin(), 0.0, scene.player.facing_yaw.cos())
                .normalize_or_zero();
            (p_pos + fwd * 5.0, scene.player.facing_yaw + std::f32::consts::PI)
        };
        let x = raw.x.clamp(-60.0, 60.0);
        let z = raw.z.clamp(-60.0, 60.0);
        let y = scene.terrain.sample_height(x, z);
        (Vec3::new(x, y, z), yaw_facing)
    }

    pub fn spawn_at(
        &mut self,
        entry: AssetEntry,
        pos: Vec3,
        yaw_facing: f32,
        scene: &mut Scene,
        audio: &AudioSystem,
    ) {
        match entry {
            AssetEntry::Pbr(idx) => {
                let yaw = self.building_yaw_deg.to_radians();
                if scene.spawn_pbr_object(idx, pos, yaw, self.spawn_scale) {
                    let name = entry.display_name(scene).to_string();
                    self.set_status(&format!("+ {} ({:.0}°) adicionado!", name, self.building_yaw_deg));
                }
            }
            AssetEntry::Nature(kind) => {
                let yaw = self.building_yaw_deg.to_radians();
                let mesh = if kind.is_rock() {
                    StaticModelAsset::load_rel(kind.asset_rel_path())
                } else {
                    None
                };
                scene.nature_objects.push(NatureObject::spawn_with_mesh(
                    kind,
                    pos,
                    yaw,
                    self.spawn_scale,
                    mesh.as_ref(),
                    &mut scene.physics,
                ));
                self.set_status(&format!("+ {} adicionado!", kind.display_name()));
            }
            AssetEntry::Village(idx) => {
                let yaw = self.building_yaw_deg.to_radians();
                if scene.spawn_building(idx, pos, yaw, self.spawn_scale) {
                    let name = entry.display_name(scene).to_string();
                    self.set_status(&format!("+ {} ({:.0}°) adicionado!", name, self.building_yaw_deg));
                }
            }
            AssetEntry::Enemy(arch) => {
                let lvl = self.enemy_level.clamp(1, 30);
                let seed = self.rng;
                self.next_rand();
                let (name, hp, dmg, spd, xp, coins, drop) = match arch {
                    EnemyArchetype::Blob => (
                        "Slime",
                        40.0 + lvl as f32 * 10.0,
                        6.0 + lvl as f32 * 1.5,
                        3.2,
                        22.0 + lvl as f32 * 4.0,
                        5 + lvl * 2,
                        Some(ItemType::HealthPotion),
                    ),
                    EnemyArchetype::Flying => (
                        "Dragão Jovem",
                        70.0 + lvl as f32 * 16.0,
                        11.0 + lvl as f32 * 2.2,
                        4.5,
                        40.0 + lvl as f32 * 8.0,
                        12 + lvl * 3,
                        Some(ItemType::IronSword),
                    ),
                    EnemyArchetype::Big => (
                        "Orc Guerreiro",
                        110.0 + lvl as f32 * 22.0,
                        15.0 + lvl as f32 * 3.0,
                        3.6,
                        65.0 + lvl as f32 * 12.0,
                        20 + lvl * 5,
                        Some(ItemType::BattleAxe),
                    ),
                    EnemyArchetype::Spider => (
                        "Aranha Gigante",
                        95.0 + lvl as f32 * 16.0,
                        14.0 + lvl as f32 * 2.4,
                        4.4,
                        55.0 + lvl as f32 * 10.0,
                        16 + lvl * 4,
                        Some(ItemType::HealthPotion),
                    ),
                    EnemyArchetype::BlackDragon => (
                        "Dragão Negro",
                        220.0 + lvl as f32 * 28.0,
                        24.0 + lvl as f32 * 3.5,
                        5.0,
                        150.0 + lvl as f32 * 18.0,
                        45 + lvl * 8,
                        Some(ItemType::RangerArmor),
                    ),
                };
                let spawn_pos = pos + Vec3::Y * arch.y_offset();
                scene.enemies.push(EnemyObject::spawn(
                    EnemyConfig {
                        archetype: arch,
                        name,
                        level: lvl,
                        max_hp: hp,
                        damage: dmg,
                        move_speed: spd,
                        aggro_chance: 0.65,
                        detect_radius: 13.0,
                        attack_range: if arch == EnemyArchetype::Big { 2.4 } else { 2.0 },
                        patrol_radius: 6.5,
                        xp_reward: xp,
                        coin_reward: coins,
                        drop_item: drop,
                        spawn_pos,
                    },
                    seed,
                ));
                self.set_status(&format!("+ {} [Nv.{}] adicionado!", name, lvl));
            }
            AssetEntry::Item(it) => {
                scene.world_items.push(ItemObject::new(it, pos));
                self.set_status(&format!("+ {} adicionado!", it.name()));
            }
            AssetEntry::Npc(kind) => {
                scene
                    .npcs
                    .push(NPCObject::spawn(kind, pos, yaw_facing, &mut scene.physics));
                self.set_status(&format!("+ {} adicionado!", kind.default_name()));
            }
        }
        audio.play(AudioCue::UiClick);
    }

    fn select_in_editor(entry: AssetEntry, editor: &mut LevelEditor, scene: &Scene) {
        match entry {
            AssetEntry::Nature(k) => {
                editor.tool = EditorTool::Props;
                editor.selected_prop = k;
            }
            AssetEntry::Enemy(e) => {
                editor.tool = EditorTool::Enemies;
                editor.selected_enemy = e;
            }
            AssetEntry::Item(it) => {
                editor.tool = EditorTool::Items;
                editor.selected_item = it;
            }
            AssetEntry::Npc(n) => {
                editor.tool = EditorTool::Npcs;
                editor.selected_npc = n;
            }
            AssetEntry::Village(_) | AssetEntry::Pbr(_) => {}
        }
        editor.set_status(&format!("Selecionado: {}", entry.display_name(scene)));
    }

    fn get_or_render_thumbnail(
        &mut self,
        ctx: &egui::Context,
        entry: AssetEntry,
        scene: &Scene,
    ) -> TextureHandle {
        if let Some(tex) = self.thumbnails.get(&entry) {
            return tex.clone();
        }
        let img = render_entry_thumbnail(entry, scene);
        let tex = ctx.load_texture(
            format!("asset_thumb_{:?}", entry),
            img,
            TextureOptions::LINEAR,
        );
        self.thumbnails.insert(entry, tex.clone());
        tex
    }

    fn draw_placement_marker(&self, ctx: &egui::Context, scene: &Scene, view_proj: Mat4) {
        let Some(hit) = self.hover_hit else {
            return;
        };
        if ctx.is_pointer_over_area() {
            return;
        }
        let screen_rect = ctx.screen_rect();
        let w = screen_rect.width().max(1.0);
        let h = screen_rect.height().max(1.0);

        let project = |world: Vec3| -> Option<Pos2> {
            let clip = view_proj * Vec4::new(world.x, world.y, world.z, 1.0);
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

        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Background,
            egui::Id::new("asset_browser_marker"),
        ));

        let ring_col = if self.ctrl_held {
            Color32::from_rgba_unmultiplied(245, 95, 85, 235)
        } else {
            Color32::from_rgba_unmultiplied(120, 240, 165, 235)
        };
        let radius = 1.2_f32;
        let segs = 28usize;
        let mut pts = Vec::with_capacity(segs + 1);
        for i in 0..=segs {
            let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
            let wx = hit.x + a.cos() * radius;
            let wz = hit.z + a.sin() * radius;
            let wy = scene.terrain.sample_height(wx, wz) + 0.08;
            if let Some(sp) = project(Vec3::new(wx, wy, wz)) {
                pts.push(sp);
            }
        }
        if pts.len() >= 2 {
            painter.add(egui::Shape::line(pts, egui::Stroke::new(2.2_f32, ring_col)));
        }

        // Seta de direção para construções da vila / PBR
        if matches!(self.selected, AssetEntry::Village(_) | AssetEntry::Pbr(_)) && !self.ctrl_held {
            let yaw = self.building_yaw_deg.to_radians();
            let dir = Vec3::new(yaw.sin(), 0.0, yaw.cos()) * 1.8;
            if let (Some(a), Some(b)) = (project(hit + Vec3::Y * 0.15), project(hit + dir + Vec3::Y * 0.15)) {
                painter.line_segment([a, b], egui::Stroke::new(2.5_f32, uistyle::ACCENT));
            }
        }

        if let Some(center_sp) = project(hit + Vec3::Y * 0.25) {
            painter.circle_filled(center_sp, 4.0, if self.ctrl_held { ring_col } else { uistyle::ACCENT });
            let label = if self.ctrl_held {
                "Ctrl+RMB: Remover peça".to_string()
            } else if matches!(self.selected, AssetEntry::Village(_) | AssetEntry::Pbr(_)) {
                format!("RMB: + {} [{:.0}°]", self.selected.display_name(scene), self.building_yaw_deg)
            } else {
                format!("RMB: + {}", self.selected.display_name(scene))
            };
            painter.text(
                center_sp + Vec2::new(0.0, -18.0),
                Align2::CENTER_BOTTOM,
                label,
                egui::FontId::proportional(12.0),
                Color32::from_rgb(235, 250, 235),
            );
        }
    }

    pub fn draw_ui(
        &mut self,
        ctx: &egui::Context,
        scene: &mut Scene,
        editor: &mut LevelEditor,
        ui_assets: &UiAssets,
        audio: &AudioSystem,
        view_proj: Mat4,
    ) {
        if !self.open {
            return;
        }

        if !editor.active {
            self.draw_placement_marker(ctx, scene, view_proj);
        }

        let mut still_open = self.open;
        let win_w = 376.0;
        let win_h = 588.0;

        egui::Window::new("asset_browser_window")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .frame(egui::Frame::NONE)
            .anchor(Align2::RIGHT_TOP, [-14.0, 92.0])
            .fixed_size([win_w, win_h])
            .show(ctx, |ui| {
                ui_assets.paint_panel(ui, ui.max_rect(), Color32::from_rgb(28, 34, 48));

                egui::Frame::NONE
                    .inner_margin(egui::Margin::symmetric(16, 14))
                    .show(ui, |ui| {
                        // Header
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("ASSETS (F8)")
                                    .size(17.0)
                                    .strong()
                                    .color(uistyle::ACCENT),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if Self::mini_btn(ui, [62.0, 24.0], "Fechar", false) {
                                    still_open = false;
                                    audio.play(AudioCue::UiClick);
                                }
                                if Self::mini_btn(ui, [86.0, 24.0], "Salvar", false) {
                                    let path = LevelEditor::level_file_path();
                                    match LevelEditor::save_level(scene, &path) {
                                        Ok(()) => self.set_status("Level salvo!"),
                                        Err(e) => self.set_status(&format!("Erro: {}", e)),
                                    }
                                    audio.play(AudioCue::UiClick);
                                }
                            });
                        });

                        let subtitle = if editor.active {
                            "Clique: selecionar | Duplo clique: inspecionar 3D | '+ Spawn'"
                        } else {
                            "Duplo clique: inspecionar 3D | RMB: Inserir | Ctrl+RMB: Remover"
                        };
                        ui.label(RichText::new(subtitle).size(10.5).color(uistyle::TEXT_MUTED));
                        ui.add_space(6.0);

                        // Abas principais
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 3.0;
                            let cats = [
                                (AssetCategory::All, "Todos"),
                                (AssetCategory::Pbr, "PBR"),
                                (AssetCategory::Village, "Vila"),
                                (AssetCategory::Nature, "Natureza"),
                                (AssetCategory::Enemies, "Mobs"),
                                (AssetCategory::Items, "Itens"),
                                (AssetCategory::Npcs, "NPCs"),
                            ];
                            for (cat, label) in cats {
                                if Self::mini_btn(ui, [46.0, 24.0], label, self.category == cat) {
                                    self.category = cat;
                                }
                            }
                        });

                        // Sub-filtros quando estiver na aba Vila
                        if self.category == AssetCategory::Village {
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 3.0;
                                for sub in ["Tudo", "Paredes", "Pisos", "Telhados", "Portas/Jan", "Escadas", "Props"] {
                                    if Self::mini_btn(ui, [46.0, 20.0], sub, self.village_subcat == sub) {
                                        self.village_subcat = sub.to_string();
                                    }
                                }
                            });
                        }

                        ui.add_space(5.0);
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.search)
                                    .hint_text("Buscar asset...")
                                    .desired_width(150.0),
                            );
                            ui.label(RichText::new("Esc:").size(11.0).color(uistyle::TEXT_MUTED));
                            ui.add(
                                egui::DragValue::new(&mut self.spawn_scale)
                                    .range(0.5..=2.4)
                                    .speed(0.05)
                                    .fixed_decimals(2),
                            );
                            ui.label(RichText::new("Nv:").size(11.0).color(uistyle::TEXT_MUTED));
                            let mut lvl_i = self.enemy_level as i32;
                            if ui.add(egui::DragValue::new(&mut lvl_i).range(1..=30).speed(0.1)).changed() {
                                self.enemy_level = lvl_i.max(1) as u32;
                            }
                        });

                        // Controles de rotação (úteis para construções da vila)
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            ui.label(
                                RichText::new(format!("Girar (Q/E): {:.0}°", self.building_yaw_deg))
                                    .size(11.0)
                                    .color(uistyle::TEXT_MUTED),
                            );
                            for (lbl, d) in [("-90°", -90.0), ("-15°", -15.0), ("+15°", 15.0), ("+90°", 90.0)] {
                                if Self::mini_btn(ui, [44.0, 20.0], lbl, false) {
                                    self.rotate_building(d);
                                }
                            }
                        });

                        ui.add_space(6.0);
                        ui_assets.draw_divider(ui, win_w - 34.0);
                        ui.add_space(6.0);

                        // Grid 2 colunas na lateral
                        let query = self.search.trim().to_lowercase();
                        let filtered: Vec<AssetEntry> = Self::all_entries(scene)
                            .into_iter()
                            .filter(|e| e.matches_category(self.category))
                            .filter(|e| {
                                if self.category == AssetCategory::Village && self.village_subcat != "Tudo" {
                                    e.category_tag(scene) == self.village_subcat
                                } else {
                                    true
                                }
                            })
                            .filter(|e| {
                                query.is_empty()
                                    || e.display_name(scene).to_lowercase().contains(&query)
                                    || e.category_tag(scene).to_lowercase().contains(&query)
                            })
                            .collect();

                        let mut clicked_select: Option<AssetEntry> = None;
                        let mut clicked_spawn: Option<AssetEntry> = None;
                        let mut clicked_inspect: Option<AssetEntry> = None;

                        egui::ScrollArea::vertical()
                            .max_height(386.0)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let cols = 2usize;
                                let card_w = 160.0;
                                let card_h = 142.0;
                                let spacing = 8.0;

                                for row in filtered.chunks(cols) {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = spacing;
                                        for &entry in row {
                                            let tex = self.get_or_render_thumbnail(ctx, entry, scene);
                                            let selected = self.selected == entry;

                                            let (rect, resp) = ui.allocate_exact_size(
                                                Vec2::new(card_w, card_h),
                                                Sense::click(),
                                            );

                                            let bg = if selected {
                                                Color32::from_rgba_unmultiplied(62, 86, 126, 240)
                                            } else if resp.hovered() {
                                                Color32::from_rgba_unmultiplied(46, 58, 82, 235)
                                            } else {
                                                Color32::from_rgba_unmultiplied(30, 38, 54, 220)
                                            };
                                            let border_col = if selected {
                                                uistyle::ACCENT
                                            } else if resp.hovered() {
                                                Color32::from_rgb(138, 166, 214)
                                            } else {
                                                Color32::from_rgba_unmultiplied(92, 108, 138, 150)
                                            };

                                            let p = ui.painter();
                                            p.rect_filled(rect, 6.0, bg);
                                            p.rect_stroke(
                                                rect,
                                                6.0,
                                                egui::Stroke::new(if selected { 2.0_f32 } else { 1.0_f32 }, border_col),
                                                egui::StrokeKind::Inside,
                                            );

                                            let thumb_rect = Rect::from_min_size(
                                                Pos2::new(rect.min.x + (card_w - 78.0) * 0.5, rect.min.y + 8.0),
                                                Vec2::new(78.0, 78.0),
                                            );
                                            p.image(
                                                tex.id(),
                                                thumb_rect,
                                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                                Color32::WHITE,
                                            );

                                            p.text(
                                                Pos2::new(rect.min.x + 6.0, rect.min.y + 5.0),
                                                Align2::LEFT_TOP,
                                                entry.category_tag(scene),
                                                egui::FontId::proportional(9.0),
                                                entry.accent_color(),
                                            );

                                            let mut title = entry.display_name(scene).to_string();
                                            if title.len() > 21 {
                                                title.truncate(19);
                                                title.push_str("..");
                                            }
                                            p.text(
                                                Pos2::new(rect.center().x, rect.min.y + 98.0),
                                                Align2::CENTER_CENTER,
                                                title,
                                                egui::FontId::proportional(10.5),
                                                uistyle::TEXT_PRIMARY,
                                            );

                                            let btn_rect = Rect::from_min_size(
                                                Pos2::new(rect.min.x + 12.0, rect.max.y - 28.0),
                                                Vec2::new(card_w - 24.0, 21.0),
                                            );
                                            let btn_resp = ui.interact(
                                                btn_rect,
                                                ui.id().with(("add_btn", entry)),
                                                Sense::click(),
                                            );
                                            let btn_bg = if btn_resp.hovered() {
                                                Color32::from_rgb(76, 132, 92)
                                            } else {
                                                Color32::from_rgb(52, 96, 68)
                                            };
                                            p.rect_filled(btn_rect, 4.0, btn_bg);
                                            p.text(
                                                btn_rect.center(),
                                                Align2::CENTER_CENTER,
                                                "+ Spawn",
                                                egui::FontId::proportional(10.5),
                                                Color32::WHITE,
                                            );

                                            if btn_resp.clicked() {
                                                clicked_spawn = Some(entry);
                                            } else if resp.double_clicked() {
                                                clicked_inspect = Some(entry);
                                            } else if resp.clicked() {
                                                clicked_select = Some(entry);
                                            }
                                        }
                                    });
                                    ui.add_space(spacing);
                                }
                            });

                        if let Some(entry) = clicked_select {
                            self.selected = entry;
                            if editor.active {
                                Self::select_in_editor(entry, editor, scene);
                            } else {
                                self.set_status(&format!(
                                    "Selecionado: {} (RMB no chão)",
                                    entry.display_name(scene)
                                ));
                            }
                            audio.play(AudioCue::UiClick);
                        }
                        if let Some(entry) = clicked_inspect {
                            self.selected = entry;
                            if editor.active {
                                Self::select_in_editor(entry, editor, scene);
                            }
                            self.open_inspector(entry, scene);
                            audio.play(AudioCue::UiClick);
                        }
                        if let Some(entry) = clicked_spawn {
                            self.selected = entry;
                            if editor.active {
                                Self::select_in_editor(entry, editor, scene);
                            }
                            let (pos, yaw) = self.compute_front_spawn_pos(scene, editor);
                            self.spawn_at(entry, pos, yaw, scene, audio);
                        }

                        if self.status_timer > 0.0 && !self.status_msg.is_empty() {
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(&self.status_msg)
                                    .size(11.5)
                                    .color(Color32::from_rgb(130, 225, 155)),
                            );
                        }
                    });
            });

        if !still_open {
            self.open = false;
            self.left_mouse_held = false;
            self.hover_hit = None;
            self.inspector.open = false;
        } else if self.inspector.open {
            self.draw_inspector_ui(ctx, scene, editor, ui_assets, audio);
        }
    }

    fn draw_inspector_ui(
        &mut self,
        ctx: &egui::Context,
        scene: &mut Scene,
        editor: &mut LevelEditor,
        ui_assets: &UiAssets,
        audio: &AudioSystem,
    ) {
        let mut win_open = self.inspector.open;
        let entry = self.inspector.entry;
        let title = entry.display_name(scene).to_string();
        let tag = entry.category_tag(scene).to_string();
        let accent = entry.accent_color();
        let mut do_spawn = false;

        egui::Window::new("asset_inspector_window")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .frame(egui::Frame::NONE)
            .anchor(Align2::CENTER_CENTER, [-130.0, 0.0])
            .fixed_size([452.0, 536.0])
            .show(ctx, |ui| {
                ui_assets.paint_panel(ui, ui.max_rect(), Color32::from_rgb(24, 30, 44));

                egui::Frame::NONE
                    .inner_margin(egui::Margin::symmetric(16, 14))
                    .show(ui, |ui| {
                        // Header
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("[{}] {}", tag, title))
                                    .size(16.0)
                                    .strong()
                                    .color(accent),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if Self::mini_btn(ui, [62.0, 24.0], "Fechar", false) {
                                    win_open = false;
                                    audio.play(AudioCue::UiClick);
                                }
                            });
                        });

                        if let Some(mesh) = &self.inspector.mesh {
                            ui.label(
                                RichText::new(format!(
                                    "{} vértices | {} triângulos",
                                    mesh.verts.len(),
                                    mesh.indices.len() / 3
                                ))
                                .size(11.0)
                                .color(uistyle::TEXT_MUTED),
                            );
                        }
                        ui.add_space(6.0);

                        // Viewport 3D interativa
                        let view_size = Vec2::new(420.0, 390.0);
                        let (view_rect, resp) = ui.allocate_exact_size(view_size, Sense::click_and_drag());

                        if resp.dragged() {
                            let delta = resp.drag_delta();
                            self.inspector.yaw =
                                (self.inspector.yaw + delta.x * 0.011).rem_euclid(std::f32::consts::TAU);
                            self.inspector.pitch =
                                (self.inspector.pitch - delta.y * 0.011).clamp(-1.45, 1.45);
                            self.inspector.auto_spin = false;
                            self.inspector.dirty = true;
                        }

                        if resp.hovered() {
                            let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
                            if scroll_y.abs() > 0.01 {
                                let factor = (1.0 + scroll_y * 0.0018).clamp(0.86, 1.16);
                                self.inspector.target_zoom =
                                    (self.inspector.target_zoom * factor).clamp(0.45, 5.0);
                            }
                        }

                        if self.inspector.dirty || self.inspector.texture.is_none() {
                            let img = if let Some(mesh) = &self.inspector.mesh {
                                let res = if mesh.indices.len() > 60_000 { 240 } else { 320 };
                                rasterize_mesh(
                                    mesh,
                                    scene,
                                    res,
                                    res,
                                    self.inspector.yaw,
                                    self.inspector.pitch,
                                    self.inspector.smooth_zoom,
                                    true,
                                )
                            } else {
                                fallback_badge(accent)
                            };
                            if let Some(tex) = &mut self.inspector.texture {
                                tex.set(img, TextureOptions::LINEAR);
                            } else {
                                self.inspector.texture = Some(ctx.load_texture(
                                    "asset_inspector_tex",
                                    img,
                                    TextureOptions::LINEAR,
                                ));
                            }
                            self.inspector.dirty = false;
                        }

                        let p = ui.painter();
                        p.rect_filled(view_rect, 6.0, Color32::from_rgb(16, 20, 30));
                        if let Some(tex) = &self.inspector.texture {
                            p.image(
                                tex.id(),
                                view_rect.shrink(2.0),
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        }
                        p.rect_stroke(
                            view_rect,
                            6.0,
                            egui::Stroke::new(1.5_f32, Color32::from_rgb(88, 108, 140)),
                            egui::StrokeKind::Inside,
                        );
                        p.text(
                            Pos2::new(view_rect.center().x, view_rect.max.y - 10.0),
                            Align2::CENTER_CENTER,
                            "Arraste para girar 360°  |  Scroll para zoom suave",
                            egui::FontId::proportional(10.5),
                            Color32::from_rgba_unmultiplied(210, 222, 240, 190),
                        );

                        ui.add_space(8.0);

                        // Controles de zoom fino
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Zoom:").size(11.5).color(uistyle::TEXT_MUTED));
                            if Self::mini_btn(ui, [26.0, 22.0], "-", false) {
                                self.inspector.target_zoom =
                                    (self.inspector.target_zoom * 0.90).clamp(0.45, 5.0);
                            }
                            let slider = egui::Slider::new(&mut self.inspector.target_zoom, 0.45..=5.0)
                                .show_value(false)
                                .step_by(0.01);
                            if ui.add_sized([220.0, 20.0], slider).changed() {
                                self.inspector.dirty = true;
                            }
                            if Self::mini_btn(ui, [26.0, 22.0], "+", false) {
                                self.inspector.target_zoom =
                                    (self.inspector.target_zoom * 1.11).clamp(0.45, 5.0);
                            }
                            ui.label(
                                RichText::new(format!("{:.0}%", self.inspector.smooth_zoom * 100.0))
                                    .size(11.5)
                                    .color(uistyle::TEXT_PRIMARY),
                            );
                        });

                        ui.add_space(6.0);

                        // Botões de ação
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if Self::mini_btn(ui, [96.0, 26.0], "Auto-girar", self.inspector.auto_spin) {
                                self.inspector.auto_spin = !self.inspector.auto_spin;
                                audio.play(AudioCue::UiClick);
                            }
                            if Self::mini_btn(ui, [96.0, 26.0], "Resetar vista", false) {
                                self.inspector.yaw = 0.58;
                                self.inspector.pitch = -0.34;
                                self.inspector.target_zoom = 1.0;
                                self.inspector.auto_spin = false;
                                self.inspector.dirty = true;
                                audio.play(AudioCue::UiClick);
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if Self::mini_btn(ui, [120.0, 26.0], "+ Spawn na Cena", true) {
                                    do_spawn = true;
                                }
                            });
                        });
                    });
            });

        if do_spawn {
            self.selected = entry;
            if editor.active {
                Self::select_in_editor(entry, editor, scene);
            }
            let (pos, yaw) = self.compute_front_spawn_pos(scene, editor);
            self.spawn_at(entry, pos, yaw, scene, audio);
        }
        self.inspector.open = win_open;
    }

    fn mini_btn(ui: &mut egui::Ui, size: [f32; 2], label: &str, active: bool) -> bool {
        let (rect, resp) = ui.allocate_exact_size(Vec2::from(size), Sense::click());
        let bg = if active {
            Color32::from_rgb(72, 102, 148)
        } else if resp.hovered() {
            Color32::from_rgb(56, 70, 96)
        } else {
            Color32::from_rgb(38, 46, 64)
        };
        let border = if active {
            uistyle::ACCENT
        } else {
            Color32::from_rgb(90, 108, 138)
        };
        ui.painter().rect_filled(rect, 4.0, bg);
        ui.painter().rect_stroke(rect, 4.0, egui::Stroke::new(1.0_f32, border), egui::StrokeKind::Inside);
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(10.5),
            if active { Color32::WHITE } else { uistyle::TEXT_PRIMARY },
        );
        resp.clicked()
    }
}

// ---------------------------------------------------------------------------
// Mini-rasterizador 3D em CPU (96x96) com suporte a textura UV (Texture2DArray)
// ---------------------------------------------------------------------------

struct ThumbVertex {
    pos: Vec3,
    normal: Vec3,
    uv: GlamVec2,
    color: Vec3,
    tex_layer: Option<u32>,
}

fn extract_entry_mesh(entry: AssetEntry, scene: &Scene) -> Option<MeshPreviewData> {
    let mut verts = Vec::new();
    let mut indices = Vec::new();
    let mut tex_kind = PreviewTexKind::None;

    match entry {
        AssetEntry::Pbr(idx) => {
            if let Some(model) = scene.pbr_models.get(idx) {
                collect_pbr_mesh(model, &mut verts, &mut indices);
                tex_kind = PreviewTexKind::Pbr(idx);
            }
        }
        AssetEntry::Nature(kind) => {
            if let Some(model) = TexturedModelAsset::load_rel(kind.asset_rel_path()) {
                collect_textured_mesh(&model, &mut verts, &mut indices);
                tex_kind = PreviewTexKind::Nature;
            } else if let Some(model) = StaticModelAsset::load_rel(kind.asset_rel_path()) {
                collect_static_mesh(&model, Vec3::ONE, &mut verts, &mut indices);
            }
        }
        AssetEntry::Village(idx) => {
            if let Some(model) = scene.village_models.get(idx) {
                collect_textured_mesh(model, &mut verts, &mut indices);
                tex_kind = PreviewTexKind::Village;
            }
        }
        AssetEntry::Item(item) => {
            if item == ItemType::StingSword {
                if let Some(idx) = scene.pbr_catalog.iter().position(|m| m.slug == "sting_sword") {
                    if let Some(model) = scene.pbr_models.get(idx) {
                        collect_pbr_mesh(model, &mut verts, &mut indices);
                        let rot = Mat3::from_rotation_x(std::f32::consts::FRAC_PI_2);
                        for v in &mut verts {
                            v.pos = rot * v.pos;
                            v.normal = (rot * v.normal).normalize_or_zero();
                        }
                        tex_kind = PreviewTexKind::Pbr(idx);
                    }
                }
            }
            if verts.is_empty() {
                let model = StaticModelAsset::load_for_item(item);
                collect_static_mesh(&model, Vec3::ONE, &mut verts, &mut indices);
            }
        }
        AssetEntry::Enemy(arch) => {
            let idx = arch.index();
            if let Some(Some(ch)) = scene.enemy_assets.get(idx) {
                let tint = match arch {
                    EnemyArchetype::Blob => Vec3::new(1.0, 0.75, 0.92),
                    EnemyArchetype::Flying => Vec3::new(1.0, 0.86, 0.72),
                    EnemyArchetype::Big => Vec3::new(0.85, 1.0, 0.80),
                    EnemyArchetype::Spider | EnemyArchetype::BlackDragon => Vec3::ONE,
                };
                collect_character_mesh(ch, tint, &mut verts, &mut indices);
                tex_kind = PreviewTexKind::Char;
            }
        }
        AssetEntry::Npc(kind) => {
            let ch_opt = if matches!(kind, NpcKind::Lyra | NpcKind::Seraphina | NpcKind::Mira) {
                scene.npc_female_asset.as_ref().or(scene.player_asset.as_ref())
            } else {
                scene.player_asset.as_ref()
            };
            if let Some(ch) = ch_opt {
                let [r, g, b] = kind.outfit_color();
                let tint = Vec3::new(0.55 + r * 0.65, 0.55 + g * 0.65, 0.55 + b * 0.65);
                collect_character_mesh(ch, tint, &mut verts, &mut indices);
                tex_kind = PreviewTexKind::Char;
            }
        }
    }

    if verts.is_empty() || indices.len() < 3 {
        return None;
    }

    let mut min_b = Vec3::splat(f32::INFINITY);
    let mut max_b = Vec3::splat(f32::NEG_INFINITY);
    for v in &verts {
        min_b = min_b.min(v.pos);
        max_b = max_b.max(v.pos);
    }
    let center = (min_b + max_b) * 0.5;
    let extent = (max_b - min_b).max(Vec3::splat(0.001));
    let inv_scale = 1.65 / extent.max_element();

    Some(MeshPreviewData {
        verts,
        indices,
        tex_kind,
        center,
        inv_scale,
    })
}

fn render_entry_thumbnail(entry: AssetEntry, scene: &Scene) -> ColorImage {
    let Some(mesh) = extract_entry_mesh(entry, scene) else {
        return fallback_badge(entry.accent_color());
    };
    rasterize_mesh(&mesh, scene, 96, 96, 0.58, -0.34, 1.0, false)
}

fn collect_pbr_mesh(
    model: &PbrModelAsset,
    verts: &mut Vec<ThumbVertex>,
    indices: &mut Vec<u32>,
) {
    verts.reserve(model.vertices.len());
    for v in &model.vertices {
        verts.push(ThumbVertex {
            pos: Vec3::from_array(v.position),
            normal: Vec3::from_array(v.normal).normalize_or_zero(),
            uv: GlamVec2::from_array(v.uv),
            color: Vec3::ONE,
            tex_layer: Some(0),
        });
    }
    indices.extend_from_slice(&model.indices);
}

fn collect_static_mesh(
    model: &StaticModelAsset,
    tint: Vec3,
    verts: &mut Vec<ThumbVertex>,
    indices: &mut Vec<u32>,
) {
    verts.reserve(model.vertices.len());
    for v in &model.vertices {
        verts.push(ThumbVertex {
            pos: Vec3::from_array(v.position),
            normal: Vec3::from_array(v.normal).normalize_or_zero(),
            uv: GlamVec2::ZERO,
            color: Vec3::from_array(v.color) * tint,
            tex_layer: None,
        });
    }
    indices.extend_from_slice(&model.indices);
}

fn collect_textured_mesh(
    model: &TexturedModelAsset,
    verts: &mut Vec<ThumbVertex>,
    indices: &mut Vec<u32>,
) {
    verts.reserve(model.vertices.len());
    for v in &model.vertices {
        let layer = v.tex_layer & 0xFFFF;
        verts.push(ThumbVertex {
            pos: Vec3::from_array(v.position),
            normal: Vec3::from_array(v.normal).normalize_or_zero(),
            uv: GlamVec2::from_array(v.uv),
            color: Vec3::from_array(v.color),
            tex_layer: if layer < 1024 { Some(layer) } else { None },
        });
    }
    indices.extend_from_slice(&model.indices);
}

fn collect_character_mesh(
    ch: &CharacterAsset,
    tint: Vec3,
    verts: &mut Vec<ThumbVertex>,
    indices: &mut Vec<u32>,
) {
    verts.reserve(ch.vertices.len());
    for v in &ch.vertices {
        let layer = v.tex_layer & 0xFFFF;
        verts.push(ThumbVertex {
            pos: Vec3::from_array(v.position),
            normal: Vec3::from_array(v.normal).normalize_or_zero(),
            uv: GlamVec2::from_array(v.uv),
            color: Vec3::from_array(v.color) * tint,
            tex_layer: if layer < 1024 { Some(layer) } else { None },
        });
    }
    indices.extend_from_slice(&ch.indices);
}

fn fallback_badge(accent: Color32) -> ColorImage {
    let w = 96;
    let h = 96;
    let mut pixels = vec![Color32::from_rgb(20, 25, 36); w * h];
    for y in 24..72 {
        for x in 24..72 {
            pixels[y * w + x] = accent;
        }
    }
    ColorImage {
        size: [w, h],
        pixels,
    }
}

fn rasterize_mesh(
    mesh: &MeshPreviewData,
    scene: &Scene,
    w: usize,
    h: usize,
    yaw: f32,
    pitch: f32,
    zoom: f32,
    high_quality: bool,
) -> ColorImage {
    let village_tex: Option<&VillageTextureArray> = match mesh.tex_kind {
        PreviewTexKind::Nature => scene.nature_textures.as_ref(),
        PreviewTexKind::Village => scene.village_textures.as_ref(),
        PreviewTexKind::Char => scene.char_textures.as_ref(),
        PreviewTexKind::None | PreviewTexKind::Pbr(_) => None,
    };
    let pbr_tex: Option<&PbrTextureSet> = match mesh.tex_kind {
        PreviewTexKind::Pbr(idx) => scene.pbr_textures.get(idx),
        _ => None,
    };

    let rot = Mat3::from_rotation_x(pitch) * Mat3::from_rotation_y(yaw);
    let key_dir = Vec3::new(0.45, 0.80, 0.45).normalize();
    let fill_dir = Vec3::new(-0.55, 0.25, -0.70).normalize();
    let half_vec = (key_dir + Vec3::Z).normalize();

    let mut proj = Vec::with_capacity(mesh.verts.len());
    let scale = mesh.inv_scale * zoom;
    for v in &mesh.verts {
        let p = rot * ((v.pos - mesh.center) * scale);
        // Perspectiva sutil no inspetor para profundidade realista sem distorcer
        let persp = if high_quality {
            let denom = (3.6 - p.z).max(0.35);
            3.6 / denom
        } else {
            1.0
        };
        let sx = (p.x * persp * 0.5 + 0.5) * (w as f32);
        let sy = (-p.y * persp * 0.5 + 0.5) * (h as f32);
        let n = (rot * v.normal).normalize_or_zero();
        proj.push((Vec3::new(sx, sy, p.z), n, v.uv, v.color, v.tex_layer));
    }

    let mut pixels = Vec::with_capacity(w * h);
    for y in 0..h {
        let t = y as f32 / h as f32;
        let bg = Color32::from_rgb(
            (18.0 + t * 12.0) as u8,
            (23.0 + t * 14.0) as u8,
            (34.0 + t * 18.0) as u8,
        );
        for _ in 0..w {
            pixels.push(bg);
        }
    }
    let mut zbuf = vec![f32::NEG_INFINITY; w * h];
    let z_clip = if high_quality { 3.25 } else { f32::INFINITY };

    for tri in mesh.indices.chunks_exact(3) {
        let (p0, n0, uv0, c0, l0) = proj[tri[0] as usize];
        let (p1, n1, uv1, c1, _) = proj[tri[1] as usize];
        let (p2, n2, uv2, c2, _) = proj[tri[2] as usize];

        if p0.z > z_clip || p1.z > z_clip || p2.z > z_clip {
            continue;
        }

        let area = (p1.x - p0.x) * (p2.y - p0.y) - (p1.y - p0.y) * (p2.x - p0.x);
        if area.abs() < 0.05 {
            continue;
        }
        let inv_area = 1.0 / area;

        let min_x = p0.x.min(p1.x).min(p2.x).floor().max(0.0) as usize;
        let max_x = p0.x.max(p1.x).max(p2.x).ceil().min((w - 1) as f32) as usize;
        let min_y = p0.y.min(p1.y).min(p2.y).floor().max(0.0) as usize;
        let max_y = p0.y.max(p1.y).max(p2.y).ceil().min((h - 1) as f32) as usize;
        if min_x > max_x || min_y > max_y {
            continue;
        }

        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let px = x as f32 + 0.5;
                let py = y as f32 + 0.5;

                let w0 = ((p1.x - px) * (p2.y - py) - (p1.y - py) * (p2.x - px)) * inv_area;
                let w1 = ((p2.x - px) * (p0.y - py) - (p2.y - py) * (p0.x - px)) * inv_area;
                let w2 = 1.0 - w0 - w1;

                if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                    continue;
                }

                let z = w0 * p0.z + w1 * p1.z + w2 * p2.z;
                let idx = y * w + x;
                if z <= zbuf[idx] {
                    continue;
                }

                let mut col = c0 * w0 + c1 * w1 + c2 * w2;
                if let Some(pts) = pbr_tex {
                    let uv = uv0 * w0 + uv1 * w1 + uv2 * w2;
                    let rgba = pts.sample_albedo(uv.x, uv.y);
                    if rgba[3] < 90 {
                        continue;
                    }
                    col *= Vec3::new(
                        rgba[0] as f32 / 255.0,
                        rgba[1] as f32 / 255.0,
                        rgba[2] as f32 / 255.0,
                    );
                } else if let (Some(layer), Some(arr)) = (l0, village_tex) {
                    let uv = uv0 * w0 + uv1 * w1 + uv2 * w2;
                    let rgba = arr.sample_rgba(layer, uv.x, uv.y);
                    if rgba[3] < 90 {
                        continue;
                    }
                    col *= Vec3::new(
                        rgba[0] as f32 / 255.0,
                        rgba[1] as f32 / 255.0,
                        rgba[2] as f32 / 255.0,
                    );
                }

                zbuf[idx] = z;
                let n = (n0 * w0 + n1 * w1 + n2 * w2).normalize_or_zero();
                let ndotl = n.dot(key_dir).max(0.0);
                let shade = if high_quality {
                    let fill = n.dot(fill_dir).max(0.0) * 0.28;
                    let spec = if pbr_tex.is_some() {
                        n.dot(half_vec).max(0.0).powi(24) * 0.25
                    } else {
                        0.0
                    };
                    0.34 + 0.68 * ndotl + fill + spec
                } else {
                    0.40 + 0.68 * ndotl
                };

                let r = (col.x * shade * 255.0).clamp(0.0, 255.0) as u8;
                let g = (col.y * shade * 255.0).clamp(0.0, 255.0) as u8;
                let b = (col.z * shade * 255.0).clamp(0.0, 255.0) as u8;
                pixels[idx] = Color32::from_rgb(r, g, b);
            }
        }
    }

    ColorImage {
        size: [w, h],
        pixels,
    }
}
