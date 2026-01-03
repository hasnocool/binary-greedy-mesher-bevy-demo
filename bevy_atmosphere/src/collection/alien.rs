//! Alien atmosphere model.

use crate::model::Atmospheric;
use bevy::{prelude::*, render::render_resource::ShaderType};

/// The Alien sky model.
///
/// An otherworldly alien atmosphere with unusual colors and multiple suns.
#[derive(Atmospheric, ShaderType, Reflect, Debug, Clone)]
#[uniform(0, Alien)]
#[internal("shaders/alien.wgsl")]
pub struct Alien {
    /// Primary Sun Position.
    pub sun1_position: Vec3,
    /// Primary Sun Size.
    pub sun1_size: f32,
    /// Primary Sun Color (Default: cyan/teal).
    pub sun1_color: LinearRgba,
    /// Secondary Sun Position.
    pub sun2_position: Vec3,
    /// Secondary Sun Size.
    pub sun2_size: f32,
    /// Secondary Sun Color (Default: magenta/purple).
    pub sun2_color: LinearRgba,
    /// Sky Zenith Color (Default: deep purple).
    pub sky_zenith: LinearRgba,
    /// Sky Horizon Color (Default: toxic green).
    pub sky_horizon: LinearRgba,
    /// Ground Color (Default: dark maroon).
    pub ground: LinearRgba,
    /// Atmospheric Haze (Default: `0.3`).
    ///
    /// Amount of colored atmospheric haze.
    pub haze: f32,
    /// Aurora Intensity (Default: `0.2`).
    ///
    /// Intensity of aurora-like bands.
    pub aurora_intensity: f32,
}

impl Default for Alien {
    fn default() -> Self {
        Self {
            sun1_position: Vec3::new(0.8, 0.4, 0.3),
            sun1_size: 0.04,
            sun1_color: Color::srgb(0.2, 1.0, 0.9).into(),
            sun2_position: Vec3::new(-0.5, 0.6, -0.4),
            sun2_size: 0.025,
            sun2_color: Color::srgb(1.0, 0.3, 0.8).into(),
            sky_zenith: Color::srgb(0.15, 0.05, 0.25).into(),
            sky_horizon: Color::srgb(0.1, 0.4, 0.15).into(),
            ground: Color::srgb(0.12, 0.04, 0.06).into(),
            haze: 0.3,
            aurora_intensity: 0.2,
        }
    }
}

impl From<&Alien> for Alien {
    fn from(alien: &Alien) -> Self {
        alien.clone()
    }
}
