use egui::{Color32, ColorImage, Pos2, Rect, Sense, Stroke, TextureHandle, TextureOptions, Vec2 as EguiVec2, pos2};
use glam::{Vec2, Vec3};

use crate::game_objects::enemy_object::EnemyObject;
use crate::game_objects::item_object::ItemObject;
use crate::game_objects::npc_object::{NPCObject, QuestData};
use crate::game_objects::nature_object::NatureObject;
use crate::game_objects::terrain_object::TerrainObject;
use crate::user_interface::{UiAssets, uistyle};

const MAP_TEX_RES: usize = 256;

pub struct Minimap {
    pub is_open: bool,
    pub waypoint: Option<Vec3>,
    pub map_zoom: f32,
    pub map_pan: Vec2,
    world_size: f32,
    baked_pixels: Vec<Color32>,
    tex_dirty: bool,
    map_texture: Option<TextureHandle>,
    drag_distance: f32,
}

impl Default for Minimap {
    fn default() -> Self {
        Self::new()
    }
}

impl Minimap {
    pub fn new() -> Self {
        Self {
            is_open: false,
            waypoint: None,
            map_zoom: 1.0,
            map_pan: Vec2::ZERO,
            world_size: 128.0,
            baked_pixels: Vec::new(),
            tex_dirty: false,
            map_texture: None,
            drag_distance: 0.0,
        }
    }

    pub fn toggle(&mut self) {
        self.is_open = !self.is_open;
    }

    pub fn reset_view(&mut self) {
        self.map_zoom = 1.0;
        self.map_pan = Vec2::ZERO;
        self.drag_distance = 0.0;
    }

    pub fn handle_zoom(&mut self, scroll: f32, norm_cursor: Option<Vec2>) {
        let old_zoom = self.map_zoom;
        let factor = if scroll > 0.0 { 1.18 } else { 1.0 / 1.18 };
        let new_zoom = (old_zoom * factor).clamp(1.0, 10.0);
        if (new_zoom - old_zoom).abs() < 1e-5 {
            return;
        }

        // Mantem o ponto sob o cursor fixo durante o zoom
        if let Some(nc) = norm_cursor {
            let old_view = self.world_size / old_zoom;
            let new_view = self.world_size / new_zoom;
            let offset_norm = Vec2::new(nc.x - 0.5, nc.y - 0.5);
            self.map_pan += offset_norm * (old_view - new_view);
        }

        self.map_zoom = new_zoom;
        if self.map_zoom <= 1.01 {
            self.map_zoom = 1.0;
            self.map_pan = Vec2::ZERO;
        } else {
            self.clamp_pan();
        }
    }

    fn clamp_pan(&mut self) {
        let view_size = self.world_size / self.map_zoom;
        let max_pan = (self.world_size * 0.5 - view_size * 0.5).max(0.0);
        self.map_pan.x = self.map_pan.x.clamp(-max_pan, max_pan);
        self.map_pan.y = self.map_pan.y.clamp(-max_pan, max_pan);
    }

