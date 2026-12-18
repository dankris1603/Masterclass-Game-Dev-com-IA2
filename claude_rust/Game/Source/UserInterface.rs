#![allow(dead_code)]

use std::fs;
use std::path::Path;

use egui::{
    Color32, ColorImage, CornerRadius, Rect, Sense, Stroke, TextureHandle, TextureOptions, Vec2,
    pos2,
};

use crate::texture_asset::TextureAsset;

pub mod uistyle {
    use super::*;

    pub const PANEL_BG: Color32 = Color32::from_rgba_premultiplied(18, 22, 30, 235);
    pub const OVERLAY_DARK: Color32 = Color32::from_rgba_premultiplied(8, 10, 14, 185);
    pub const BORDER: Color32 = Color32::from_rgb(88, 104, 130);
    pub const ACCENT: Color32 = Color32::from_rgb(76, 148, 235);
    pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(236, 240, 246);
    pub const TEXT_MUTED: Color32 = Color32::from_rgb(160, 172, 190);
    pub const DANGER: Color32 = Color32::from_rgb(214, 72, 72);
}

pub struct UiAssets {
    pub panel: Option<TextureHandle>,
    pub button_panel: Option<TextureHandle>,
    pub divider: Option<TextureHandle>,
    pub icon_sword: Option<TextureHandle>,
    pub icon_axe: Option<TextureHandle>,
    pub icon_potion: Option<TextureHandle>,
    pub icon_ranger_armor: Option<TextureHandle>,
    pub icon_peasant_armor: Option<TextureHandle>,
}

impl UiAssets {
    pub fn load(ctx: &egui::Context) -> Self {
        Self {
            panel: Self::try_load_tex(ctx, "panel-000.evtxqoi", "kenney_panel"),
            button_panel: Self::try_load_tex(ctx, "panel-002.evtxqoi", "kenney_button"),
            divider: Self::try_load_tex(ctx, "divider-000.evtxqoi", "kenney_divider"),
            icon_sword: Self::try_load_tex(ctx, "icon_sword.evtxqoi", "icon_sword"),
            icon_axe: Self::try_load_tex(ctx, "icon_axe.evtxqoi", "icon_axe"),
            icon_potion: Self::try_load_tex(ctx, "icon_potion.evtxqoi", "icon_potion"),
            icon_ranger_armor: Self::try_load_tex(ctx, "icon_ranger_armor.evtxqoi", "icon_ranger_armor"),
            icon_peasant_armor: Self::try_load_tex(ctx, "icon_peasant_armor.evtxqoi", "icon_peasant_armor"),
        }
    }

    pub fn item_icon(&self, item: crate::item::ItemType) -> Option<&TextureHandle> {
        match item {
            crate::item::ItemType::IronSword | crate::item::ItemType::StingSword => self.icon_sword.as_ref(),
            crate::item::ItemType::BattleAxe => self.icon_axe.as_ref(),
            crate::item::ItemType::HealthPotion => self.icon_potion.as_ref(),
            crate::item::ItemType::RangerArmor => self.icon_ranger_armor.as_ref(),
            crate::item::ItemType::PeasantArmor => self.icon_peasant_armor.as_ref(),
        }
    }

    fn try_load_tex(ctx: &egui::Context, filename: &str, name: &str) -> Option<TextureHandle> {
        let candidates = [
            Path::new("assets/ui").join(filename),
            Path::new("../Build/Debug/assets/ui").join(filename),
            Path::new("../Build/Development/assets/ui").join(filename),
        ];
        for path in &candidates {
            if path.exists() {
                if let Ok(bytes) = fs::read(path) {
                    if let Ok(tex) = TextureAsset::decode_evtxqoi(&bytes) {
                        let image = ColorImage::from_rgba_unmultiplied(
                            [tex.width as usize, tex.height as usize],
                            &tex.rgba,
                        );
                        log::info!("Loaded UI texture {:?} ({}x{})", path, tex.width, tex.height);
                        return Some(ctx.load_texture(name, image, TextureOptions::LINEAR));
                    }
                }
            }
        }
        None
    }

