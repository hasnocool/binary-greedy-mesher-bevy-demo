# Bevy 0.17.3 Raytracing Documentation (Solari)

**Version:** 0.17.3  
**Module:** `bevy::solari`  
**Status:** Experimental  
**Feature Flag:** `bevy_solari`

## Overview

Bevy Solari provides raytraced lighting capabilities for the Bevy game engine. It's an experimental feature that enables real-time and non-realtime raytracing for enhanced lighting effects.

## Important Notes

### WebGL Compatibility
⚠️ **Warning:** Raytracing features are incompatible with WebGL. The solari module requires hardware ray tracing support.

### Required GPU Features
To use Solari, your system must support specific WGPU features. Use `SolariPlugins::required_wgpu_features()` to check required features.

## Plugin Structure

### SolariPlugins

An experimental set of plugins for raytraced lighting implemented as a `PluginGroup`.

#### Included Plugins

The plugin group includes:

1. **SolariLightingPlugin** - Raytraced direct and indirect lighting (realtime)
2. **RaytracingScenePlugin** - BLAS building, resource and lighting binding
3. **PathtracingPlugin** - Non-realtime pathtracer for validation purposes (not added by default)

#### Usage

```rust
use bevy::prelude::*;
use bevy::solari::prelude::*;

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, SolariPlugins))
        .run();
}
```

#### Methods

- `SolariPlugins::required_wgpu_features()` - Returns `WgpuFeatures` required for these plugins to function

## Modules

### pathtracer

Provides non-realtime path tracing functionality.

#### Structs

- **Pathtracer** - Component for enabling path tracing on a camera
- **PathtracingPlugin** - Plugin for non-realtime pathtracing

### realtime

Provides real-time raytraced lighting.

#### Structs

- **SolariLighting** - Component for enabling real-time raytraced lighting
- **SolariLightingPlugin** - Plugin for raytraced direct and indirect lighting

### scene

Manages raytracing scene data and acceleration structures.

#### Structs

- **RaytracingMesh3d** - Mesh component used for raytracing
- **RaytracingSceneBindings** - Resource for raytracing scene bindings
- **RaytracingScenePlugin** - Creates acceleration structures and binding arrays for raytracing

### prelude

Contains commonly used items for convenient imports.

```rust
use bevy::solari::prelude::*;
```

## Components

### SolariLighting

A component for a 3D camera entity to enable the Solari raytraced lighting system.

#### Requirements

- Must be used with `CameraMainTextureUsages::default().with(TextureUsages::STORAGE_BINDING)`
- Requires `Msaa::Off`

#### Fields

- `reset: bool` - Controls whether to reset the raytracing accumulation

#### Example

```rust
fn setup(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        SolariLighting::default(),
        CameraMainTextureUsages::default()
            .with(TextureUsages::STORAGE_BINDING),
        Msaa::Off,
    ));
}
```

### Pathtracer

A component for non-realtime pathtracing on a camera entity.

#### Required Components

- **Hdr** - Automatically inserted when Pathtracer is added

#### Fields

- `reset: bool` - Controls whether to reset the pathtracing accumulation

#### Example

```rust
fn setup(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Pathtracer::default(),
        // Hdr is automatically added as a required component
    ));
}
```

### RaytracingMesh3d

A mesh component used for raytracing. This should be added to entities that you want to participate in raytracing.

#### Usage

```rust
fn spawn_raytraced_mesh(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        RaytracingMesh3d,
        MeshMaterial3d(materials.add(StandardMaterial::default())),
        Mesh3d(meshes.add(Cuboid::default())),
        Transform::default(),
    ));
}
```

## Getting Started

### Basic Setup

1. **Add the feature to Cargo.toml:**

```toml
[dependencies]
bevy = { version = "0.17.3", features = ["bevy_solari"] }
```

2. **Add the plugin group:**

```rust
use bevy::prelude::*;
use bevy::solari::prelude::*;

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, SolariPlugins))
        .add_systems(Startup, setup)
        .run();
}
```

3. **Set up a camera with raytraced lighting:**

```rust
fn setup(mut commands: Commands) {
    // Camera with real-time raytraced lighting
    commands.spawn((
        Camera3d::default(),
        SolariLighting::default(),
        CameraMainTextureUsages::default()
            .with(TextureUsages::STORAGE_BINDING),
        Msaa::Off,
        Transform::from_xyz(0.0, 5.0, 10.0)
            .looking_at(Vec3::ZERO, Vec3::Y),
    ));
}
```

4. **Add raytraced meshes:**

```rust
fn setup_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Add a raytraced cube
    commands.spawn((
        RaytracingMesh3d,
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.8, 0.3, 0.3),
            ..default()
        })),
        Mesh3d(meshes.add(Cuboid::new(1.0, 1.0, 1.0))),
        Transform::from_xyz(0.0, 0.5, 0.0),
    ));
    
    // Add a ground plane
    commands.spawn((
        RaytracingMesh3d,
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.5, 0.5, 0.5),
            ..default()
        })),
        Mesh3d(meshes.add(Plane3d::default().mesh().size(10.0, 10.0))),
        Transform::from_xyz(0.0, 0.0, 0.0),
    ));
}
```

### Pathtracing Example

For non-realtime, high-quality rendering:

```rust
fn setup_pathtracer(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Pathtracer { reset: false },
        Transform::from_xyz(0.0, 5.0, 10.0)
            .looking_at(Vec3::ZERO, Vec3::Y),
    ));
}
```

## Performance Considerations

### Real-time Raytracing (SolariLighting)

- Designed for interactive frame rates
- Provides direct and indirect lighting
- May require modern GPUs with hardware raytracing support
- Performance depends on scene complexity and mesh count

### Pathtracing

- Not designed for real-time use
- Provides high-quality, physically accurate lighting
- Useful for validation and generating reference images
- Accumulates samples over multiple frames

## Technical Details

### Acceleration Structures

The `RaytracingScenePlugin` automatically manages:
- Bottom-Level Acceleration Structures (BLAS) for individual meshes
- Top-Level Acceleration Structure (TLAS) for the scene
- Resource binding arrays for materials and textures

### Material Support

Currently supports `StandardMaterial` with raytracing. Materials should be added using `MeshMaterial3d<StandardMaterial>`.

### Lighting Model

- Direct lighting from light sources
- Indirect lighting through global illumination
- Physically-based rendering compatible

## Troubleshooting

### Common Issues

1. **Pink/Missing Rendering:**
   - Ensure `Msaa::Off` is set on the camera
   - Verify `CameraMainTextureUsages` includes `STORAGE_BINDING`
   - Check that GPU supports required WGPU features

2. **Performance Issues:**
   - Reduce scene complexity
   - Lower mesh polygon counts
   - Ensure hardware raytracing is available

3. **Compilation Errors:**
   - Verify `bevy_solari` feature is enabled in Cargo.toml
   - Check Bevy version compatibility (0.17.3)

## Limitations

- Experimental feature - API may change
- Requires modern GPU with raytracing support
- Not compatible with WebGL/WASM builds
- MSAA must be disabled
- May have performance implications on lower-end hardware

## Additional Resources

- [Bevy Main Documentation](https://docs.rs/bevy/0.17.3/bevy/)
- [Bevy Examples](https://github.com/bevyengine/bevy/tree/main/examples)
- [WGPU Documentation](https://docs.rs/wgpu/)

## License

Dual-licensed under MIT OR Apache-2.0, same as Bevy engine.
