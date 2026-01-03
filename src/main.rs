use anyhow::{Context, Result};
use bevy::prelude::*;
use bevy::app::AppExit;
use bevy::render::render_resource::{PrimitiveTopology, TextureUsages};
use bevy::render::settings::{Backends, InstanceFlags, RenderCreation, WgpuSettings};
use bevy::render::RenderPlugin;
use bevy::render::sync_world::SyncToRenderWorld;
use bevy::render::view::NoIndirectDrawing;
use bevy::light::{
    CascadeShadowConfig, CascadeShadowConfigBuilder, Cascades, DirectionalLightShadowMap, FogVolume,
    VolumetricFog, VolumetricLight,
};
use bevy_camera::CameraMainTextureUsages;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use bevy_asset::RenderAssetUsages;
use bevy_atmosphere::prelude::*;
// Explicit imports for atmosphere models (avoid conflict with bevy::prelude::Gradient)
use bevy_atmosphere::prelude::{
    Nishita, Gradient as AtmosphereGradient, Sunset, NightSky, Alien, Overcast, Martian
};
use bevy_atmosphere::settings::AtmosphereSettings;
use bevy_egui::{egui, EguiContext, EguiContexts, EguiGlobalSettings, EguiPlugin, EguiPrimaryContextPass, PrimaryEguiContext};
use bevy_mesh::Indices;
use bevy::tasks::{AsyncComputeTaskPool, Task};
use bevy::solari::prelude::*;
use binary_greedy_mesher_demo_rs as demo;
use demo::data::{level_file::LevelFile, rle};
use demo::mesher::{mesh, MeshData};
use demo::{parse_xyz_key, CS, CS_P3};
use rayon::prelude::*;
use std::path::PathBuf;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use bevy::log::{BoxedLayer, LogPlugin};
use tracing::{Event, Level};
use tracing_subscriber::{layer::Context as TracingContext, registry::LookupSpan, Layer};

use bevy_sun_move::{ISunTime, SkyCenter, TypedSunMovePlugin};
use chrono::{Datelike, Timelike};

#[derive(Resource, Default, Clone, Copy)]
struct SystemSunTime {
    seconds_since_midnight: f32,
    delta_seconds: f32,
    last_seconds_since_midnight: Option<f32>,
}

impl ISunTime for SystemSunTime {
    fn delta_secs(&self) -> f32 {
        self.delta_seconds
    }

    fn elapsed_secs(&self) -> f32 {
        self.seconds_since_midnight
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SunTimeMode {
    Host,
    Simulated,
}

#[derive(Resource, Clone, Copy, Debug)]
struct SunTimeControl {
    mode: SunTimeMode,
    last_mode: SunTimeMode,
    simulated_seconds_since_midnight: f32,
    simulated_speed: f32,
    scrubbing: bool,
}

impl Default for SunTimeControl {
    fn default() -> Self {
        Self {
            mode: SunTimeMode::Host,
            last_mode: SunTimeMode::Host,
            simulated_seconds_since_midnight: 12.0 * 60.0 * 60.0,
            simulated_speed: 1.0,
            scrubbing: false,
        }
    }
}

fn format_hms_from_seconds(seconds: f32) -> String {
    let s = seconds.max(0.0);
    let total = (s.floor() as u32) % (24 * 60 * 60);
    let hh = total / 3600;
    let mm = (total % 3600) / 60;
    let ss = total % 60;
    format!("{hh:02}:{mm:02}:{ss:02}")
}

#[derive(Component)]
struct SunLight;

/// Marker for the fog volume that should follow the camera to avoid visible edges.
#[derive(Component)]
struct CameraFogVolume;


#[cfg(feature = "dev_console")]
compile_error!(
    "The upstream `bevy_dev_console` git crate currently depends on Bevy 0.14.x and is not compatible with this project (Bevy 0.17.3).\n\
Disable the `dev_console` feature, or fork/port `bevy_dev_console` to Bevy 0.17.x.\n\
This project includes an in-game egui dev log console alternative (see `DevLogConsolePlugin`)."
);

#[derive(Clone, Debug)]
struct DevLogEntry {
    level: Level,
    target: String,
    message: String,
}

#[derive(Resource, Clone)]
struct DevLogBuffer {
    entries: Arc<Mutex<VecDeque<DevLogEntry>>>,
    capacity: usize,
}

impl Default for DevLogBuffer {
    fn default() -> Self {
        Self {
            entries: Arc::new(Mutex::new(VecDeque::new())),
            capacity: 2000,
        }
    }
}

#[derive(Resource, Default)]
struct DevLogConsoleState {
    open: bool,
}

struct DevLogCaptureLayer {
    buffer: Arc<Mutex<VecDeque<DevLogEntry>>>,
    capacity: usize,
}

impl<S> Layer<S> for DevLogCaptureLayer
where
    S: tracing::Subscriber + for<'span> LookupSpan<'span>,
{
    fn on_event(&self, event: &Event<'_>, _ctx: TracingContext<'_, S>) {
        let meta = event.metadata();

        // Basic message extraction. Most Bevy logs use `message`.
        struct Visitor {
            message: Option<String>,
        }
        impl tracing::field::Visit for Visitor {
            fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
                if field.name() == "message" {
                    self.message = Some(value.to_string());
                }
            }
            fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
                if field.name() == "message" {
                    self.message = Some(format!("{value:?}"));
                }
            }
        }

        let mut visitor = Visitor { message: None };
        event.record(&mut visitor);

        let Some(message) = visitor.message else { return; };

        let level = *meta.level();
        let entry = DevLogEntry {
            level,
            target: meta.target().to_string(),
            message,
        };

        if let Ok(mut q) = self.buffer.lock() {
            q.push_back(entry);
            while q.len() > self.capacity {
                q.pop_front();
            }
        }
    }
}

fn dev_log_capture_layer(app: &mut App) -> Option<BoxedLayer> {
    let buffer = app.world().resource::<DevLogBuffer>().clone();
    Some(Box::new(DevLogCaptureLayer {
        buffer: buffer.entries,
        capacity: buffer.capacity,
    }))
}

struct DevLogConsolePlugin;

impl Plugin for DevLogConsolePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DevLogBuffer>();
        app.init_resource::<DevLogConsoleState>();
        app.add_systems(Update, dev_log_console_toggle);
        app.add_systems(EguiPrimaryContextPass, dev_log_console_ui);
    }
}

fn dev_log_console_toggle(keys: Res<ButtonInput<KeyCode>>, mut state: ResMut<DevLogConsoleState>) {
    // Same key as Source console: ` / ~.
    if keys.just_pressed(KeyCode::Backquote) {
        state.open = !state.open;
    }
}

fn dev_log_console_ui(mut contexts: EguiContexts, state: Res<DevLogConsoleState>, buffer: Res<DevLogBuffer>) {
    if !state.open {
        return;
    }

    let Ok(ctx) = contexts.ctx_mut() else { return; };

    egui::Window::new("Dev Console (Logs)")
        .default_width(820.0)
        .default_height(420.0)
        .show(ctx, |ui| {
            ui.label("Toggle: ` / ~");
            ui.separator();

            let entries: Vec<DevLogEntry> = buffer
                .entries
                .lock()
                .map(|q| q.iter().cloned().collect())
                .unwrap_or_default();

            egui::ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
                for e in entries {
                    let level_text = match e.level {
                        Level::ERROR => "ERROR",
                        Level::WARN => "WARN",
                        Level::INFO => "INFO",
                        Level::DEBUG => "DEBUG",
                        Level::TRACE => "TRACE",
                    };
                    let row = ui.horizontal(|ui| {
                        ui.monospace(level_text);
                        ui.monospace(&e.target);
                        ui.label(&e.message);
                    });
                    row.response.on_hover_text(format!("{}\n{}", e.target, e.message));
                }
            });
        });
}

mod voxel_material;
use voxel_material::VoxelMaterial;

const DEMO_LEVEL_FILE: &str = "demo_terrain_96";
const DEMO_LEVEL_SIZE_CHUNKS: f32 = 96.0;
const REGION_CHUNKS: i32 = 8;

#[derive(Resource)]
struct MeshProducer {
    task: Option<Task<Result<Vec<RegionMeshCpuData>>>>,
    pending: Vec<RegionMeshCpuData>,
}

#[derive(Resource, Clone)]
struct ChunkMaterial(Handle<VoxelMaterial>);

#[derive(Resource, Clone)]
struct RaytracingMaterial(Handle<StandardMaterial>);

