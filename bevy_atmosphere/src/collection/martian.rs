//! Martian atmosphere model.

use crate::model::Atmospheric;
use bevy::{prelude::*, render::render_resource::ShaderType};

/// The Martian sky model.
///
/// A Mars-like reddish-brown atmosphere with dust and a distant sun.
#[derive(Atmospheric, ShaderType, Reflect, Debug, Clone)]
#[uniform(0, Martian)]
#[internal("shaders/martian.wgsl")]
pub struct Martian {
    /// Sun Position.
    pub sun_position: Vec3,
    /// Sun Size (Default: `0.02`) - smaller/more distant than Earth.
    pub sun_size: f32,
    /// Sun Color (Default: pale white/yellow).
    pub sun_color: LinearRgba,
    /// Sky Zenith Color (Default: butterscotch/salmon).
    pub sky_zenith: LinearRgba,
    /// Sky Horizon Color (Default: dusty pink/tan).
    pub sky_horizon: LinearRgba,
    /// Ground Color (Default: rusty red-brown).
    pub ground: LinearRgba,
    /// Dust Density (Default: `0.4`).
    ///
    /// Amount of atmospheric dust.
    pub dust_density: f32,
    /// Dust Scale (Default: `8.0`).
    ///
    /// Scale of dust patterns.
    pub dust_scale: f32,
}

impl Default for Martian {
    fn default() -> Self {
        Self {
            sun_position: Vec3::new(0.5, 0.4, 0.3),
            sun_size: 0.02,
            sun_color: Color::srgb(0.95, 0.95, 0.9).into(),
            sky_zenith: Color::srgb(0.7, 0.5, 0.35).into(),
            sky_horizon: Color::srgb(0.85, 0.65, 0.5).into(),
            ground: Color::srgb(0.5, 0.25, 0.15).into(),
            dust_density: 0.4,
            dust_scale: 8.0,
        }
    }
}

impl From<&Martian> for Martian {
    fn from(martian: &Martian) -> Self {
        martian.clone()
    }
}
