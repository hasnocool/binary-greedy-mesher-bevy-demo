//! Night sky model with stars.

use crate::model::Atmospheric;
use bevy::{prelude::*, render::render_resource::ShaderType};

/// The NightSky model.
///
/// A dark night sky with procedural stars and optional moon.
#[derive(Atmospheric, ShaderType, Reflect, Debug, Clone)]
#[uniform(0, NightSky)]
#[internal("shaders/nightsky.wgsl")]
pub struct NightSky {
    /// Moon Position (Default: `(0.5, 0.6, 0.3)`).
    ///
    /// Direction of the moon in the sky.
    pub moon_position: Vec3,
    /// Moon Size (Default: `0.03`).
    pub moon_size: f32,
    /// Moon Color (Default: pale white/yellow).
    pub moon_color: LinearRgba,
    /// Sky Color (Default: very dark blue).
    pub sky_color: LinearRgba,
    /// Horizon Color (Default: slightly lighter dark blue).
    pub horizon_color: LinearRgba,
    /// Star Density (Default: `500.0`).
    ///
    /// Higher values = more stars.
    pub star_density: f32,
    /// Star Brightness (Default: `1.0`).
    pub star_brightness: f32,
    /// Star Twinkle Speed (Default: `2.0`).
    ///
    /// How fast stars twinkle (use 0 for static stars).
    pub twinkle_speed: f32,
    /// Milky Way Intensity (Default: `0.15`).
    ///
    /// Intensity of the milky way band.
    pub milky_way_intensity: f32,
}

impl Default for NightSky {
    fn default() -> Self {
        Self {
            moon_position: Vec3::new(0.5, 0.6, 0.3),
            moon_size: 0.03,
            moon_color: Color::srgb(0.95, 0.93, 0.85).into(),
            sky_color: Color::srgb(0.01, 0.01, 0.03).into(),
            horizon_color: Color::srgb(0.02, 0.03, 0.06).into(),
            star_density: 500.0,
            star_brightness: 1.0,
            twinkle_speed: 2.0,
            milky_way_intensity: 0.15,
        }
    }
}

impl From<&NightSky> for NightSky {
    fn from(sky: &NightSky) -> Self {
        sky.clone()
    }
}