    pub fn paint_nine_slice(
        &self,
        ui: &egui::Ui,
        tex_opt: Option<&TextureHandle>,
        rect: Rect,
        border_px: f32,
        uv_margin: f32,
        tint: Color32,
    ) {
        let Some(tex) = tex_opt else {
            ui.painter().rect_filled(rect, 8.0, uistyle::PANEL_BG);
            ui.painter()
                .rect_stroke(rect, 8.0, Stroke::new(1.5_f32, uistyle::BORDER), egui::StrokeKind::Inside);
            return;
        };

        let bx = border_px.min(rect.width() * 0.45);
        let by = border_px.min(rect.height() * 0.45);
        let xs = [rect.left(), rect.left() + bx, rect.right() - bx, rect.right()];
        let ys = [rect.top(), rect.top() + by, rect.bottom() - by, rect.bottom()];
        let us = [0.0, uv_margin, 1.0 - uv_margin, 1.0];
        let vs = [0.0, uv_margin, 1.0 - uv_margin, 1.0];

        let painter = ui.painter();
        for row in 0..3 {
            if ys[row + 1] <= ys[row] {
                continue;
            }
            for col in 0..3 {
                if xs[col + 1] <= xs[col] {
                    continue;
                }
                let q_rect = Rect::from_min_max(pos2(xs[col], ys[row]), pos2(xs[col + 1], ys[row + 1]));
                let q_uv = Rect::from_min_max(pos2(us[col], vs[row]), pos2(us[col + 1], vs[row + 1]));
                painter.image(tex.id(), q_rect, q_uv, tint);
            }
        }
    }

    pub fn paint_panel(&self, ui: &egui::Ui, rect: Rect, tint: Color32) {
        self.paint_nine_slice(ui, self.panel.as_ref(), rect, 22.0, 0.30, tint);
    }

    pub fn button(&self, ui: &mut egui::Ui, size: [f32; 2], label: &str) -> bool {
        let (rect, response) = ui.allocate_exact_size(Vec2::from(size), Sense::click());
        let tint = if response.is_pointer_button_down_on() {
            Color32::from_rgb(70, 130, 210)
        } else if response.hovered() {
            Color32::from_rgb(95, 160, 240)
        } else {
            Color32::from_rgb(55, 68, 92)
        };
        self.paint_nine_slice(ui, self.button_panel.as_ref(), rect, 14.0, 0.30, tint);
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(16.0),
            uistyle::TEXT_PRIMARY,
        );
        response.clicked()
    }

    pub fn draw_divider(&self, ui: &mut egui::Ui, width: f32) {
        if let Some(ref tex) = self.divider {
            ui.add(egui::Image::new((tex.id(), Vec2::new(width, 16.0))).tint(uistyle::ACCENT));
        } else {
            ui.separator();
        }
    }
}

pub fn apply_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals.window_fill = uistyle::PANEL_BG;
    style.visuals.panel_fill = uistyle::PANEL_BG;
    style.visuals.window_stroke = Stroke::new(1.5_f32, uistyle::BORDER);
    style.visuals.window_corner_radius = CornerRadius::same(8);
    style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(32, 39, 52);
    style.visuals.widgets.hovered.bg_fill = uistyle::ACCENT;
    style.visuals.widgets.active.bg_fill = Color32::from_rgb(56, 124, 210);
    style.visuals.override_text_color = Some(uistyle::TEXT_PRIMARY);
    ctx.set_style(style);
}