#[derive(Clone)]
struct RegionMeshCpuData {
    region_translation: Vec3,
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

#[derive(Component)]
struct FlyCam {
    yaw: f32,
    pitch: f32,
    base_speed: f32,
    fast_multiplier: f32,
    mouse_sensitivity: f32,
}

#[derive(Resource, Default)]
struct SpawnStats {
    spawned_chunks: usize,
}

#[derive(Resource, Clone, Copy)]
struct LodSettings {
    /// Within this distance (XZ), raytracing components are enabled.
    raytracing_distance: f32,
    /// Beyond this distance (XZ), the region is hidden entirely.
    cull_distance: f32,
}

impl Default for LodSettings {
    fn default() -> Self {
        Self {
            raytracing_distance: 1600.0,
            cull_distance: 6000.0,
        }
    }
}

#[derive(Component, Clone, Copy)]
struct RegionLod {
    origin: Vec3,
    size: f32,
    state: RegionLodState,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RegionLodState {
    Near,
    Mid,
    Culled,
}

#[derive(Resource)]
struct SolariRtDebugLog {
    timer: Timer,
}

#[derive(Resource)]
struct FrameTimeTracker {
    recent_frame_times: Vec<f32>,
    index: usize,
}

impl Default for FrameTimeTracker {
    fn default() -> Self {
        Self {
            recent_frame_times: vec![0.016; 10], // assume 60fps initially
            index: 0,
        }
    }
}

impl FrameTimeTracker {
    fn update(&mut self, delta: f32) {
        self.recent_frame_times[self.index] = delta;
        self.index = (self.index + 1) % self.recent_frame_times.len();
    }
    
    fn average_frame_time(&self) -> f32 {
        self.recent_frame_times.iter().sum::<f32>() / self.recent_frame_times.len() as f32
    }
}

#[derive(Resource, Default)]
struct EscapeState {
    cursor_released: bool,
}

#[derive(Resource)]
struct UiState {
    show_tuning: bool,
    show_loading_overlay: bool,
    selected_atmosphere: AtmosphereType,
}

/// Available atmosphere types for runtime switching
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum AtmosphereType {
    #[default]
    Nishita,
    Gradient,
    Sunset,
    NightSky,
    Alien,
    Overcast,
    Martian,
}

impl AtmosphereType {
    const ALL: [AtmosphereType; 7] = [
        AtmosphereType::Nishita,
        AtmosphereType::Gradient,
        AtmosphereType::Sunset,
        AtmosphereType::NightSky,
        AtmosphereType::Alien,
        AtmosphereType::Overcast,
        AtmosphereType::Martian,
    ];

    fn name(&self) -> &'static str {
        match self {
            AtmosphereType::Nishita => "Nishita (Realistic)",
            AtmosphereType::Gradient => "Gradient (Simple)",
            AtmosphereType::Sunset => "Sunset",
            AtmosphereType::NightSky => "Night Sky",
            AtmosphereType::Alien => "Alien Planet",
            AtmosphereType::Overcast => "Overcast",
            AtmosphereType::Martian => "Martian",
        }
    }
}

#[derive(Resource, Clone, Reflect)]
struct TuningParams {
    // Sun
    sun_illuminance: f32,
    sun_color: [f32; 3],

    // Shadows (Directional)
    shadow_map_size: usize,
    shadow_max_distance: f32,
    shadow_first_cascade_far: f32,

    // Ambient
    ambient_color: [f32; 3],
    ambient_affects_lightmapped_meshes: bool,
    ambient_brightness: f32,
}

impl TuningParams {
    fn new_initial() -> Self {
        Self {
            // Start closer to real sunlight so the scene isn't overly dim by default.
            sun_illuminance: 100_000.0,
            sun_color: [1.0, 1.0, 1.0],

            // Larger defaults so shadows remain visible in this large voxel world.
            // (Fine tune in the F1 menu.)
            shadow_map_size: 4096,
            shadow_max_distance: 6000.0,
            shadow_first_cascade_far: 60.0,

            ambient_color: [1.0, 1.0, 1.0],
            ambient_affects_lightmapped_meshes: true,
            ambient_brightness: 15.0,
        }
    }
}

fn main() {
    // Some Windows dev setups enable Vulkan validation layers globally (via env vars).
    // Bevy/wgpu internal shaders can trip strict SPIR-V validator checks in those layers.
    // Unset them for this process so the app runs on Vulkan without validation.
    if cfg!(windows) {
        unsafe {
            std::env::remove_var("VK_INSTANCE_LAYERS");
            std::env::remove_var("VK_LAYER_PATH");
        }
    }

    // Prefer Vulkan on Windows here.
    // DX12 + FXC can fail compiling Bevy's generated HLSL shaders on some GPUs/drivers
    // (loop-unrolling limits), and Dynamic DXC can be version-sensitive depending on
    // what dxcompiler.dll is available on the machine.
    let render_creation = RenderCreation::Automatic(WgpuSettings {
        backends: Some(Backends::VULKAN),
        instance_flags: InstanceFlags::empty(),
        ..default()
    });

    let tuning = TuningParams::new_initial();

    let mut app = App::new();

    // Attach our in-game dev log console and also capture logs into its ring buffer.
    app.init_resource::<DevLogBuffer>();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Binary Greedy Meshing (Bevy) - Raytracing".to_string(),
                    ..default()
                }),
                ..default()
            })
            .set(RenderPlugin {
                render_creation,
                ..default()
            })
            .set(LogPlugin {
                custom_layer: dev_log_capture_layer,
                ..default()
            }),
    );

    app.add_plugins(DevLogConsolePlugin);

    app
        .add_plugins(SolariPlugins)
        .init_resource::<SystemSunTime>()
        .init_resource::<SunTimeControl>()
        .add_plugins(TypedSunMovePlugin::<SystemSunTime>::default())
        .add_plugins(bevy::pbr::MaterialPlugin::<VoxelMaterial>::default())
        // bevy_egui will, by default, auto-create a primary egui context on the first camera it
        // sees. We create our own on the main camera, so disable auto creation to avoid ending up
        // with multiple `PrimaryEguiContext` entities (which panics in multipass mode).
        .insert_resource(EguiGlobalSettings {
            auto_create_primary_context: false,
            ..default()
        })
        .add_plugins(EguiPlugin::default())
        .add_plugins(AtmospherePlugin)
        // Ensure the atmosphere resource exists so UI/model switching works.
        .insert_resource(AtmosphereModel::new(Sunset::default())) // Sunset model has well-defined sun disk
        // The procedural skies are HDR-ish; a multiplier helps them read as "sky".
        .insert_resource(AtmosphereSettings {
            brightness: 10.0,
            ..default()
        })
        .insert_resource(UiState { 
            show_tuning: false,
            show_loading_overlay: true,
            selected_atmosphere: AtmosphereType::Nishita,
        })
        .insert_resource(tuning.clone())
        .insert_resource(DirectionalLightShadowMap {
            size: tuning.shadow_map_size,
        })
        .insert_resource(SpawnStats::default())
        .insert_resource(FrameTimeTracker::default())
        .insert_resource(EscapeState::default())
        .insert_resource(LodSettings::default())
        .insert_resource(SolariRtDebugLog {
            timer: Timer::from_seconds(1.0, TimerMode::Repeating),
        })
        .add_systems(Startup, (setup_scene, start_level_task))
        .add_systems(EguiPrimaryContextPass, (tuning_window_ui, loading_overlay_ui))
        .add_systems(
            Update,
            (
                toggle_tuning_window,
                toggle_grid_lines,
                apply_tuning_to_lighting,
                apply_tuning_to_shadows,
                sync_cursor_for_ui,
                handle_escape,
                poll_mesh_producer,
                fly_camera_look,
                fly_camera_move,
                update_region_lod,
                solari_rt_debug_log,
            ),
        )
        .add_systems(PostUpdate, (sync_atmosphere_sun_position, follow_camera_fog_volume))
        // Keep the sky's time-of-day in sync with the host clock.
        .add_systems(PreUpdate, sync_system_sun_time)
        .run();
}

fn sync_atmosphere_sun_position(
    sun: Query<&GlobalTransform, With<SunLight>>,
    mut atmosphere_model: ResMut<AtmosphereModel>,
) {
    let Some(sun_transform) = sun.iter().next() else {
        return;
    };

    let sun_dir = sun_transform.translation().normalize_or_zero();
    if sun_dir.length_squared() < f32::EPSILON {
        return;
    }

    // Sun elevation: 0 = horizon, 1 = zenith, negative = below horizon
    let elevation = sun_dir.y;

    // Keep whichever sky model is active in-sync with the orbiting SunLight.
    if let Some(nishita) = atmosphere_model.to_mut::<Nishita>() {
        nishita.sun_position = sun_dir;
    }
    if let Some(sunset) = atmosphere_model.to_mut::<Sunset>() {
        sunset.sun_position = sun_dir;
        // Dynamically adjust colors based on sun elevation for realistic day/night cycle.
        // The Sunset shader has a nice defined sun disk - we use it for all times.
        update_sunset_colors_for_elevation(sunset, elevation);
    }
    if let Some(overcast) = atmosphere_model.to_mut::<Overcast>() {
        overcast.sun_position = sun_dir;
    }
    if let Some(martian) = atmosphere_model.to_mut::<Martian>() {
        martian.sun_position = sun_dir;
    }
}

