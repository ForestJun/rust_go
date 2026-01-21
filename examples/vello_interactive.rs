//! # Vello-based interactive renderer for Game
//!
//! Run with: `cargo run --example vello_interactive --features render`
//! Controls:
//!   Mouse - Move towards cursor
//!   W - Split
//!   Q - Eject spore
//!   Space - Toggle auto-play / manual control
//!   V - Toggle partial/full vision
//!   1-4 - Select player to control
//!   R - Reset game
//!   +/- - Add/Remove 50 food balls
//!   [/] - Add/Remove 5 thorns balls
//!   D - Toggle debug info
//!   Escape - Exit

use std::collections::HashMap;
use std::sync::Arc;

use rust_go::balls::{Ball, FoodBall, ThornsBall};
use rust_go::managers::Manager;
use rust_go::{Action, PlayerId, Server, ServerConfig};
use vello::{
    kurbo::{Affine, Circle, Line, Rect, Stroke as KurboStroke},
    peniko::{Color, Fill},
    util::{RenderContext, RenderSurface},
    wgpu, AaConfig, AaSupport, RenderParams, Renderer, RendererOptions, Scene,
};
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::ActiveEventLoop,
    event_loop::EventLoop,
    keyboard::{KeyCode, PhysicalKey},
    window::Window,
    window::WindowAttributes,
};

fn main() {
    println!("=== Game Vello Renderer ===");

    // Create server with PrecisionSimd collision detection (fastest for large balls around small balls)
    // Create server with PrecisionSimd collision detection (fastest for large balls around small balls)
    let config = ServerConfig {
        team_num: 256,
        collision_detection: rust_go::core::CollisionDetectionConfig {
            detection_type: rust_go::core::CollisionDetectionType::PrecisionSimd,
            ..Default::default()
        },
        ..Default::default()
    };

    let mut server = Server::new(config);
    server.reset();

    println!("Server initialized");
    println!(
        "Map: {}x{}",
        server.border().width(),
        server.border().height()
    );
    println!(
        "Players: {}",
        server.managers.player.get_all_player_info().len()
    );

    // Create event loop
    let event_loop = EventLoop::new().expect("Failed to create event loop");

    let vision_x_min: f32 = 32.0;
    let vision_y_min: f32 = 32.0;
    let scale_up_ratio: f32 = 1.8;
    let scale_up_len = vision_x_min.max(vision_y_min);
    let viewport_size = scale_up_len * scale_up_ratio;

    // Create application
    let mut app = VelloApp {
        context: RenderContext::new(),
        renderers: Vec::new(),
        state: AppState::Suspended(None),
        server,
        scale: 5.0,
        auto_play: true, // Start with auto-play
        player_control: None,
        mouse_pos: (512.0, 512.0), // Center of 1024x1024 window
        key_states: HashMap::new(),
        scene: Scene::new(),
        last_frame_time: std::time::Instant::now(),
        last_server_step: std::time::Instant::now(),
        frame_count: 0,
        tick_count: 0,
        partial_vision: true, // Default to partial vision like Game
        viewport_size,        // Game vision viewport (36.0 x 36.0)
        render_scale: 1.0,
        player_screen_pos: None,
        debug_enabled: false,
        last_debug_update: std::time::Instant::now(),
        window_width: 1024.0,  // Initial window width
        window_height: 1024.0, // Initial window height
        accumulator: std::time::Duration::ZERO,
    };

    println!("Vello renderer initialized");
    println!("\n=== Controls ===");
    println!("Mouse - Move towards cursor");
    println!("W - Split");
    println!("Q - Eject spore");
    println!("Space - Toggle auto-play / manual control");
    println!("V - Toggle partial/full vision");
    println!("1-4 - Select player to control");
    println!("R - Reset game");
    println!("+/- - Add/Remove 1000 food balls");
    println!("[/] - Add/Remove 5 thorns balls");
    println!("D - Toggle debug info");
    println!("Escape - Exit");
    println!("================\n");

    // Run event loop
    let _ = event_loop.run_app(&mut app);
}

enum AppState {
    Suspended(Option<Arc<Window>>),
    Active {
        surface: Box<RenderSurface<'static>>,
        window: Arc<Window>,
    },
}

struct VelloApp {
    context: RenderContext,
    renderers: Vec<Option<Renderer>>,
    state: AppState,
    server: Server,
    scale: f32,
    auto_play: bool,
    player_control: Option<PlayerId>,
    mouse_pos: (f32, f32),
    key_states: HashMap<KeyCode, bool>,
    scene: Scene,
    last_frame_time: std::time::Instant,
    last_server_step: std::time::Instant,
    frame_count: u32,
    tick_count: u32,
    partial_vision: bool,
    viewport_size: f32, // Game vision viewport size (36.0 x 36.0)
    // Store render transform for mouse direction calculation
    render_scale: f32,
    player_screen_pos: Option<(f32, f32)>, // Player's position on screen
    debug_enabled: bool,                   // Show debug info
    last_debug_update: std::time::Instant, // Throttle debug output
    window_width: f32,                     // Current window width (for resize handling)
    window_height: f32,                    // Current window height (for resize handling)
    accumulator: std::time::Duration,
}