pub fn draw_gameplay_hud(
    ctx: &egui::Context,
    ui_assets: &UiAssets,
    player: &crate::game_objects::player_object::PlayerObject,
    nearby_item: Option<crate::item::ItemType>,
    nearby_npc_name: Option<&str>,
) {
    egui::Window::new("hud_player_stats")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .frame(egui::Frame::NONE)
        .anchor(egui::Align2::LEFT_TOP, [14.0, 14.0])
        .fixed_size([275.0, 128.0])
        .show(ctx, |ui| {
            ui_assets.paint_panel(ui, ui.max_rect(), Color32::from_rgb(34, 42, 56));
            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(16, 12))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!("Nível {}", player.level))
                                .size(16.0)
                                .strong()
                                .color(uistyle::ACCENT),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new(format!("ATQ {:.0} | DEF {:.0}", player.attack_damage(), player.defense()))
                                    .size(12.0)
                                    .color(uistyle::TEXT_MUTED),
                            );
                        });
                    });

                    ui.add_space(4.0);
                    let hp_frac = (player.hp / player.max_hp.max(1.0)).clamp(0.0, 1.0);
                    ui.add(
                        egui::ProgressBar::new(hp_frac)
                            .fill(Color32::from_rgb(200, 56, 64))
                            .text(format!("HP {:.0}/{:.0}", player.hp, player.max_hp)),
                    );

                    ui.add_space(4.0);
                    let xp_frac = (player.xp / player.xp_to_next.max(1.0)).clamp(0.0, 1.0);
                    ui.add(
                        egui::ProgressBar::new(xp_frac)
                            .fill(Color32::from_rgb(66, 142, 224))
                            .text(format!("XP {:.0}/{:.0}", player.xp, player.xp_to_next)),
                    );

                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(format!("Ouro: {}", player.coins))
                            .size(13.0)
                            .strong()
                            .color(Color32::from_rgb(245, 200, 72)),
                    );
                });
        });

    egui::Area::new(egui::Id::new("hud_controls_hint"))
        .anchor(egui::Align2::RIGHT_TOP, [-14.0, 14.0])
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(Color32::from_rgba_premultiplied(14, 18, 26, 180))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("WASD: Mover | Espaço: Pular").size(12.0).color(uistyle::TEXT_PRIMARY));
                    ui.label(egui::RichText::new("Clique Esq: Atacar | Scroll: Zoom").size(12.0).color(uistyle::TEXT_PRIMARY));
                    ui.label(egui::RichText::new("Tab: Inventário | M: Mapa | E: Coletar | ESC: Pausa").size(12.0).color(uistyle::ACCENT));
                });
        });

    let interact_text = if let Some(item) = nearby_item {
        Some(format!("[E] Coletar {}", item.name()))
    } else {
        nearby_npc_name.map(|n| format!("[E] Falar com {}", n))
    };

    if let Some(prompt_str) = interact_text {
        egui::Area::new(egui::Id::new("hud_interact_prompt"))
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -48.0])
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(Color32::from_rgba_premultiplied(16, 20, 28, 220))
                    .stroke(Stroke::new(1.5_f32, uistyle::ACCENT))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(prompt_str)
                                .size(16.0)
                                .strong()
                                .color(uistyle::TEXT_PRIMARY),
                        );
                    });
            });
    }

    if player.death_respawn_timer > 0.0 {
        egui::Area::new(egui::Id::new("hud_respawn_banner"))
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(Color32::from_rgba_premultiplied(24, 10, 14, 225))
                    .stroke(Stroke::new(2.0_f32, uistyle::DANGER))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::symmetric(24, 16))
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.label(
                                egui::RichText::new("Você foi derrotado!")
                                    .size(22.0)
                                    .strong()
                                    .color(uistyle::DANGER),
                            );
                            ui.label(
                                egui::RichText::new(format!(
                                    "Renascendo em {:.1}s...",
                                    player.death_respawn_timer
                                ))
                                .size(14.0)
                                .color(uistyle::TEXT_PRIMARY),
                            );
                        });
                    });
            });
    }
}

pub fn draw_enemy_bars(
    ctx: &egui::Context,
    enemies: &[crate::game_objects::enemy_object::EnemyObject],
    player_pos: glam::Vec3,
    view_proj: glam::Mat4,
) {
    let screen = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Background,
        egui::Id::new("enemy_hp_bars"),
    ));

    let mut visible_bars: Vec<(f32, f32, f32, &crate::game_objects::enemy_object::EnemyObject)> =
        Vec::new();
    for enemy in enemies {
        if !enemy.is_alive() {
            continue;
        }
        let dist_sq = enemy.position.distance_squared(player_pos);
        let damaged = enemy.hp < enemy.max_hp;
        if dist_sq > 40.0 * 40.0 || (!damaged && dist_sq > 22.0 * 22.0) {
            continue;
        }
        let dist = dist_sq.sqrt();

        let world_p = enemy.head_world_pos();
        let clip = view_proj * glam::Vec4::new(world_p.x, world_p.y, world_p.z, 1.0);
        if clip.w <= 0.001 {
            continue;
        }
        let ndc = clip.truncate() / clip.w;
        if ndc.z < 0.0 || ndc.z > 1.0 || ndc.x.abs() > 1.05 || ndc.y.abs() > 1.05 {
            continue;
        }

        let sx = screen.min.x + (ndc.x * 0.5 + 0.5) * screen.width();
        let sy = screen.min.y + (-ndc.y * 0.5 + 0.5) * screen.height();
        visible_bars.push((dist, sx, sy, enemy));
    }

    visible_bars.sort_by(|a, b| a.0.total_cmp(&b.0));
    visible_bars.truncate(14);

    for (_dist, sx, sy, enemy) in visible_bars {

        let bar_w = 96.0_f32;
        let bar_h = 8.0_f32;
        let hp_frac = (enemy.hp / enemy.max_hp.max(1.0)).clamp(0.0, 1.0);

        let title = format!("{} [Nv.{}]", enemy.name, enemy.level);
        painter.text(
            pos2(sx, sy - 14.0),
            egui::Align2::CENTER_CENTER,
            title,
            egui::FontId::proportional(12.0),
            Color32::WHITE,
        );

        let bg_rect = Rect::from_center_size(pos2(sx, sy), Vec2::new(bar_w, bar_h));
        painter.rect_filled(bg_rect, 3.0, Color32::from_rgba_unmultiplied(12, 14, 20, 210));
        let fill_rect = Rect::from_min_size(bg_rect.min, Vec2::new(bar_w * hp_frac, bar_h));
        let fill_color = if enemy.is_aggressive || enemy.provoked {
            Color32::from_rgb(214, 62, 68)
        } else {
            Color32::from_rgb(224, 168, 56)
        };
        painter.rect_filled(fill_rect, 3.0, fill_color);
        painter.rect_stroke(
            bg_rect,
            3.0,
            Stroke::new(1.0_f32, Color32::from_rgb(50, 56, 72)),
            egui::StrokeKind::Inside,
        );
    }
}