/// Keep the fog volume centered on the camera so its edges are never visible.
fn follow_camera_fog_volume(
    camera: Query<&GlobalTransform, With<Camera3d>>,
    mut fog_volumes: Query<&mut Transform, With<CameraFogVolume>>,
) {
    let Ok(cam_transform) = camera.single() else {
        return;
    };
    let cam_pos = cam_transform.translation();

    for mut fog_transform in &mut fog_volumes {
        // Keep fog volume centered on camera (only XZ; keep Y at a sensible altitude).
        fog_transform.translation.x = cam_pos.x;
        fog_transform.translation.z = cam_pos.z;
        // Optionally track Y but offset upward so fog extends above and below camera.
        fog_transform.translation.y = cam_pos.y + fog_transform.scale.y * 0.1;
    }
}

/// Dynamically adjust Sunset shader colors based on sun elevation for a full day/night cycle.
/// This gives us the nice defined sun disk from Sunset but with realistic sky colors at all times.
fn update_sunset_colors_for_elevation(sunset: &mut Sunset, elevation: f32) {
    // Thresholds for different times of day
    const NIGHT_THRESHOLD: f32 = -0.1;      // Below this = full night
    const TWILIGHT_LOW: f32 = 0.0;          // Horizon
    const TWILIGHT_HIGH: f32 = 0.15;        // Golden hour ends
    const DAY_THRESHOLD: f32 = 0.3;         // Full daylight

    if elevation < NIGHT_THRESHOLD {
        // Night time - dark sky, no visible sun
        sunset.sky_top = Color::srgb(0.02, 0.02, 0.05).into();
        sunset.horizon = Color::srgb(0.03, 0.03, 0.06).into();
        sunset.ground = Color::srgb(0.01, 0.01, 0.02).into();
        sunset.sun_color = Color::srgb(0.0, 0.0, 0.0).into(); // Sun hidden
        sunset.sun_glow = 0.0;
    } else if elevation < TWILIGHT_LOW {
        // Deep twilight - sun just below horizon, sky has color
        let t = (elevation - NIGHT_THRESHOLD) / (TWILIGHT_LOW - NIGHT_THRESHOLD);
        sunset.sky_top = lerp_color(
            Color::srgb(0.02, 0.02, 0.05),
            Color::srgb(0.15, 0.1, 0.25),
            t,
        ).into();
        sunset.horizon = lerp_color(
            Color::srgb(0.03, 0.03, 0.06),
            Color::srgb(0.8, 0.3, 0.15),
            t,
        ).into();
        sunset.ground = Color::srgb(0.02, 0.02, 0.03).into();
        sunset.sun_color = lerp_color(
            Color::srgb(0.0, 0.0, 0.0),
            Color::srgb(1.0, 0.4, 0.1),
            t,
        ).into();
        sunset.sun_glow = t * 0.4;
    } else if elevation < TWILIGHT_HIGH {
        // Golden hour / sunrise-sunset - warm colors
        let t = (elevation - TWILIGHT_LOW) / (TWILIGHT_HIGH - TWILIGHT_LOW);
        sunset.sky_top = lerp_color(
            Color::srgb(0.15, 0.1, 0.25),
            Color::srgb(0.3, 0.5, 0.8),
            t,
        ).into();
        sunset.horizon = lerp_color(
            Color::srgb(0.8, 0.3, 0.15),
            Color::srgb(0.9, 0.7, 0.5),
            t,
        ).into();
        sunset.ground = lerp_color(
            Color::srgb(0.02, 0.02, 0.03),
            Color::srgb(0.1, 0.08, 0.06),
            t,
        ).into();
        sunset.sun_color = lerp_color(
            Color::srgb(1.0, 0.4, 0.1),
            Color::srgb(1.0, 0.9, 0.7),
            t,
        ).into();
        sunset.sun_glow = 0.4 - t * 0.2;
    } else if elevation < DAY_THRESHOLD {
        // Transition to full daylight
        let t = (elevation - TWILIGHT_HIGH) / (DAY_THRESHOLD - TWILIGHT_HIGH);
        sunset.sky_top = lerp_color(
            Color::srgb(0.3, 0.5, 0.8),
            Color::srgb(0.4, 0.6, 0.95),
            t,
        ).into();
        sunset.horizon = lerp_color(
            Color::srgb(0.9, 0.7, 0.5),
            Color::srgb(0.7, 0.85, 1.0),
            t,
        ).into();
        sunset.ground = lerp_color(
            Color::srgb(0.1, 0.08, 0.06),
            Color::srgb(0.15, 0.12, 0.1),
            t,
        ).into();
        sunset.sun_color = lerp_color(
            Color::srgb(1.0, 0.9, 0.7),
            Color::srgb(1.0, 0.98, 0.95),
            t,
        ).into();
        sunset.sun_glow = 0.2 - t * 0.1;
    } else {
        // Full daylight - bright blue sky, white sun
        sunset.sky_top = Color::srgb(0.4, 0.6, 0.95).into();
        sunset.horizon = Color::srgb(0.7, 0.85, 1.0).into();
        sunset.ground = Color::srgb(0.15, 0.12, 0.1).into();
        sunset.sun_color = Color::srgb(1.0, 0.98, 0.95).into();
        sunset.sun_glow = 0.1;
    }

    // Keep sun disk size consistent and visible
    sunset.sun_size = 0.04;
    sunset.horizon_falloff = 3.0;
}

/// Linear interpolation between two colors.
fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let a_lin = a.to_linear();
    let b_lin = b.to_linear();
    Color::linear_rgba(
        a_lin.red + (b_lin.red - a_lin.red) * t,
        a_lin.green + (b_lin.green - a_lin.green) * t,
        a_lin.blue + (b_lin.blue - a_lin.blue) * t,
        1.0,
    )
}

fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

fn sync_system_sun_time(
    time: Res<Time>,
    mut system_time: ResMut<SystemSunTime>,
    mut time_control: ResMut<SunTimeControl>,
    mut skies: Query<&mut SkyCenter>,
) {
    // Map the host's local wall-clock time onto a 24-hour cycle.
    let now = chrono::Local::now();

    let seconds_since_midnight = now.num_seconds_from_midnight() as f32
        + (now.nanosecond() as f32) * 1e-9;

    let year = now.year();
    let days_in_year = if is_leap_year(year) { 366.0 } else { 365.0 };
    let year_fraction = (now.ordinal0() as f32) / days_in_year;

    let day_len = 24.0 * 60.0 * 60.0;
    let host_seconds = seconds_since_midnight.clamp(0.0, day_len);

    // Avoid bogus deltas when switching between host/simulated.
    // When entering simulated mode, snap to host time for continuity.
    if time_control.mode != time_control.last_mode {
        system_time.last_seconds_since_midnight = None;
        system_time.delta_seconds = 0.0;
        if time_control.mode == SunTimeMode::Simulated {
            time_control.simulated_seconds_since_midnight = host_seconds;
        }
        time_control.last_mode = time_control.mode;
    }

    let (effective_seconds, delta_seconds) = match time_control.mode {
        SunTimeMode::Host => {
            let delta = if let Some(last) = system_time.last_seconds_since_midnight {
                // Handle midnight wrap (e.g., 86399 -> 0).
                let mut d = host_seconds - last;
                if d < 0.0 {
                    d += day_len;
                }
                d
            } else {
                0.0
            };
            (host_seconds, delta)
        }
        SunTimeMode::Simulated => {
            let speed = time_control.simulated_speed.max(0.0);
            let delta = if time_control.scrubbing {
                0.0
            } else {
                time.delta_secs() * speed
            };
            time_control.simulated_seconds_since_midnight += delta;
            // Wrap into [0, day_len)
            time_control.simulated_seconds_since_midnight %= day_len;
            if time_control.simulated_seconds_since_midnight < 0.0 {
                time_control.simulated_seconds_since_midnight += day_len;
            }
            (time_control.simulated_seconds_since_midnight, delta)
        }
    };

    // One-frame flag: clear after consumption so it can't stick if UI closes.
    time_control.scrubbing = false;

    system_time.seconds_since_midnight = effective_seconds;
    system_time.delta_seconds = delta_seconds;
    system_time.last_seconds_since_midnight = Some(effective_seconds);

    // `bevy_sun_move` does not update `year_fraction` for us; keep it synced here.
    for mut sky in &mut skies {
        sky.year_fraction = year_fraction.clamp(0.0, 1.0);
    }
}

