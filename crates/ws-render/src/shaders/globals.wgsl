// ---- globals.wgsl : group 0 = per-view uniforms, plus maths every shader shares ----
// Render space = world position minus the camera position (the camera sits at the origin).
// Depth is reverse-Z with an infinite far plane in the main view, ordinary 0..1 in shadow views.
struct Globals {
    view_proj: mat4x4<f32>,        // active view: main camera, or the cascade in a Shadow stage
    main_view_proj: mat4x4<f32>,   // always the main camera
    inv_view_proj: mat4x4<f32>,    // main camera clip -> render space
    shadow_vp: array<mat4x4<f32>, 2>, // render space -> cascade clip
    cam_block: vec4<i32>,          // xyz floor(camera world position), w frame number
    cam_frac: vec4<f32>,           // xyz camera - cam_block, w time in seconds
    cam_wrap: vec4<f32>,           // xyz camera world position mod 256, w time of day 0..1
    cam_right: vec4<f32>,          // xyz, w tan(fov_y / 2)
    cam_up: vec4<f32>,             // xyz, w aspect
    cam_fwd: vec4<f32>,            // xyz, w near plane
    key_dir: vec4<f32>,            // xyz direction TO the key light (sun by day, moon by night), w direct light visibility 0..1
    key_color: vec4<f32>,          // rgb radiance of the key light
    sun_dir: vec4<f32>,            // xyz to the sun, w sin(elevation)
    moon_dir: vec4<f32>,           // xyz to the moon, w phase 0..1
    sky_zenith: vec4<f32>,         // rgb, w star visibility
    sky_horizon: vec4<f32>,        // rgb, w cloud cover 0..1
    sky_glow: vec4<f32>,           // rgb glow around the sun, w moon size
    ambient_sky: vec4<f32>,        // rgb light from above, w daylight 0..1
    ambient_ground: vec4<f32>,     // rgb bounce from below, w night floor
    block_light: vec4<f32>,        // rgb colour of block light (torches), w strength
    fog_color: vec4<f32>,          // rgb tint over the sky colour (1 = none), w density per metre
    fog_params: vec4<f32>,         // x height falloff per metre, y camera height above the fog floor, z far fade start, w far fade end
    weather: vec4<f32>,            // x wetness, y snow, z precipitation strength, w lightning flash
    wind: vec4<f32>,               // xy wind (m/s), zw camera xz plus cloud scroll, wrapped at the cloud period (add to render-space xz)
    grass_tint: vec4<f32>,         // rgb multiplier for living greens (1 = the home valley's green), w strength
    water_tint: vec4<f32>,         // rgb water colour, w strength
    screen: vec4<f32>,             // xy render size in px, zw 1 / size
    shadow: vec4<f32>,             // x cascade 0 radius, y cascade 1 radius, z 1 / shadow texels, w shadows on (0/1)
    post: vec4<f32>,               // x exposure, y bloom, z underwater 0/1, w in-cave 0..1
    quality: vec4<f32>,            // x quality step, y cloud detail, z detail distance, w particle scale
    ripple: vec4<f32>,             // xyz centre in render space, w radius (<= 0: none)
    ripple_color: vec4<f32>,       // rgb, w strength
    target_block: vec4<f32>,       // xyz min corner of the targeted block in render space, w dig progress (< 0: none)
    extra: vec4<f32>,              // x brightness gamma, y sea level - camera y, z 1 when the final target encodes sRGB itself, w cloud height - camera y
    misc: vec4<f32>,               // x precipitation kind (0 rain, 1 snow, 2 ash), y weather particle count, z anti-aliasing on, w sharpen amount
    post2: vec4<f32>,              // x colour vision mode (0 off, 1 protan, 2 deutan, 3 tritan), y contact darkness 0..1, z lit air 0..1, w how open the crowns of trees are to the sun
    held_light: vec4<f32>,         // xyz the light the player carries, in render space, w its reach in metres (0 = none)
    rain: vec4<f32>,               // rain cover map: xy centre xz in render space, z half size in metres (0 = no map), w top y in render space
    bolt: vec4<f32>,               // lightning bolt: xy unit direction on the ground towards it, z seed, w strength
    sun_screen: vec4<f32>,         // xy sun position in screen uv, z light shaft strength, w unused
    sky_fx: vec4<f32>,             // x moons in the sky (fractional while one fades), y star density (1 = usual), z turn of the star field (radians), w unused
    moons: array<vec4<f32>, 4>,    // moons two to five: xyz direction, w size relative to the first
    grade_lo: vec4<f32>,           // rgb what darks are multiplied by, w contrast
    grade_hi: vec4<f32>,           // rgb what lights are multiplied by, w saturation
    air: vec4<f32>,                // x low mist 0..1, y top of the mist in render space, z metres over which it thins, w how much light the air catches
    mote: vec4<f32>,               // x kind (looks.rs Motes), y how many, z aurora, w how far clouds are drawn into streaks
    mote_color: vec4<f32>,         // rgb, w 1 when this frame has the scene copy (mirrors in water and puddles)
    land: vec4<f32>,               // xy camera xz mod 1024, z 1 when greens follow the land's own biomes, w height of the grass near the camera
    bloom: vec4<f32>,              // rgb of the small flowers, w how many squares carry one
};
@group(0) @binding(0) var<uniform> G: Globals;

const PI: f32 = 3.14159265;

