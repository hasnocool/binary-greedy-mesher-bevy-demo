//! Provides a `Plugin` for making skyboxes with procedural sky textures.

use bevy::{
    camera::visibility::RenderLayers,
    core_pipeline::Skybox,
    prelude::*,
    render::RenderApp,
};

use crate::pipeline::*;

#[cfg(feature = "detection")]
use crate::settings::AtmosphereSettings;

#[cfg(any(feature = "gradient", feature = "nishita", feature = "sunset", feature = "nightsky", feature = "alien", feature = "overcast", feature = "martian"))]
use crate::model::AddAtmosphereModel as _;

/// A `Plugin` that adds the prerequisites for a procedural sky.
#[derive(Default, Debug, Clone, Copy)]
pub struct AtmospherePlugin;

impl Plugin for AtmospherePlugin {
    fn build(&self, app: &mut App) {
        #[cfg(feature = "procedural")]
        app.add_plugins(AtmospherePipelinePlugin);

        #[cfg(feature = "detection")]
        {
            app.add_systems(PostUpdate, (atmosphere_insert, atmosphere_remove, atmosphere_update_skybox));
        }
    }

    fn finish(&self, app: &mut App) {
        let render_app = app.sub_app_mut(RenderApp);

        render_app.init_resource::<AtmosphereImageBindGroupLayout>();

        #[cfg(feature = "gradient")]
        app.add_atmosphere_model::<crate::collection::gradient::Gradient>();

        #[cfg(feature = "nishita")]
        app.add_atmosphere_model::<crate::collection::nishita::Nishita>();

        #[cfg(feature = "sunset")]
        app.add_atmosphere_model::<crate::collection::sunset::Sunset>();

        #[cfg(feature = "nightsky")]
        app.add_atmosphere_model::<crate::collection::nightsky::NightSky>();

        #[cfg(feature = "alien")]
        app.add_atmosphere_model::<crate::collection::alien::Alien>();

        #[cfg(feature = "overcast")]
        app.add_atmosphere_model::<crate::collection::overcast::Overcast>();

        #[cfg(feature = "martian")]
        app.add_atmosphere_model::<crate::collection::martian::Martian>();
    }
}

/// A marker `Component` for a `Camera` that receives a skybox.
///
/// When added, a skybox will be created as a child.
/// When removed, that skybox will also be removed.
/// This behaviour can be disabled by turning off the "detection" feature.
#[derive(Component, Default, Debug, Clone)]
pub struct AtmosphereCamera {
    /// Controls whether or not the skybox will be seen only on certain render layers.
    pub render_layers: Option<RenderLayers>,
}

/// A marker `Component` for skybox entities.
///
/// Added for the skybox generated when an `AtmosphereCamera` is detected by the "detection" feature.
#[derive(Component, Debug, Clone, Copy)]
pub struct AtmosphereSkyBox;

/// Inserts a skybox when the `AtmosphereCamera` component is added.
#[cfg(feature = "detection")]
fn atmosphere_insert(
    mut commands: Commands,
    atmosphere_image: Res<AtmosphereImage>,
    settings: Option<Res<AtmosphereSettings>>,
    atmosphere_cameras: Query<(Entity, &AtmosphereCamera), Added<AtmosphereCamera>>,
) {
    let brightness = settings.map(|s| s.brightness).unwrap_or(1.0);

    for (camera, atmosphere_camera) in &atmosphere_cameras {
        trace!("Adding Skybox to camera entity (ID:{:?})", camera);

        let mut entity_commands = commands.entity(camera);
        entity_commands.insert((
            Skybox {
                image: atmosphere_image.handle.clone(),
                brightness,
                rotation: Quat::IDENTITY,
            },
            AtmosphereSkyBox,
        ));

        if let AtmosphereCamera {
            render_layers: Some(render_layers),
        } = atmosphere_camera
        {
            entity_commands.insert(render_layers.clone());
        }
    }
}

/// Removes the skybox when the `AtmosphereCamera` component is removed.
#[cfg(feature = "detection")]
fn atmosphere_remove(
    mut commands: Commands,
    mut atmosphere_cameras: RemovedComponents<AtmosphereCamera>,
) {
    for camera in &mut atmosphere_cameras.read() {
        trace!("Removing Skybox from camera entity (ID:{:?})", camera);
        commands.entity(camera).remove::<(Skybox, AtmosphereSkyBox)>();
    }
}

/// Updates the Skybox image handle when the AtmosphereImage changes.
#[cfg(feature = "detection")]
fn atmosphere_update_skybox(
    atmosphere_image: Res<AtmosphereImage>,
    atmosphere_settings: Option<Res<AtmosphereSettings>>,
    mut skyboxes: Query<&mut Skybox, With<AtmosphereSkyBox>>,
) {
    let settings_changed = atmosphere_settings
        .as_ref()
        .is_some_and(|settings| settings.is_changed());

    if atmosphere_image.is_changed() {
        for mut skybox in &mut skyboxes {
            skybox.image = atmosphere_image.handle.clone();
        }
    }
    if atmosphere_image.is_changed() || settings_changed {
        let brightness = atmosphere_settings.as_ref().map(|s| s.brightness);
        for mut skybox in &mut skyboxes {
            if atmosphere_image.is_changed() {
                skybox.image = atmosphere_image.handle.clone();
            }
            if let Some(brightness) = brightness {
                skybox.brightness = brightness;
            }
        }
    }
}