fn solari_rt_debug_log(
    time: Res<Time>,
    mut dbg: ResMut<SolariRtDebugLog>,
    rt_meshes: Query<(), With<RaytracingMesh3d>>,
    regions: Query<&RegionLod>,
) {
    if !dbg.timer.tick(time.delta()).just_finished() {
        return;
    }

    let mut near = 0usize;
    let mut mid = 0usize;
    let mut culled = 0usize;
    for r in &regions {
        match r.state {
            RegionLodState::Near => near += 1,
            RegionLodState::Mid => mid += 1,
            RegionLodState::Culled => culled += 1,
        }
    }

    info!(
        "Solari RT: rt_meshes={} | regions: near={} mid={} culled={}",
        rt_meshes.iter().len(),
        near,
        mid,
        culled
    );
}

fn update_region_lod(
    mut commands: Commands,
    settings: Res<LodSettings>,
    camera: Query<&GlobalTransform, (With<Camera3d>, With<FlyCam>)>,
    mut regions: Query<(
        Entity,
        &Mesh3d,
        &mut Visibility,
        &mut RegionLod,
        Option<&RaytracingMesh3d>,
    ), With<RegionLod>>,
) {
    let Ok(camera_transform) = camera.single() else { return; };
    let camera_pos = camera_transform.translation();

    for (entity, mesh, mut vis, mut lod, rt_mesh) in &mut regions {
        let center = lod.origin + Vec3::splat(lod.size * 0.5);
        // Use XZ distance so flying up doesn't unexpectedly de-LOD terrain.
        let dx = camera_pos.x - center.x;
        let dz = camera_pos.z - center.z;
        let dist_xz = (dx * dx + dz * dz).sqrt();

        let desired = if dist_xz > settings.cull_distance {
            RegionLodState::Culled
        } else if dist_xz > settings.raytracing_distance {
            RegionLodState::Mid
        } else {
            RegionLodState::Near
        };

        if desired == lod.state {
            continue;
        }

        lod.state = desired;

        match desired {
            RegionLodState::Near => {
                *vis = Visibility::Visible;
                // Solari participation is controlled by presence of `RaytracingMesh3d`.
                // Keep PBR material components stable; only toggle this Solari component.
                if rt_mesh.is_none() {
                    commands
                        .entity(entity)
                        .insert(RaytracingMesh3d(mesh.0.clone()));
                }
            }
            RegionLodState::Mid => {
                *vis = Visibility::Visible;
                if rt_mesh.is_some() {
                    commands.entity(entity).remove::<RaytracingMesh3d>();
                }
            }
            RegionLodState::Culled => {
                *vis = Visibility::Hidden;
                if rt_mesh.is_some() {
                    commands.entity(entity).remove::<RaytracingMesh3d>();
                }
            }
        }

    }
}

fn apply_tuning_to_lighting(
    tuning: Res<TuningParams>,
    mut dir_lights: Query<&mut DirectionalLight, With<SunLight>>,
    mut ambient: ResMut<AmbientLight>,
) {
    if !tuning.is_changed() {
        return;
    }

    let sun_color = Color::srgb(tuning.sun_color[0], tuning.sun_color[1], tuning.sun_color[2]);
    for mut light in &mut dir_lights {
        light.illuminance = tuning.sun_illuminance;
        light.color = sun_color;
    }

    ambient.color = Color::srgb(
        tuning.ambient_color[0],
        tuning.ambient_color[1],
        tuning.ambient_color[2],
    );
    ambient.brightness = tuning.ambient_brightness;
    ambient.affects_lightmapped_meshes = tuning.ambient_affects_lightmapped_meshes;
}

fn apply_tuning_to_shadows(
    tuning: Res<TuningParams>,
    mut shadow_map: ResMut<DirectionalLightShadowMap>,
    mut cascade_configs: Query<&mut CascadeShadowConfig, With<SunLight>>,
) {
    if !tuning.is_changed() {
        return;
    }

    // Global directional shadowmap size (resolution). Bigger = sharper shadows, more GPU cost.
    shadow_map.size = tuning.shadow_map_size;

    // Cascade tuning (distance coverage). Bigger = shadows visible farther, more aliasing.
    let max_distance = tuning.shadow_max_distance.max(1.0);
    let first_far = tuning
        .shadow_first_cascade_far
        .clamp(0.2, (max_distance - 0.01).max(0.2));

    let builder = CascadeShadowConfigBuilder {
        num_cascades: 4,
        minimum_distance: 0.1,
        maximum_distance: max_distance,
        first_cascade_far_bound: first_far,
        overlap_proportion: 0.2,
    };

    let config: CascadeShadowConfig = builder.build();
    for mut cfg in &mut cascade_configs {
        *cfg = config.clone();
    }
}

fn toggle_tuning_window(keys: Res<ButtonInput<KeyCode>>, mut ui_state: ResMut<UiState>) {
    if keys.just_pressed(KeyCode::F1) {
        ui_state.show_tuning = !ui_state.show_tuning;
    }
}

fn toggle_grid_lines(
    keys: Res<ButtonInput<KeyCode>>,
    material_handle: Res<ChunkMaterial>,
    mut materials: ResMut<Assets<VoxelMaterial>>,
) {
    if keys.just_pressed(KeyCode::KeyG) {
        if let Some(mat) = materials.get_mut(&material_handle.0) {
            mat.params.show_grid_lines = if mat.params.show_grid_lines != 0 { 0 } else { 1 };
            info!("Grid lines: {}", if mat.params.show_grid_lines != 0 { "ON" } else { "OFF" });
        }
    }
}

