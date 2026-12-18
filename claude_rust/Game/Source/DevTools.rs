#![allow(dead_code)]

use egui::{Align2, Color32, RichText};
use glam::Vec3;

use crate::game_objects::terrain_object::TerrainObject;
use crate::render_culling::{OptConfig, RenderStats};
use crate::scene::Scene;
use crate::user_interface::uistyle;

pub struct PerfMonitor {
    pub enabled: bool,
    pub fps: f32,
    pub frame_ms: f32,
    pub update_ms: f32,
    pub ui_ms: f32,
    pub render_ms: f32,
    accum_dt: f32,
    accum_frames: u32,
}

impl Default for PerfMonitor {
    fn default() -> Self {
        Self {
            enabled: true,
            fps: 0.0,
            frame_ms: 0.0,
            update_ms: 0.0,
            ui_ms: 0.0,
            render_ms: 0.0,
            accum_dt: 0.0,
            accum_frames: 0,
        }
    }
}

impl PerfMonitor {
    pub fn record(&mut self, raw_dt: f32, update_ms: f32, ui_ms: f32, render_ms: f32) {
        let alpha = 0.12;
        let total_ms = raw_dt * 1000.0;
        self.frame_ms = if self.frame_ms == 0.0 {
            total_ms
        } else {
            self.frame_ms + (total_ms - self.frame_ms) * alpha
        };
        self.update_ms = if self.update_ms == 0.0 {
            update_ms
        } else {
            self.update_ms + (update_ms - self.update_ms) * alpha
        };
        self.ui_ms = if self.ui_ms == 0.0 {
            ui_ms
        } else {
            self.ui_ms + (ui_ms - self.ui_ms) * alpha
        };
        self.render_ms = if self.render_ms == 0.0 {
            render_ms
        } else {
            self.render_ms + (render_ms - self.render_ms) * alpha
        };

        self.accum_dt += raw_dt;
        self.accum_frames += 1;
        if self.accum_dt >= 0.25 {
            self.fps = self.accum_frames as f32 / self.accum_dt.max(1e-4);
            self.accum_dt = 0.0;
            self.accum_frames = 0;
        }
    }
}

pub struct DevToolsState {
    pub show_player_editor: bool,
    pub show_opt_panel: bool,
    pub perf: PerfMonitor,
    pub opt_config: OptConfig,
    pub render_stats: RenderStats,
    pub tp_x: f32,
    pub tp_y: f32,
    pub tp_z: f32,
}

impl Default for DevToolsState {
    fn default() -> Self {
        Self {
            show_player_editor: false,
            show_opt_panel: false,
            perf: PerfMonitor::default(),
            opt_config: OptConfig::default(),
            render_stats: RenderStats::default(),
            tp_x: 0.0,
            tp_y: 2.0,
            tp_z: 0.0,
        }
    }
}

impl DevToolsState {
    pub fn sync_position_fields(&mut self, scene: &Scene) {
        let p = scene.player.position(&scene.physics);
        self.tp_x = (p.x * 10.0).round() / 10.0;
        self.tp_y = (p.y * 10.0).round() / 10.0;
        self.tp_z = (p.z * 10.0).round() / 10.0;
    }

