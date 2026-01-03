// Sunset/Sunrise atmospheric shader

struct Sunset {
    sun_position: vec3<f32>,
    _pad0: f32,
    sun_color: vec4<f32>,
    sky_top: vec4<f32>,
    horizon: vec4<f32>,
    ground: vec4<f32>,
    sun_size: f32,
    sun_glow: f32,
    horizon_falloff: f32,
}

const PI: f32 = 3.141592653589793;

fn render_sunset(ray: vec3<f32>, s: Sunset) -> vec3<f32> {
    let r = normalize(ray);
    let sun_dir = normalize(s.sun_position);
    let y = r.y;
    
    // Calculate base sky gradient
    let horizon_blend = pow(1.0 - abs(y), s.horizon_falloff);
    var sky_color: vec3<f32>;
    
    if y >= 0.0 {
        // Above horizon: blend from top to horizon
        sky_color = mix(s.sky_top.xyz, s.horizon.xyz, horizon_blend);
    } else {
        // Below horizon: blend from horizon to ground
        let ground_blend = pow(-y, 0.5);
        sky_color = mix(s.horizon.xyz, s.ground.xyz, ground_blend);
    }
    
    // Sun disk and glow
    let sun_cos = dot(r, sun_dir);
    
    // Sharp sun disk
    let sun_disk = smoothstep(1.0 - s.sun_size * 0.5, 1.0 - s.sun_size * 0.3, sun_cos);
    
    // Soft sun glow
    let glow_factor = pow(max(sun_cos, 0.0), 8.0) * s.sun_glow;
    
    // Additional horizon glow near sun
    let horizon_glow = pow(max(sun_cos, 0.0), 2.0) * horizon_blend * 0.5;
    
    // Combine sun effects
    let sun_contribution = s.sun_color.xyz * (sun_disk + glow_factor);
    
    // Add atmospheric scattering color near horizon
    let scatter_color = mix(s.horizon.xyz, s.sun_color.xyz, 0.3);
    let scatter_contribution = scatter_color * horizon_glow;
    
    return sky_color + sun_contribution + scatter_contribution;
}

@group(0) @binding(0)
var<uniform> sunset: Sunset;

@group(1) @binding(0)
var image: texture_storage_2d_array<rgba16float, write>;

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) invocation_id: vec3<u32>, @builtin(num_workgroups) num_workgroups: vec3<u32>) {
    let size = textureDimensions(image).x;
    let scale = f32(size) / 2.0;
    
    let dir = vec2<f32>((f32(invocation_id.x) / scale) - 1.0, (f32(invocation_id.y) / scale) - 1.0);

    var ray: vec3<f32>;
    
    switch invocation_id.z {
        case 0u {
            ray = vec3<f32>(1.0, -dir.y, -dir.x); // +X
        }
        case 1u {
            ray = vec3<f32>(-1.0, -dir.y, dir.x); // -X
        }
        case 2u {
            ray = vec3<f32>(dir.x, 1.0, dir.y); // +Y
        }
        case 3u {
            ray = vec3<f32>(dir.x, -1.0, -dir.y); // -Y
        }
        case 4u {
            ray = vec3<f32>(dir.x, -dir.y, 1.0); // +Z
        }
        default: {
            ray = vec3<f32>(-dir.x, -dir.y, -1.0); // -Z
        }
    }

    let render = render_sunset(ray, sunset);

    textureStore(
        image,
        vec2<i32>(invocation_id.xy),
        i32(invocation_id.z),
        vec4<f32>(render, 1.0)
    );
}
