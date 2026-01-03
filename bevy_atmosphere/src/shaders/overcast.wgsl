// Overcast/Cloudy atmospheric shader

struct Overcast {
    cloud_color: vec4<f32>,
    sky_color: vec4<f32>,
    horizon_color: vec4<f32>,
    ground_color: vec4<f32>,
    cloud_density: f32,
    cloud_scale: f32,
    cloud_brightness: f32,
    _pad0: f32,
    sun_position: vec3<f32>,
    sun_break: f32,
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

fn fbm(p: vec2<f32>, octaves: i32) -> f32 {
    var value = 0.0;
    var amplitude = 0.5;
    var frequency = 1.0;
    var pos = p;
    
    for (var i = 0; i < octaves; i++) {
        value += amplitude * noise2d(pos * frequency);
        amplitude *= 0.5;
        frequency *= 2.0;
    }
    
    return value;
}

fn clouds(ray: vec3<f32>, scale: f32, density: f32) -> f32 {
    // Project ray onto a dome for cloud sampling
    let theta = atan2(ray.z, ray.x);
    let phi = asin(max(ray.y, 0.0));
    
    // Stretch near horizon for depth illusion
    let horizon_stretch = 1.0 + pow(1.0 - ray.y, 3.0) * 2.0;
    let uv = vec2<f32>(theta * horizon_stretch, phi) * scale;
    
    // Multiple octaves of noise for cloud detail
    var cloud = fbm(uv, 5);
    
    // Apply density threshold
    cloud = smoothstep(1.0 - density, 1.0, cloud);
    
    return cloud;
}

fn render_overcast(ray: vec3<f32>, o: Overcast) -> vec3<f32> {
    let r = normalize(ray);
    let y = r.y;
    
    var sky: vec3<f32>;
    
    if y >= 0.0 {
        // Above horizon
        let horizon_blend = pow(1.0 - y, 3.0);
        sky = mix(o.sky_color.xyz, o.horizon_color.xyz, horizon_blend);
        
        // Cloud layer
        let cloud_amount = clouds(r, o.cloud_scale, o.cloud_density);
        
        // Cloud brightness variation based on height
        let cloud_bright = o.cloud_color.xyz * (0.8 + 0.2 * y) * o.cloud_brightness;
        
        // Blend clouds with sky
        sky = mix(sky, cloud_bright, cloud_amount);
        
        // Sun breaking through
        let sun_dir = normalize(o.sun_position);
        let sun_cos = dot(r, sun_dir);
        let sun_break_amount = pow(max(sun_cos, 0.0), 8.0) * o.sun_break;
        
        // Sun breaks through more where clouds are thinner
        let break_color = vec3<f32>(0.95, 0.93, 0.88);
        sky = mix(sky, break_color, sun_break_amount * (1.0 - cloud_amount * 0.5));
        
    } else {
        // Below horizon - grey haze
        let blend = pow(-y, 0.5);
        sky = mix(o.horizon_color.xyz, o.ground_color.xyz, blend);
    }
    
    return sky;
}

@group(0) @binding(0)
var<uniform> overcast: Overcast;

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

    let render = render_overcast(ray, overcast);

    textureStore(
        image,
        vec2<i32>(invocation_id.xy),
        i32(invocation_id.z),
        vec4<f32>(render, 1.0)
    );
}
