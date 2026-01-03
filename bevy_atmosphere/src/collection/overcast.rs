//! Overcast/cloudy sky model.

use crate::model::Atmospheric;
use bevy::{prelude::*, render::render_resource::ShaderType};

/// The Overcast sky model.
///
/// A grey, cloudy sky with procedural cloud cover.
#[derive(Atmospheric, ShaderType, Reflect, Debug, Clone)]
#[uniform(0, Overcast)]
#[internal("shaders/overcast.wgsl")]
pub struct Overcast {
    /// Cloud Color (Default: light grey).
    pub cloud_color: LinearRgba,
    /// Sky Color (Default: darker grey).
    pub sky_color: LinearRgba,
    /// Horizon Color (Default: hazy grey).
    pub horizon_color: LinearRgba,
    /// Ground Color (Default: dark grey).
    pub ground_color: LinearRgba,
    /// Cloud Density (Default: `0.7`).
    ///
    /// Higher values = more cloud coverage.
    pub cloud_density: f32,
    /// Cloud Scale (Default: `5.0`).
    ///
    /// Scale of the cloud patterns.
    pub cloud_scale: f32,
    /// Cloud Brightness (Default: `1.0`).
    ///
    /// Overall brightness of the clouds.
    pub cloud_brightness: f32,
    /// Sun Position (Default: `(0.0, 1.0, 0.0)`).
    ///
    /// Affects where light breaks through clouds.
    pub sun_position: Vec3,
    /// Sun Break Intensity (Default: `0.3`).
    ///
    /// How much sun breaks through the clouds.
    pub sun_break: f32,
}

impl Default for Overcast {
    fn default() -> Self {
        Self {
            cloud_color: Color::srgb(0.75, 0.77, 0.80).into(),
            sky_color: Color::srgb(0.55, 0.58, 0.62).into(),
            horizon_color: Color::srgb(0.65, 0.68, 0.72).into(),
            ground_color: Color::srgb(0.3, 0.32, 0.35).into(),
            cloud_density: 0.7,
            cloud_scale: 5.0,
            cloud_brightness: 1.0,
            sun_position: Vec3::new(0.0, 1.0, 0.0),
            sun_break: 0.3,
        }
    }
}

impl From<&Overcast> for Overcast {
    fn from(overcast: &Overcast) -> Self {
        overcast.clone()
    }
}