const SLOT_EQUIP_WEAPON: usize = 16;
const SLOT_EQUIP_ARMOR: usize = 17;

fn short_item_label(item: crate::item::ItemType, quantity: u32) -> String {
    if quantity > 1 {
        return format!("x{}", quantity);
    }
    match item {
        crate::item::ItemType::IronSword => "Espada".to_string(),
        crate::item::ItemType::StingSword => "Sting".to_string(),
        crate::item::ItemType::BattleAxe => "Machado".to_string(),
        crate::item::ItemType::HealthPotion => "Poção".to_string(),
        crate::item::ItemType::RangerArmor => "Ranger".to_string(),
        crate::item::ItemType::PeasantArmor => "Camponês".to_string(),
    }
}

fn draw_slot_box(
    ui: &mut egui::Ui,
    ui_assets: &UiAssets,
    slot: Option<crate::item::InventorySlot>,
    is_selected: bool,
    empty_hint: Option<&str>,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(86.0, 56.0), Sense::click_and_drag());
    let bg = if is_selected {
        Color32::from_rgb(76, 124, 190)
    } else if resp.hovered() {
        Color32::from_rgb(56, 70, 96)
    } else {
        Color32::from_rgb(32, 38, 52)
    };
    ui.painter().rect_filled(rect, 6.0, bg);
    ui.painter().rect_stroke(
        rect,
        6.0,
        Stroke::new(1.5_f32, uistyle::BORDER),
        egui::StrokeKind::Inside,
    );

    if let Some(s) = slot {
        if let Some(icon) = ui_assets.item_icon(s.item) {
            let icon_rect = Rect::from_center_size(
                pos2(rect.center().x, rect.min.y + 22.0),
                Vec2::new(34.0, 34.0),
            );
            ui.painter().image(
                icon.id(),
                icon_rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        } else {
            let [r, g, b] = s.item.color_rgb();
            let swatch = Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8);
            let dot_rect = Rect::from_min_size(rect.min + Vec2::new(6.0, 6.0), Vec2::new(10.0, 10.0));
            ui.painter().rect_filled(dot_rect, 2.0, swatch);
        }

        ui.painter().text(
            pos2(rect.center().x, rect.max.y - 10.0),
            egui::Align2::CENTER_CENTER,
            short_item_label(s.item, s.quantity),
            egui::FontId::proportional(10.0),
            uistyle::TEXT_PRIMARY,
        );
    } else if let Some(hint) = empty_hint {
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            hint,
            egui::FontId::proportional(11.0),
            uistyle::TEXT_MUTED,
        );
    }

    resp
}

