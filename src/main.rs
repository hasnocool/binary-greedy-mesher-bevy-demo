use anyhow::{Context, Result};
use bevy::prelude::*;
use bevy::app::AppExit;
use bevy::render::render_resource::PrimitiveTopology;
use bevy::render::settings::{Backends, Dx12Compiler, RenderCreation, WgpuSettings};
use bevy::render::RenderPlugin;
use bevy::render::view::NoIndirectDrawing;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use bevy_asset::RenderAssetUsages;
use bevy_mesh::Indices;
use bevy::tasks::{AsyncComputeTaskPool, Task};
use binary_greedy_mesher_demo_rs as demo;
use demo::data::{level_file::LevelFile, rle};
use demo::mesher::{mesh, MeshData};
use demo::{parse_xyz_key, CS, CS_P3};
use rayon::prelude::*;
use std::path::PathBuf;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

const DEMO_LEVEL_FILE: &str = "demo_terrain_96";
const DEMO_LEVEL_SIZE_CHUNKS: f32 = 96.0;
const REGION_CHUNKS: i32 = 8;

#[derive(Resource)]
struct MeshProducer {
    task: Option<Task<Result<Vec<RegionMeshCpuData>>>>,
    pending: Vec<RegionMeshCpuData>,
}

#[derive(Resource, Clone)]
struct ChunkMaterial(Handle<StandardMaterial>);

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

#[derive(Resource, Default)]
struct EscapeState {
    cursor_released: bool,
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

    // Prefer DX12 on Windows to avoid Vulkan SPIR-V validation issues seen on
    // some setups. Force FXC to sidestep DXIL validator version mismatches.
    let render_creation = RenderCreation::Automatic(WgpuSettings {
        backends: Some(Backends::DX12),
        dx12_shader_compiler: Dx12Compiler::Fxc,
        ..default()
    });

    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Binary Greedy Meshing (Bevy)".to_string(),
                        ..default()
                    }),
                    ..default()
                })
                .set(RenderPlugin {
                    render_creation,
                    ..default()
                }),
        )
        .insert_resource(ClearColor(Color::srgb(0.55, 0.75, 1.0)))
        .insert_resource(SpawnStats::default())
        .insert_resource(EscapeState::default())
        .add_systems(Startup, (setup_scene, start_level_task))
        .add_systems(
            Update,
            (
                handle_escape,
                poll_mesh_producer,
                fly_camera_look,
                fly_camera_move,
            ),
        )
        .run();
}

fn setup_scene(
    mut commands: Commands,
    mut cursor: Query<&mut CursorOptions, With<PrimaryWindow>>,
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

    commands.spawn((
        Camera3d::default(),
        NoIndirectDrawing,
        Transform::from_translation(position).looking_at(target, Vec3::Y),
        FlyCam {
            yaw,
            pitch,
            base_speed: 80.0,
            fast_multiplier: 6.0,
            mouse_sensitivity: 0.0025,
        },
    ));

    // Ensure the scene isn't black even if normals/lights end up odd.
    commands.insert_resource(AmbientLight {
        color: Color::WHITE,
        brightness: 150.0,
        affects_lightmapped_meshes: true,
    });

    commands.spawn((
        DirectionalLight {
            illuminance: 12_000.0,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -1.0, -1.2, 0.0)),
    ));
}

fn handle_escape(
    keys: Res<ButtonInput<KeyCode>>,
    mut escape: ResMut<EscapeState>,
    mut cursor: Query<&mut CursorOptions, With<PrimaryWindow>>,
    mut exit: MessageWriter<AppExit>,
) {
    if !keys.just_pressed(KeyCode::Escape) {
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
    mut materials: ResMut<Assets<StandardMaterial>>,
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
        .join("..")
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

    let material = materials.add(StandardMaterial {
        perceptual_roughness: 1.0,
        metallic: 0.0,
        ..default()
    });

    let task = AsyncComputeTaskPool::get().spawn(async move { build_region_meshes(level_path) });

    commands.insert_resource(MeshProducer {
        task: Some(task),
        pending: Vec::new(),
    });
    commands.insert_resource(ChunkMaterial(material));
}

fn poll_mesh_producer(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    material: Res<ChunkMaterial>,
    mut stats: ResMut<SpawnStats>,
    producer: Option<ResMut<MeshProducer>>,
) {
    use bevy::tasks::futures_lite::future;

    const SPAWN_BATCH_PER_FRAME: usize = 1;

    let Some(mut producer) = producer else { return; };

    // If we already have pending meshes, spread spawning across frames to
    // avoid long main-thread stalls (which can make the window appear hung).
    if !producer.pending.is_empty() {
        let mut spawned_this_frame = 0usize;
        for _ in 0..SPAWN_BATCH_PER_FRAME {
            let Some(rm) = producer.pending.pop() else { break; };
            if rm.indices.is_empty() || rm.positions.is_empty() {
                continue;
            }

            let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, rm.positions);
            mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, rm.normals);
            mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, rm.colors);
            mesh.insert_indices(Indices::U32(rm.indices));

            let mesh_handle = meshes.add(mesh);
            commands.spawn((
                Mesh3d(mesh_handle),
                MeshMaterial3d(material.0.clone()),
                Transform::from_translation(rm.region_translation),
            ));

            spawned_this_frame += 1;
            stats.spawned_chunks += 1;
        }

        if spawned_this_frame > 0 && stats.spawned_chunks % 32 == 0 {
            info!("Spawned {} region meshes...", stats.spawned_chunks);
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
) {
    if escape.cursor_released {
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
) {
    if escape.cursor_released {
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
