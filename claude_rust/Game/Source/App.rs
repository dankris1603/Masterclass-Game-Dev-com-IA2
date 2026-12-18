#![allow(dead_code)]

use std::sync::Arc;
use std::time::Instant;

use egui::{Align2, RichText};
use glam::Vec3;
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowId};

use crate::asset_browser::AssetBrowser;
use crate::audio_system::{AudioCue, AudioSystem};
use crate::camera::FreeCamera;
#[cfg(all(debug_assertions, feature = "dev-tools"))]
use crate::dev_tools::DevToolsState;
use crate::game_settings::GameSettings;
use crate::game_objects::npc_object::QuestData;
use crate::level_editor::LevelEditor;
use crate::main_menu_scene::MainMenuScene;
use crate::menu_action::MenuAction;
use crate::minimap::Minimap;
use crate::renderer::Renderer;
use crate::scene::{InputState, Scene};
use crate::settings_menu::draw_settings_menu;
use crate::user_interface::{
    NpcDialogAction, UiAssets, apply_theme, draw_active_quest_panel, draw_enemy_bars,
    draw_gameplay_hud, draw_inventory_window, draw_loading_screen, draw_npc_dialog,
    draw_npc_nameplates, uistyle,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AppMode {
    MainMenu,
    Loading,
    Playing,
    Paused,
}

struct AppState {
    window: Arc<Window>,
    renderer: Renderer,
    egui_state: egui_winit::State,
    egui_ctx: egui::Context,
    ui_assets: UiAssets,
    main_menu: MainMenuScene,
    scene: Scene,
    audio: AudioSystem,
    settings: GameSettings,
    input: InputState,
    mode: AppMode,
    loading_step: u8,
    elapsed_time: f32,
    show_settings: bool,
    inventory_open: bool,
    active_npc_dialog: Option<(usize, Option<QuestData>)>,
    drag_source: Option<usize>,
    selected_slot: Option<usize>,
    cursor_locked: bool,
    last_frame: Instant,
    level_editor: LevelEditor,
    asset_browser: AssetBrowser,
    free_cam: FreeCamera,
    minimap: Minimap,
    editor_up: bool,
    editor_down: bool,
    editor_fast: bool,
    free_cam_down: bool,
    #[cfg(all(debug_assertions, feature = "dev-tools"))]
    dev_tools: DevToolsState,
}

pub struct App {
    state: Option<AppState>,
}

impl App {
    pub fn new() -> Self {
        Self { state: None }
    }

    pub fn run() {
        let event_loop = EventLoop::new().expect("Failed to create event loop");
        event_loop.set_control_flow(ControlFlow::Poll);
        let mut app = App::new();
        event_loop.run_app(&mut app).expect("Event loop error");
    }
}

impl AppState {
    fn set_cursor_locked(&mut self, locked: bool) {
        self.cursor_locked = locked;
        self.window.set_cursor_visible(!locked);
        if locked {
            let _ = self
                .window
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| self.window.set_cursor_grab(CursorGrabMode::Confined));
        } else {
            let _ = self.window.set_cursor_grab(CursorGrabMode::None);
        }
    }

    fn is_overlay_open(&self) -> bool {
        if self.level_editor.active || self.asset_browser.open {
            return true;
        }
        #[cfg(all(debug_assertions, feature = "dev-tools"))]
        if self.dev_tools.show_player_editor || self.dev_tools.show_opt_panel {
            return true;
        }
        if self.inventory_open || self.minimap.is_open || self.active_npc_dialog.is_some() {
            return true;
        }
        false
    }

    fn apply_window_settings(&self) {
        if self.settings.fullscreen {
            self.window
                .set_fullscreen(Some(Fullscreen::Borderless(None)));
        } else {
            self.window.set_fullscreen(None);
            let _ = self.window.request_inner_size(winit::dpi::LogicalSize::new(
                self.settings.window_width,
                self.settings.window_height,
            ));
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }

        let mut settings = GameSettings::default();
        let mut attrs = Window::default_attributes()
            .with_title("Open World RPG — Milestone 09")
            .with_inner_size(winit::dpi::LogicalSize::new(
                settings.window_width,
                settings.window_height,
            ));
        if settings.fullscreen {
            attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
        }

        let window = Arc::new(
            event_loop
                .create_window(attrs)
                .expect("Failed to create window"),
        );

        let inner = window.inner_size();
        let aspect = inner.width.max(1) as f32 / inner.height.max(1) as f32;
        let mut scene = Scene::new();
        scene.camera.aspect_ratio = aspect;

        let main_menu = MainMenuScene::new(aspect);
        let renderer = Renderer::new(Arc::clone(&window), &scene);
        settings.apply_recommended_shadows(renderer.system_info.recommended_shadow_quality);

        let egui_ctx = egui::Context::default();
        apply_theme(&egui_ctx);
        let ui_assets = UiAssets::load(&egui_ctx);
        let egui_state = egui_winit::State::new(
            egui_ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            None,
        );

        let audio = AudioSystem::new(settings.master_volume);
        let mut minimap = Minimap::new();
        minimap.bake_static_map(&scene.terrain, &scene.nature_objects);

        self.state = Some(AppState {
            window,
            renderer,
            egui_state,
            egui_ctx,
            ui_assets,
            main_menu,
            scene,
            audio,
            settings,
            input: InputState::default(),
            mode: AppMode::MainMenu,
            loading_step: 0,
            elapsed_time: 0.0,
            show_settings: false,
            inventory_open: false,
            active_npc_dialog: None,
            drag_source: None,
            selected_slot: None,
            cursor_locked: false,
            last_frame: Instant::now(),
            level_editor: LevelEditor::default(),
            asset_browser: AssetBrowser::default(),
            free_cam: FreeCamera::default(),
            minimap,
            editor_up: false,
            editor_down: false,
            editor_fast: false,
            free_cam_down: false,
            #[cfg(all(debug_assertions, feature = "dev-tools"))]
            dev_tools: DevToolsState::default(),
        });
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: DeviceId,
        event: DeviceEvent,
    ) {
        let Some(state) = self.state.as_mut() else {
            return;
        };

        if let DeviceEvent::MouseMotion { delta: (dx, dy) } = event {
            if state.mode == AppMode::Playing {
                if state.level_editor.active && state.level_editor.right_mouse_held {
                    state.level_editor.rotate_free_cam(
                        dx as f32,
                        dy as f32,
                        state.settings.mouse_sensitivity,
                    );
                } else if state.free_cam.active && !state.level_editor.active {
                    if state.cursor_locked
                        || (state.asset_browser.open && state.asset_browser.left_mouse_held)
                    {
                        state.free_cam.rotate(
                            dx as f32,
                            dy as f32,
                            state.settings.mouse_sensitivity,
                        );
                    }
                } else if state.asset_browser.open
                    && !state.level_editor.active
                    && state.asset_browser.left_mouse_held
                {
                    state.scene.camera.add_look(
                        dx as f32,
                        dy as f32,
                        state.settings.mouse_sensitivity,
                    );
                } else if state.cursor_locked {
                    state.scene.camera.add_look(
                        dx as f32,
                        dy as f32,
                        state.settings.mouse_sensitivity,
                    );
                }
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(state) = self.state.as_mut() else {
            return;
        };

        if let WindowEvent::KeyboardInput { event, .. } = &event {
            if event.state == ElementState::Pressed && !event.repeat && state.mode == AppMode::Playing {
                if let PhysicalKey::Code(code) = event.physical_key {
                    match code {
                        KeyCode::Tab => {
                            state.inventory_open = !state.inventory_open;
                            state.input.attack_held = false;
                            state.drag_source = None;
                            state.set_cursor_locked(!state.is_overlay_open());
                            return;
                        }
                        KeyCode::KeyM => {
                            state.minimap.toggle();
                            state.audio.play(AudioCue::MinimapToggle);
                            state.input.attack_held = false;
                            state.set_cursor_locked(!state.is_overlay_open());
                            return;
                        }
                        KeyCode::F1 => {
                            let p_pos = state.scene.player.position(&state.scene.physics);
                            state.level_editor.toggle(&mut state.scene, p_pos);
                            state.input.attack_held = false;
                            state.set_cursor_locked(!state.is_overlay_open());
                            return;
                        }
                        #[cfg(all(debug_assertions, feature = "dev-tools"))]
                        KeyCode::F2 => {
                            state.dev_tools.show_player_editor = !state.dev_tools.show_player_editor;
                            if state.dev_tools.show_player_editor {
                                state.dev_tools.sync_position_fields(&state.scene);
                            }
                            state.input.attack_held = false;
                            state.set_cursor_locked(!state.is_overlay_open());
                            return;
                        }
                        #[cfg(all(debug_assertions, feature = "dev-tools"))]
                        KeyCode::F3 => {
                            state.dev_tools.perf.enabled = !state.dev_tools.perf.enabled;
                            return;
                        }
                        #[cfg(all(debug_assertions, feature = "dev-tools"))]
                        KeyCode::F4 => {
                            state.scene.player.hp = state.scene.player.max_hp;
                            state.scene.player.death_respawn_timer = 0.0;
                            return;
                        }
                        #[cfg(all(debug_assertions, feature = "dev-tools"))]
                        KeyCode::F5 => {
                            let next = state.scene.player.level + 1;
                            state.scene.player.set_level_clamped(next);
                            state.scene.player.hp = state.scene.player.max_hp;
                            return;
                        }
                        #[cfg(all(debug_assertions, feature = "dev-tools"))]
                        KeyCode::F6 => {
                            state.scene.player.coins = state.scene.player.coins.saturating_add(100);
                            return;
                        }
                        #[cfg(all(debug_assertions, feature = "dev-tools"))]
                        KeyCode::F7 => {
                            state.dev_tools.show_opt_panel = !state.dev_tools.show_opt_panel;
                            state.input.attack_held = false;
                            state.set_cursor_locked(!state.is_overlay_open());
                            return;
                        }
                        KeyCode::F8 => {
                            state.asset_browser.toggle();
                            state.audio.play(AudioCue::UiClick);
                            state.input.attack_held = false;
                            state.set_cursor_locked(!state.is_overlay_open());
                            return;
                        }
                        KeyCode::F9 => {
                            state.free_cam.toggle_from(&state.scene.camera);
                            state.audio.play(AudioCue::UiClick);
                            state.input.attack_held = false;
                            state.set_cursor_locked(!state.is_overlay_open());
                            return;
                        }
                        _ => {}
                    }
                }
            }
        }

        if !state.cursor_locked {
            let response = state.egui_state.on_window_event(&state.window, &event);
            if response.consumed {
                return;
            }
        }

        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }
            WindowEvent::Resized(new_size) => {
                state.renderer.resize(new_size.width, new_size.height);
                state.level_editor.screen_size = [new_size.width as f32, new_size.height as f32];
                state.asset_browser.screen_size = [new_size.width as f32, new_size.height as f32];
                let aspect = new_size.width as f32 / new_size.height.max(1) as f32;
                state.scene.camera.aspect_ratio = aspect;
                state.main_menu.camera.aspect_ratio = aspect;
            }
            WindowEvent::CursorMoved { position, .. } => {
                state.level_editor.cursor_pos = [position.x as f32, position.y as f32];
                state.asset_browser.cursor_pos = [position.x as f32, position.y as f32];
            }
            WindowEvent::MouseInput {
                state: btn_state,
                button: MouseButton::Right,
                ..
            } => {
                let pressed = btn_state == ElementState::Pressed;
                if state.mode == AppMode::Playing && state.level_editor.active {
                    state.level_editor.right_mouse_held = pressed;
                } else {
                    state.level_editor.right_mouse_held = false;
                    if pressed
                        && state.mode == AppMode::Playing
                        && state.asset_browser.open
                        && !state.egui_ctx.is_pointer_over_area()
                    {
                        state.asset_browser.handle_right_click(&mut state.scene, &state.audio);
                    }
                }
            }
            WindowEvent::MouseInput {
                state: btn_state,
                button: MouseButton::Left,
                ..
            } => {
                let pressed = btn_state == ElementState::Pressed;
                if state.mode == AppMode::Playing && state.level_editor.active {
                    state.level_editor.mouse_down = pressed;
                    if pressed {
                        state.level_editor.handle_left_click(&mut state.scene);
                    } else {
                        state.level_editor.flatten_height = None;
                    }
                    state.input.attack_held = false;
                    state.asset_browser.left_mouse_held = false;
                } else if state.mode == AppMode::Playing
                    && state.asset_browser.open
                    && !state.level_editor.active
                {
                    if pressed && state.egui_ctx.is_pointer_over_area() {
                        state.asset_browser.left_mouse_held = false;
                    } else {
                        state.asset_browser.left_mouse_held = pressed;
                    }
                    state.input.attack_held = false;
                } else if state.mode == AppMode::Playing && !state.is_overlay_open() {
                    state.asset_browser.left_mouse_held = false;
                    if pressed && !state.cursor_locked {
                        state.set_cursor_locked(true);
                    } else if state.cursor_locked {
                        state.input.attack_held = pressed;
                    }
                } else {
                    state.asset_browser.left_mouse_held = false;
                    state.input.attack_held = false;
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if state.mode == AppMode::Playing && !state.minimap.is_open {
                    let scroll_y = match delta {
                        MouseScrollDelta::LineDelta(_, y) => y,
                        MouseScrollDelta::PixelDelta(pos) => pos.y as f32 / 30.0,
                    };
                    if state.level_editor.active && state.level_editor.tool != crate::level_editor::EditorTool::Terrain {
                        if !state.egui_ctx.is_pointer_over_area() {
                            let step = if state.editor_fast { 90.0 } else { 15.0 };
                            state.level_editor.rotate_preview(scroll_y.signum() * step);
                        }
                    } else if state.free_cam.active && !state.level_editor.active {
                        if !state.egui_ctx.is_pointer_over_area() {
                            state.free_cam.add_speed(scroll_y);
                        }
                    } else if !state.egui_ctx.is_pointer_over_area() {
                        state.scene.camera.add_zoom(scroll_y);
                    }
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let pressed = event.state == ElementState::Pressed;
                if let PhysicalKey::Code(code) = event.physical_key {
                    match code {
                        KeyCode::KeyW => state.input.forward = pressed,
                        KeyCode::KeyS => state.input.backward = pressed,
                        KeyCode::KeyA => state.input.left = pressed,
                        KeyCode::KeyD => state.input.right = pressed,
                        KeyCode::Space => state.input.jump = pressed,
                        KeyCode::KeyZ => state.free_cam_down = pressed,
                        KeyCode::KeyQ => {
                            state.editor_down = pressed;
                            if pressed
                                && !event.repeat
                                && state.mode == AppMode::Playing
                                && state.asset_browser.open
                                && !state.level_editor.active
                            {
                                let step = if state.editor_fast { -90.0 } else { -15.0 };
                                state.asset_browser.rotate_building(step);
                            }
                        }
                        KeyCode::KeyR => {
                            if pressed
                                && !event.repeat
                                && state.mode == AppMode::Playing
                                && state.level_editor.active
                                && state.level_editor.tool != crate::level_editor::EditorTool::Terrain
                            {
                                let step = if state.editor_fast { 90.0 } else { 15.0 };
                                state.level_editor.rotate_preview(step);
                            }
                        }
                        KeyCode::ShiftLeft | KeyCode::ShiftRight => state.editor_fast = pressed,
                        KeyCode::ControlLeft | KeyCode::ControlRight => {
                            state.level_editor.ctrl_held = pressed;
                            state.asset_browser.ctrl_held = pressed;
                        }
                        KeyCode::KeyE => {
                            state.editor_up = pressed;
                            if pressed
                                && !event.repeat
                                && state.mode == AppMode::Playing
                                && state.asset_browser.open
                                && !state.level_editor.active
                            {
                                let step = if state.editor_fast { 90.0 } else { 15.0 };
                                state.asset_browser.rotate_building(step);
                            } else if pressed && state.mode == AppMode::Playing && !state.is_overlay_open() {
                                if state.scene.nearby_item_index().is_some() {
                                    state.scene.pickup_nearby_item();
                                } else if let Some(npc_idx) = state.scene.nearest_npc() {
                                    let offered = if state.scene.active_quest.is_none() {
                                        Some(state.scene.generate_quest_for_npc(npc_idx))
                                    } else {
                                        None
                                    };
                                    state.active_npc_dialog = Some((npc_idx, offered));
                                    state.input.attack_held = false;
                                    state.set_cursor_locked(false);
                                }
                            }
                        }
                        KeyCode::Tab if pressed && state.mode == AppMode::Playing => {
                            state.inventory_open = !state.inventory_open;
                            state.audio.play(AudioCue::InventoryToggle);
                            state.input.attack_held = false;
                            state.set_cursor_locked(!state.inventory_open);
                        }
                        KeyCode::Escape if pressed => match state.mode {
                            AppMode::Loading => {}
                            AppMode::Playing => {
                                if state.active_npc_dialog.is_some() {
                                    state.active_npc_dialog = None;
                                    state.set_cursor_locked(!state.is_overlay_open());
                                    return;
                                }
                                if state.level_editor.active {
                                    state.level_editor.active = false;
                                    state.level_editor.mouse_down = false;
                                    state.set_cursor_locked(!state.is_overlay_open());
                                    return;
                                }
                                #[cfg(all(debug_assertions, feature = "dev-tools"))]
                                if state.dev_tools.show_player_editor {
                                    state.dev_tools.show_player_editor = false;
                                    state.set_cursor_locked(!state.is_overlay_open());
                                    return;
                                }
                                #[cfg(all(debug_assertions, feature = "dev-tools"))]
                                if state.dev_tools.show_opt_panel {
                                    state.dev_tools.show_opt_panel = false;
                                    state.set_cursor_locked(!state.is_overlay_open());
                                    return;
                                }
                                if state.inventory_open {
                                    state.inventory_open = false;
                                    state.set_cursor_locked(!state.is_overlay_open());
                                } else if state.minimap.is_open {
                                    state.minimap.is_open = false;
                                    state.set_cursor_locked(!state.is_overlay_open());
                                } else {
                                    state.mode = AppMode::Paused;
                                    state.show_settings = false;
                                    state.set_cursor_locked(false);
                                }
                            }
                            AppMode::Paused => {
                                if state.show_settings {
                                    state.show_settings = false;
                                } else {
                                    state.mode = AppMode::Playing;
                                    state.set_cursor_locked(true);
                                }
                            }
                            AppMode::MainMenu => {
                                state.show_settings = false;
                            }
                        },
                        _ => {}
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let raw_dt = (now - state.last_frame).as_secs_f32();
                let dt = raw_dt.min(0.05);
                state.last_frame = now;

                #[cfg(all(debug_assertions, feature = "dev-tools"))]
                let wind_speed = state.dev_tools.opt_config.wind_speed;
                #[cfg(not(all(debug_assertions, feature = "dev-tools")))]
                let wind_speed = 1.0_f32;
                state.elapsed_time += dt * wind_speed;
                let t_upd0 = Instant::now();
                match state.mode {
                    AppMode::MainMenu | AppMode::Loading => state.main_menu.update(dt),
                    AppMode::Playing => {
                        state.asset_browser.update(dt);
                        #[cfg(all(debug_assertions, feature = "dev-tools"))]
                        let cpu_anim_culling = state.dev_tools.opt_config.cpu_anim_culling;
                        #[cfg(not(all(debug_assertions, feature = "dev-tools")))]
                        let cpu_anim_culling = true;
                        if state.level_editor.active {
                            let fwd = (state.input.forward as i32 - state.input.backward as i32) as f32;
                            let right = (state.input.right as i32 - state.input.left as i32) as f32;
                            let up = (state.editor_up as i32 - state.editor_down as i32) as f32;
                            state.level_editor.update_free_cam(
                                dt,
                                fwd,
                                right,
                                up,
                                state.editor_fast,
                            );
                            state.level_editor.update_hover(
                                &state.scene,
                                state.scene.camera.aspect_ratio,
                            );
                            state.scene.update(dt, &InputState::default(), cpu_anim_culling);
                            state.level_editor.apply_continuous_brush(&mut state.scene, dt);
                        } else if state.free_cam.active {
                            let fwd = (state.input.forward as i32 - state.input.backward as i32) as f32;
                            let right = (state.input.right as i32 - state.input.left as i32) as f32;
                            let up_down = if state.asset_browser.open {
                                (state.input.jump as i32 - state.free_cam_down as i32) as f32
                            } else {
                                ((state.input.jump || state.editor_up) as i32
                                    - (state.free_cam_down || state.editor_down) as i32) as f32
                            };
                            state.free_cam.update(dt, fwd, right, up_down, state.editor_fast);
                            state.scene.update(dt, &InputState::default(), cpu_anim_culling);
                            if state.asset_browser.open {
                                let vp = state
                                    .free_cam
                                    .view_proj_matrix(state.scene.camera.aspect_ratio);
                                state.asset_browser.update_hover(&state.scene, vp);
                            }
                        } else if state.asset_browser.open
                            && !state.inventory_open
                            && !state.minimap.is_open
                            && state.active_npc_dialog.is_none()
                        {
                            let mut nav_input = state.input.clone();
                            nav_input.attack_held = false;
                            state.scene.update(dt, &nav_input, cpu_anim_culling);
                            let vp = state.scene.camera.view_proj_matrix();
                            state.asset_browser.update_hover(&state.scene, vp);
                        } else if state.is_overlay_open() {
                            state.scene.update(dt, &InputState::default(), cpu_anim_culling);
                        } else {
                            state.scene.update(dt, &state.input, cpu_anim_culling);
                        }
                    }
                    AppMode::Paused => {}
                }
                let update_ms = t_upd0.elapsed().as_secs_f32() * 1000.0;

                let t_ui0 = Instant::now();
                let raw_input = state.egui_state.take_egui_input(&state.window);
                let mut pending_action = MenuAction::None;
                let mut window_changed = false;
                let mut vsync_changed = false;
                let mut dropped_item = None;
                let was_map_open = state.minimap.is_open;
                let nearby_item = state
                    .scene
                    .nearby_item_index()
                    .map(|idx| state.scene.world_items[idx].item_type);
                let nearby_npc_name = if nearby_item.is_none() {
                    state
                        .scene
                        .nearest_npc()
                        .map(|idx| state.scene.npcs[idx].name.clone())
                } else {
                    None
                };
                let mut npc_dialog_action = NpcDialogAction::None;

                let full_output = state.egui_ctx.run(raw_input, |ctx| {
                    if state.show_settings {
                        if state.mode == AppMode::Paused {
                            draw_pause_backdrop(ctx);
                        }
                        let out = draw_settings_menu(ctx, &mut state.settings, &state.ui_assets);
                        pending_action = out.action;
                        window_changed = out.window_changed;
                        vsync_changed = out.vsync_changed;
                    } else {
                        match state.mode {
                            AppMode::MainMenu => {
                                pending_action = state.main_menu.draw_ui(ctx, &state.ui_assets);
                            }
                            AppMode::Loading => {
                                let (pct, msg) = match state.loading_step {
                                    0 => (0.15, "Preparando terreno e física..."),
                                    1 => (0.45, "Carregando personagens, monstros e itens..."),
                                    2 => (0.75, "Sincronizando malhas e heightmap na GPU..."),
                                    _ => (0.95, "Gerando minimapa e grama procedural..."),
                                };
                                draw_loading_screen(ctx, &state.ui_assets, pct, msg);
                            }
                            AppMode::Playing => {
                                let p_pos = state.scene.player.position(&state.scene.physics);
                                let cam_fwd = state.scene.camera.forward_xz();
                                if !state.inventory_open
                                    && !state.level_editor.active
                                    && !state.minimap.is_open
                                    && state.active_npc_dialog.is_none()
                                {
                                    let vp = state.scene.camera.view_proj_matrix();
                                    draw_enemy_bars(
                                        ctx,
                                        &state.scene.enemies,
                                        p_pos,
                                        vp,
                                    );
                                    draw_npc_nameplates(
                                        ctx,
                                        &state.scene.npcs,
                                        state.scene.active_quest.as_ref(),
                                        p_pos,
                                        vp,
                                    );
                                }
                                if !state.level_editor.active {
                                    let hide_prompt = state.inventory_open
                                        || state.minimap.is_open
                                        || state.active_npc_dialog.is_some();
                                    draw_gameplay_hud(
                                        ctx,
                                        &state.ui_assets,
                                        &state.scene.player,
                                        if hide_prompt { None } else { nearby_item },
                                        if hide_prompt { None } else { nearby_npc_name.as_deref() },
                                    );
                                    if let Some(ref q) = state.scene.active_quest {
                                        draw_active_quest_panel(ctx, &state.ui_assets, q);
                                    }
                                    state.minimap.draw_compass(
                                        ctx,
                                        &state.ui_assets,
                                        cam_fwd,
                                        p_pos,
                                        &state.scene.enemies,
                                        state.scene.active_quest.as_ref(),
                                        &state.scene.npcs,
                                    );
                                    state.minimap.draw_radial_hud(
                                        ctx,
                                        &state.ui_assets,
                                        p_pos,
                                        state.scene.player.level,
                                        cam_fwd,
                                        &state.scene.enemies,
                                        &state.scene.world_items,
                                        &state.scene.npcs,
                                    );
                                }
                                if state.minimap.is_open {
                                    state.minimap.draw_full_map(
                                        ctx,
                                        &state.ui_assets,
                                        p_pos,
                                        state.scene.player.level,
                                        cam_fwd,
                                        &state.scene.enemies,
                                        &state.scene.world_items,
                                        &state.scene.npcs,
                                    );
                                }
                                if let Some((npc_idx, ref offered)) = state.active_npc_dialog {
                                    let (npc_name, npc_greeting) = state
                                        .scene
                                        .npcs
                                        .get(npc_idx)
                                        .map(|n| (n.name.as_str(), n.kind.greeting()))
                                        .unwrap_or(("NPC", "Ola, viajante."));
                                    npc_dialog_action = draw_npc_dialog(
                                        ctx,
                                        &state.ui_assets,
                                        npc_name,
                                        npc_greeting,
                                        npc_idx,
                                        state.scene.active_quest.as_ref(),
                                        offered.as_ref(),
                                    );
                                }
                                if state.inventory_open {
                                    dropped_item = draw_inventory_window(
                                        ctx,
                                        &state.ui_assets,
                                        &mut state.scene.player,
                                        &mut state.drag_source,
                                        &mut state.selected_slot,
                                    );
                                }
                                state.level_editor.draw_ui(
                                    ctx,
                                    &mut state.scene,
                                    &state.ui_assets,
                                    &mut state.asset_browser.open,
                                );
                                let active_vp = if state.level_editor.active {
                                    state.level_editor.view_proj_matrix(state.scene.camera.aspect_ratio)
                                } else if state.free_cam.active {
                                    state.free_cam.view_proj_matrix(state.scene.camera.aspect_ratio)
                                } else {
                                    state.scene.camera.view_proj_matrix()
                                };
                                if state.free_cam.active && !state.level_editor.active {
                                    egui::Area::new(egui::Id::new("free_cam_banner"))
                                        .anchor(Align2::CENTER_TOP, [0.0, 52.0])
                                        .show(ctx, |ui| {
                                            egui::Frame::new()
                                                .fill(egui::Color32::from_rgba_unmultiplied(18, 22, 32, 200))
                                                .corner_radius(6.0)
                                                .inner_margin(egui::Margin::symmetric(12, 5))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "CÂMERA LIVRE (F9) | Vel: {:.0} m/s (Scroll) | WASD + Espaço/Z + Shift",
                                                            state.free_cam.speed
                                                        ))
                                                        .size(12.0)
                                                        .color(uistyle::ACCENT),
                                                    );
                                                });
                                        });
                                }
                                state.asset_browser.draw_ui(
                                    ctx,
                                    &mut state.scene,
                                    &mut state.level_editor,
                                    &state.ui_assets,
                                    &state.audio,
                                    active_vp,
                                );
                                #[cfg(all(debug_assertions, feature = "dev-tools"))]
                                {
                                    state.dev_tools.draw_perf_overlay(ctx, &state.scene);
                                    state.dev_tools.draw_player_editor(ctx, &mut state.scene);
                                    state.dev_tools.draw_opt_panel(ctx);
                                }
                            }
                            AppMode::Paused => {
                                draw_pause_backdrop(ctx);
                                pending_action = draw_pause_menu(ctx, &state.ui_assets);
                            }
                        }
                    }
                });
                let ui_ms = t_ui0.elapsed().as_secs_f32() * 1000.0;

                if was_map_open && !state.minimap.is_open {
                    state.set_cursor_locked(!state.is_overlay_open());
                }
                if let Some(item) = dropped_item {
                    state.scene.drop_item(item);
                }
                match npc_dialog_action {
                    NpcDialogAction::AcceptQuest => {
                        if let Some((_, Some(q))) = state.active_npc_dialog.take() {
                            state.scene.accept_quest(q);
                            state.audio.play(AudioCue::QuestAccept);
                        }
                        state.set_cursor_locked(!state.is_overlay_open());
                    }
                    NpcDialogAction::CompleteQuest => {
                        state.scene.complete_active_quest();
                        state.active_npc_dialog = None;
                        state.set_cursor_locked(!state.is_overlay_open());
                    }
                    NpcDialogAction::Close => {
                        state.audio.play(AudioCue::UiClick);
                        state.active_npc_dialog = None;
                        state.set_cursor_locked(!state.is_overlay_open());
                    }
                    NpcDialogAction::None => {}
                }

                for cue in state.scene.pending_audio.drain(..) {
                    state.audio.play(cue);
                }
                state.audio.set_volume(state.settings.master_volume);
                let wind_audio = if state.mode == AppMode::Playing {
                    #[cfg(all(debug_assertions, feature = "dev-tools"))]
                    let ws = state.dev_tools.opt_config.wind_speed;
                    #[cfg(not(all(debug_assertions, feature = "dev-tools")))]
                    let ws = 1.0_f32;
                    (ws / 2.5).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                state.audio.set_ambient_wind(wind_audio);

                if window_changed {
                    state.apply_window_settings();
                }
                if vsync_changed {
                    state.renderer.set_vsync(state.settings.vsync);
                }
                if state.level_editor.terrain_dirty {
                    state.renderer.refresh_terrain_mesh(&state.scene);
                    state.renderer.sync_terrain_heightmap(&state.scene.terrain);
                    state.minimap.bake_static_map(&state.scene.terrain, &state.scene.nature_objects);
                    state.level_editor.terrain_dirty = false;
                }

                if pending_action != MenuAction::None {
                    state.audio.play(AudioCue::UiClick);
                }

                match pending_action {
                    MenuAction::StartGame => {
                        state.mode = AppMode::Loading;
                        state.loading_step = 0;
                        state.show_settings = false;
                        state.set_cursor_locked(false);
                    }
                    MenuAction::OpenSettings => {
                        state.show_settings = true;
                    }
                    MenuAction::CloseSettings => {
                        state.show_settings = false;
                    }
                    MenuAction::ResumeGame => {
                        state.mode = AppMode::Playing;
                        state.show_settings = false;
                        state.set_cursor_locked(true);
                    }
                    MenuAction::MainMenu => {
                        state.mode = AppMode::MainMenu;
                        state.show_settings = false;
                        state.set_cursor_locked(false);
                    }
                    MenuAction::ExitGame => {
                        event_loop.exit();
                    }
                    MenuAction::None => {}
                }

                state
                    .egui_state
                    .handle_platform_output(&state.window, full_output.platform_output.clone());

                let t_ren0 = Instant::now();
                let render_res = match state.mode {
                    AppMode::MainMenu | AppMode::Loading => state
                        .renderer
                        .render_view(
                            &state.window,
                            state.main_menu.camera.view_proj_matrix(),
                            state.main_menu.camera.position,
                            state.main_menu.sun_direction,
                            Vec3::new(0.0, 2.0, 0.0),
                            state.main_menu.cube_model_matrix(),
                            &state.egui_ctx,
                            full_output,
                        )
                        .map(|_| Default::default()),
                    AppMode::Playing | AppMode::Paused => {
                        let cam_override = if state.mode == AppMode::Playing && state.level_editor.active {
                            let vp = state
                                .level_editor
                                .view_proj_matrix(state.scene.camera.aspect_ratio);
                            let focus = state
                                .level_editor
                                .hover_hit
                                .unwrap_or(state.level_editor.cam_pos + state.level_editor.forward() * 20.0);
                            Some((vp, state.level_editor.cam_pos, focus))
                        } else if state.mode == AppMode::Playing && state.free_cam.active {
                            let vp = state
                                .free_cam
                                .view_proj_matrix(state.scene.camera.aspect_ratio);
                            let focus = state
                                .asset_browser
                                .hover_hit
                                .unwrap_or(state.free_cam.pos + state.free_cam.forward() * 20.0);
                            Some((vp, state.free_cam.pos, focus))
                        } else {
                            None
                        };
                        #[cfg(all(debug_assertions, feature = "dev-tools"))]
                        let opt = state.dev_tools.opt_config;
                        #[cfg(not(all(debug_assertions, feature = "dev-tools")))]
                        let opt = crate::render_culling::OptConfig::default();
                        state.scene.editor_preview = if state.mode == AppMode::Playing {
                            if state.level_editor.active {
                                state.level_editor.current_preview()
                            } else if state.asset_browser.open {
                                state.asset_browser.current_preview()
                            } else {
                                None
                            }
                        } else {
                            None
                        };
                        state.renderer.render_frame(
                            &state.window,
                            &state.scene,
                            cam_override,
                            opt,
                            state.settings.grass_distance,
                            state.elapsed_time,
                            &state.egui_ctx,
                            full_output,
                        )
                    }
                };
                let render_ms = t_ren0.elapsed().as_secs_f32() * 1000.0;
                #[cfg(all(debug_assertions, feature = "dev-tools"))]
                state
                    .dev_tools
                    .perf
                    .record(raw_dt, update_ms, ui_ms, render_ms);
                #[cfg(not(all(debug_assertions, feature = "dev-tools")))]
                let _ = (raw_dt, update_ms, ui_ms, render_ms);

                match render_res {
                    Ok(stats) => {
                        #[cfg(all(debug_assertions, feature = "dev-tools"))]
                        {
                            state.dev_tools.render_stats = stats;
                        }
                        #[cfg(not(all(debug_assertions, feature = "dev-tools")))]
                        let _ = stats;
                    }
                    Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                        let size = state.window.inner_size();
                        state.renderer.resize(size.width, size.height);
                    }
                    Err(wgpu::SurfaceError::OutOfMemory) => {
                        log::error!("Out of GPU memory!");
                        event_loop.exit();
                    }
                    Err(wgpu::SurfaceError::Timeout) => {
                        log::warn!("Surface timeout");
                    }
                    Err(wgpu::SurfaceError::Other) => {
                        log::warn!("Surface other error");
                    }
                }

                if state.mode == AppMode::Loading {
                    match state.loading_step {
                        0 => {
                            state.loading_step = 1;
                        }
                        1 => {
                            state.scene = Scene::new();
                            state.loading_step = 2;
                        }
                        2 => {
                            state.scene.camera.aspect_ratio = state.main_menu.camera.aspect_ratio;
                            state.renderer.refresh_terrain_mesh(&state.scene);
                            state.renderer.sync_terrain_heightmap(&state.scene.terrain);
                            state.renderer.upload_village_assets(
                                &state.scene.village_models,
                                state.scene.village_textures.as_ref(),
                            );
                            state.renderer.upload_pbr_assets(
                                &state.scene.pbr_models,
                                &state.scene.pbr_textures,
                            );
                            state.loading_step = 3;
                        }
                        _ => {
                            state
                                .minimap
                                .bake_static_map(&state.scene.terrain, &state.scene.nature_objects);
                            state.mode = AppMode::Playing;
                            state.show_settings = false;
                            state.set_cursor_locked(true);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(state) = self.state.as_ref() {
            state.window.request_redraw();
        }
    }
}

fn draw_pause_backdrop(ctx: &egui::Context) {
    let screen_rect = ctx.screen_rect();
    egui::Area::new(egui::Id::new("pause_backdrop"))
        .fixed_pos(screen_rect.min)
        .order(egui::Order::Background)
        .show(ctx, |ui| {
            ui.painter()
                .rect_filled(screen_rect, 0.0, uistyle::OVERLAY_DARK);
        });
}

fn draw_pause_menu(ctx: &egui::Context, ui_assets: &UiAssets) -> MenuAction {
    let mut action = MenuAction::None;

    egui::Window::new("pause_menu_panel")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .frame(egui::Frame::NONE)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .fixed_size([300.0, 290.0])
        .show(ctx, |ui| {
            let panel_rect = ui.max_rect();
            ui_assets.paint_panel(ui, panel_rect, egui::Color32::from_rgb(38, 46, 62));

            ui.add_space(18.0);
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new("JOGO PAUSADO")
                        .size(22.0)
                        .strong()
                        .color(uistyle::TEXT_PRIMARY),
                );
                ui.add_space(4.0);
                ui_assets.draw_divider(ui, 220.0);
                ui.add_space(12.0);

                if ui_assets.button(ui, [230.0, 38.0], "Continuar") {
                    action = MenuAction::ResumeGame;
                }
                ui.add_space(8.0);
                if ui_assets.button(ui, [230.0, 38.0], "Configurações") {
                    action = MenuAction::OpenSettings;
                }
                ui.add_space(8.0);
                if ui_assets.button(ui, [230.0, 38.0], "Voltar para o menu principal") {
                    action = MenuAction::MainMenu;
                }
                ui.add_space(8.0);
                if ui_assets.button(ui, [230.0, 38.0], "Sair do jogo") {
                    action = MenuAction::ExitGame;
                }
            });
        });

    action
}
