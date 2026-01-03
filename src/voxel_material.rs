use bevy::{
    prelude::*,
    reflect::TypePath,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};

pub const VOXEL_SHADER_ASSET_PATH: &str = "shaders/voxel_material.wgsl";

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct VoxelMaterial {
    #[uniform(0)]
    pub params: VoxelMaterialParams,
}

#[derive(ShaderType, Debug, Clone, Copy)]
pub struct VoxelMaterialParams {
    pub diffuse_color: Vec4,
    pub rim_color: Vec4,
    pub sun_position: Vec4,
    pub show_grid_lines: u32,
    pub _padding1: u32,
    pub _padding2: u32,
    pub _padding3: u32,
}

impl Default for VoxelMaterial {
    fn default() -> Self {
        // Matches the C++ demo shader (main.fs):
        // diffuse_color = vec3(0.15)
        // rim_color = vec3(0.04)
        // sun_position = vec3(250, 1000, 750) * 10000
        Self {
            params: VoxelMaterialParams {
                diffuse_color: Vec4::new(0.15, 0.15, 0.15, 1.0),
                rim_color: Vec4::new(0.04, 0.04, 0.04, 1.0),
                sun_position: Vec4::new(2_500_000.0, 10_000_000.0, 7_500_000.0, 0.0),
                show_grid_lines: 1,
                _padding1: 0,
                _padding2: 0,
                _padding3: 0,
            },
        }
    }
}

impl Material for VoxelMaterial {
    fn fragment_shader() -> ShaderRef {
        VOXEL_SHADER_ASSET_PATH.into()
    }
}