fn tuning_window_ui(
    mut contexts: EguiContexts,
    mut ui_state: ResMut<UiState>,
    mut tuning: ResMut<TuningParams>,
    material_handle: Res<ChunkMaterial>,
    mut materials: ResMut<Assets<VoxelMaterial>>,
    mut atmosphere_model: ResMut<AtmosphereModel>,
    mut atmosphere_settings: Option<ResMut<AtmosphereSettings>>,
    system_time: Res<SystemSunTime>,
    mut time_control: ResMut<SunTimeControl>,
    mut skies: Query<&mut SkyCenter>,
    sun: Query<&GlobalTransform, With<SunLight>>,
    mut volumetric_fog: Query<&mut VolumetricFog, With<Camera3d>>,
    mut fog_volumes: Query<&mut FogVolume>,
) {
    if !ui_state.show_tuning {
        return;
    }

    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };

    // Track state changes to avoid borrow issues
    let mut new_atmosphere: Option<AtmosphereType> = None;
    let current_atmosphere = ui_state.selected_atmosphere;
    let mut open = ui_state.show_tuning;

    let now = chrono::Local::now();
    let local_time_str = format!(
        "{:02}:{:02}:{:02}",
        now.hour(),
        now.minute(),
        now.second()
    );

    let sun_clock_str = format_hms_from_seconds(system_time.seconds_since_midnight);

    let (latitude_initial, year_fraction_initial) = skies
        .iter_mut()
        .next()
        .map(|sky| (sky.latitude_degrees, sky.year_fraction))
        .unwrap_or((45.0, 0.0));

    let (sun_above_horizon_initial, sun_dir_initial) = sun
        .iter()
        .next()
        .map(|t| {
            let dir = t.translation().normalize_or_zero();
            (dir.y > 0.0, dir)
        })
        .unwrap_or((false, Vec3::ZERO));

    let mut latitude_degrees = latitude_initial;

    let mut use_host_clock = time_control.mode == SunTimeMode::Host;
    let mut sim_hours = (time_control.simulated_seconds_since_midnight / 3600.0).clamp(0.0, 24.0);
    let mut sim_speed = time_control.simulated_speed.clamp(0.0, 240.0);
    let mut scrub_dragging = false;
    let mut preset_seconds: Option<f32> = None;

    let (volumetric_ambient_intensity_initial, volumetric_step_count_initial) = volumetric_fog
        .iter_mut()
        .next()
        .map(|fog| (fog.ambient_intensity, fog.step_count))
        .unwrap_or((0.0, 0));

    let (fog_density_initial, fog_asymmetry_initial, fog_light_intensity_initial) = fog_volumes
        .iter_mut()
        .next()
        .map(|v| (v.density_factor, v.scattering_asymmetry, v.light_intensity))
        .unwrap_or((0.0, 0.0, 0.0));

    let mut volumetric_ambient_intensity = volumetric_ambient_intensity_initial;
    let mut volumetric_step_count = volumetric_step_count_initial as f32;
    let mut fog_density = fog_density_initial;
    let mut fog_asymmetry = fog_asymmetry_initial;
    let mut fog_light_intensity = fog_light_intensity_initial;

    egui::Window::new("Tuning")
        .open(&mut open)
        .resizable(true)
        .show(ctx, |ui| {
            ui.label("Toggle: F1 (Esc closes if open) | Grid: G");
            ui.separator();

            if let Some(mat) = materials.get_mut(&material_handle.0) {
                let mut show_grid = mat.params.show_grid_lines != 0;
                if ui.checkbox(&mut show_grid, "Show Grid Lines (G)").changed() {
                    mat.params.show_grid_lines = if show_grid { 1 } else { 0 };
                }
            }
            ui.separator();

            // Atmosphere Model Selector
            egui::CollapsingHeader::new("🌤 Atmosphere")
                .default_open(true)
                .show(ui, |ui| {
                    ui.label("Select sky type:");
                    egui::ComboBox::from_label("")
                        .selected_text(current_atmosphere.name())
                        .show_ui(ui, |ui| {
                            for atmo_type in AtmosphereType::ALL {
                                if ui.selectable_label(current_atmosphere == atmo_type, atmo_type.name()).clicked() {
                                    new_atmosphere = Some(atmo_type);
                                }
                            }
                        });

                    if let Some(settings) = atmosphere_settings.as_mut() {
                        ui.add_space(8.0);
                        ui.add(
                            egui::Slider::new(&mut settings.brightness, 0.0..=200.0)
                                .text("Skybox Brightness"),
                        );
                    }
                    ui.add_space(5.0);
                    ui.label("Tip: Each atmosphere has unique visual effects!");
                });

            ui.separator();

            egui::CollapsingHeader::new("Sun")
                .default_open(true)
                .show(ui, |ui| {
                    ui.add(
                        egui::Slider::new(&mut tuning.sun_illuminance, 0.0..=300_000.0)
                            .text("Illuminance"),
                    );
                    ui.label("Sun color (rgb)");
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut tuning.sun_color[0]).speed(0.01).range(0.0..=1.0));
                        ui.add(egui::DragValue::new(&mut tuning.sun_color[1]).speed(0.01).range(0.0..=1.0));
                        ui.add(egui::DragValue::new(&mut tuning.sun_color[2]).speed(0.01).range(0.0..=1.0));
                    });
                });

            ui.separator();

            egui::CollapsingHeader::new("Shadows")
                .default_open(true)
                .show(ui, |ui| {
                    ui.label("Directional shadows (cascaded shadow maps)");

                    ui.add(
                        egui::Slider::new(&mut tuning.shadow_max_distance, 50.0..=20_000.0)
                            .text("Shadow distance"),
                    );
                    ui.add(
                        egui::Slider::new(&mut tuning.shadow_first_cascade_far, 1.0..=500.0)
                            .text("First cascade far"),
                    );

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label("Shadow map size");
                        let mut size = tuning.shadow_map_size;
                        egui::ComboBox::from_id_salt("shadow_map_size")
                            .selected_text(format!("{}", size))
                            .show_ui(ui, |ui| {
                                for candidate in [1024_usize, 2048, 4096, 8192] {
                                    ui.selectable_value(&mut size, candidate, format!("{}", candidate));
                                }
                            });
                        tuning.shadow_map_size = size;
                    });
                    ui.label("Tip: Increase distance to see horizon shadows; increase size for sharper shadows.");
                });

            ui.separator();

            egui::CollapsingHeader::new("🌞 Day/Night")
                .default_open(true)
                .show(ui, |ui| {
                    ui.label(format!("Local time: {local_time_str}"));
                    ui.label(format!("Sun clock: {sun_clock_str}"));
                    ui.label(format!(
                        "Seconds since midnight: {:.3}",
                        system_time.seconds_since_midnight
                    ));
                    ui.label(format!("Year fraction: {:.4}", year_fraction_initial));

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label("Clock source:");
                        ui.checkbox(&mut use_host_clock, "Use host clock");
                    });
                    ui.label("Tip: Uncheck host clock to scrub time for testing.");

                    ui.add_space(6.0);
                    ui.label(format!(
                        "Sun above horizon: {}",
                        if sun_above_horizon_initial { "YES" } else { "NO" }
                    ));
                    ui.label(format!(
                        "Sun dir: [{:.3}, {:.3}, {:.3}]",
                        sun_dir_initial.x, sun_dir_initial.y, sun_dir_initial.z
                    ));

                    ui.add_space(8.0);
                    ui.add(
                        egui::Slider::new(&mut latitude_degrees, -90.0..=90.0)
                            .text("Latitude (deg)"),
                    );

                    ui.add_space(10.0);
                    ui.label("Volumetrics (god rays)");
                    ui.add(
                        egui::Slider::new(&mut volumetric_ambient_intensity, 0.0..=0.5)
                            .text("Volumetric ambient")
                            .clamping(egui::SliderClamping::Always),
                    );
                    ui.add(
                        egui::Slider::new(&mut volumetric_step_count, 8.0..=128.0)
                            .text("Volumetric steps")
                            .clamping(egui::SliderClamping::Always),
                    );
                    ui.add(
                        egui::Slider::new(&mut fog_density, 0.0..=0.02)
                            .text("Fog density")
                            .clamping(egui::SliderClamping::Always),
                    );
                    ui.add(
                        egui::Slider::new(&mut fog_asymmetry, 0.0..=0.99)
                            .text("Shaft anisotropy")
                            .clamping(egui::SliderClamping::Always),
                    );
                    ui.add(
                        egui::Slider::new(&mut fog_light_intensity, 0.0..=5.0)
                            .text("Shaft strength")
                            .clamping(egui::SliderClamping::Always),
                    );

                    ui.add_space(8.0);
                    let slider = egui::Slider::new(&mut sim_hours, 0.0..=24.0)
                        .text("Test time (hours)")
                        .clamping(egui::SliderClamping::Always);
                    let resp = ui.add_enabled(!use_host_clock, slider);
                    scrub_dragging = resp.dragged() || resp.drag_started();

                    ui.add_space(6.0);
                    let speed_slider = egui::Slider::new(&mut sim_speed, 0.0..=240.0)
                        .text("Sim speed (x)")
                        .clamping(egui::SliderClamping::Always);
                    ui.add_enabled(!use_host_clock, speed_slider);
                    ui.label("Tip: 0 pauses; 60 = 1 minute per second.");

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label("Presets:");
                        if ui.add_enabled(!use_host_clock, egui::Button::new("Midnight")).clicked() {
                            preset_seconds = Some(0.0);
                            sim_hours = 0.0;
                        }
                        if ui.add_enabled(!use_host_clock, egui::Button::new("Sunrise (06:00)")).clicked() {
                            preset_seconds = Some(6.0 * 3600.0);
                            sim_hours = 6.0;
                        }
                        if ui.add_enabled(!use_host_clock, egui::Button::new("Noon")).clicked() {
                            preset_seconds = Some(12.0 * 3600.0);
                            sim_hours = 12.0;
                        }
                        if ui.add_enabled(!use_host_clock, egui::Button::new("Sunset (18:00)")).clicked() {
                            preset_seconds = Some(18.0 * 3600.0);
                            sim_hours = 18.0;
                        }
                    });

                });

            egui::CollapsingHeader::new("Ambient")
                .default_open(true)
                .show(ui, |ui| {
                    ui.add(egui::Slider::new(&mut tuning.ambient_brightness, 0.0..=200.0).text("Brightness"));
                    ui.checkbox(
                        &mut tuning.ambient_affects_lightmapped_meshes,
                        "Affects lightmapped meshes",
                    );
                    ui.label("Ambient color (rgb)");
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut tuning.ambient_color[0]).speed(0.01).range(0.0..=1.0));
                        ui.add(egui::DragValue::new(&mut tuning.ambient_color[1]).speed(0.01).range(0.0..=1.0));
                        ui.add(egui::DragValue::new(&mut tuning.ambient_color[2]).speed(0.01).range(0.0..=1.0));
                    });
                });
        });

    // Apply egui close button state
    ui_state.show_tuning = open;

    // Apply day/night tuning changes outside the closure.
    if (latitude_degrees - latitude_initial).abs() > f32::EPSILON {
        for mut sky in skies.iter_mut() {
            sky.latitude_degrees = latitude_degrees;
        }
    }

    // Apply clock mode + scrubbing.
    if use_host_clock {
        time_control.mode = SunTimeMode::Host;
    } else {
        // Switching to simulated: start from current clock for continuity.
        if time_control.mode == SunTimeMode::Host {
            time_control.simulated_seconds_since_midnight = system_time.seconds_since_midnight;
        }
        time_control.mode = SunTimeMode::Simulated;

        time_control.simulated_speed = sim_speed.clamp(0.0, 240.0);

        let desired_seconds = (sim_hours * 3600.0).clamp(0.0, 24.0 * 60.0 * 60.0);
        if let Some(preset) = preset_seconds {
            time_control.simulated_seconds_since_midnight = preset;
        } else if scrub_dragging {
            time_control.simulated_seconds_since_midnight = desired_seconds;
            time_control.scrubbing = true;
        } else if (desired_seconds - time_control.simulated_seconds_since_midnight).abs() > f32::EPSILON {
            // If the slider value changed without a drag (e.g. keyboard), still snap.
            time_control.simulated_seconds_since_midnight = desired_seconds;
        }
    }

    // Apply volumetric tuning.
    if let Ok(mut fog) = volumetric_fog.single_mut() {
        if (volumetric_ambient_intensity - volumetric_ambient_intensity_initial).abs() > f32::EPSILON {
            fog.ambient_intensity = volumetric_ambient_intensity;
        }
        let desired_steps = volumetric_step_count.round().clamp(8.0, 128.0) as u32;
        if fog.step_count != desired_steps {
            fog.step_count = desired_steps;
        }
    }

    if let Ok(mut v) = fog_volumes.single_mut() {
        if (fog_density - fog_density_initial).abs() > f32::EPSILON {
            v.density_factor = fog_density;
        }
        if (fog_asymmetry - fog_asymmetry_initial).abs() > f32::EPSILON {
            v.scattering_asymmetry = fog_asymmetry;
        }
        if (fog_light_intensity - fog_light_intensity_initial).abs() > f32::EPSILON {
            v.light_intensity = fog_light_intensity;
        }
    }

    // Apply atmosphere change outside the closure
    if let Some(atmo_type) = new_atmosphere {
        ui_state.selected_atmosphere = atmo_type;
        match atmo_type {
            AtmosphereType::Nishita => {
                *atmosphere_model = AtmosphereModel::new(Nishita::default());
            }
            AtmosphereType::Gradient => {
                *atmosphere_model = AtmosphereModel::new(AtmosphereGradient::default());
            }
            AtmosphereType::Sunset => {
                *atmosphere_model = AtmosphereModel::new(Sunset::default());
            }
            AtmosphereType::NightSky => {
                *atmosphere_model = AtmosphereModel::new(NightSky::default());
            }
            AtmosphereType::Alien => {
                *atmosphere_model = AtmosphereModel::new(Alien::default());
            }
            AtmosphereType::Overcast => {
                *atmosphere_model = AtmosphereModel::new(Overcast::default());
            }
            AtmosphereType::Martian => {
                *atmosphere_model = AtmosphereModel::new(Martian::default());
            }
        }
        info!("Switched atmosphere to: {}", atmo_type.name());
    }
}

