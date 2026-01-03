// Night Sky with Stars atmospheric shader

struct NightSky {
    moon_position: vec3<f32>,
    moon_size: f32,
    moon_color: vec4<f32>,
    sky_color: vec4<f32>,
    horizon_color: vec4<f32>,
    star_density: f32,
    star_brightness: f32,
    twinkle_speed: f32,
    milky_way_intensity: f32,
}

const PI: f32 = 3.141592653589793;

// Simple hash functions for procedural noise
fn hash21(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 = p3 + dot(p3, vec3<f32>(p3.y + 33.33, p3.z + 33.33, p3.x + 33.33));
    return fract((p3.x + p3.y) * p3.z);
}

fn hash31(p: vec3<f32>) -> f32 {
    var p3 = fract(p * 0.1031);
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

fn stars(ray: vec3<f32>, density: f32, brightness: f32) -> f32 {
    // Convert ray to spherical coordinates for stable star positions
    let theta = atan2(ray.z, ray.x);
    let phi = asin(ray.y);
    
    // Use spherical coords as 2D position
    let uv = vec2<f32>(theta / PI, phi / (PI * 0.5)) * density;
    
    // Cell-based stars
    let cell = floor(uv);
    let cell_uv = fract(uv) - 0.5;
    
    // Random star position within cell
    let star_pos = vec2<f32>(hash21(cell) - 0.5, hash21(cell + vec2<f32>(127.1, 311.7)) - 0.5) * 0.8;
    
    // Distance to star
    let d = length(cell_uv - star_pos);
    
    // Star visibility (random per cell)
    let star_visible = step(0.7, hash21(cell + vec2<f32>(73.1, 157.3)));
    
    // Star size variation
    let star_size = 0.02 + hash21(cell + vec2<f32>(41.7, 289.1)) * 0.03;
    
    // Create star point
    let star = smoothstep(star_size, 0.0, d) * star_visible * brightness;
    
    // Star color variation (slight blue/white/yellow tint)
    return star;
}

fn milky_way(ray: vec3<f32>, intensity: f32) -> f32 {
    // Milky way band along a diagonal
    let band_dir = normalize(vec3<f32>(1.0, 0.2, 0.5));
    let band_dist = abs(dot(ray, cross(band_dir, vec3<f32>(0.0, 1.0, 0.0))));
    
    // Noise for cloudy texture
    let theta = atan2(ray.z, ray.x);
    let phi = asin(ray.y);
    let uv = vec2<f32>(theta, phi) * 10.0;
    
    var cloud = 0.0;
    cloud += noise2d(uv * 1.0) * 0.5;
    cloud += noise2d(uv * 2.0) * 0.25;
    cloud += noise2d(uv * 4.0) * 0.125;
    
    let band = smoothstep(0.4, 0.0, band_dist) * intensity;
    
    return band * cloud;
}

fn render_nightsky(ray: vec3<f32>, ns: NightSky) -> vec3<f32> {
    let r = normalize(ray);
    let y = r.y;
    
    // Base sky gradient
    let horizon_blend = pow(1.0 - abs(y), 2.0);
    var sky = mix(ns.sky_color.xyz, ns.horizon_color.xyz, horizon_blend);
    
    // Only render stars/moon above horizon
    if y > -0.1 {
        // Stars
        let star_brightness = stars(r, ns.star_density, ns.star_brightness);
        
        // Star color variation
        let star_color_var = hash31(r * 1000.0);
        var star_color = vec3<f32>(1.0, 1.0, 1.0);
        if star_color_var < 0.3 {
            star_color = vec3<f32>(0.8, 0.85, 1.0); // Blue-ish
        } else if star_color_var > 0.7 {
            star_color = vec3<f32>(1.0, 0.95, 0.8); // Yellow-ish
        }
        
        sky = sky + star_color * star_brightness;
        
        // Milky way
        let mw = milky_way(r, ns.milky_way_intensity);
        sky = sky + vec3<f32>(0.6, 0.7, 0.9) * mw;
        
        // Moon
        let moon_dir = normalize(ns.moon_position);
        let moon_cos = dot(r, moon_dir);
        let moon_disk = smoothstep(1.0 - ns.moon_size * 0.3, 1.0 - ns.moon_size * 0.1, moon_cos);
        let moon_glow = pow(max(moon_cos, 0.0), 32.0) * 0.3;
        
        sky = sky + ns.moon_color.xyz * (moon_disk + moon_glow);
    }
    
    return sky;
}

@group(0) @binding(0)
var<uniform> nightsky: NightSky;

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

    let render = render_nightsky(ray, nightsky);

    textureStore(
        image,
        vec2<i32>(invocation_id.xy),
        i32(invocation_id.z),
        vec4<f32>(render, 1.0)
    );
}