impl VelloApp {
    fn calculate_viewport(&self, player_id: Option<PlayerId>) -> (f32, f32, f32, f32, f32, f32) {
        let border = self.server.border();

        // Default to full map if full vision is enabled
        if !self.partial_vision {
            let center_x = (border.minx + border.maxx) / 2.0;
            let center_y = (border.miny + border.maxy) / 2.0;
            return (
                center_x,
                center_y,
                border.minx,
                border.miny,
                border.maxx,
                border.maxy,
            );
        }

        // Partial vision logic
        if let Some(pid) = player_id {
            // Get player's balls
            let all_balls = self.server.managers.player.get_all_balls();
            let player_balls: Vec<_> = all_balls.iter().filter(|c| c.player_id == pid).collect();

            if !player_balls.is_empty() {
                // Calculate bounding box of all player's balls
                let mut min_x = f32::MAX;
                let mut max_x = f32::MIN;
                let mut min_y = f32::MAX;
                let mut max_y = f32::MIN;

                for ball in &player_balls {
                    let pos = ball.position();
                    let radius = ball.radius();
                    min_x = min_x.min(pos.x - radius);
                    max_x = max_x.max(pos.x + radius);
                    min_y = min_y.min(pos.y - radius);
                    max_y = max_y.max(pos.y + radius);
                }

                // Calculate center of spread
                let center_x = (min_x + max_x) / 2.0;
                let center_y = (min_y + max_y) / 2.0;

                // Calculate viewport from ball spread with padding
                // Padding 3.0 means balls occupy at most 1/3 of the screen dimension
                let padding = 3.0;
                let spread_width = max_x - min_x;
                let spread_height = max_y - min_y;

                // Determine base dimensions required to cover the balls
                let required_width = spread_width * padding;
                let required_height = spread_height * padding;

                // Ensure minimum viewport size
                // We use viewport_size (36.0) as the minimum dimension
                let final_viewport_width = required_width.max(self.viewport_size);
                let final_viewport_height = required_height.max(self.viewport_size);

                // Calculate raw viewport bounds centered on spread
                let mut viewport_min_x = center_x - final_viewport_width / 2.0;
                let mut viewport_max_x = center_x + final_viewport_width / 2.0;
                let mut viewport_min_y = center_y - final_viewport_height / 2.0;
                let mut viewport_max_y = center_y + final_viewport_height / 2.0;

                // Clamp to border logic
                // X Axis
                if viewport_min_x < border.minx {
                    let diff = border.minx - viewport_min_x;
                    viewport_min_x += diff;
                    viewport_max_x += diff;
                }
                if viewport_max_x > border.maxx {
                    let diff = viewport_max_x - border.maxx;
                    viewport_min_x -= diff;
                    viewport_max_x -= diff;
                }
                // Hard clamp if still out of bounds
                viewport_min_x = viewport_min_x.max(border.minx);
                viewport_max_x = viewport_max_x.min(border.maxx);

                // Y Axis
                if viewport_min_y < border.miny {
                    let diff = border.miny - viewport_min_y;
                    viewport_min_y += diff;
                    viewport_max_y += diff;
                }
                if viewport_max_y > border.maxy {
                    let diff = viewport_max_y - border.maxy;
                    viewport_min_y -= diff;
                    viewport_max_y -= diff;
                }
                viewport_min_y = viewport_min_y.max(border.miny);
                viewport_max_y = viewport_max_y.min(border.maxy);

                // Recalculate center based on clamped viewport
                let actual_center_x = (viewport_min_x + viewport_max_x) / 2.0;
                let actual_center_y = (viewport_min_y + viewport_max_y) / 2.0;

                return (
                    actual_center_x,
                    actual_center_y,
                    viewport_min_x,
                    viewport_min_y,
                    viewport_max_x,
                    viewport_max_y,
                );
            }
        }

        // Fallback: No player selected or player has no balls
        // Try to follow the first available ball (any player's ball)
        let all_balls = self.server.managers.player.get_all_balls();
        if let Some(first_ball) = all_balls.first() {
            let center_x = first_ball.position().x;
            let center_y = first_ball.position().y;
            let half_size = self.viewport_size / 2.0;

            // Calculate viewport centered on first ball
            let mut viewport_min_x = center_x - half_size;
            let mut viewport_max_x = center_x + half_size;
            let mut viewport_min_y = center_y - half_size;
            let mut viewport_max_y = center_y + half_size;

            // Clamp to border
            if viewport_min_x < border.minx {
                let diff = border.minx - viewport_min_x;
                viewport_min_x += diff;
                viewport_max_x += diff;
            }
            if viewport_max_x > border.maxx {
                let diff = viewport_max_x - border.maxx;
                viewport_min_x -= diff;
                viewport_max_x -= diff;
            }
            viewport_min_x = viewport_min_x.max(border.minx);
            viewport_max_x = viewport_max_x.min(border.maxx);

            if viewport_min_y < border.miny {
                let diff = border.miny - viewport_min_y;
                viewport_min_y += diff;
                viewport_max_y += diff;
            }
            if viewport_max_y > border.maxy {
                let diff = viewport_max_y - border.maxy;
                viewport_min_y -= diff;
                viewport_max_y -= diff;
            }
            viewport_min_y = viewport_min_y.max(border.miny);
            viewport_max_y = viewport_max_y.min(border.maxy);

            return (
                center_x,
                center_y,
                viewport_min_x,
                viewport_min_y,
                viewport_max_x,
                viewport_max_y,
            );
        }

        // Ultimate fallback: no balls at all, use map center
        let center_x = (border.minx + border.maxx) / 2.0;
        let center_y = (border.miny + border.maxy) / 2.0;
        let half_size = self.viewport_size / 2.0;

        let min_x = (center_x - half_size).max(border.minx);
        let max_x = (center_x + half_size).min(border.maxx);
        let min_y = (center_y - half_size).max(border.miny);
        let max_y = (center_y + half_size).min(border.maxy);

        (center_x, center_y, min_x, min_y, max_x, max_y)
    }
}

