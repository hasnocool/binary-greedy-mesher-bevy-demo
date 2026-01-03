# bevy_atmosphere Documentation

**Version:** 0.13.0  
**License:** MIT OR Apache-2.0  
**Repository:** https://github.com/JonahPlusPlus/bevy_atmosphere

## Overview

A procedural sky plugin for the [Bevy game engine](https://bevyengine.org/).

Provides a framework for creating and using atmospheric models.

### Warning: WebGL Incompatibility 🚧

Versions 0.4 and higher break compatibility with WebGL by using a compute shader for efficiency.

## Bevy Compatibility

| bevy_atmosphere | bevy |
|-----------------|------|
| 0.16 | 0.13 |
| 0.15 | 0.11-0.12 |
| 0.14 | 0.10 |
| 0.13 | 0.9 |
| 0.12 | 0.8 |
| 0.11 | 0.7 |
| 0.10 | 0.6 |
| 0.9 | 0.5 |
| 0.8 | 0.4 |
| 0.7 | 0.3 |
| 0.6 | 0.1 |

## Getting Started

### Basic Example

```rust
use bevy::prelude::*;
use bevy_atmosphere::prelude::*;

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, AtmospherePlugin))
        .add_systems(Startup, setup)
        .run();
}

fn setup(mut commands: Commands) {
    commands.spawn((Camera3d::default(), AtmosphereCamera::default()));
}
```

## Core Concepts

### Atmospheric Models

How the sky is rendered is described by an `Atmospheric` model. bevy_atmosphere provides a collection of models to use, but you can create your own as well.

### Reading and Modifying Models

To read and modify the atmospheric model, use the `Atmosphere<T>` and `AtmosphereMut<T>` system params or the `AtmosphereModel` resource.

```rust
fn read_nishita(atmosphere: Atmosphere<Nishita>) {
    let sun_position = atmosphere.sun_position;
    println!("Sun is at {sun_position}");
}

fn write_gradient(mut atmosphere: AtmosphereMut<Gradient>) {
    atmosphere.horizon = LinearRgba::RED;
}

fn check_model(atmosphere: Res<AtmosphereModel>) {
    if let Some(nishita) = atmosphere.to_ref::<Nishita>() {
        println!("Sun is at {}", nishita.sun_position);
    } else {
        println!("Model isn't Nishita");
    }
}
```

### Atmosphere Settings

Use the `AtmosphereSettings` resource to change how the sky is rendered.

```rust
use bevy_atmosphere::settings::AtmosphereSettings;

AtmosphereSettings {
    // changes the resolution (should be a multiple of 8)
    resolution: 1024,
    // turns off dithering
    dithering: false,
    ..default()
}
```

### Skybox Creation Mode

When using the `detection` feature, you can use `SkyboxCreationMode` to control the size of the generated skybox.

```rust
use bevy_atmosphere::settings::{AtmosphereSettings, SkyboxCreationMode};

AtmosphereSettings {
    // Will use the camera projections `far` value or `1000.0` as a fallback
    skybox_creation_mode: SkyboxCreationMode::FromProjectionFarWithFallback(1000.0),
    ..default()
}
```

## Modules

### collection

Provides a collection of atmospheric models.

#### Available Models:

- **gradient** - Gradient sky model
- **nishita** - Nishita sky model (physically-based atmospheric scattering)

### model

Provides the `Atmospheric` trait and `AtmosphereModel` resource.

#### Creating Custom Models

Most models will look something like the following:

```rust
#[derive(Atmospheric, ShaderType, Reflect, Debug, Clone)]
// This is shorthand for when all fields are uniform.
// Use other `AsBindGroup` attributes if this doesn't apply.
#[uniform(0, MyModel)]
// The `external` attribute loads external assets.
// The `internal` attribute is for loading internal assets.
#[external("shader.wgsl")]
struct MyModel {
    color: Color,
}

// Required for `#[uniform(0, MyModel)]`
// (if we were using a different GPU representation, this is where we would convert to it)
impl From<&MyModel> for MyModel {
    fn from(model: &MyModel) -> Self {
        model.clone()
    }
}
```

It can then be registered by calling `AddAtmosphereModel::add_atmosphere_model`.

#### Structs

- **AtmosphereModel** - A `Resource` that stores an `Atmospheric` model
- **AtmosphereModelMetadata** - The `TypeData` for `Atmospheric` models

#### Traits

- **AddAtmosphereModel** - A trait for using `RegisterAtmosphereModel` from `App`
- **Atmospheric** - A trait for defining atmosphere models
- **RegisterAtmosphereModel** - A trait for registering `AtmosphereModelMetadata`

#### Derive Macros

- **Atmospheric** - A derive macro for implementing `Atmospheric`

### pipeline

Provides types and logic for a compute pipeline that renders the procedural sky texture.

### plugin

Provides a `Plugin` for making skyboxes with procedural sky textures.

**Main Plugin:** `AtmospherePlugin`

### prelude

`use bevy_atmosphere::prelude::*;` to import the most commonly used items.

### settings

Provides `AtmosphereSettings` resource, a type that controls how the sky is rendered.

#### Structs

- **AtmosphereSettings** - Provides settings for how the sky is rendered

#### Enums

- **SkyboxCreationMode** - Available methods for determining the size of the auto-created skybox

### skybox

Provides types and data needed for rendering a skybox.

### system_param

Provides system params for easy reading/modifying of `Atmospheric` models.

**System Parameters:**
- `Atmosphere<T>` - Read-only access to atmospheric model
- `AtmosphereMut<T>` - Mutable access to atmospheric model

## Examples

For more examples, view the [examples directory](https://github.com/JonahPlusPlus/bevy_atmosphere/tree/master/examples) in the repository.

### Cycle Example

Demonstrates cycling through different atmospheric conditions.

## Additional Resources

- [Crates.io](https://crates.io/crates/bevy_atmosphere)
- [Documentation](https://docs.rs/bevy_atmosphere/)
- [GitHub Repository](https://github.com/JonahPlusPlus/bevy_atmosphere)
- [Technical Documentation](https://github.com/JonahPlusPlus/bevy_atmosphere/blob/master/docs)
- [Author's Blog](https://jonahplusplus.dev/)
- [Discord](https://discord.com/channels/691052431525675048/1035260359952576603)

## Dependencies

- bevy ^0.16
- bevy_atmosphere_macros ^0.8
- cfg-if ^1.0

## Development Dependencies

- bevy ^0.16
- bevy_spectator ^0.8

## Contributors

The project has 16+ contributors including:
- JonahPlusPlus (Primary maintainer)
- Shatur (Co-maintainer)
- And many other community contributors

## License

Dual-licensed under:
- MIT License
- Apache-2.0 License