    /// Assa o snapshot top-down do terreno + natureza uma única vez no carregamento ou após edição.
    pub fn bake_static_map(&mut self, terrain: &TerrainObject, nature: &[NatureObject]) {
        self.world_size = terrain.half_extent * 2.0;
        let half = terrain.half_extent;
        let step = self.world_size / MAP_TEX_RES as f32;
        let eps = (step * 0.5).max(0.4);
        let sun_dir = Vec3::new(0.4, 0.85, 0.3).normalize();

        self.baked_pixels.clear();
        self.baked_pixels.resize(MAP_TEX_RES * MAP_TEX_RES, Color32::BLACK);

        for gz in 0..MAP_TEX_RES {
            let wz = -half + (gz as f32 + 0.5) * step;
            for gx in 0..MAP_TEX_RES {
                let wx = -half + (gx as f32 + 0.5) * step;
                let h = terrain.sample_height(wx, wz);
                let hx0 = terrain.sample_height(wx - eps, wz);
                let hx1 = terrain.sample_height(wx + eps, wz);
                let hz0 = terrain.sample_height(wx, wz - eps);
                let hz1 = terrain.sample_height(wx, wz + eps);
                let normal = Vec3::new(hx0 - hx1, 2.0 * eps, hz0 - hz1).normalize();

                let shade = (0.62 + normal.dot(sun_dir) * 0.38).clamp(0.38, 1.12);
                let slope = 1.0 - normal.y;

                let base = if slope > 0.25 {
                    [94.0, 88.0, 80.0] // rocha / encosta íngreme
                } else if h < -1.0 {
                    [78.0, 92.0, 56.0] // vale
                } else if h > 10.0 {
                    [136.0, 144.0, 134.0] // topo alto
                } else {
                    [52.0, 118.0, 48.0] // grama
                };

                let r = (base[0] * shade).clamp(0.0, 255.0) as u8;
                let g = (base[1] * shade).clamp(0.0, 255.0) as u8;
                let b = (base[2] * shade).clamp(0.0, 255.0) as u8;
                self.baked_pixels[gz * MAP_TEX_RES + gx] = Color32::from_rgb(r, g, b);
            }
        }

        // Pinta pontos estáticos de natureza na textura assada
        for obj in nature {
            let u = (obj.position.x + half) / self.world_size;
            let v = (obj.position.z + half) / self.world_size;
            if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
                continue;
            }
            let cx = (u * (MAP_TEX_RES - 1) as f32).round() as isize;
            let cz = (v * (MAP_TEX_RES - 1) as f32).round() as isize;
            let radius: isize = if obj.kind.collider_shape().is_some() { 2 } else { 1 };
            let c = obj.kind.preview_color();
            let col = Color32::from_rgb(
                (c[0] as f32 * 0.88) as u8,
                (c[1] as f32 * 0.88) as u8,
                (c[2] as f32 * 0.88) as u8,
            );

            for dz in -radius..=radius {
                for dx in -radius..=radius {
                    if dx * dx + dz * dz > radius * radius {
                        continue;
                    }
                    let px = cx + dx;
                    let pz = cz + dz;
                    if px >= 0 && px < MAP_TEX_RES as isize && pz >= 0 && pz < MAP_TEX_RES as isize {
                        self.baked_pixels[pz as usize * MAP_TEX_RES + px as usize] = col;
                    }
                }
            }
        }

