// Alien Planet atmospheric shader

struct Alien {
    sun1_position: vec3<f32>,
    sun1_size: f32,
    sun1_color: vec4<f32>,
    sun2_position: vec3<f32>,
    sun2_size: f32,
    sun2_color: vec4<f32>,
    sky_zenith: vec4<f32>,
    sky_horizon: vec4<f32>,
    ground: vec4<f32>,
    haze: f32,
    aurora_intensity: f32,
}

const PI: f32 = 3.141592653589793;

fn hash21(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 = p3 + dot(p3, vec3<f32>(p3.y + 33.33, p3.z + 33.33, p3.x + 33.33));
    return fract((p3.x + p3.y) * p3.z);
}

fn noise2d(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    
    return mix(
        mix(hash21(i + vec2<f32>(0.0, 0.0)), hash21(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(hash21(i + vec2<f32>(0.0, 1.0)), hash21(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y
    );
}

fn aurora(ray: vec3<f32>, intensity: f32) -> vec3<f32> {
    let theta = atan2(ray.z, ray.x);
    let phi = asin(ray.y);
    
    // Aurora bands that follow latitude
    var bands = 0.0;
    let band_uv = vec2<f32>(theta * 2.0, phi * 8.0);
    bands += sin(band_uv.y + noise2d(band_uv * 0.5) * 4.0) * 0.5 + 0.5;
    bands *= smoothstep(0.2, 0.6, ray.y) * smoothstep(0.9, 0.6, ray.y);
    
    // Color variation
    let color1 = vec3<f32>(0.2, 1.0, 0.4); // Green
    let color2 = vec3<f32>(0.8, 0.2, 1.0); // Purple
    let color_mix = noise2d(band_uv * 0.3);
    
    let aurora_color = mix(color1, color2, color_mix);
    
    return aurora_color * bands * intensity;
}

fn render_sun(ray: vec3<f32>, sun_pos: vec3<f32>, sun_size: f32, sun_color: vec4<f32>) -> vec3<f32> {
    let sun_dir = normalize(sun_pos);
    let sun_cos = dot(ray, sun_dir);
    
    // Sun disk
    let sun_disk = smoothstep(1.0 - sun_size * 0.3, 1.0 - sun_size * 0.1, sun_cos);
    
    // Sun glow
    let glow = pow(max(sun_cos, 0.0), 16.0) * 0.5;
    let outer_glow = pow(max(sun_cos, 0.0), 4.0) * 0.15;
    
    return sun_color.xyz * (sun_disk + glow + outer_glow);
}

fn render_alien(ray: vec3<f32>, a: Alien) -> vec3<f32> {
    let r = normalize(ray);
    let y = r.y;
    
    // Base sky gradient with exotic colors
    var sky: vec3<f32>;
    
    if y >= 0.0 {
        // Nonlinear blend for more interesting gradient
        let blend = pow(1.0 - y, 2.5);
        sky = mix(a.sky_zenith.xyz, a.sky_horizon.xyz, blend);
        
        // Add haze layer near horizon
        let haze_factor = pow(1.0 - y, 8.0) * a.haze;
        let haze_color = (a.sun1_color.xyz + a.sun2_color.xyz) * 0.25;
        sky = mix(sky, haze_color, haze_factor);
    } else {
        // Below horizon
        let blend = pow(-y, 0.5);
        sky = mix(a.sky_horizon.xyz, a.ground.xyz, blend);
    }
    
    // Add aurora bands
    if y > 0.1 {
        sky = sky + aurora(r, a.aurora_intensity);
    }
    
    // Add both suns
    sky = sky + render_sun(r, a.sun1_position, a.sun1_size, a.sun1_color);
    sky = sky + render_sun(r, a.sun2_position, a.sun2_size, a.sun2_color);
    
    // Color interaction between suns (subtle)
    let sun1_dir = normalize(a.sun1_position);
    let sun2_dir = normalize(a.sun2_position);
    let between_suns = max(dot(r, sun1_dir), 0.0) * max(dot(r, sun2_dir), 0.0);
    let interaction_color = (a.sun1_color.xyz + a.sun2_color.xyz) * 0.5;
    sky = sky + interaction_color * between_suns * 0.1;
    
    return sky;
}

@group(0) @binding(0)
var<uniform> alien: Alien;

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

    let render = render_alien(ray, alien);

    textureStore(
        image,
        vec2<i32>(invocation_id.xy),
        i32(invocation_id.z),
        vec4<f32>(render, 1.0)
    );
}