fn loading_overlay_ui(
    mut contexts: EguiContexts,
    mut ui_state: ResMut<UiState>,
    producer: Option<Res<MeshProducer>>,
    stats: Res<SpawnStats>,
    frame_tracker: Res<FrameTimeTracker>,
) {
    // Hide overlay once loading is complete
    if producer.is_none() && ui_state.show_loading_overlay {
        ui_state.show_loading_overlay = false;
        return;
    }
    
    if !ui_state.show_loading_overlay || producer.is_none() {
        return;
    }

    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };

    let producer = producer.unwrap();
    let is_meshing = producer.task.is_some();
    let pending_count = producer.pending.len();
    let spawned_count = stats.spawned_chunks;
    let total_regions = spawned_count + pending_count;
    let avg_frame_ms = frame_tracker.average_frame_time() * 1000.0;

    egui::Window::new("Loading")
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.heading("Loading Voxel Terrain");
                ui.add_space(10.0);
                
                if is_meshing {
                    ui.label("🔄 Generating meshes...");
                    ui.spinner();
                } else if pending_count > 0 {
                    ui.label(format!("📦 Spawning regions: {}/{}", spawned_count, total_regions));
                    
                    let progress = spawned_count as f32 / total_regions as f32;
                    ui.add(egui::ProgressBar::new(progress)
                        .text(format!("{:.0}%", progress * 100.0)));
                    
                    ui.add_space(5.0);
                    ui.label(format!("Frame time: {:.1}ms", avg_frame_ms));
                }
                
                ui.add_space(10.0);
                ui.label("⏳ Non-blocking async loading...");
            });
        });
}

fn sync_cursor_for_ui(
    ui_state: Res<UiState>,
    mut last_visible: Local<bool>,
    mut escape: ResMut<EscapeState>,
    mut cursor: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    if ui_state.show_tuning == *last_visible {
        return;
    }
    *last_visible = ui_state.show_tuning;

    let Ok(mut cursor) = cursor.single_mut() else { return; };
    if ui_state.show_tuning {
        cursor.visible = true;
        cursor.grab_mode = CursorGrabMode::None;
        escape.cursor_released = true;
    } else {
        cursor.visible = false;
        cursor.grab_mode = CursorGrabMode::Locked;
        escape.cursor_released = false;
    }
}

fn setup_scene(
    mut commands: Commands,
    mut cursor: Query<&mut CursorOptions, With<PrimaryWindow>>,
    tuning: Res<TuningParams>,
) {
    // Capture cursor for mouse-look.
    if let Ok(mut cursor) = cursor.single_mut() {
        cursor.visible = false;
        cursor.grab_mode = CursorGrabMode::Locked;
    }

    // Put the camera somewhere sensible for the demo level size and look toward the center.
    let world_extent = DEMO_LEVEL_SIZE_CHUNKS * CS as f32;
    let target = Vec3::new(world_extent * 0.5, 0.0, world_extent * 0.5);
    let position = target + Vec3::new(0.0, world_extent * 0.25, world_extent * 0.75);
    let forward = (target - position).normalize_or_zero();
    let yaw = forward.x.atan2(-forward.z);
    let pitch = forward.y.asin().clamp(-1.55, 1.55);

    // Bevy's default 3D camera far plane is often ~1000; this scene is larger than that.
    // If the far plane is too small, the skybox can render while all voxel meshes get clipped.
    let far = (world_extent * 4.0).max(5000.0);

    // Pick LOD distances based on world size.
    // - Raytracing is very expensive; keep it relatively close.
    // - Cull distance should remain within the camera far plane.
    commands.insert_resource(LodSettings {
        raytracing_distance: (world_extent * 0.35).clamp(800.0, 3000.0),
        cull_distance: (far * 0.9).max(world_extent * 0.9),
    });

    commands
        .spawn((
        Camera3d::default(),
        NoIndirectDrawing,
        VolumetricFog {
            // Keep some ambient so the fog pass can't black out the scene.
            // Shafts will still show best at low sun angles.
            ambient_intensity: 0.10,
            step_count: 48,
            ..default()
        },
        AtmosphereCamera::default(),
        EguiContext::default(),
        PrimaryEguiContext,
        SolariLighting::default(),
        CameraMainTextureUsages::default().with(TextureUsages::STORAGE_BINDING),
        Msaa::Off,
        Transform::from_translation(position).looking_at(target, Vec3::Y),
        FlyCam {
            yaw,
            pitch,
            base_speed: 80.0,
            fast_multiplier: 6.0,
            mouse_sensitivity: 0.0025,
        },
        ))
        .insert(Projection::Perspective(PerspectiveProjection {
            near: 0.1,
            far,
            ..default()
        }));



    // A large fog volume around the camera so volumetric lighting (god rays) has something to render into.
    // The fog volume follows the camera so you never see its edges.
    commands.spawn((
        FogVolume {
            // Conservative defaults: should be visible without blacking out the entire frame.
            density_factor: 0.0015,
            absorption: 0.02,
            scattering: 0.18,
            scattering_asymmetry: 0.9,
            fog_color: Color::srgb(1.0, 1.0, 1.0),
            light_tint: Color::srgb(1.0, 0.98, 0.92),
            light_intensity: 1.0,
            ..default()
        },
        // Large cube that will be centered on the camera each frame.
        Transform::from_translation(position)
            .with_scale(Vec3::splat(world_extent * 4.0)),
        CameraFogVolume,
        Visibility::Visible,
    ));

    // Spawn the sun (directional light). bevy_sun_move will update its transform.
    let sun_id = commands
        .spawn((
        DirectionalLight {
            color: Color::srgb(tuning.sun_color[0], tuning.sun_color[1], tuning.sun_color[2]),
            illuminance: tuning.sun_illuminance,
            shadows_enabled: true,
            ..default()
        },
        // Ensure cascaded shadows are actually computed (requires both the config and cascades).
        CascadeShadowConfigBuilder {
            num_cascades: 4,
            minimum_distance: 0.1,
            maximum_distance: tuning.shadow_max_distance.max(1.0),
            first_cascade_far_bound: tuning
                .shadow_first_cascade_far
                .clamp(0.2, (tuning.shadow_max_distance - 0.01).max(0.2)),
            overlap_proportion: 0.2,
        }
        .build(),
        Cascades::default(),
        VolumetricLight::default(),
        Transform::default(),
        SunLight,
    ))
        .id();



    // SkyCenter drives sun position based on astronomical parameters.
    // Note: latitude is hard-coded here; adjust as desired.
    commands.spawn((
        SkyCenter {
            sun: sun_id,
            latitude_degrees: 45.0,
            cycle_duration_secs: 24.0 * 60.0 * 60.0,
            ..default()
        },
        Transform::default(),
        Visibility::Visible,
    ));

    // Add ambient light
    commands.insert_resource(AmbientLight {
        color: Color::srgb(tuning.ambient_color[0], tuning.ambient_color[1], tuning.ambient_color[2]),
        brightness: tuning.ambient_brightness,
        affects_lightmapped_meshes: tuning.ambient_affects_lightmapped_meshes,
    });
}