fn handle_inventory_drop(
    player: &mut crate::game_objects::player_object::PlayerObject,
    src: usize,
    dst: usize,
    selected_slot: &mut Option<usize>,
) {
    use crate::item::{InventorySlot, ItemCategory};
    if src == dst {
        return;
    }

    // Mochila -> Mochila
    if src < crate::item::INVENTORY_SIZE && dst < crate::item::INVENTORY_SIZE {
        player.inventory.swap_slots(src, dst);
        *selected_slot = Some(dst);
        return;
    }

    // Mochila -> Slot de Arma Equipada
    if src < crate::item::INVENTORY_SIZE && dst == SLOT_EQUIP_WEAPON {
        if let Some(slot) = player.inventory.slots[src] {
            if slot.item.category() == ItemCategory::Weapon {
                let prev = player.inventory.equipped_weapon.replace(slot.item);
                player.inventory.slots[src] = prev.map(|item| InventorySlot { item, quantity: 1 });
            }
        }
        return;
    }

    // Mochila -> Slot de Armadura Equipada
    if src < crate::item::INVENTORY_SIZE && dst == SLOT_EQUIP_ARMOR {
        if let Some(slot) = player.inventory.slots[src] {
            if slot.item.category() == ItemCategory::Armor {
                let prev = player.inventory.equipped_armor.replace(slot.item);
                player.inventory.slots[src] = prev.map(|item| InventorySlot { item, quantity: 1 });
            }
        }
        return;
    }

    // Slot de Arma Equipada -> Mochila
    if src == SLOT_EQUIP_WEAPON && dst < crate::item::INVENTORY_SIZE {
        if let Some(eq_weapon) = player.inventory.equipped_weapon {
            match player.inventory.slots[dst] {
                None => {
                    player.inventory.equipped_weapon = None;
                    player.inventory.slots[dst] = Some(InventorySlot {
                        item: eq_weapon,
                        quantity: 1,
                    });
                    *selected_slot = Some(dst);
                }
                Some(dst_slot) if dst_slot.item.category() == ItemCategory::Weapon => {
                    player.inventory.equipped_weapon = Some(dst_slot.item);
                    player.inventory.slots[dst] = Some(InventorySlot {
                        item: eq_weapon,
                        quantity: 1,
                    });
                    *selected_slot = Some(dst);
                }
                _ => {}
            }
        }
        return;
    }

    // Slot de Armadura Equipada -> Mochila
    if src == SLOT_EQUIP_ARMOR && dst < crate::item::INVENTORY_SIZE {
        if let Some(eq_armor) = player.inventory.equipped_armor {
            match player.inventory.slots[dst] {
                None => {
                    player.inventory.equipped_armor = None;
                    player.inventory.slots[dst] = Some(InventorySlot {
                        item: eq_armor,
                        quantity: 1,
                    });
                    *selected_slot = Some(dst);
                }
                Some(dst_slot) if dst_slot.item.category() == ItemCategory::Armor => {
                    player.inventory.equipped_armor = Some(dst_slot.item);
                    player.inventory.slots[dst] = Some(InventorySlot {
                        item: eq_armor,
                        quantity: 1,
                    });
                    *selected_slot = Some(dst);
                }
                _ => {}
            }
        }
    }
}