impl ApplicationHandler for VelloApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let AppState::Suspended(cached) = &mut self.state else {
            return;
        };

        let window = cached.take().unwrap_or_else(|| {
            Arc::new(
                event_loop
                    .create_window(
                        WindowAttributes::default()
                            .with_title("Game - Vello Renderer")
                            .with_inner_size(PhysicalSize::new(1024, 1024)),
                    )
                    .expect("Failed to create window"),
            )
        });

        let size = window.inner_size();

        // Update window size in app state
        self.window_width = size.width as f32;
        self.window_height = size.height as f32;

        // Create surface using RenderContext
        let surface = pollster::block_on(self.context.create_surface(
            window.clone(),
            size.width,
            size.height,
            wgpu::PresentMode::AutoVsync,
        ))
        .expect("Failed to create surface");

        // Ensure renderers vector is large enough
        if self.renderers.len() <= surface.dev_id {
            self.renderers.resize_with(surface.dev_id + 1, || None);
        }

        // Create renderer for this surface's device if not already created
        self.renderers[surface.dev_id].get_or_insert_with(|| {
            Renderer::new(
                &self.context.devices[surface.dev_id].device,
                RendererOptions {
                    antialiasing_support: AaSupport::area_only(),
                    use_cpu: false,
                    ..Default::default()
                },
            )
            .expect("Failed to create renderer")
        });

        self.state = AppState::Active {
            surface: Box::new(surface),
            window,
        };

        println!("Surface resumed and configured");
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        if let AppState::Active { window, .. } = &self.state {
            self.state = AppState::Suspended(Some(window.clone()));
        }
    }

    fn window_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        window_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        let AppState::Active { surface, window } = &mut self.state else {
            return;
        };

        if window.id() != window_id {
            return;
        }

        match event {
            WindowEvent::CloseRequested => {
                _event_loop.exit();
            }
            WindowEvent::Resized(size) => {
                if size.width > 0 && size.height > 0 {
                    println!("Window resized to {:?}", size);
                    // Update window size in app state
                    self.window_width = size.width as f32;
                    self.window_height = size.height as f32;
                    self.context
                        .resize_surface(surface, size.width, size.height);
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                // Update mouse position for direction control
                self.mouse_pos = (position.x as f32, position.y as f32);
            }
            WindowEvent::KeyboardInput { event, .. } => {
                // Track key state
                if let PhysicalKey::Code(key_code) = event.physical_key {
                    match event.state {
                        ElementState::Pressed => {
                            self.key_states.insert(key_code, true);
                            self.handle_key_press(key_code, _event_loop);
                        }
                        ElementState::Released => {
                            self.key_states.insert(key_code, false);
                        }
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                // Mouse click could be used for additional actions
                if state == ElementState::Pressed {
                    match button {
                        MouseButton::Left => {
                            // Left click - could be used for quick split
                        }
                        MouseButton::Right => {
                            // Right click - could be used for quick eject
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        // Game server runs at 20 FPS (50ms per frame)
        let frame_duration = std::time::Duration::from_millis(50); // 1000ms / 20 fps
        let elapsed = self.last_server_step.elapsed();

        if elapsed >= frame_duration {
            // Use unified viewport calculation
            let (
                _center_x,
                _center_y,
                viewport_min_x,
                viewport_min_y,
                viewport_max_x,
                viewport_max_y,
            ) = self.calculate_viewport(self.player_control);

            // Calculate render scale and player screen position
            let viewport_width = viewport_max_x - viewport_min_x;
            let viewport_height = viewport_max_y - viewport_min_y;
            let scale_x = self.window_width / viewport_width;
            let scale_y = self.window_height / viewport_height;
            let render_scale = scale_x.min(scale_y);

            // Calculate offset for centering
            let offset_x = (self.window_width - viewport_width * render_scale) / 2.0
                - viewport_min_x * render_scale;
            let offset_y = (self.window_height - viewport_height * render_scale) / 2.0
                - viewport_min_y * render_scale;

            // Calculate viewport center screen position (for mouse direction)
            let actual_center_x = (viewport_min_x + viewport_max_x) / 2.0;
            let actual_center_y = (viewport_min_y + viewport_max_y) / 2.0;
            let player_screen_x = actual_center_x * render_scale + offset_x;
            let player_screen_y = actual_center_y * render_scale + offset_y;

            // Save render parameters for mouse direction calculation
            self.render_scale = render_scale;
            self.player_screen_pos = Some((player_screen_x, player_screen_y));

            // Decoupled game loop: Fixed time step accumulator
            let now = std::time::Instant::now();
            let delta = now.duration_since(self.last_server_step);
            self.last_server_step = now;
            self.accumulator += delta;

            let ticks_per_sec = self.server.config().fps as f32;
            let tick_interval = std::time::Duration::from_secs_f32(1.0 / ticks_per_sec);

            // Cap accumulator to avoid spiral of death (max 1 tick per frame)
            // If simulation is slow, we slow down the game time rather than freezing
            if self.accumulator > std::time::Duration::from_secs_f32(0.05) {
                self.accumulator = std::time::Duration::from_secs_f32(0.05);
            }

            // Perform as many ticks as needed
            while self.accumulator >= tick_interval {
                self.accumulator -= tick_interval;

                if self.server.is_game_over() {
                    println!(
                        "Game Over (Frame {} reached). Resetting...",
                        self.server.frame_count()
                    );
                    self.server.reset();
                    if self.debug_enabled {
                        self.print_debug_info();
                    }
                } else if self.auto_play {
                    step_game_auto(&mut self.server);
                    self.tick_count += 1;
                } else if let Some(player_id) = self.player_control {
                    // Manual control with mouse direction
                    step_game_manual(
                        &mut self.server,
                        player_id,
                        &self.key_states,
                        self.mouse_pos,
                        self.player_screen_pos.unwrap_or((640.0, 360.0)),
                        self.window_width,
                        self.window_height,
                    );
                    self.tick_count += 1;
                }
            }
        }

        // Calculate viewport before taking mutable borrow of state
        let player_control = self.player_control;
        let (_camera_x, _camera_y, viewport_min_x, viewport_min_y, viewport_max_x, viewport_max_y) =
            self.calculate_viewport(player_control);

        // Render if we have an active surface
        let AppState::Active { surface, window } = &mut self.state else {
            return;
        };

        // Reset and rebuild scene
        self.scene.reset();

        // Get border for rendering
        let border = self.server.border();

        // Calculate transform to center the camera on screen
        let viewport_width = viewport_max_x - viewport_min_x;
        let viewport_height = viewport_max_y - viewport_min_y;

        // Scale to fit viewport in window while maintaining aspect ratio
        let scale_x = self.window_width / viewport_width;
        let scale_y = self.window_height / viewport_height;
        let scale = scale_x.min(scale_y);

        let offset_x = (self.window_width - viewport_width * scale) / 2.0 - viewport_min_x * scale;
        let offset_y =
            (self.window_height - viewport_height * scale) / 2.0 - viewport_min_y * scale;

        let transform =
            Affine::translate((offset_x as f64, offset_y as f64)) * Affine::scale(scale as f64);

        // Calculate actual visible world bounds for culling
        // Because we preserve aspect ratio, the visible area might be larger than viewport
        let visible_min_x = (0.0 - offset_x) / scale;
        let visible_max_x = (self.window_width - offset_x) / scale;
        let visible_min_y = (0.0 - offset_y) / scale;
        let visible_max_y = (self.window_height - offset_y) / scale;

        // Draw full border (dimmed in partial vision)
        let border_rect = Rect::new(
            border.minx as f64,
            border.miny as f64,
            border.maxx as f64,
            border.maxy as f64,
        );
        let border_color = if self.partial_vision {
            Color::from_rgba8(100, 100, 120, 50) // Semi-transparent in partial vision
        } else {
            Color::from_rgb8(100, 100, 120)
        };

        self.scene.stroke(
            &KurboStroke::new(2.0 / scale as f64),
            transform,
            border_color,
            None,
            &border_rect,
        );

        // Game color scheme
        // Food: (253, 246, 227) - cream/white
        // Thorns: (107, 194, 12) - green
        // Spore: (255, 153, 18) - orange
        // Team 0: (38, 139, 210) - blue
        // Team 1: (254, 223, 2) - yellow
        // Team 2: (177, 109, 202) - purple
        // Team 3: (42, 161, 152) - green
        // Background: (0, 43, 54) - dark blue-gray

        // Draw food balls (cream color)
        for food in self.server.managers.food.get_all_balls() {
            let pos = Ball::position(food);
            let radius = Ball::radius(food);

            // Culling: Check if outside visible area
            if pos.x + radius < visible_min_x
                || pos.x - radius > visible_max_x
                || pos.y + radius < visible_min_y
                || pos.y - radius > visible_max_y
            {
                continue;
            }

            // Culling: Check if too small to see (sub-pixel)
            if radius * scale < 0.5 {
                continue;
            }

            let center = (pos.x as f64, pos.y as f64);
            let circle = Circle::new(center, radius as f64);
            self.scene.fill(
                Fill::NonZero,
                transform,
                Color::from_rgb8(253, 246, 227), // Game FOOD_COLOR
                None,
                &circle,
            );
        }

        // Draw thorns balls (green)
        for thorns in self.server.managers.thorns.get_all_balls() {
            let pos = Ball::position(thorns);
            let radius = Ball::radius(thorns);

            // Culling
            if pos.x + radius < visible_min_x
                || pos.x - radius > visible_max_x
                || pos.y + radius < visible_min_y
                || pos.y - radius > visible_max_y
                || radius * scale < 0.5
            {
                continue;
            }

            let center = (pos.x as f64, pos.y as f64);
            let circle = Circle::new(center, radius as f64);
            self.scene.fill(
                Fill::NonZero,
                transform,
                Color::from_rgb8(107, 194, 12), // Game THORNS_COLOR
                None,
                &circle,
            );
        }

        // Draw spore balls (orange)
        for spore in self.server.managers.spore.get_all_balls() {
            let pos = Ball::position(spore);
            let radius = Ball::radius(spore);

            // Culling
            if pos.x + radius < viewport_min_x
                || pos.x - radius > viewport_max_x
                || pos.y + radius < viewport_min_y
                || pos.y - radius > viewport_max_y
                || radius * scale < 0.5
            {
                continue;
            }

            let center = (pos.x as f64, pos.y as f64);
            let circle = Circle::new(center, radius as f64);
            self.scene.fill(
                Fill::NonZero,
                transform,
                Color::from_rgb8(255, 153, 18), // Game SPORE_COLOR
                None,
                &circle,
            );
        }

        // Draw clone balls (team colors) - always draw controlled player's balls

        for clone in self.server.managers.player.get_all_balls() {
            let pos = Ball::position(clone);
            let radius = Ball::radius(clone);

            // Culling
            if pos.x + radius < viewport_min_x
                || pos.x - radius > viewport_max_x
                || pos.y + radius < viewport_min_y
                || pos.y - radius > viewport_max_y
                || radius * scale < 0.5
            {
                continue;
            }

            let color = get_team_color(clone.team_id);
            let center = (pos.x as f64, pos.y as f64);
            let circle = Circle::new(center, radius as f64);

            // Highlight controlled player's clones
            if self.player_control == Some(clone.player_id) {
                // Draw white outline for controlled player
                self.scene.stroke(
                    &KurboStroke::new(3.0 / scale as f64),
                    transform,
                    Color::from_rgb8(255, 255, 255),
                    None,
                    &circle,
                );
            }

            self.scene
                .fill(Fill::NonZero, transform, color, None, &circle);
        }

        // Draw direction indicator for controlled player (pointing from largest ball toward mouse)
        if let Some(player_id) = self.player_control {
            let all_balls = self.server.managers.player.get_all_balls();
            let player_balls: Vec<_> = all_balls
                .iter()
                .filter(|c| c.player_id == player_id)
                .collect();

            if !player_balls.is_empty() {
                // Find the largest ball (same as camera logic)
                let largest_ball = player_balls
                    .iter()
                    .max_by(|a, b| {
                        use std::cmp::Ordering;
                        let score_a = a.score();
                        let score_b = b.score();
                        score_a.partial_cmp(&score_b).unwrap_or(Ordering::Equal)
                    })
                    .unwrap();

                let pos = largest_ball.position();
                let center = (pos.x as f64, pos.y as f64);

                // Calculate direction from player's screen position to mouse
                let player_screen = self.player_screen_pos.unwrap_or((640.0, 360.0));

                let mouse_dx = (self.mouse_pos.0 - player_screen.0) / scale;
                let mouse_dy = (self.mouse_pos.1 - player_screen.1) / scale;

                // Draw direction arrow
                let arrow_length = 10.0; // Arrow length in game units
                let length = (mouse_dx * mouse_dx + mouse_dy * mouse_dy).sqrt();
                let (dx, dy) = if length > 0.0 {
                    (
                        mouse_dx / length * arrow_length,
                        mouse_dy / length * arrow_length,
                    )
                } else {
                    (arrow_length, 0.0)
                };

                let arrow_end = (center.0 + dx as f64, center.1 + dy as f64);

                // Draw a line from largest ball center toward mouse
                self.scene.stroke(
                    &KurboStroke::new(2.0 / scale as f64),
                    transform,
                    Color::from_rgb8(255, 255, 0),
                    None,
                    &Line::new(center, arrow_end),
                );
            }
        }

        // Get device handle for this surface
        let device_handle = &self.context.devices[surface.dev_id];

        // Render to the surface's target texture (Rgba8Unorm with STORAGE_BINDING)
        self.renderers[surface.dev_id]
            .as_mut()
            .unwrap()
            .render_to_texture(
                &device_handle.device,
                &device_handle.queue,
                &self.scene,
                &surface.target_view,
                &RenderParams {
                    base_color: Color::from_rgb8(13, 13, 26),
                    width: surface.config.width,
                    height: surface.config.height,
                    antialiasing_method: AaConfig::Area,
                },
            )
            .expect("Render failed");

        // Get the surface texture and blit the rendered image to it
        let surface_texture = surface
            .surface
            .get_current_texture()
            .expect("Failed to get surface texture");

        let mut encoder =
            device_handle
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("Blit encoder"),
                });

        // Use the blitter to copy from render target to surface
        surface.blitter.copy(
            &device_handle.device,
            &mut encoder,
            &surface.target_view,
            &surface_texture
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default()),
        );

        device_handle.queue.submit(Some(encoder.finish()));
        surface_texture.present();

        // Request next frame - THIS IS THE KEY FOR AUTO-REFRESH
        window.request_redraw();

        // Update frame rate display
        self.frame_count += 1;
        let now = std::time::Instant::now();
        if now.duration_since(self.last_frame_time).as_secs() >= 1 {
            let duration = now.duration_since(self.last_frame_time).as_secs_f32();
            let fps = self.frame_count as f32 / duration;
            let tps = self.tick_count as f32 / duration;

            let mode = if self.auto_play {
                "AUTO".to_string()
            } else if let Some(pid) = self.player_control {
                format!("MANUAL (P{})", pid)
            } else {
                "MANUAL (no player)".to_string()
            };

            let vision_mode = if self.partial_vision {
                "PARTIAL"
            } else {
                "FULL"
            };

            window.set_title(&format!(
                "Game - {} | {} | TPS: {:.1} | FPS: {:.1} | Frame: {} | Food:{} Thorns:{} Spore:{} Players:{}{}",
                mode,
                vision_mode,
                tps,
                fps,
                self.server.frame_count(),
                self.server.managers.food.get_all_balls().len(),
                self.server.managers.thorns.get_all_balls().len(),
                self.server.managers.spore.get_all_balls().len(),
                self.server.managers.player.get_all_balls().len(),
                if self.debug_enabled { " [DEBUG]" } else { "" },
            ));
            self.frame_count = 0;
            self.tick_count = 0;
            self.last_frame_time = now;
        }

        // Update debug info if enabled
        self.update_debug_info();
    }
}

impl VelloApp {
    fn handle_key_press(&mut self, key_code: KeyCode, event_loop: &ActiveEventLoop) {
        match key_code {
            KeyCode::Space => {
                self.auto_play = !self.auto_play;
                if self.auto_play {
                    self.player_control = None;
                    println!("Switched to AUTO-PLAY mode");
                } else {
                    // Auto-select first player when switching to manual mode
                    let players = self.server.managers.player.get_all_player_info();
                    if !players.is_empty() {
                        self.player_control = Some(players[0].player_id);
                        println!(
                            "Switched to MANUAL mode - Controlling Player {}",
                            players[0].player_id
                        );
                    } else {
                        println!("Switched to MANUAL mode - No players available");
                    }
                }
            }
            KeyCode::KeyV => {
                self.partial_vision = !self.partial_vision;
                println!(
                    "Vision mode: {}",
                    if self.partial_vision {
                        "PARTIAL"
                    } else {
                        "FULL"
                    }
                );
            }
            KeyCode::KeyR => {
                self.server.reset();
                println!("Game reset");
            }
            KeyCode::Escape => {
                event_loop.exit();
            }
            KeyCode::Digit1 | KeyCode::Numpad1 => {
                if !self.auto_play {
                    let players = self.server.managers.player.get_all_player_info();
                    if !players.is_empty() {
                        self.player_control = Some(players[0].player_id);
                        println!("Controlling Player {}", players[0].player_id);
                    }
                }
            }
            KeyCode::Digit2 | KeyCode::Numpad2 => {
                if !self.auto_play {
                    let players = self.server.managers.player.get_all_player_info();
                    if players.len() > 1 {
                        self.player_control = Some(players[1].player_id);
                        println!("Controlling Player {}", players[1].player_id);
                    }
                }
            }
            KeyCode::Digit3 | KeyCode::Numpad3 => {
                if !self.auto_play {
                    let players = self.server.managers.player.get_all_player_info();
                    if players.len() > 2 {
                        self.player_control = Some(players[2].player_id);
                        println!("Controlling Player {}", players[2].player_id);
                    }
                }
            }
            KeyCode::Digit4 | KeyCode::Numpad4 => {
                if !self.auto_play {
                    let players = self.server.managers.player.get_all_player_info();
                    if players.len() > 3 {
                        self.player_control = Some(players[3].player_id);
                        println!("Controlling Player {}", players[3].player_id);
                    }
                }
            }
            KeyCode::KeyD => {
                self.debug_enabled = !self.debug_enabled;
                println!(
                    "Debug info: {}",
                    if self.debug_enabled { "ON" } else { "OFF" }
                );
                if self.debug_enabled {
                    self.print_debug_info();
                }
            }
            KeyCode::Equal | KeyCode::NumpadAdd => {
                // Add 1000 food balls
                let border = *self.server.border();
                for _ in 0..1000 {
                    let ball = FoodBall::random(&border, 100.0, 100.0);
                    self.server.managers.food.add_ball(ball);
                }
                println!(
                    "Added 1000 food balls (total: {})",
                    self.server.managers.food.ball_count()
                );
                if self.debug_enabled {
                    self.print_debug_info();
                }
            }
            KeyCode::Minus | KeyCode::NumpadSubtract => {
                // Remove 1000 food balls
                let balls: Vec<_> = self
                    .server
                    .managers
                    .food
                    .get_all_balls()
                    .into_iter()
                    .take(1000)
                    .map(|b| b.ball_id())
                    .collect();
                for ball_id in balls {
                    self.server.managers.food.remove_ball(ball_id);
                }
                let removed = 1000.min(self.server.managers.food.ball_count() + 1000);
                println!(
                    "Removed {} food balls (total: {})",
                    removed,
                    self.server.managers.food.ball_count()
                );
                if self.debug_enabled {
                    self.print_debug_info();
                }
            }
            KeyCode::ArrowUp => {
                if let Some(player_id) = self.player_control {
                    let mut total_added = 0.0;
                    // Gather balls first to avoid borrow issues
                    let balls: Vec<_> = self
                        .server
                        .managers
                        .player
                        .get_all_balls()
                        .into_iter()
                        .filter(|b| b.player_id == player_id)
                        .map(|b| b.ball_id())
                        .collect();

                    for ball_id in balls {
                        if let Some(ball) = self.server.managers.player.get_clone_mut(ball_id) {
                            let new_score = ball.score() + 10000.0;
                            ball.set_score(new_score);
                            total_added += 10000.0;
                        }
                    }
                    if total_added > 0.0 {
                        println!(
                            "Player {} size INCREASED (Total +{})",
                            player_id, total_added
                        );
                    }
                }
            }
            KeyCode::ArrowDown => {
                if let Some(player_id) = self.player_control {
                    let mut total_removed = 0.0;
                    let balls: Vec<_> = self
                        .server
                        .managers
                        .player
                        .get_all_balls()
                        .into_iter()
                        .filter(|b| b.player_id == player_id)
                        .map(|b| b.ball_id())
                        .collect();

                    for ball_id in balls {
                        if let Some(ball) = self.server.managers.player.get_clone_mut(ball_id) {
                            let current = ball.score();
                            if current > 100.0 {
                                let new_score = (current - 10000.0).max(10.0);
                                let diff = current - new_score;
                                ball.set_score(new_score);
                                total_removed += diff;
                            }
                        }
                    }
                    if total_removed > 0.0 {
                        println!(
                            "Player {} size DECREASED (Total -{})",
                            player_id, total_removed
                        );
                    }
                }
            }
            KeyCode::BracketRight => {
                // Add 5 thorns balls
                let border = *self.server.border();
                for _ in 0..5 {
                    let ball = ThornsBall::random(&border, 10000.0, 15000.0);
                    self.server.managers.thorns.add_ball(ball);
                }
                println!(
                    "Added 5 thorns balls (total: {})",
                    self.server.managers.thorns.ball_count()
                );
                if self.debug_enabled {
                    self.print_debug_info();
                }
            }
            KeyCode::BracketLeft => {
                // Remove 5 thorns balls
                let balls: Vec<_> = self
                    .server
                    .managers
                    .thorns
                    .get_all_balls()
                    .into_iter()
                    .take(5)
                    .map(|b| b.ball_id())
                    .collect();
                for ball_id in balls {
                    self.server.managers.thorns.remove_ball(ball_id);
                }
                let removed = 5.min(self.server.managers.thorns.ball_count() + 5);
                println!(
                    "Removed {} thorns balls (total: {})",
                    removed,
                    self.server.managers.thorns.ball_count()
                );
                if self.debug_enabled {
                    self.print_debug_info();
                }
            }
            _ => {}
        }
    }

    fn print_debug_info(&self) {
        println!("\n=== Debug Info ===");
        println!("Frame: {}", self.server.frame_count());
        println!("Food balls: {}", self.server.managers.food.ball_count());
        println!("Thorns balls: {}", self.server.managers.thorns.ball_count());
        println!("Spore balls: {}", self.server.managers.spore.ball_count());
        println!("Player balls: {}", self.server.managers.player.ball_count());

        // Count player balls per player
        let mut player_ball_counts: std::collections::HashMap<uuid::Uuid, usize> =
            std::collections::HashMap::new();
        for clone in self.server.managers.player.get_all_balls() {
            *player_ball_counts.entry(clone.player_id).or_insert(0) += 1;
        }

        println!("\nPlayer ball counts:");
        for player_info in self.server.managers.player.get_all_player_info() {
            let count = *player_ball_counts.get(&player_info.player_id).unwrap_or(&0);
            let score = player_info.score;
            println!(
                "  Player {}: {} balls, score: {:.1}",
                player_info.player_id, count, score
            );
        }
        println!("==================\n");
    }

    fn update_debug_info(&mut self) {
        if self.debug_enabled {
            let now = std::time::Instant::now();
            // Update debug info every 0.5 seconds
            if now.duration_since(self.last_debug_update).as_secs_f32() >= 0.5 {
                self.last_debug_update = now;
                self.print_debug_info();
            }
        }
    }
}

/// Simple spatial grid for optimizing neighbor searches
struct SimpleGrid {
    cells: Vec<Vec<usize>>,
    width: f32,
    height: f32,
    cols: usize,
    rows: usize,
    cell_size: f32,
}

impl SimpleGrid {
    fn new(width: f32, height: f32, cell_size: f32) -> Self {
        let cols = (width / cell_size).ceil() as usize;
        let rows = (height / cell_size).ceil() as usize;
        Self {
            cells: vec![vec![]; cols * rows],
            width,
            height,
            cols,
            rows,
            cell_size,
        }
    }

    fn insert(&mut self, x: f32, y: f32, id: usize) {
        if x < 0.0 || x >= self.width || y < 0.0 || y >= self.height {
            return;
        }
        let c = (x / self.cell_size) as usize;
        let r = (y / self.cell_size) as usize;
        if c < self.cols && r < self.rows {
            self.cells[r * self.cols + c].push(id);
        }
    }

    fn query(&self, x: f32, y: f32, radius: f32, results: &mut Vec<usize>) {
        results.clear();
        let search_r = radius.max(0.0);

        let start_c = ((x - search_r) / self.cell_size).floor().max(0.0) as usize;
        let end_c = ((x + search_r) / self.cell_size)
            .floor()
            .min((self.cols - 1) as f32) as usize;

        let start_r = ((y - search_r) / self.cell_size).floor().max(0.0) as usize;
        let end_r = ((y + search_r) / self.cell_size)
            .floor()
            .min((self.rows - 1) as f32) as usize;

        for r in start_r..=end_r {
            for c in start_c..=end_c {
                results.extend_from_slice(&self.cells[r * self.cols + c]);
            }
        }
    }
}

/// Get bot actions for all players
fn get_bot_actions(server: &Server) -> HashMap<PlayerId, Action> {
    use rand::Rng;
    use rust_go::balls::Ball;
    use rust_go::balls::CloneBall;

    // 1. Get Game State Snapshots
    let food_balls = server.managers.food.get_all_balls();
    let all_clones = server.managers.player.get_all_balls();

    // Build Spatial Grid for Clones
    // Cell size 20.0 is reasonable for ball sizes (usually 2-50)
    let map_w = server.config().map_width;
    let map_h = server.config().map_height;
    let mut grid = SimpleGrid::new(map_w, map_h, 20.0);

    for (i, clone) in all_clones.iter().enumerate() {
        let p = clone.position();
        grid.insert(p.x, p.y, i);
    }

    // Group clones by player for processing
    let mut player_clones: HashMap<PlayerId, Vec<&CloneBall>> = HashMap::new();
    for clone in &all_clones {
        player_clones
            .entry(clone.player_id)
            .or_default()
            .push(clone);
    }

    let mut actions = HashMap::new();
    let mut query_buf = Vec::with_capacity(64); // Reusable buffer

    // 2. Decide Action for each player
    for (player_id, clones) in player_clones {
        if clones.is_empty() {
            continue;
        }

        // Calculate weighted center of player's clones
        let mut center_x = 0.0;
        let mut center_y = 0.0;
        let mut total_radius = 0.0;
        let mut max_radius = 0.0;

        for clone in &clones {
            let r = clone.radius();
            let p = clone.position();
            center_x += p.x * r;
            center_y += p.y * r;
            total_radius += r;
            if r > max_radius {
                max_radius = r;
            }
        }
        if total_radius > 0.0 {
            center_x /= total_radius;
            center_y /= total_radius;
        }

        // Strategy Priorities:
        // 1. Avoid dangerous enemies (radius > my_radius).
        // 2. Chase edible enemies (radius < my_radius).
        // 3. Eat food.

        let mut target_x = center_x;
        let mut target_y = center_y;
        let mut behavior_found = false;

        let mut nearest_threat_dist_sq = f32::MAX;
        let mut nearest_prey_dist_sq = f32::MAX;

        // Optimized: Scan other players using grid
        // Search radius: max_radius * 5.0 (Look reasonably far)
        // or fixed range like 200.0 (as used in original logic)
        let vision_range = 200.0;
        grid.query(center_x, center_y, vision_range, &mut query_buf);

        for &idx in &query_buf {
            if idx >= all_clones.len() {
                continue;
            }
            let other_clone = &all_clones[idx];

            if other_clone.player_id == player_id {
                continue;
            }

            let p = other_clone.position();
            let dx = p.x - center_x;
            let dy = p.y - center_y;
            let d_sq = dx * dx + dy * dy;
            let other_r = other_clone.radius();

            // Ignore far away enemies (Grid returns broad phase, double check)
            if d_sq > vision_range * vision_range {
                continue;
            }

            if other_r > max_radius * 1.05 {
                // Threat: Run AWAY
                if d_sq < nearest_threat_dist_sq {
                    nearest_threat_dist_sq = d_sq;
                    target_x = center_x - dx; // Move opposite
                    target_y = center_y - dy;
                }
            } else if other_r < max_radius * 0.9 {
                // Prey: Chase (only if no threat found yet)
                if d_sq < nearest_prey_dist_sq && nearest_threat_dist_sq == f32::MAX {
                    nearest_prey_dist_sq = d_sq;
                    target_x = p.x;
                    target_y = p.y;
                }
            }
        }

        if nearest_threat_dist_sq != f32::MAX {
            behavior_found = true;
        } else if nearest_prey_dist_sq != f32::MAX {
            behavior_found = true;
        }

        // If no enemy interaction, find food
        if !behavior_found && !food_balls.is_empty() {
            let mut min_food_dist_sq = f32::MAX;
            // Sample random food to save CPU
            let mut rng = rand::rng();
            let attempts = 20;
            for _ in 0..attempts {
                let idx = rng.random_range(0..food_balls.len());
                let food = food_balls[idx];
                let p = food.position();
                let dx = p.x - center_x;
                let dy = p.y - center_y;
                let d_sq = dx * dx + dy * dy;
                if d_sq < min_food_dist_sq {
                    min_food_dist_sq = d_sq;
                    target_x = p.x;
                    target_y = p.y;
                }
            }
        }

        // Calculate Direction
        let dir_x = target_x - center_x;
        let dir_y = target_y - center_y;
        let len = (dir_x * dir_x + dir_y * dir_y).sqrt();
        let (nx, ny) = if len > 0.0 {
            (dir_x / len, dir_y / len)
        } else {
            (0.0, 0.0)
        };

        // Check limit for split
        let can_split = if let Some(info) = server.managers.player.get_player_info(player_id) {
            info.clone_count
                < server
                    .config()
                    .manager_settings
                    .player_manager
                    .max_clone_num
        } else {
            false
        };

        let mut rng = rand::rng();
        // Rare random actions (0.5% chance)
        let action_type = if can_split && rng.random_range(0.0..1.0) < 0.005 {
            0
        }
        // Split
        else if rng.random_range(0.0..1.0) < 0.005 {
            1
        }
        // Eject
        else {
            -1
        };

        actions.insert(player_id, Action::new(nx, ny, action_type));
    }

    actions
}

/// Auto-play with random actions
fn step_game_auto(server: &mut Server) {
    let actions = get_bot_actions(server);
    server.step_one_frame(actions);
    server.step_one_frame(HashMap::new());
}

/// Manual control for a single player using mouse direction
fn step_game_manual(
    server: &mut Server,
    player_id: PlayerId,
    key_states: &HashMap<KeyCode, bool>,
    mouse_pos: (f32, f32),
    player_screen_pos: (f32, f32),
    window_width: f32,
    window_height: f32,
) {
    // Calculate direction from player's screen position to mouse position
    let dx = mouse_pos.0 - player_screen_pos.0;
    let dy = mouse_pos.1 - player_screen_pos.1;

    // Game logic: Normalized by window dimensions / 4
    // This matches Game's play.py behavior which uses (mouse - center) / (screen / 4)
    // This makes the joystick sensitivity consistent with the official Python client
    let rx = dx / (window_width / 4.0);
    let ry = dy / (window_height / 4.0);

    let length = (rx * rx + ry * ry).sqrt();

    // Deadzone and smoothing logic
    // User requested larger deadzone and smoother transition
    const DEADZONE: f32 = 0.2;

    let (dx, dy) = if length < DEADZONE {
        (0.0, 0.0)
    } else if length > 1.0 {
        // Normalize to unit vector if magnitude > 1.0 (clamping speed)
        (rx / length, ry / length)
    } else {
        // Smooth transition: Remap [DEADZONE, 1.0] to [0.0, 1.0]
        // This avoids jump from 0 to DEADZONE speed when crossing movement threshold
        let new_mag = (length - DEADZONE) / (1.0 - DEADZONE);
        (rx / length * new_mag, ry / length * new_mag)
    };

    // Check action keys
    let action_type = if key_states.get(&KeyCode::KeyW).copied().unwrap_or(false) {
        0 // Split
    } else if key_states.get(&KeyCode::KeyQ).copied().unwrap_or(false) {
        1 // Eject
    } else {
        -1 // Move only
    };

    // Create action for the controlled player
    let action = Action::new(dx, dy, action_type);

    let mut actions = get_bot_actions(server);
    actions.insert(player_id, action);

    // Game: step twice - once with actions, once with empty actions
    server.step_one_frame(actions);
    server.step_one_frame(HashMap::new());
}

#[allow(dead_code)]
fn get_team_color(team_id: usize) -> Color {
    // Golden ratio conjugate to spread colors evenly
    let golden_ratio_conjugate = 0.618033988749895;
    let h = ((team_id as f64 * golden_ratio_conjugate).fract() * 360.0) as f32;

    // High saturation and medium-high lightness for good visibility
    let s: f32 = 0.8;
    let l: f32 = 0.55;

    let c = (1.0f32 - (2.0f32 * l - 1.0f32).abs()) * s;
    let x = c * (1.0f32 - ((h / 60.0f32) % 2.0f32 - 1.0f32).abs());
    let m = l - c / 2.0f32;

    let (r, g, b) = if h < 60.0f32 {
        (c, x, 0.0f32)
    } else if h < 120.0f32 {
        (x, c, 0.0f32)
    } else if h < 180.0f32 {
        (0.0f32, c, x)
    } else if h < 240.0f32 {
        (0.0f32, x, c)
    } else if h < 300.0f32 {
        (x, 0.0f32, c)
    } else {
        (c, 0.0f32, x)
    };

    Color::from_rgb8(
        ((r + m) * 255.0f32) as u8,
        ((g + m) * 255.0f32) as u8,
        ((b + m) * 255.0f32) as u8,
    )
}