fn handle_escape(
    keys: Res<ButtonInput<KeyCode>>,
    mut escape: ResMut<EscapeState>,
    mut cursor: Query<&mut CursorOptions, With<PrimaryWindow>>,
    mut exit: MessageWriter<AppExit>,
    mut ui_state: ResMut<UiState>,
) {
    if !keys.just_pressed(KeyCode::Escape) {
        return;
    }

    if ui_state.show_tuning {
        ui_state.show_tuning = false;
        return;
    }

    // First press: release cursor so the user can change focus.
    // Second press (while released): exit the app.
    if !escape.cursor_released {
        if let Ok(mut cursor) = cursor.single_mut() {
            cursor.visible = true;
            cursor.grab_mode = CursorGrabMode::None;
        }
        escape.cursor_released = true;
    } else {
        exit.write(AppExit::Success);
    }
}

fn start_level_task(
    mut commands: Commands,
    mut materials: ResMut<Assets<VoxelMaterial>>,
    mut standard_materials: ResMut<Assets<StandardMaterial>>,
) {
    // If the user hasn't configured Rayon thread count, reserve a couple threads
    // for Bevy's main + render work so the window stays responsive while meshing.
    if std::env::var("RAYON_NUM_THREADS").is_err() {
        let available = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
        let threads = available.saturating_sub(2).max(1);
        unsafe {
            std::env::set_var("RAYON_NUM_THREADS", threads.to_string());
        }
        info!("RAYON_NUM_THREADS not set; defaulting to {threads} (available={available})");
    } else if let Ok(v) = std::env::var("RAYON_NUM_THREADS") {
        info!("Using RAYON_NUM_THREADS={v}");
    }

    let level_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("levels")
        .join(DEMO_LEVEL_FILE);

    match std::fs::metadata(&level_path) {
        Ok(meta) => info!(
            "Loading level file '{}' ({} bytes)",
            level_path.to_string_lossy(),
            meta.len()
        ),
        Err(e) => warn!(
            "Level file '{}' not found/readable: {e}",
            level_path.to_string_lossy()
        ),
    }

    // Match the C++ demo's look: simple sun diffuse + rim lighting in a custom shader.
    // This is not shadow maps; it's a lightweight stylized shading model.
    let material = materials.add(VoxelMaterial::default());
    let raytracing_material = standard_materials.add(StandardMaterial::default());

    let task = AsyncComputeTaskPool::get().spawn(async move { build_region_meshes(level_path) });

    commands.insert_resource(MeshProducer {
        task: Some(task),
        pending: Vec::new(),
    });
    commands.insert_resource(ChunkMaterial(material));
    commands.insert_resource(RaytracingMaterial(raytracing_material));
}

fn poll_mesh_producer(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    material: Res<ChunkMaterial>,
    raytracing_material: Res<RaytracingMaterial>,
    mut stats: ResMut<SpawnStats>,
    time: Res<Time>,
    mut frame_tracker: ResMut<FrameTimeTracker>,
    producer: Option<ResMut<MeshProducer>>,
) {
    use bevy::tasks::futures_lite::future;

    // Update frame time tracking
    frame_tracker.update(time.delta_secs());
    
    // Adaptive spawning: use more budget when frames are fast
    const TARGET_FRAME_TIME: f32 = 0.016; // 60fps
    const MAX_SPAWN_TIME_MS: f32 = 2.0; // max 2ms per frame for spawning
    
    let avg_frame = frame_tracker.average_frame_time();
    let headroom = (TARGET_FRAME_TIME - avg_frame).max(0.0);
    
    // Calculate how many meshes we can spawn based on available time
    // Estimate ~0.5ms per mesh spawn operation
    let base_budget = (MAX_SPAWN_TIME_MS / 0.5) as usize;
    let bonus = ((headroom * 1000.0) / 0.5) as usize;
    let spawn_budget = (base_budget + bonus).clamp(1, 32);

    let Some(mut producer) = producer else { return; };

    // If we already have pending meshes, spread spawning across frames using adaptive budget
    if !producer.pending.is_empty() {
        let start_time = std::time::Instant::now();
        let mut spawned_this_frame = 0usize;
        
        for _ in 0..spawn_budget {
            // Check if we've used our time budget
            if start_time.elapsed().as_secs_f32() * 1000.0 > MAX_SPAWN_TIME_MS {
                break;
            }
            
            let Some(rm) = producer.pending.pop() else { break; };
            if rm.indices.is_empty() || rm.positions.is_empty() {
                continue;
            }

            let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, rm.positions);
            mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, rm.normals);
            mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, rm.colors);
            mesh.insert_indices(Indices::U32(rm.indices));
            mesh.enable_raytracing = true;

            let mesh_handle = meshes.add(mesh);
            let mesh_handle_for_rt = mesh_handle.clone();
            commands
                .spawn((
                    Mesh3d(mesh_handle),
                    MeshMaterial3d::<VoxelMaterial>(material.0.clone()),
                    // Start in "near" state: enable raytracing components.
                    RaytracingMesh3d(mesh_handle_for_rt),
                    MeshMaterial3d::<StandardMaterial>(raytracing_material.0.clone()),
                    Transform::from_translation(rm.region_translation),
                    GlobalTransform::default(),
                    Visibility::Visible,
                    InheritedVisibility::default(),
                    ViewVisibility::default(),
                    RegionLod {
                        origin: rm.region_translation,
                        size: (REGION_CHUNKS as f32) * (CS as f32),
                        state: RegionLodState::Near,
                    },
                    SyncToRenderWorld,
                ));

            spawned_this_frame += 1;
            stats.spawned_chunks += 1;
        }

        if spawned_this_frame > 0 {
            if stats.spawned_chunks % 32 == 0 {
                info!("Spawned {} region meshes... (rate: {}/frame, avg frame: {:.1}ms)", 
                      stats.spawned_chunks, spawned_this_frame, avg_frame * 1000.0);
            }
        }

        if producer.pending.is_empty() {
            info!("Spawn complete: {} region meshes", stats.spawned_chunks);
            commands.remove_resource::<MeshProducer>();
        }

        return;
    }

    // Otherwise, keep polling the background task.
    let Some(task) = producer.task.as_mut() else { return; };
    let Some(result) = future::block_on(future::poll_once(task)) else {
        return;
    };

    producer.task = None;
    match result {
        Ok(mut region_meshes) => {
            // Pop() from the back is O(1); reverse to keep original order.
            region_meshes.reverse();
            info!("Meshing done. Queued {} region meshes for spawning...", region_meshes.len());
            producer.pending = region_meshes;
        }
        Err(e) => {
            error!("Mesh producer failed: {e:?}");
            commands.remove_resource::<MeshProducer>();
        }
    }
}

fn fly_camera_look(
    mut mouse_motion: MessageReader<bevy::input::mouse::MouseMotion>,
    mut query: Query<(&mut Transform, &mut FlyCam)>,
    escape: Res<EscapeState>,
    ui_state: Res<UiState>,
) {
    if escape.cursor_released || ui_state.show_tuning {
        return;
    }
    let Ok((mut transform, mut flycam)) = query.single_mut() else { return; };

    let mut delta = Vec2::ZERO;
    for ev in mouse_motion.read() {
        delta += ev.delta;
    }
    if delta == Vec2::ZERO {
        return;
    }

    flycam.yaw -= delta.x * flycam.mouse_sensitivity;
    flycam.pitch -= delta.y * flycam.mouse_sensitivity;
    flycam.pitch = flycam.pitch.clamp(-1.55, 1.55);

    transform.rotation = Quat::from_axis_angle(Vec3::Y, flycam.yaw)
        * Quat::from_axis_angle(Vec3::X, flycam.pitch);
}