pub fn draw_inventory_window(
    ctx: &egui::Context,
    ui_assets: &UiAssets,
    player: &mut crate::game_objects::player_object::PlayerObject,
    drag_source: &mut Option<usize>,
    selected_slot: &mut Option<usize>,
) -> Option<crate::item::ItemType> {
    let mut dropped_item = None;

    egui::Window::new("inventory_panel")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .frame(egui::Frame::NONE)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .fixed_size([430.0, 506.0])
        .show(ctx, |ui| {
            ui_assets.paint_panel(ui, ui.max_rect(), Color32::from_rgb(36, 44, 60));

            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(24, 20))
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new("INVENTÁRIO")
                                .size(20.0)
                                .strong()
                                .color(uistyle::TEXT_PRIMARY),
                        );
                        ui_assets.draw_divider(ui, 300.0);
                        ui.label(
                            egui::RichText::new(format!("Ouro: {}", player.coins))
                                .size(14.0)
                                .strong()
                                .color(Color32::from_rgb(245, 200, 72)),
                        );
                    });

                    let mut hovered_slot: Option<usize> = None;

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.add_space(28.0);
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new("Arma Equipada").size(12.0).color(uistyle::ACCENT));
                            let eq_slot = player.inventory.equipped_weapon.map(|item| {
                                crate::item::InventorySlot { item, quantity: 1 }
                            });
                            let resp = draw_slot_box(ui, ui_assets, eq_slot, false, Some("Arma"));
                            if resp.hovered() {
                                hovered_slot = Some(SLOT_EQUIP_WEAPON);
                            }
                            if resp.drag_started() && eq_slot.is_some() {
                                *drag_source = Some(SLOT_EQUIP_WEAPON);
                            }
                            if resp.double_clicked() && eq_slot.is_some() {
                                if let Some(empty_idx) = player.inventory.slots.iter().position(|s| s.is_none()) {
                                    handle_inventory_drop(player, SLOT_EQUIP_WEAPON, empty_idx, selected_slot);
                                }
                            }
                        });

                        ui.add_space(36.0);
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new("Armadura Equipada").size(12.0).color(uistyle::ACCENT));
                            let eq_slot = player.inventory.equipped_armor.map(|item| {
                                crate::item::InventorySlot { item, quantity: 1 }
                            });
                            let resp = draw_slot_box(ui, ui_assets, eq_slot, false, Some("Armadura"));
                            if resp.hovered() {
                                hovered_slot = Some(SLOT_EQUIP_ARMOR);
                            }
                            if resp.drag_started() && eq_slot.is_some() {
                                *drag_source = Some(SLOT_EQUIP_ARMOR);
                            }
                            if resp.double_clicked() && eq_slot.is_some() {
                                if let Some(empty_idx) = player.inventory.slots.iter().position(|s| s.is_none()) {
                                    handle_inventory_drop(player, SLOT_EQUIP_ARMOR, empty_idx, selected_slot);
                                }
                            }
                        });
                    });

                    ui.add_space(10.0);

                    for row in 0..4 {
                        ui.horizontal(|ui| {
                            for col in 0..4 {
                                let idx = row * 4 + col;
                                let slot = player.inventory.slots[idx];
                                let is_selected = *selected_slot == Some(idx);

                                let resp = draw_slot_box(ui, ui_assets, slot, is_selected, None);

                                if resp.hovered() {
                                    hovered_slot = Some(idx);
                                }
                                if resp.drag_started() && slot.is_some() {
                                    *drag_source = Some(idx);
                                }
                                if resp.clicked() {
                                    *selected_slot = Some(idx);
                                }
                                if resp.double_clicked() {
                                    player.use_or_equip_slot(idx);
                                }
                            }
                        });
                    }

                    if let Some(src) = *drag_source {
                        let dragged_item = if src < crate::item::INVENTORY_SIZE {
                            player.inventory.slots[src].map(|s| s.item)
                        } else if src == SLOT_EQUIP_WEAPON {
                            player.inventory.equipped_weapon
                        } else if src == SLOT_EQUIP_ARMOR {
                            player.inventory.equipped_armor
                        } else {
                            None
                        };
                        if let (Some(item), Some(pointer)) = (dragged_item, ctx.pointer_latest_pos()) {
                            if let Some(icon) = ui_assets.item_icon(item) {
                                let painter = ctx.layer_painter(egui::LayerId::new(
                                    egui::Order::Tooltip,
                                    egui::Id::new("drag_item_preview"),
                                ));
                                painter.image(
                                    icon.id(),
                                    Rect::from_center_size(pointer, Vec2::new(36.0, 36.0)),
                                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 220),
                                );
                            }
                        }
                    }

                    if ui.input(|i| i.pointer.any_released()) {
                        if let (Some(src), Some(dst)) = (*drag_source, hovered_slot) {
                            handle_inventory_drop(player, src, dst, selected_slot);
                        }
                        *drag_source = None;
                    }

                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui_assets.button(ui, [175.0, 34.0], "Usar / Equipar") {
                            if let Some(idx) = *selected_slot {
                                player.use_or_equip_slot(idx);
                            }
                        }
                        ui.add_space(10.0);
                        if ui_assets.button(ui, [175.0, 34.0], "Dropar Item") {
                            if let Some(idx) = *selected_slot {
                                dropped_item = player.inventory.take_one(idx);
                            }
                        }
                    });
                });
        });

    dropped_item
}

