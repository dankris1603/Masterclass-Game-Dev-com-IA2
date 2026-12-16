#![allow(dead_code)]

use egui::{Align2, Color32, Pos2, Rect, RichText, Sense, Vec2};

use crate::game_settings::GameSettings;
use crate::menu_action::MenuAction;
use crate::user_interface::{UiAssets, uistyle};

pub struct SettingsMenuOutput {
    pub action: MenuAction,
    pub window_changed: bool,
    pub vsync_changed: bool,
}

fn styled_chip(ui: &mut egui::Ui, ui_assets: &UiAssets, size: [f32; 2], label: &str, selected: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::from(size), Sense::click());
    let tint = if selected {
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
        egui::FontId::proportional(13.5),
        if selected {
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
    format_fn: impl Fn(f32) -> String,
) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(150.0, 28.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(RichText::new(label).size(14.0).color(uistyle::TEXT_PRIMARY));
            },
        );

        let track_size = Vec2::new(165.0, 26.0);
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
        ui_assets.paint_nine_slice(ui, ui_assets.button_panel.as_ref(), rect, 10.0, 0.30, track_tint);

        let frac = ((*value - min) / (max - min).max(1e-5)).clamp(0.0, 1.0);
        let inner = rect.shrink2(Vec2::new(8.0, 7.0));
        let fill_w = (inner.width() * frac).max(0.0);
        if fill_w > 1.0 {
            let fill_rect = Rect::from_min_size(inner.min, Vec2::new(fill_w, inner.height()));
            ui.painter()
                .rect_filled(fill_rect, 4.0, Color32::from_rgb(84, 152, 236));
        }

        let knob_x = inner.left() + inner.width() * frac;
        let knob_rect = Rect::from_center_size(Pos2::new(knob_x, rect.center().y), Vec2::new(16.0, 22.0));
        let knob_tint = if response.dragged() || response.hovered() {
            Color32::from_rgb(130, 188, 255)
        } else {
            Color32::from_rgb(95, 160, 240)
        };
        ui_assets.paint_nine_slice(ui, ui_assets.button_panel.as_ref(), knob_rect, 6.0, 0.30, knob_tint);

        ui.add_space(6.0);
        ui.label(
            RichText::new(format_fn(*value))
                .size(13.5)
                .color(uistyle::ACCENT),
        );
    });
}

pub fn draw_settings_menu(
    ctx: &egui::Context,
    settings: &mut GameSettings,
    ui_assets: &UiAssets,
) -> SettingsMenuOutput {
    let mut action = MenuAction::None;
    let mut window_changed = false;
    let mut vsync_changed = false;

    egui::Window::new("settings_panel")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .frame(egui::Frame::NONE)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .fixed_size([460.0, 474.0])
        .show(ctx, |ui| {
            let panel_rect = ui.max_rect();
            ui_assets.paint_panel(ui, panel_rect, Color32::from_rgb(38, 46, 62));

            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(28, 22))
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("CONFIGURAÇÕES")
                                .size(22.0)
                                .strong()
                                .color(uistyle::TEXT_PRIMARY),
                        );
                        ui.add_space(4.0);
                        ui_assets.draw_divider(ui, 340.0);
                    });

                    ui.add_space(10.0);
                    ui.heading(RichText::new("Gráficos").color(uistyle::ACCENT));
                    ui.add_space(6.0);

                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            Vec2::new(150.0, 28.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.label(RichText::new("Tela Cheia:").size(14.0).color(uistyle::TEXT_PRIMARY));
                            },
                        );
                        let label = if settings.fullscreen { "Ligado" } else { "Desligado" };
                        if styled_chip(ui, ui_assets, [110.0, 28.0], label, settings.fullscreen) {
                            settings.fullscreen = !settings.fullscreen;
                            window_changed = true;
                        }
                    });

                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            Vec2::new(150.0, 28.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.label(RichText::new("VSync:").size(14.0).color(uistyle::TEXT_PRIMARY));
                            },
                        );
                        let label = if settings.vsync { "Ligado" } else { "Desligado" };
                        if styled_chip(ui, ui_assets, [110.0, 28.0], label, settings.vsync) {
                            settings.vsync = !settings.vsync;
                            vsync_changed = true;
                        }
                    });

                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            Vec2::new(150.0, 28.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.label(RichText::new("Sombras:").size(14.0).color(uistyle::TEXT_PRIMARY));
                            },
                        );
                        let shadow_labels = ["Baixa", "Média", "Alta"];
                        for (idx, label) in shadow_labels.iter().enumerate() {
                            if styled_chip(
                                ui,
                                ui_assets,
                                [76.0, 28.0],
                                label,
                                settings.shadow_quality as usize == idx,
                            ) {
                                settings.shadow_quality = idx as u8;
                            }
                        }
                    });

                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            Vec2::new(150.0, 28.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.label(RichText::new("Resolução:").size(14.0).color(uistyle::TEXT_PRIMARY));
                            },
                        );
                        let presets = [(1280, 720), (1600, 900), (1920, 1080)];
                        for &(w, h) in &presets {
                            let label = format!("{}x{}", w, h);
                            let selected = settings.window_width == w && settings.window_height == h;
                            if styled_chip(ui, ui_assets, [78.0, 28.0], &label, selected) {
                                settings.window_width = w;
                                settings.window_height = h;
                                window_changed = true;
                            }
                        }
                    });

                    ui.add_space(12.0);
                    ui.heading(RichText::new("Gameplay").color(uistyle::ACCENT));
                    ui.add_space(4.0);
                    styled_slider(
                        ui,
                        ui_assets,
                        "Sensibilidade:",
                        &mut settings.mouse_sensitivity,
                        0.05,
                        0.50,
                        |v| format!("{:.2}", v),
                    );

                    ui.add_space(12.0);
                    ui.heading(RichText::new("Áudio").color(uistyle::ACCENT));
                    ui.add_space(4.0);
                    styled_slider(
                        ui,
                        ui_assets,
                        "Volume Geral:",
                        &mut settings.master_volume,
                        0.0,
                        1.0,
                        |v| format!("{:.0}%", v * 100.0),
                    );

                    ui.add_space(18.0);
                    ui.vertical_centered(|ui| {
                        if ui_assets.button(ui, [190.0, 38.0], "Voltar") {
                            action = MenuAction::CloseSettings;
                        }
                    });
                });
        });

    SettingsMenuOutput {
        action,
        window_changed,
        vsync_changed,
    }
}
