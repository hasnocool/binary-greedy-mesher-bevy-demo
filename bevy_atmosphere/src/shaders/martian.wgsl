// Martian atmospheric shader

struct Martian {
    sun_position: vec3<f32>,
    sun_size: f32,
    sun_color: vec4<f32>,
    sky_zenith: vec4<f32>,
    sky_horizon: vec4<f32>,
    ground: vec4<f32>,
    dust_density: f32,
    dust_scale: f32,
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

fn dust_particles(ray: vec3<f32>, scale: f32, density: f32) -> f32 {
    let theta = atan2(ray.z, ray.x);
    let phi = asin(ray.y);
    let uv = vec2<f32>(theta, phi) * scale;
    
    // Layered noise for dust
    var dust = 0.0;
    dust += noise2d(uv * 1.0) * 0.5;
    dust += noise2d(uv * 2.0 + vec2<f32>(1.7, 2.3)) * 0.25;
    dust += noise2d(uv * 4.0 + vec2<f32>(4.1, 6.7)) * 0.125;
    
    return dust * density;
}

fn render_martian(ray: vec3<f32>, m: Martian) -> vec3<f32> {
    let r = normalize(ray);
    let y = r.y;
    
    var sky: vec3<f32>;
    
    if y >= 0.0 {
        // Mars has an inverted color gradient compared to Earth
        // Bluer near sun, redder away from it due to Rayleigh scattering in CO2
        let sun_dir = normalize(m.sun_position);
        let sun_cos = dot(r, sun_dir);
        
        // Base gradient
        let horizon_blend = pow(1.0 - y, 2.0);
        sky = mix(m.sky_zenith.xyz, m.sky_horizon.xyz, horizon_blend);
        
        // Dust haze - more near horizon
        let dust_amount = dust_particles(r, m.dust_scale, m.dust_density);
        let dust_color = vec3<f32>(0.75, 0.55, 0.4);
        let haze_factor = pow(1.0 - y, 4.0);
        sky = mix(sky, dust_color, haze_factor * 0.5 + dust_amount * 0.3);
        
        // Sun with Martian blue halo
        // On Mars, due to fine dust, the sky is bluer near the sun
        let sun_disk = smoothstep(1.0 - m.sun_size * 0.3, 1.0 - m.sun_size * 0.15, sun_cos);
        let sun_glow = pow(max(sun_cos, 0.0), 32.0) * 0.4;
        
        // Blue halo around sun (unique to Mars)
        let blue_halo = pow(max(sun_cos, 0.0), 8.0) * 0.2;
        let blue_tint = vec3<f32>(0.5, 0.6, 0.8);
        
        sky = sky + m.sun_color.xyz * (sun_disk + sun_glow);
        sky = sky + blue_tint * blue_halo;
        
    } else {
        // Below horizon
        let blend = pow(-y, 0.5);
        sky = mix(m.sky_horizon.xyz, m.ground.xyz, blend);
    }
    
    return sky;
}

@group(0) @binding(0)
var<uniform> martian: Martian;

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

    let render = render_martian(ray, martian);

    textureStore(
        image,
        vec2<i32>(invocation_id.xy),
        i32(invocation_id.z),
        vec4<f32>(render, 1.0)
    );
}