pub fn draw_loading_screen(
    ctx: &egui::Context,
    assets: &UiAssets,
    progress: f32,
    status_text: &str,
) {
    let screen = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Background,
        egui::Id::new("loading_bg"),
    ));
    painter.rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(8, 12, 20, 235));

    egui::Area::new(egui::Id::new("loading_panel"))
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            let panel_size = Vec2::new(460.0, 210.0);
            let (rect, _) = ui.allocate_exact_size(panel_size, egui::Sense::hover());
            assets.paint_panel(ui, rect, uistyle::PANEL_BG);

            ui.allocate_new_ui(
                egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(28.0, 22.0))),
                |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new("CARREGANDO MUNDO")
                                .size(22.0)
                                .strong()
                                .color(uistyle::ACCENT),
                        );
                        ui.add_space(6.0);
                        assets.draw_divider(ui, 340.0);
                        ui.add_space(16.0);
                        ui.label(
                            egui::RichText::new(status_text)
                                .size(14.5)
                                .color(uistyle::TEXT_PRIMARY),
                        );
                        ui.add_space(16.0);

                        let bar_size = Vec2::new(380.0, 20.0);
                        let (bar_rect, _) = ui.allocate_exact_size(bar_size, egui::Sense::hover());
                        ui.painter()
                            .rect_filled(bar_rect, 4.0, Color32::from_rgb(16, 22, 34));
                        let pct = progress.clamp(0.0, 1.0);
                        let fill_rect = Rect::from_min_size(
                            bar_rect.min,
                            Vec2::new(bar_rect.width() * pct, bar_rect.height()),
                        );
                        ui.painter()
                            .rect_filled(fill_rect, 4.0, Color32::from_rgb(76, 168, 240));
                        ui.painter().rect_stroke(
                            bar_rect,
                            4.0,
                            Stroke::new(1.5_f32, uistyle::BORDER),
                            egui::StrokeKind::Inside,
                        );
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new(format!("{:.0}%", pct * 100.0))
                                .size(13.0)
                                .color(uistyle::TEXT_MUTED),
                        );
                    });
                },
            );
        });
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NpcDialogAction {
    None,
    AcceptQuest,
    CompleteQuest,
    Close,
}

pub fn draw_npc_nameplates(
    ctx: &egui::Context,
    npcs: &[crate::game_objects::npc_object::NPCObject],
    active_quest: Option<&crate::game_objects::npc_object::QuestData>,
    player_pos: glam::Vec3,
    view_proj: glam::Mat4,
) {
    let screen = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Background,
        egui::Id::new("npc_nameplates"),
    ));

    for (idx, npc) in npcs.iter().enumerate() {
        let dist = npc.pos.distance(player_pos);
        if dist > 22.0 {
            continue;
        }
        let world_p = npc.head_world_pos();
        let clip = view_proj * glam::Vec4::new(world_p.x, world_p.y, world_p.z, 1.0);
        if clip.w <= 0.001 {
            continue;
        }
        let ndc = clip.truncate() / clip.w;
        if ndc.z < 0.0 || ndc.z > 1.0 || ndc.x.abs() > 1.05 || ndc.y.abs() > 1.05 {
            continue;
        }

        let sx = screen.min.x + (ndc.x * 0.5 + 0.5) * screen.width();
        let sy = screen.min.y + (-ndc.y * 0.5 + 0.5) * screen.height();

        let has_marker = active_quest.map_or(true, |q| q.npc_index == idx && q.is_completed());
        let color = if has_marker {
            Color32::from_rgb(248, 212, 72)
        } else {
            uistyle::ACCENT
        };

        painter.text(
            pos2(sx + 1.0, sy - 9.0),
            egui::Align2::CENTER_CENTER,
            &npc.name,
            egui::FontId::proportional(13.0),
            Color32::from_rgba_unmultiplied(0, 0, 0, 190),
        );
        painter.text(
            pos2(sx, sy - 10.0),
            egui::Align2::CENTER_CENTER,
            &npc.name,
            egui::FontId::proportional(13.0),
            color,
        );
    }
}

pub fn draw_active_quest_panel(
    ctx: &egui::Context,
    assets: &UiAssets,
    quest: &crate::game_objects::npc_object::QuestData,
) {
    egui::Area::new(egui::Id::new("hud_active_quest"))
        .anchor(egui::Align2::LEFT_TOP, [14.0, 152.0])
        .show(ctx, |ui| {
            let panel_size = Vec2::new(275.0, 96.0);
            let (rect, _) = ui.allocate_exact_size(panel_size, egui::Sense::hover());
            assets.paint_panel(ui, rect, uistyle::PANEL_BG);

            ui.allocate_new_ui(
                egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(14.0, 10.0))),
                |ui| {
                    ui.label(
                        egui::RichText::new("QUEST ATIVA")
                            .size(13.0)
                            .strong()
                            .color(uistyle::ACCENT),
                    );
                    ui.add_space(3.0);
                    let status_line = if quest.is_completed() {
                        format!("Concluida! Volte a {}", quest.npc_name)
                    } else {
                        format!(
                            "Derrote {}: {}/{}",
                            quest.enemy_label(),
                            quest.current_kills,
                            quest.required_kills
                        )
                    };
                    let status_color = if quest.is_completed() {
                        Color32::from_rgb(95, 224, 128)
                    } else {
                        uistyle::TEXT_PRIMARY
                    };
                    ui.label(egui::RichText::new(status_line).size(13.0).color(status_color));
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "Recompensa: {:.0} XP | {} Ouro",
                            quest.reward_xp, quest.reward_gold
                        ))
                        .size(11.5)
                        .color(uistyle::TEXT_MUTED),
                    );
                },
            );
        });
}

