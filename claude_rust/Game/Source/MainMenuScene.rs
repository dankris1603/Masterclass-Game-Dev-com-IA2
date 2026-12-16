#![allow(dead_code)]

use egui::{Align2, RichText};
use glam::{Mat4, Vec3};

use crate::camera::Camera;
use crate::menu_action::MenuAction;
use crate::user_interface::{UiAssets, uistyle};

pub struct MainMenuScene {
    pub camera: Camera,
    pub orbit_angle: f32,
    pub sun_direction: Vec3,
}

impl MainMenuScene {
    pub fn new(aspect_ratio: f32) -> Self {
        let mut camera = Camera::default();
        camera.aspect_ratio = aspect_ratio;
        Self {
            camera,
            orbit_angle: 0.0,
            sun_direction: Vec3::new(-0.45, -0.8, -0.35).normalize(),
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.orbit_angle += dt * 0.35;
        let radius = 8.5;
        let center = Vec3::new(0.0, 2.0, 0.0);
        self.camera.target = center;
        self.camera.position = Vec3::new(
            self.orbit_angle.sin() * radius,
            center.y + 3.2,
            self.orbit_angle.cos() * radius,
        );
    }

    pub fn cube_model_matrix(&self) -> Mat4 {
        Mat4::from_translation(Vec3::new(0.0, 2.0, 0.0))
    }

    pub fn draw_ui(&self, ctx: &egui::Context, ui_assets: &UiAssets) -> MenuAction {
        let mut action = MenuAction::None;

        egui::Window::new("main_menu_panel")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .frame(egui::Frame::NONE)
            .anchor(Align2::CENTER_CENTER, [0.0, -10.0])
            .fixed_size([340.0, 300.0])
            .show(ctx, |ui| {
                let panel_rect = ui.max_rect();
                ui_assets.paint_panel(ui, panel_rect, egui::Color32::from_rgb(38, 46, 62));

                ui.add_space(24.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("OPEN WORLD RPG")
                            .size(34.0)
                            .strong()
                            .color(uistyle::TEXT_PRIMARY),
                    );
                    ui.add_space(6.0);
                    ui_assets.draw_divider(ui, 240.0);
                    ui.add_space(18.0);

                    if ui_assets.button(ui, [220.0, 42.0], "Jogar") {
                        action = MenuAction::StartGame;
                    }
                    ui.add_space(10.0);
                    if ui_assets.button(ui, [220.0, 42.0], "Configurações") {
                        action = MenuAction::OpenSettings;
                    }
                    ui.add_space(10.0);
                    if ui_assets.button(ui, [220.0, 42.0], "Sair") {
                        action = MenuAction::ExitGame;
                    }
                });
            });

        egui::Area::new(egui::Id::new("main_menu_credits"))
            .anchor(Align2::LEFT_BOTTOM, [16.0, -14.0])
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(format!("Tio Dani  |  Build v{}", env!("CARGO_PKG_VERSION")))
                        .size(13.0)
                        .color(uistyle::TEXT_MUTED),
                );
            });

        action
    }
}