fn fly_camera_move(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut query: Query<(&mut Transform, &FlyCam)>,
    escape: Res<EscapeState>,
    ui_state: Res<UiState>,
) {
    if escape.cursor_released || ui_state.show_tuning {
        return;
    }
    let Ok((mut transform, flycam)) = query.single_mut() else { return; };

    let mut axis = Vec3::ZERO;
    if keys.pressed(KeyCode::KeyW) {
        axis.z -= 1.0;
    }
    if keys.pressed(KeyCode::KeyS) {
        axis.z += 1.0;
    }
    if keys.pressed(KeyCode::KeyA) {
        axis.x -= 1.0;
    }
    if keys.pressed(KeyCode::KeyD) {
        axis.x += 1.0;
    }
    if keys.pressed(KeyCode::Space) {
        axis.y += 1.0;
    }
    if keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight) {
        axis.y -= 1.0;
    }

    if axis.length_squared() == 0.0 {
        return;
    }

    let speed = if keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight) {
        flycam.base_speed * flycam.fast_multiplier
    } else {
        flycam.base_speed
    };

    let dir = (transform.rotation * axis).normalize_or_zero();
    transform.translation += dir * speed * time.delta_secs();
}

fn build_region_meshes(level_path: PathBuf) -> Result<Vec<RegionMeshCpuData>> {
    let mut level = LevelFile::default();
    level.load_from_file(&level_path).with_context(|| {
        format!(
            "load level file '{}'",
            level_path.to_string_lossy()
        )
    })?;

    info!(
        "Level loaded: chunk_table={} buffer_bytes={}",
        level.chunk_table.len(),
        level.buffer.len()
    );

    // Merge many chunks into fewer meshes so we can spawn once without creating
    // thousands of entities (which is slow in Bevy).
    #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    struct RegionKey(i32, i32, i32);

    struct RegionAccum {
        region_translation: Vec3,
        positions: Vec<[f32; 3]>,
        normals: Vec<[f32; 3]>,
        colors: Vec<[f32; 4]>,
        indices: Vec<u32>,
    }

    let progress = AtomicUsize::new(0);

    let (regions, chunk_count) = (0..level.chunk_table.len())
        .into_par_iter()
        .fold(
            || {
                (
                    vec![0u8; CS_P3],
                    MeshData::new(10_000),
                    BTreeMap::<RegionKey, RegionAccum>::new(),
                    0usize,
                )
            },
            |(mut voxels, mut mesh_data, mut regions, mut chunk_count), idx| {
                let entry = &level.chunk_table[idx];
                if entry.rle_data_size == 0 {
                    return (voxels, mesh_data, regions, chunk_count);
                }

                let (x, y, z) = parse_xyz_key(entry.key);
                let x = x as i32;
                let y = y as i32;
                let z = z as i32;

                let rx = x.div_euclid(REGION_CHUNKS);
                let ry = y.div_euclid(REGION_CHUNKS);
                let rz = z.div_euclid(REGION_CHUNKS);

                let region_translation = Vec3::new(
                    (rx * REGION_CHUNKS) as f32 * CS as f32,
                    (ry * REGION_CHUNKS) as f32 * CS as f32,
                    (rz * REGION_CHUNKS) as f32 * CS as f32,
                );
                let chunk_translation =
                    Vec3::new(x as f32 * CS as f32, y as f32 * CS as f32, z as f32 * CS as f32);
                let chunk_offset = chunk_translation - region_translation;

                voxels.fill(0);
                mesh_data.opaque_mask.fill(0);
                mesh_data.face_masks.fill(0);
                mesh_data.forward_merged.fill(0);
                mesh_data.right_merged.fill(0);
                mesh_data.face_vertex_begin = [0; 6];
                mesh_data.face_vertex_length = [0; 6];

                let start = entry.rle_data_begin as usize;
                let end = start + entry.rle_data_size as usize;
                let rle_slice = &level.buffer[start..end];

                rle::decompress_to_voxels_and_opaque_mask(
                    rle_slice,
                    &mut voxels,
                    &mut mesh_data.opaque_mask,
                );
                mesh(&voxels, &mut mesh_data);

                let mut cm = quads_to_cpu_mesh(&mesh_data);
                if cm.indices.is_empty() || cm.positions.is_empty() {
                    return (voxels, mesh_data, regions, chunk_count);
                }

                // Make chunk-local vertices region-local.
                for p in &mut cm.positions {
                    p[0] += chunk_offset.x;
                    p[1] += chunk_offset.y;
                    p[2] += chunk_offset.z;
                }

                let key = RegionKey(rx, ry, rz);
                let region = regions.entry(key).or_insert_with(|| RegionAccum {
                    region_translation,
                    positions: Vec::new(),
                    normals: Vec::new(),
                    colors: Vec::new(),
                    indices: Vec::new(),
                });

                let base = region.positions.len() as u32;
                region.positions.extend(cm.positions);
                region.normals.extend(cm.normals);
                region.colors.extend(cm.colors);
                region
                    .indices
                    .extend(cm.indices.into_iter().map(|i| i + base));

                chunk_count += 1;

                // Progress logging (cheap atomic, throttled).
                let done = progress.fetch_add(1, Ordering::Relaxed) + 1;
                if done % 2048 == 0 {
                    info!("Meshed {done} chunks...");
                }

                (voxels, mesh_data, regions, chunk_count)
            },
        )
        .map(|(_voxels, _mesh_data, regions, chunk_count)| (regions, chunk_count))
        .reduce(
            || (BTreeMap::<RegionKey, RegionAccum>::new(), 0usize),
            |(mut a, ca), (b, cb)| {
                for (key, r) in b {
                    use std::collections::btree_map::Entry;
                    match a.entry(key) {
                        Entry::Vacant(v) => {
                            v.insert(r);
                        }
                        Entry::Occupied(mut o) => {
                            let dst = o.get_mut();
                            let base = dst.positions.len() as u32;
                            dst.positions.extend(r.positions);
                            dst.normals.extend(r.normals);
                            dst.colors.extend(r.colors);
                            dst.indices.extend(r.indices.into_iter().map(|i| i + base));
                        }
                    }
                }
                (a, ca + cb)
            },
        );

    info!(
        "Meshing complete from level file: chunks={} regions={}",
        chunk_count,
        regions.len()
    );

    let out = regions
        .into_values()
        .map(|r| RegionMeshCpuData {
            region_translation: r.region_translation,
            positions: r.positions,
            normals: r.normals,
            colors: r.colors,
            indices: r.indices,
        })
        .collect();

    Ok(out)
}

fn quads_to_cpu_mesh(mesh_data: &MeshData) -> RegionMeshCpuData {
    const FLIP: [i32; 6] = [1, -1, -1, 1, -1, 1];
    const NORMALS: [[f32; 3]; 6] = [
        [0.0, 1.0, 0.0],
        [0.0, -1.0, 0.0],
        [1.0, 0.0, 0.0],
        [-1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, 0.0, -1.0],
    ];
    const COLORS: [[f32; 4]; 8] = [
        [0.2, 0.659, 0.839, 1.0],
        [0.302, 0.302, 0.302, 1.0],
        [0.278, 0.600, 0.141, 1.0],
        [0.1, 0.1, 0.6, 1.0],
        [0.1, 0.6, 0.6, 1.0],
        [0.6, 0.1, 0.6, 1.0],
        [0.6, 0.6, 0.1, 1.0],
        [0.6, 0.1, 0.1, 1.0],
    ];

    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    for face in 0..6u32 {
        let begin = mesh_data.face_vertex_begin[face as usize];
        let len = mesh_data.face_vertex_length[face as usize];
        if len == 0 {
            continue;
        }

        let w_dir = ((face & 2) >> 1) as usize;
        let h_dir = (2 - (face >> 2)) as usize;
        let flip = FLIP[face as usize] as i32;
        let normal = NORMALS[face as usize];

        for q in &mesh_data.vertices[begin..begin + len] {
            let (x, y, z, w, h) = unpack_quad_data1(q.quad_data1);
            let ty = (q.quad_data2 & 255).saturating_sub(1) as usize;
            let color = COLORS.get(ty).copied().unwrap_or([1.0, 0.0, 1.0, 1.0]);

            let base_index = positions.len() as u32;

            for vertex_id in 0..4u32 {
                let w_mod = (vertex_id >> 1) as i32;
                let h_mod = (vertex_id & 1) as i32;

                let mut p = [x as i32, y as i32, z as i32];
                p[w_dir] += (w as i32) * w_mod * flip;
                p[h_dir] += (h as i32) * h_mod;

                positions.push([p[0] as f32, p[1] as f32, p[2] as f32]);
                normals.push(normal);
                colors.push(color);
            }

            // Two triangles matching the original index order.
            indices.extend_from_slice(&[
                base_index + 2,
                base_index + 0,
                base_index + 1,
                base_index + 1,
                base_index + 3,
                base_index + 2,
            ]);
        }
    }

    RegionMeshCpuData {
        region_translation: Vec3::ZERO,
        positions,
        normals,
        colors,
        indices,
    }
}

fn unpack_quad_data1(v: u32) -> (u32, u32, u32, u32, u32) {
    let x = v & 63;
    let y = (v >> 6) & 63;
    let z = (v >> 12) & 63;
    let w = (v >> 18) & 63;
    let h = (v >> 24) & 63;
    (x, y, z, w, h)
}