pub fn draw_npc_dialog(
    ctx: &egui::Context,
    assets: &UiAssets,
    npc_name: &str,
    npc_greeting: &str,
    npc_idx: usize,
    active_quest: Option<&crate::game_objects::npc_object::QuestData>,
    offered_quest: Option<&crate::game_objects::npc_object::QuestData>,
) -> NpcDialogAction {
    let mut action = NpcDialogAction::None;

    egui::Area::new(egui::Id::new("npc_dialog_modal"))
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            let panel_size = Vec2::new(470.0, 270.0);
            let (rect, _) = ui.allocate_exact_size(panel_size, egui::Sense::hover());
            assets.paint_panel(ui, rect, uistyle::PANEL_BG);

            ui.allocate_new_ui(
                egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(26.0, 20.0))),
                |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new(npc_name)
                                .size(21.0)
                                .strong()
                                .color(uistyle::ACCENT),
                        );
                        ui.add_space(6.0);
                        assets.draw_divider(ui, 360.0);
                        ui.add_space(10.0);
                        ui.label(
                            egui::RichText::new(npc_greeting)
                                .size(13.5)
                                .italics()
                                .color(uistyle::TEXT_MUTED),
                        );
                        ui.add_space(14.0);

                        if let Some(active) = active_quest {
                            if active.npc_index == npc_idx && active.is_completed() {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Excelente trabalho! Voce derrotou os {} ({}/{}).",
                                        active.enemy_label(),
                                        active.current_kills,
                                        active.required_kills
                                    ))
                                    .size(14.5)
                                    .color(Color32::from_rgb(95, 224, 128)),
                                );
                                ui.add_space(6.0);
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Recompensa: +{:.0} XP e +{} Ouro",
                                        active.reward_xp, active.reward_gold
                                    ))
                                    .size(14.0)
                                    .color(Color32::from_rgb(248, 212, 72)),
                                );
                                ui.add_space(18.0);
                                if assets.button(ui, [220.0, 40.0], "Entregar Quest") {
                                    action = NpcDialogAction::CompleteQuest;
                                }
                            } else {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Missao em andamento: {}/{} {} (de {}).",
                                        active.current_kills,
                                        active.required_kills,
                                        active.enemy_label(),
                                        active.npc_name
                                    ))
                                    .size(14.0)
                                    .color(uistyle::TEXT_PRIMARY),
                                );
                                ui.add_space(22.0);
                                if assets.button(ui, [180.0, 38.0], "Fechar") {
                                    action = NpcDialogAction::Close;
                                }
                            }
                        } else if let Some(q) = offered_quest {
                            ui.label(
                                egui::RichText::new(format!(
                                    "Nova Missao: Derrote {} {} na regiao.",
                                    q.required_kills,
                                    q.enemy_label()
                                ))
                                .size(15.0)
                                .strong()
                                .color(uistyle::TEXT_PRIMARY),
                            );
                            ui.add_space(6.0);
                            ui.label(
                                egui::RichText::new(format!(
                                    "Recompensa: +{:.0} XP e +{} Ouro",
                                    q.reward_xp, q.reward_gold
                                ))
                                .size(13.5)
                                .color(Color32::from_rgb(248, 212, 72)),
                            );
                            ui.add_space(18.0);
                            ui.horizontal(|ui| {
                                ui.add_space(24.0);
                                if assets.button(ui, [175.0, 40.0], "Aceitar Quest") {
                                    action = NpcDialogAction::AcceptQuest;
                                }
                                ui.add_space(16.0);
                                if assets.button(ui, [150.0, 40.0], "Recusar") {
                                    action = NpcDialogAction::Close;
                                }
                            });
                        } else if assets.button(ui, [180.0, 38.0], "Fechar") {
                            action = NpcDialogAction::Close;
                        }
                    });
                },
            );
        });

    action
}