fn saturate3(v: vec3<f32>) -> vec3<f32> { return clamp(v, vec3<f32>(0.0), vec3<f32>(1.0)); }
fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)); }
fn hash11(p: f32) -> f32 { var x = fract(p * 0.1031); x *= x + 33.33; x *= x + x; return fract(x); }
fn hash21(p: vec2<f32>) -> f32 { var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031); p3 += dot(p3, p3.yzx + 33.33); return fract((p3.x + p3.y) * p3.z); }
fn hash22(p: vec2<f32>) -> vec2<f32> { var p3 = fract(vec3<f32>(p.x, p.y, p.x) * vec3<f32>(0.1031, 0.1030, 0.0973)); p3 += dot(p3, p3.yzx + 33.33); return fract((p3.xx + p3.yz) * p3.zy); }
fn hash31(p: vec3<f32>) -> f32 { var p3 = fract(p * 0.1031); p3 += dot(p3, p3.zyx + 31.32); return fract((p3.x + p3.y) * p3.z); }
// Integer hash of a voxel cell: stable per block, used for the per-voxel colour jitter.
fn cell_hash(c: vec3<i32>) -> u32 {
    var h = u32(c.x) * 0x8da6b343u ^ u32(c.y) * 0xd8163841u ^ u32(c.z) * 0xcb1ab31fu;
    h ^= h >> 15u; h *= 0x2c1b3c6du; h ^= h >> 12u; h *= 0x297a2d39u; h ^= h >> 15u;
    return h;
}
fn u01(h: u32) -> f32 { return f32(h & 0xffffu) / 65535.0; }
// The scene buffer keeps 6 bits of red and green and 5 of blue per doubling: without a little noise of that size, skies and mist
// show steps. Multiply colours by this as they are written.
fn undither(c: vec3<f32>, px: vec2<f32>) -> vec3<f32> {
    let a = fract(52.9829189 * fract(dot(floor(px), vec2<f32>(0.06711056, 0.00583715)))) - 0.5;
    let b = fract(52.9829189 * fract(dot(floor(px) + vec2<f32>(47.0, 17.0), vec2<f32>(0.06711056, 0.00583715)))) - 0.5;
    return c * (1.0 + vec3<f32>(a, b, a) * vec3<f32>(0.016, 0.016, 0.032));
}
// Screen-space ordered noise in 0..1 for dithered fades (stable per pixel).
fn dither(px: vec2<f32>) -> f32 { return fract(52.9829189 * fract(dot(floor(px), vec2<f32>(0.06711056, 0.00583715)))); }
fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> { return pow(c, vec3<f32>(2.2)); }

// Sky colour without sun, moon, stars or clouds. Fog uses it too, so far terrain dissolves into the sky.
fn sky_base(d: vec3<f32>) -> vec3<f32> {
    let up = clamp(d.y, -1.0, 1.0);
    let t = pow(1.0 - max(up, 0.0), 3.2);
    var c = mix(G.sky_zenith.rgb, G.sky_horizon.rgb, t);
    // Below the horizon the haze deepens a little so the world edge never reads as a line.
    c = mix(c, G.sky_horizon.rgb * 0.82, smoothstep(0.0, -0.35, up));
    let s = max(dot(d, G.sun_dir.xyz), 0.0);
    let low = 1.0 - smoothstep(0.0, 0.7, abs(up));
    c += G.sky_glow.rgb * (pow(s, 6.0) * 0.35 * (0.35 + low) + pow(s, 48.0) * 0.55);
    return c;
}

// 0 = clear, 1 = fully fogged. `rel` is the fragment in render space.
fn fog_amount(rel: vec3<f32>) -> f32 {
    let d = length(rel);
    let y = rel.y * 0.5 + G.fog_params.y;
    let thin = exp(-max(y, 0.0) * G.fog_params.x);
    let x = d * G.fog_color.w * mix(0.35, 1.0, thin);
    let f = 1.0 - exp(-x * x);
    let far = smoothstep(G.fog_params.z, G.fog_params.w, length(rel.xz));
    return clamp(max(f, far), 0.0, 1.0);
}
fn fog_tint(rel: vec3<f32>) -> vec3<f32> {
    let d = normalize(vec3<f32>(rel.x, rel.y * 0.35 + 0.02 * length(rel.xz), rel.z));
    return sky_base(d) * G.fog_color.rgb;
}
fn apply_fog(color: vec3<f32>, rel: vec3<f32>) -> vec3<f32> { return mix(color, fog_tint(rel), fog_amount(rel)); }

// Fullscreen triangle: uv 0..1 with y down, matching texture coordinates.
struct FsTri { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
fn fullscreen(vi: u32) -> FsTri {
    var o: FsTri;
    let p = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2<f32>(p.x, 1.0 - p.y);
    return o;
}
// View ray in render space for a screen uv (y down).
fn view_ray(uv: vec2<f32>) -> vec3<f32> {
    let x = (uv.x * 2.0 - 1.0) * G.cam_right.w * G.cam_up.w;
    let y = (1.0 - uv.y * 2.0) * G.cam_right.w;
    return normalize(G.cam_fwd.xyz + G.cam_right.xyz * x + G.cam_up.xyz * y);
}
// Distance along the view axis for a reverse-Z depth sample.
fn linear_depth(d: f32) -> f32 { return G.cam_fwd.w / max(d, 1e-7); }
