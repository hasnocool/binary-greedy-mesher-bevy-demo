//! Sunset sky model.

use crate::model::Atmospheric;
use bevy::{prelude::*, render::render_resource::ShaderType};

/// The Sunset sky model.
///
/// A warm sunset/sunrise sky with vibrant orange and pink colors.
#[derive(Atmospheric, ShaderType, Reflect, Debug, Clone)]
#[uniform(0, Sunset)]
#[internal("shaders/sunset.wgsl")]
pub struct Sunset {
    /// Sun Position (Default: `(1.0, 0.1, 0.5)`).
    ///
    /// Controls position of the sun near the horizon.
    pub sun_position: Vec3,
    /// Sun Color (Default: `(1.0, 0.6, 0.2)`).
    ///
    /// The warm color of the setting sun.
    pub sun_color: LinearRgba,
    /// Sky Top Color (Default: deep blue transitioning to orange).
    pub sky_top: LinearRgba,
    /// Horizon Color (Default: warm orange/pink).
    pub horizon: LinearRgba,
    /// Ground Color (Default: dark silhouette color).
    pub ground: LinearRgba,
    /// Sun Size (Default: `0.05`).
    ///
    /// Controls how large the sun disk appears.
    pub sun_size: f32,
    /// Sun Glow (Default: `0.3`).
    ///
    /// Controls the glow/bloom around the sun.
    pub sun_glow: f32,
    /// Horizon Falloff (Default: `3.0`).
    ///
    /// How quickly colors blend near the horizon.
    pub horizon_falloff: f32,
}

impl Default for Sunset {
    fn default() -> Self {
        Self {
            sun_position: Vec3::new(1.0, 0.1, 0.5),
            sun_color: Color::srgb(1.0, 0.7, 0.3).into(),
            sky_top: Color::srgb(0.1, 0.15, 0.4).into(),
            horizon: Color::srgb(1.0, 0.5, 0.3).into(),
            ground: Color::srgb(0.05, 0.03, 0.02).into(),
            sun_size: 0.05,
            sun_glow: 0.3,
            horizon_falloff: 3.0,
        }
    }
}

impl From<&Sunset> for Sunset {
    fn from(sunset: &Sunset) -> Self {
        sunset.clone()
    }
}