        self.tex_dirty = true;
    }

    fn ensure_texture(&mut self, ctx: &egui::Context) -> Option<&TextureHandle> {
        if self.baked_pixels.len() == MAP_TEX_RES * MAP_TEX_RES && (self.tex_dirty || self.map_texture.is_none()) {
            let image = ColorImage {
                size: [MAP_TEX_RES, MAP_TEX_RES],
                pixels: self.baked_pixels.clone(),
            };
            match &mut self.map_texture {
                Some(handle) => handle.set(image, TextureOptions::LINEAR),
                None => {
                    self.map_texture = Some(ctx.load_texture("world_minimap_bake", image, TextureOptions::LINEAR));
                }
            }
            self.tex_dirty = false;
        }
        self.map_texture.as_ref()
    }

    fn enemy_relative_color(enemy_lvl: u32, player_lvl: u32) -> Color32 {
        let diff = (enemy_lvl as i32) - (player_lvl as i32);
        if diff >= 0 {
            let t = (diff as f32 / 5.0).clamp(0.0, 1.0);
            let r = 242;
            let g = (140.0 * (1.0 - t) + 36.0 * t) as u8;
            let b = 32;
            Color32::from_rgb(r, g, b)
        } else {
            let t = ((-diff) as f32 / 5.0).clamp(0.0, 1.0);
            let r = (242.0 * (1.0 - t) + 52.0 * t) as u8;
            let g = (140.0 * (1.0 - t) + 216.0 * t) as u8;
            let b = (32.0 * (1.0 - t) + 72.0 * t) as u8;
            Color32::from_rgb(r, g, b)
        }
    }

    /// Bússola estilo Skyrim no topo da HUD
    pub fn draw_compass(
        &self,
        ctx: &egui::Context,
        assets: &UiAssets,
        cam_fwd_xz: Vec3,
        player_pos: Vec3,
        enemies: &[EnemyObject],
        quest: Option<&QuestData>,
        npcs: &[NPCObject],
    ) {
        let screen = ctx.screen_rect();
        let w = 420.0;
        let h = 32.0;
        let x = (screen.width() - w) * 0.5;
        let y = 14.0;
        let rect = Rect::from_min_size(pos2(x, y), EguiVec2::new(w, h));

        egui::Area::new(egui::Id::new("hud_compass_area"))
            .fixed_pos(rect.min)
            .interactable(false)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.set_min_size(rect.size());
                let painter = ui.painter();
                painter.rect_filled(rect, 4.0, Color32::from_rgba_unmultiplied(16, 20, 28, 215));
                painter.rect_stroke(rect, 4.0, Stroke::new(1.5_f32, uistyle::BORDER), egui::StrokeKind::Inside);
                // Linha central indicadora
                painter.line_segment(
                    [pos2(rect.center().x, rect.top() + 2.0), pos2(rect.center().x, rect.bottom() - 2.0)],
                    Stroke::new(1.5_f32, uistyle::ACCENT),
                );

                let fwd_angle = cam_fwd_xz.x.atan2(cam_fwd_xz.z);
                let fov_span = 2.2;

                // Norte = -Z (PI), Leste = +X (+FRAC_PI_2), Sul = +Z (0), Oeste = -X (-FRAC_PI_2)
                let dirs = [
                    (std::f32::consts::PI, "N"),
                    (-std::f32::consts::FRAC_PI_4 * 3.0, "NO"),
                    (-std::f32::consts::FRAC_PI_2, "O"),
                    (-std::f32::consts::FRAC_PI_4, "SO"),
                    (0.0, "S"),
                    (std::f32::consts::FRAC_PI_4, "SE"),
                    (std::f32::consts::FRAC_PI_2, "L"),
                    (std::f32::consts::FRAC_PI_4 * 3.0, "NE"),
                ];

                for (ang, label) in dirs {
                    let delta = wrap_angle(ang - fwd_angle);
                    if delta.abs() <= fov_span * 0.5 {
                        let sx = rect.center().x + (delta / (fov_span * 0.5)) * (w * 0.45);
                        let col = if label == "N" { uistyle::ACCENT } else { uistyle::TEXT_PRIMARY };
                        let size = if label.len() == 1 { 13.0 } else { 10.5 };
                        painter.text(
                            pos2(sx, rect.center().y),
                            egui::Align2::CENTER_CENTER,
                            label,
                            egui::FontId::proportional(size),
                            col,
                        );
                    }
                }

                // Inimigos muito próximos na bússola (até 35m, cap 24 marcadores)
                let mut compass_enemy_count = 0usize;
                for enemy in enemies {
                    if !enemy.is_alive() {
                        continue;
                    }
                    let d = Vec3::new(enemy.position.x - player_pos.x, 0.0, enemy.position.z - player_pos.z);
                    let d2 = d.length_squared();
                    if d2 > 35.0 * 35.0 || d2 < 0.25 {
                        continue;
                    }
                    let ang = d.x.atan2(d.z);
                    let delta = wrap_angle(ang - fwd_angle);
                    if delta.abs() <= fov_span * 0.5 {
                        let sx = rect.center().x + (delta / (fov_span * 0.5)) * (w * 0.45);
                        painter.circle_filled(pos2(sx, rect.bottom() - 5.0), 2.8, Color32::from_rgb(235, 75, 65));
                        compass_enemy_count += 1;
                        if compass_enemy_count >= 24 {
                            break;
                        }
                    }
                }

                // Waypoint personalizado na bússola
                if let Some(wp) = self.waypoint {
                    let d = Vec3::new(wp.x - player_pos.x, 0.0, wp.z - player_pos.z);
                    let dist = d.length();
                    let ang = d.x.atan2(d.z);
                    let delta = wrap_angle(ang - fwd_angle).clamp(-fov_span * 0.47, fov_span * 0.47);
                    let sx = rect.center().x + (delta / (fov_span * 0.5)) * (w * 0.45);
                    let cy = rect.top() + 8.0;
                    let diamond = vec![
                        pos2(sx, cy - 4.5),
                        pos2(sx + 4.5, cy),
                        pos2(sx, cy + 4.5),
                        pos2(sx - 4.5, cy),
                    ];
                    painter.add(egui::Shape::convex_polygon(
                        diamond,
                        Color32::from_rgb(70, 225, 255),
                        Stroke::new(1.0_f32, Color32::WHITE),
                    ));
                    painter.text(
                        pos2(sx, rect.bottom() - 7.0),
                        egui::Align2::CENTER_CENTER,
                        format!("{:.0}m", dist),
                        egui::FontId::proportional(10.0),
                        Color32::from_rgb(150, 235, 255),
                    );
                }

                // Alvo da Quest ativa na bússola (ou NPC de entrega se concluída)
                if let Some(q) = quest {
                    let q_pos = if q.is_completed() {
                        npcs.get(q.npc_index).map(|n| n.pos)
                    } else {
                        q.target_spawn_pos
                    };
                    if let Some(target) = q_pos {
                        let d = Vec3::new(target.x - player_pos.x, 0.0, target.z - player_pos.z);
                        let dist = d.length();
                        let ang = d.x.atan2(d.z);
                        let delta = wrap_angle(ang - fwd_angle).clamp(-fov_span * 0.47, fov_span * 0.47);
                        let sx = rect.center().x + (delta / (fov_span * 0.5)) * (w * 0.45);
                        let cy = rect.top() + 8.0;
                        let gold = Color32::from_rgb(248, 212, 72);
                        painter.circle_filled(pos2(sx, cy), 4.5, gold);
                        painter.circle_stroke(pos2(sx, cy), 4.5, Stroke::new(1.0_f32, Color32::WHITE));
                        painter.text(
                            pos2(sx, rect.bottom() - 7.0),
                            egui::Align2::CENTER_CENTER,
                            format!("! {:.0}m", dist),
                            egui::FontId::proportional(10.0),
                            gold,
                        );
                    }
                }
            });
        let _ = assets;
    }

    /// Minimapa na HUD (canto inferior esquerdo, janela de 55m de raio)
    pub fn draw_radial_hud(
        &mut self,
        ctx: &egui::Context,
        assets: &UiAssets,
        player_pos: Vec3,
        player_level: u32,
        cam_fwd_xz: Vec3,
        enemies: &[EnemyObject],
        items: &[ItemObject],
        npcs: &[NPCObject],
    ) {
        let screen = ctx.screen_rect();
        let size = 156.0;
        let x = 18.0;
        let y = screen.height() - size - 18.0;
        let panel_rect = Rect::from_min_size(pos2(x, y), EguiVec2::new(size, size));
        let inner = panel_rect.shrink(6.0);
        let cx = inner.center().x;
        let cy = inner.center().y;
        let half_px = inner.width() * 0.5;
        let range_m = 55.0;

        let tex_id = self.ensure_texture(ctx).map(|t| t.id());

        egui::Area::new(egui::Id::new("hud_minimap_area"))
            .fixed_pos(panel_rect.min)
            .interactable(false)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.set_min_size(panel_rect.size());
                assets.paint_panel(ui, panel_rect, Color32::from_rgb(38, 46, 62));
                let painter = ui.painter();
                painter.rect_filled(inner, 4.0, Color32::from_rgb(18, 28, 20));

                // Desenha recorte da textura assada centrada no jogador
                if let Some(tid) = tex_id {
                    let half_world = self.world_size * 0.5;
                    let u0 = ((player_pos.x - range_m + half_world) / self.world_size).clamp(0.0, 1.0);
                    let u1 = ((player_pos.x + range_m + half_world) / self.world_size).clamp(0.0, 1.0);
                    let v0 = ((player_pos.z - range_m + half_world) / self.world_size).clamp(0.0, 1.0);
                    let v1 = ((player_pos.z + range_m + half_world) / self.world_size).clamp(0.0, 1.0);
                    let uv = Rect::from_min_max(pos2(u0, v0), pos2(u1, v1));
                    painter.image(tid, inner, uv, Color32::WHITE);
                }

                let to_px = |wx: f32, wz: f32| -> Option<Pos2> {
                    let dx = wx - player_pos.x;
                    let dz = wz - player_pos.z;
                    if dx.abs() > range_m || dz.abs() > range_m {
                        return None;
                    }
                    let scale = half_px / range_m;
                    Some(pos2(cx + dx * scale, cy + dz * scale))
                };

                for it in items {
                    if let Some(p) = to_px(it.position.x, it.position.z) {
                        painter.circle_filled(p, 2.5, Color32::from_rgb(72, 175, 255));
                    }
                }

                let mut minimap_enemy_count = 0usize;
                for enemy in enemies {
                    if !enemy.is_alive() {
                        continue;
                    }
                    if let Some(p) = to_px(enemy.position.x, enemy.position.z) {
                        let col = Self::enemy_relative_color(enemy.level, player_level);
                        painter.circle_filled(p, 2.8, col);
                        minimap_enemy_count += 1;
                        if minimap_enemy_count >= 80 {
                            break;
                        }
                    }
                }

                for npc in npcs {
                    if let Some(p) = to_px(npc.pos.x, npc.pos.z) {
                        painter.circle_filled(p, 3.2, Color32::from_rgb(248, 212, 72));
                        painter.circle_stroke(p, 3.2, Stroke::new(0.8_f32, Color32::BLACK));
                    }
                }

                if let Some(wp) = self.waypoint {
                    if let Some(p) = to_px(wp.x, wp.z) {
                        let diamond = vec![
                            pos2(p.x, p.y - 4.5),
                            pos2(p.x + 4.5, p.y),
                            pos2(p.x, p.y + 4.5),
                            pos2(p.x - 4.5, p.y),
                        ];
                        painter.add(egui::Shape::convex_polygon(
                            diamond,
                            Color32::from_rgb(70, 225, 255),
                            Stroke::new(1.0_f32, Color32::WHITE),
                        ));
                    }
                }

                // Seta direcional do jogador no centro
                let dir = Vec2::new(cam_fwd_xz.x, cam_fwd_xz.z).normalize_or_zero();
                let perp = Vec2::new(-dir.y, dir.x);
                let tip = pos2(cx + dir.x * 7.5, cy + dir.y * 7.5);
                let left = pos2(cx - dir.x * 4.5 + perp.x * 4.5, cy - dir.y * 4.5 + perp.y * 4.5);
                let right = pos2(cx - dir.x * 4.5 - perp.x * 4.5, cy - dir.y * 4.5 - perp.y * 4.5);
                painter.add(egui::Shape::convex_polygon(
                    vec![tip, left, right],
                    Color32::from_rgb(100, 200, 255),
                    Stroke::new(1.0_f32, Color32::WHITE),
                ));

                painter.rect_stroke(inner, 4.0, Stroke::new(1.2_f32, uistyle::BORDER), egui::StrokeKind::Inside);
                painter.text(
                    pos2(cx, inner.top() + 8.0),
                    egui::Align2::CENTER_CENTER,
                    "N",
                    egui::FontId::proportional(11.0),
                    uistyle::ACCENT,
                );
                painter.text(
                    pos2(inner.right() - 6.0, inner.bottom() - 6.0),
                    egui::Align2::RIGHT_BOTTOM,
                    "[M]",
                    egui::FontId::proportional(10.0),
                    uistyle::TEXT_MUTED,
                );
            });
    }

    /// Mapa Mundi completo (tecla M) com zoom no scroll, navegação (pan) com mouse, tooltips e Waypoint
    pub fn draw_full_map(
        &mut self,
        ctx: &egui::Context,
        assets: &UiAssets,
        player_pos: Vec3,
        player_level: u32,
        cam_fwd_xz: Vec3,
        enemies: &[EnemyObject],
        items: &[ItemObject],
        npcs: &[NPCObject],
    ) {
        let screen = ctx.screen_rect();
        let map_size = (screen.height() - 150.0)
            .min(screen.width() - 120.0)
            .clamp(320.0, 620.0);
        let pad = 24.0;
        let panel_w = map_size + pad * 2.0;
        let panel_h = map_size + 108.0;
        let panel_rect = Rect::from_center_size(screen.center(), EguiVec2::new(panel_w, panel_h));

        // Backdrop escuro
        let bg_painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Middle,
            egui::Id::new("world_map_backdrop"),
        ));
        bg_painter.rect_filled(screen, 0.0, uistyle::OVERLAY_DARK);

        let tex_id = self.ensure_texture(ctx).map(|t| t.id());

        egui::Area::new(egui::Id::new("world_map_window"))
            .fixed_pos(panel_rect.min)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.set_min_size(panel_rect.size());
                ui.set_max_size(panel_rect.size());
                assets.paint_panel(ui, panel_rect, Color32::from_rgb(38, 46, 62));

                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(panel_rect.shrink(16.0)), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("MAPA DO MUNDO (M)")
                                .size(19.0)
                                .strong()
                                .color(uistyle::ACCENT),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if assets.button(ui, [72.0, 26.0], "Fechar") {
                                self.is_open = false;
                            }
                            if assets.button(ui, [96.0, 26.0], "Reset Zoom") {
                                self.reset_view();
                            }
                            if assets.button(ui, [72.0, 26.0], "Player") {
                                self.map_pan = Vec2::new(player_pos.x, player_pos.z);
                                self.clamp_pan();
                            }
                            if self.waypoint.is_some()
                                && assets.button(ui, [126.0, 26.0], "Limpar Marcador")
                            {
                                self.waypoint = None;
                            }
                        });
                    });

                    assets.draw_divider(ui, map_size);
                    ui.add_space(4.0);

                    let (map_rect, response) =
                        ui.allocate_exact_size(EguiVec2::splat(map_size), Sense::click_and_drag());

                    // Zoom no scroll do mouse ancorado no cursor
                    if response.hovered() {
                        let scroll_y = ctx.input(|i| i.raw_scroll_delta.y);
                        if scroll_y.abs() > 0.01 {
                            let norm_cursor = response.hover_pos().map(|p| {
                                Vec2::new(
                                    ((p.x - map_rect.left()) / map_size).clamp(0.0, 1.0),
                                    ((p.y - map_rect.top()) / map_size).clamp(0.0, 1.0),
                                )
                            });
                            self.handle_zoom(scroll_y, norm_cursor);
                        }
                    }

                    let view_size = self.world_size / self.map_zoom;
                    let view_half = view_size * 0.5;

                    // Navegação (pan) arrastando com o botão esquerdo do mouse
                    if response.dragged_by(egui::PointerButton::Primary) {
                        let delta = response.drag_delta();
                        self.map_pan.x -= (delta.x / map_size) * view_size;
                        self.map_pan.y -= (delta.y / map_size) * view_size;
                        self.clamp_pan();
                    }

                    // Botão direito cria ou remove Waypoint (sem conflitar com arrastar)
                    if response.secondary_clicked() {
                        if let Some(pos) = response.interact_pointer_pos() {
                            let click_wx =
                                self.map_pan.x + ((pos.x - map_rect.left()) / map_size - 0.5) * view_size;
                            let click_wz =
                                self.map_pan.y + ((pos.y - map_rect.top()) / map_size - 0.5) * view_size;

                            if let Some(wp) = self.waypoint {
                                let wpx = map_rect.left()
                                    + ((wp.x - self.map_pan.x) / view_size + 0.5) * map_size;
                                let wpy = map_rect.top()
                                    + ((wp.z - self.map_pan.y) / view_size + 0.5) * map_size;
                                if (pos.x - wpx).abs() <= 12.0 && (pos.y - wpy).abs() <= 12.0 {
                                    self.waypoint = None;
                                } else {
                                    self.waypoint = Some(Vec3::new(click_wx, 0.0, click_wz));
                                }
                            } else {
                                self.waypoint = Some(Vec3::new(click_wx, 0.0, click_wz));
                            }
                        }
                    }

                    let min_wx = self.map_pan.x - view_half;
                    let max_wx = self.map_pan.x + view_half;
                    let min_wz = self.map_pan.y - view_half;
                    let max_wz = self.map_pan.y + view_half;

                    let painter = ui.painter_at(map_rect);
                    painter.rect_filled(map_rect, 4.0, Color32::from_rgb(20, 34, 22));

                    if let Some(tid) = tex_id {
                        let half_w = self.world_size * 0.5;
                        let u0 = ((min_wx + half_w) / self.world_size).clamp(0.0, 1.0);
                        let u1 = ((max_wx + half_w) / self.world_size).clamp(0.0, 1.0);
                        let v0 = ((min_wz + half_w) / self.world_size).clamp(0.0, 1.0);
                        let v1 = ((max_wz + half_w) / self.world_size).clamp(0.0, 1.0);
                        painter.image(tid, map_rect, Rect::from_min_max(pos2(u0, v0), pos2(u1, v1)), Color32::WHITE);
                    }

                    let world_to_map = |wx: f32, wz: f32| -> Option<Pos2> {
                        if wx < min_wx || wx > max_wx || wz < min_wz || wz > max_wz {
                            return None;
                        }
                        let sx = map_rect.left() + ((wx - min_wx) / view_size) * map_size;
                        let sy = map_rect.top() + ((wz - min_wz) / view_size) * map_size;
                        Some(pos2(sx, sy))
                    };

                    let hover_pos = response.hover_pos();
                    let mut tooltip: Option<String> = None;
                    let hover_r = 9.0;

                    for it in items {
                        if let Some(p) = world_to_map(it.position.x, it.position.z) {
                            painter.circle_filled(p, 4.0, Color32::from_rgb(72, 175, 255));
                            painter.circle_stroke(p, 4.0, Stroke::new(1.0_f32, Color32::WHITE));
                            if let Some(hp) = hover_pos {
                                if hp.distance(p) <= hover_r {
                                    tooltip = Some(it.item_type.name().to_string());
                                }
                            }
                        }
                    }

                    let mut fullmap_enemy_count = 0usize;
                    for enemy in enemies {
                        if !enemy.is_alive() {
                            continue;
                        }
                        if let Some(p) = world_to_map(enemy.position.x, enemy.position.z) {
                            let col = Self::enemy_relative_color(enemy.level, player_level);
                            painter.circle_filled(p, 4.0, col);
                            painter.circle_stroke(p, 4.0, Stroke::new(1.0_f32, Color32::from_rgb(20, 20, 20)));
                            if let Some(hp) = hover_pos {
                                if hp.distance(p) <= hover_r {
                                    tooltip = Some(format!("{} [Nv.{}]", enemy.name, enemy.level));
                                }
                            }
                            fullmap_enemy_count += 1;
                            if fullmap_enemy_count >= 120 {
                                break;
                            }
                        }
                    }

                    for npc in npcs {
                        if let Some(p) = world_to_map(npc.pos.x, npc.pos.z) {
                            painter.circle_filled(p, 4.8, Color32::from_rgb(248, 212, 72));
                            painter.circle_stroke(p, 4.8, Stroke::new(1.2_f32, Color32::WHITE));
                            if let Some(hp) = hover_pos {
                                if hp.distance(p) <= hover_r + 1.0 {
                                    tooltip = Some(format!("NPC: {}", npc.name));
                                }
                            }
                        }
                    }

                    if let Some(wp) = self.waypoint {
                        if let Some(p) = world_to_map(wp.x, wp.z) {
                            let diamond = vec![
                                pos2(p.x, p.y - 6.0),
                                pos2(p.x + 6.0, p.y),
                                pos2(p.x, p.y + 6.0),
                                pos2(p.x - 6.0, p.y),
                            ];
                            painter.add(egui::Shape::convex_polygon(
                                diamond,
                                Color32::from_rgb(70, 225, 255),
                                Stroke::new(1.4_f32, Color32::WHITE),
                            ));
                            if let Some(hp) = hover_pos {
                                if hp.distance(p) <= hover_r + 2.0 {
                                    tooltip = Some(format!("Marcador ({:.0}, {:.0})", wp.x, wp.z));
                                }
                            }
                        }
                    }

                    if let Some(p) = world_to_map(player_pos.x, player_pos.z) {
                        let dir = Vec2::new(cam_fwd_xz.x, cam_fwd_xz.z).normalize_or_zero();
                        let perp = Vec2::new(-dir.y, dir.x);
                        let tip = pos2(p.x + dir.x * 9.0, p.y + dir.y * 9.0);
                        let left = pos2(p.x - dir.x * 5.5 + perp.x * 5.5, p.y - dir.y * 5.5 + perp.y * 5.5);
                        let right = pos2(p.x - dir.x * 5.5 - perp.x * 5.5, p.y - dir.y * 5.5 - perp.y * 5.5);
                        painter.add(egui::Shape::convex_polygon(
                            vec![tip, left, right],
                            Color32::from_rgb(100, 200, 255),
                            Stroke::new(1.4_f32, Color32::WHITE),
                        ));
                        if let Some(hp) = hover_pos {
                            if hp.distance(p) <= 11.0 {
                                tooltip = Some("Você (Player)".to_string());
                            }
                        }
                    }

                    // Pontos cardeais
                    painter.text(
                        pos2(map_rect.center().x, map_rect.top() + 12.0),
                        egui::Align2::CENTER_CENTER,
                        "NORTE",
                        egui::FontId::proportional(12.0),
                        uistyle::ACCENT,
                    );
                    painter.text(
                        pos2(map_rect.center().x, map_rect.bottom() - 12.0),
                        egui::Align2::CENTER_CENTER,
                        "SUL",
                        egui::FontId::proportional(12.0),
                        uistyle::TEXT_PRIMARY,
                    );
                    painter.text(
                        pos2(map_rect.left() + 12.0, map_rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        "OESTE",
                        egui::FontId::proportional(12.0),
                        uistyle::TEXT_PRIMARY,
                    );
                    painter.text(
                        pos2(map_rect.right() - 12.0, map_rect.center().y),
                        egui::Align2::RIGHT_CENTER,
                        "LESTE",
                        egui::FontId::proportional(12.0),
                        uistyle::TEXT_PRIMARY,
                    );

                    painter.rect_stroke(
                        map_rect,
                        4.0,
                        Stroke::new(1.5_f32, uistyle::BORDER),
                        egui::StrokeKind::Inside,
                    );

                    if let (Some(tip), Some(hp)) = (tooltip, hover_pos) {
                        let tip_rect = Rect::from_min_size(
                            pos2(hp.x + 12.0, hp.y - 24.0),
                            EguiVec2::new((tip.len() as f32 * 8.0 + 18.0).max(90.0), 22.0),
                        );
                        painter.rect_filled(tip_rect, 4.0, Color32::from_rgba_unmultiplied(12, 16, 24, 240));
                        painter.rect_stroke(tip_rect, 4.0, Stroke::new(1.0_f32, uistyle::ACCENT), egui::StrokeKind::Inside);
                        painter.text(
                            tip_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            tip,
                            egui::FontId::proportional(12.0),
                            uistyle::TEXT_PRIMARY,
                        );
                    }

                    ui.add_space(4.0);
                    ui.centered_and_justified(|ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "Zoom: {:.1}x (Scroll) | Arraste Esq: Navegar | Clique Dir: Marcador | Área: {:.0}x{:.0}m",
                                self.map_zoom, self.world_size, self.world_size
                            ))
                            .size(12.0)
                            .color(uistyle::TEXT_MUTED),
                        );
                    });
                });
            });
    }
}

fn wrap_angle(mut a: f32) -> f32 {
    while a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    }
    while a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    a
}
