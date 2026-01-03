#import bevy_pbr::mesh_view_bindings::view
#import bevy_pbr::forward_io::VertexOutput

struct VoxelMaterialParams {
    diffuse_color: vec4<f32>,
    rim_color: vec4<f32>,
    sun_position: vec4<f32>,
    show_grid_lines: u32,
    _padding1: u32,
    _padding2: u32,
    _padding3: u32,
};

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> material: VoxelMaterialParams;

fn grid_line(coord: f32) -> f32 {
    let f = fract(coord);
    let dist = min(f, 1.0 - f);
    let fw = fwidth(coord);
    let width = max(0.02, fw * 1.5);
    return 1.0 - smoothstep(0.0, width, dist);
}

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    // Base voxel color from vertex colors.
    var base = vec3<f32>(1.0, 0.0, 1.0);
    var alpha = 1.0;

#ifdef VERTEX_COLORS
    base = mesh.color.rgb;
    alpha = mesh.color.a;
#endif

#ifdef VERTEX_POSITIONS
#ifdef VERTEX_NORMALS
    let world_pos = mesh.world_position.xyz;
    let world_normal = normalize(mesh.world_normal);

    let L = normalize(material.sun_position.xyz - world_pos);
    let V = normalize(view.world_position - world_pos);

    // "Proper" voxel shading: darken faces that turn away from the sun.
    // This helps readability versus purely additive lighting.
    let ndotl = max(0.0, dot(L, world_normal));
    let ambient_strength = 0.55;
    let diffuse_strength = 0.75;
    let light = clamp(ambient_strength + diffuse_strength * ndotl, 0.0, 1.0);

    var rim = 1.0 - max(dot(V, world_normal), 0.0);
    rim = smoothstep(0.6, 1.0, rim);
    let rim_light = material.rim_color.rgb * rim;

    // Start with multiplicative lighting, then add a small rim term.
    var out_rgb = (base * light) + rim_light;

    // Add world-space "block edge" darkening (grid lines) so edges remain visible
    // even when greedy meshing merges many voxels into large quads.

    let an = abs(world_normal);
    var a = world_pos.x;
    var b = world_pos.z;
    if an.y > an.x && an.y > an.z {
        // Top/bottom face: draw grid on XZ.
        a = world_pos.x;
        b = world_pos.z;
    } else if an.x > an.z {
        // +/-X face: draw grid on YZ.
        a = world_pos.y;
        b = world_pos.z;
    } else {
        // +/-Z face: draw grid on XY.
        a = world_pos.x;
        b = world_pos.y;
    }

    if material.show_grid_lines != 0u {
        let line = max(grid_line(a), grid_line(b));
        let edge_dark = 1.0 - line * 0.30;
        out_rgb *= edge_dark;
    }

    // Make voxels more vibrant (less washed out): a small saturation + contrast boost.
    // This keeps the same lighting model but helps the palette read better.
    let luma = dot(out_rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    out_rgb = mix(vec3<f32>(luma), out_rgb, 1.25);
    out_rgb = (out_rgb - vec3<f32>(0.5)) * 1.10 + vec3<f32>(0.5);
    out_rgb = clamp(out_rgb, vec3<f32>(0.0), vec3<f32>(1.0));

    return vec4<f32>(out_rgb, alpha);
#endif
#endif

    // Fallback if mesh lacks positions/normals.
    return vec4<f32>(base, alpha);
}