    pub fn draw_perf_overlay(&self, ctx: &egui::Context, scene: &Scene) {
        if !self.perf.enabled {
            return;
        }

        let pos = scene.player.position(&scene.physics);
        let alive_enemies = scene.enemies.iter().filter(|e| e.is_alive()).count();

        egui::Window::new("dev_perf_monitor")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .interactable(false)
            .anchor(Align2::RIGHT_TOP, [-14.0, 96.0])
            .frame(
                egui::Frame::NONE
                    .fill(Color32::from_rgba_unmultiplied(14, 18, 26, 200))
                    .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(65, 110, 170)))
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::symmetric(12, 8)),
            )
            .show(ctx, |ui| {
                let fps_color = if self.perf.fps >= 55.0 {
                    Color32::from_rgb(100, 230, 140)
                } else if self.perf.fps >= 30.0 {
                    Color32::from_rgb(245, 200, 90)
                } else {
                    Color32::from_rgb(240, 95, 95)
                };

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("DEV PERF | {:.0} FPS", self.perf.fps))
                            .size(13.0)
                            .strong()
                            .color(fps_color),
                    );
                    ui.label(
                        RichText::new(format!("({:.2} ms)", self.perf.frame_ms))
                            .size(12.0)
                            .color(uistyle::TEXT_MUTED),
                    );
                });

                let cpu_measured = (self.perf.update_ms + self.perf.ui_ms + self.perf.render_ms).max(0.01);
                let draw_bar = |ui: &mut egui::Ui, label: &str, ms: f32, col: Color32| {
                    let pct = ((ms / cpu_measured) * 100.0).clamp(0.0, 100.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("{:<13} {:>5.2} ms ({:>2.0}%)", label, ms, pct))
                                .size(11.5)
                                .monospace()
                                .color(uistyle::TEXT_PRIMARY),
                        );
                    });
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(215.0, 4.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 2.0, Color32::from_rgb(28, 34, 46));
                    let fill_rect = egui::Rect::from_min_size(
                        rect.min,
                        egui::vec2(rect.width() * (pct / 100.0), rect.height()),
                    );
                    ui.painter().rect_filled(fill_rect, 2.0, col);
                };

                draw_bar(ui, "Update+Fis:", self.perf.update_ms, Color32::from_rgb(90, 195, 130));
                draw_bar(ui, "UI (egui):", self.perf.ui_ms, Color32::from_rgb(235, 185, 80));
                draw_bar(ui, "Render GPU:", self.perf.render_ms, Color32::from_rgb(95, 165, 245));

                ui.add_space(4.0);
                let s = self.render_stats;
                ui.label(
                    RichText::new(format!(
                        "DrawCalls: {} | Nat: {}/{} (BB:{}) | Mobs: {}/{}",
                        s.draw_calls,
                        s.nature_visible,
                        s.nature_total,
                        s.billboard_count,
                        s.enemies_visible,
                        s.enemies_total
                    ))
                    .size(11.0)
                    .color(uistyle::TEXT_PRIMARY),
                );
                ui.label(
                    RichText::new(format!(
                        "CSM: [{}, {}, {}] | Pos: ({:.0}, {:.0}, {:.0})",
                        s.shadow_cascades[0],
                        s.shadow_cascades[1],
                        s.shadow_cascades[2],
                        pos.x,
                        pos.y,
                        pos.z,
                    ))
                    .size(11.0)
                    .color(uistyle::TEXT_MUTED),
                );
                let _ = alive_enemies;
                ui.label(
                    RichText::new("F2: Player | F3: Perf | F7: Otimizações | F4-F6: Cheats")
                        .size(10.5)
                        .color(Color32::from_rgb(130, 175, 235)),
                );
            });
    }

    pub fn draw_player_editor(&mut self, ctx: &egui::Context, scene: &mut Scene) {
        if !self.show_player_editor {
            return;
        }

        egui::Window::new("DEV — Editor do Player (F2)")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::LEFT_CENTER, [16.0, 0.0])
            .default_width(330.0)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("Atalhos: F4 Curar | F5 +1 Nível | F6 +100 Ouro")
                        .size(11.5)
                        .color(uistyle::ACCENT),
                );
                ui.separator();

                // Cheats / Modos de Debug
                ui.horizontal(|ui| {
                    ui.checkbox(&mut scene.player.god_mode, "Imortal (Sem Dano)");
                    let mut no_collision = !scene.player.collision_enabled;
                    if ui
                        .checkbox(&mut no_collision, "Desativar Colisão")
                        .changed()
                    {
                        scene
                            .player
                            .set_collision_enabled(&mut scene.physics, !no_collision);
                    }
                });
                ui.separator();

                // Nível
                ui.horizontal(|ui| {
                    ui.label(format!("Nível: {}", scene.player.level));
                    if ui.button("-1").clicked() {
                        scene.player.set_level_clamped(scene.player.level.saturating_sub(1));
                    }
                    if ui.button("+1").clicked() {
                        scene.player.set_level_clamped(scene.player.level + 1);
                        scene.player.hp = scene.player.max_hp;
                    }
                    if ui.button("+5").clicked() {
                        scene.player.set_level_clamped(scene.player.level + 5);
                        scene.player.hp = scene.player.max_hp;
                    }
                    if ui.button("Nv.1").clicked() {
                        scene.player.set_level_clamped(1);
                        scene.player.hp = scene.player.max_hp;
                    }
                });

                // Vida (HP)
                let max_hp = scene.player.max_hp.max(1.0);
                ui.add(egui::Slider::new(&mut scene.player.hp, 1.0..=max_hp).text("HP"));
                ui.horizontal(|ui| {
                    if ui.button("Curar 100%").clicked() {
                        scene.player.hp = scene.player.max_hp;
                        scene.player.death_respawn_timer = 0.0;
                    }
                    if ui.button("1 HP").clicked() {
                        scene.player.hp = 1.0;
                    }
                });

                // XP
                let max_xp = (scene.player.xp_to_next - 1.0).max(1.0);
                ui.add(egui::Slider::new(&mut scene.player.xp, 0.0..=max_xp).text("XP"));
                if ui.button("+50 XP").clicked() {
                    scene.player.gain_xp(50.0);
                }

                // Ouro
                ui.horizontal(|ui| {
                    ui.label("Ouro:");
                    ui.add(egui::DragValue::new(&mut scene.player.coins).speed(5));
                    if ui.button("+100").clicked() {
                        scene.player.coins = scene.player.coins.saturating_add(100);
                    }
                    if ui.button("+1000").clicked() {
                        scene.player.coins = scene.player.coins.saturating_add(1000);
                    }
                    if ui.button("0").clicked() {
                        scene.player.coins = 0;
                    }
                });

                ui.separator();
                ui.label(RichText::new("Teleporte / Posição").strong().color(uistyle::ACCENT));
                ui.horizontal(|ui| {
                    ui.label("X:");
                    ui.add(egui::DragValue::new(&mut self.tp_x).speed(0.5));
                    ui.label("Y:");
                    ui.add(egui::DragValue::new(&mut self.tp_y).speed(0.5));
                    ui.label("Z:");
                    ui.add(egui::DragValue::new(&mut self.tp_z).speed(0.5));
                });
                ui.horizontal(|ui| {
                    if ui.button("Teleportar").clicked() {
                        scene
                            .player
                            .teleport(&mut scene.physics, Vec3::new(self.tp_x, self.tp_y, self.tp_z));
                    }
                    if ui.button("Puxar Pos Atual").clicked() {
                        self.sync_position_fields(scene);
                    }
                });

                ui.add_space(4.0);
                let presets = [
                    ("Clareira (0, 0)", 0.0_f32, 0.0_f32),
                    ("Pinheiros (-20, -24)", -20.0, -24.0),
                    ("Outono (+36, +6)", 36.0, 6.0),
                    ("Zona Seca (-38, -36)", -38.0, -36.0),
                    ("Fim Trilha (+22, +48)", 22.0, 48.0),
                ];
                ui.horizontal_wrapped(|ui| {
                    for (label, px, pz) in presets {
                        if ui.button(label).clicked() {
                            let py = TerrainObject::height_at(px, pz) + 1.4;
                            self.tp_x = px;
                            self.tp_y = py;
                            self.tp_z = pz;
                            scene.player.teleport(&mut scene.physics, Vec3::new(px, py, pz));
                        }
                    }
                });
            });
    }

    pub fn draw_opt_panel(&mut self, ctx: &egui::Context) {
        if !self.show_opt_panel {
            return;
        }

        egui::Window::new("DEV — Otimizações (F7)")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::RIGHT_CENTER, [-16.0, 0.0])
            .default_width(320.0)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("Ative/desative em tempo real e compare no Perf (F3)")
                        .size(11.5)
                        .color(uistyle::ACCENT),
                );
                ui.separator();

                ui.checkbox(
                    &mut self.opt_config.cpu_anim_culling,
                    "CPU Anim Culling + Rayon (Mobs)",
                );
                ui.checkbox(
                    &mut self.opt_config.frustum_culling,
                    "Frustum Culling (Câmera + Sombras)",
                );
                ui.checkbox(
                    &mut self.opt_config.distance_culling,
                    "Distance Culling (Props/Objetos)",
                );
                if self.opt_config.distance_culling {
                    ui.indent("dist_cull_cfg", |ui| {
                        ui.add(
                            egui::Slider::new(&mut self.opt_config.prop_cull_dist, 20.0..=150.0)
                                .text("Props (m)"),
                        );
                        ui.add(
                            egui::Slider::new(&mut self.opt_config.cull_dist, 50.0..=260.0)
                                .text("Máx. (m)"),
                        );
                        ui.add(
                            egui::Slider::new(&mut self.opt_config.mob_cull_dist, 15.0..=360.0)
                                .text("Mobs (m)"),
                        );
                    });
                }
                ui.checkbox(
                    &mut self.opt_config.gpu_instancing,
                    "GPU Instancing (Natureza)",
                );
                ui.checkbox(
                    &mut self.opt_config.shadow_cascades,
                    "3 Shadow Cascades (CSM 22/65/160m)",
                );
                ui.add_enabled_ui(self.opt_config.shadow_cascades, |ui| {
                    ui.checkbox(
                        &mut self.opt_config.shadow_smart_culling,
                        "Cascade Size/Overlap Culling",
                    );
                });
                ui.checkbox(
                    &mut self.opt_config.billboards,
                    "Billboards de 4 Vistas (LOD Árvores)",
                );
                if self.opt_config.billboards {
                    ui.indent("bb_cfg", |ui| {
                        ui.add(
                            egui::Slider::new(&mut self.opt_config.billboard_dist, 20.0..=140.0)
                                .text("Billboard (m)"),
                        );
                        ui.checkbox(&mut self.opt_config.mipmaps, "Mipmaps (Atlas)");
                    });
                }
                ui.checkbox(
                    &mut self.opt_config.grass_compute,
                    "Grama Procedural (Compute + Dither)",
                );
                ui.checkbox(
                    &mut self.opt_config.pbr_reflections,
                    "Reflexos PBR (Especular + IBL)",
                );
                ui.add(
                    egui::Slider::new(&mut self.opt_config.wind_speed, 0.0..=3.0)
                        .text("Velocidade do Vento"),
                );

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("Ligar Todas").clicked() {
                        self.opt_config.set_all(true);
                    }
                    if ui.button("Desligar Todas (Baseline)").clicked() {
                        self.opt_config.set_all(false);
                    }
                });

                ui.separator();
                let s = self.render_stats;
                ui.label(
                    RichText::new(format!(
                        "Draw Calls: {}  |  FPS: {:.0} ({:.2} ms)",
                        s.draw_calls, self.perf.fps, self.perf.frame_ms
                    ))
                    .size(11.5)
                    .monospace()
                    .color(uistyle::TEXT_PRIMARY),
                );
                ui.label(
                    RichText::new(format!(
                        "Natureza visível: {}/{} | Mobs: {}/{} | Itens: {}/{}",
                        s.nature_visible,
                        s.nature_total,
                        s.enemies_visible,
                        s.enemies_total,
                        s.items_visible,
                        s.items_total
                    ))
                    .size(11.0)
                    .color(uistyle::TEXT_MUTED),
                );
                ui.label(
                    RichText::new(format!(
                        "Shadow Cascades: C0={}  C1={}  C2={}",
                        s.shadow_cascades[0], s.shadow_cascades[1], s.shadow_cascades[2]
                    ))
                    .size(11.0)
                    .color(uistyle::TEXT_MUTED),
                );
            });
    }
}
