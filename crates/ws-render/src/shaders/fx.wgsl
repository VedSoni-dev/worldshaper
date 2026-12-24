// ---- fx.wgsl : targeted-block highlight with dig cracks, and stateless weather particles ----
struct TOut { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) rel: vec3<f32>, @location(2) @interpolate(flat) face: u32 };

@vertex fn vs_target(@builtin(vertex_index) vi: u32) -> TOut {
    var o: TOut;
    let face = vi / 6u;
    // same winding rule as terrain quads: faces 0, 2 and 5 are wound the other way round
    let rev = face == 0u || face == 2u || face == 5u;
    let c = (select(3492u, 1944u, rev) >> (2u * (vi % 6u))) & 3u;
    let cu = f32(c & 1u); let cv = f32(c >> 1u);
    let axis = face >> 1u;
    let pos_side = (face & 1u) == 0u;
    var nn = vec3<f32>(1.0, 0.0, 0.0); var uu = vec3<f32>(0.0, 0.0, 1.0); var vv = vec3<f32>(0.0, 1.0, 0.0);
    if (axis == 1u) { nn = vec3<f32>(0.0, 1.0, 0.0); uu = vec3<f32>(1.0, 0.0, 0.0); vv = vec3<f32>(0.0, 0.0, 1.0); }
    if (axis == 2u) { nn = vec3<f32>(0.0, 0.0, 1.0); uu = vec3<f32>(1.0, 0.0, 0.0); vv = vec3<f32>(0.0, 1.0, 0.0); }
    var local = uu * cu + vv * cv + nn * select(0.0, 1.0, pos_side);
    local = (local - 0.5) * 1.006 + 0.5;
    let rel = G.target_block.xyz + local;
    o.rel = rel;
    o.uv = vec2<f32>(cu, cv);
    o.face = face;
    o.clip = G.main_view_proj * vec4<f32>(rel, 1.0);
    return o;
}
@fragment fn fs_target(v: TOut) -> @location(0) vec4<f32> {
    let dig = clamp(G.target_block.w, 0.0, 1.0);
    let e = min(min(v.uv.x, 1.0 - v.uv.x), min(v.uv.y, 1.0 - v.uv.y));
    let n1 = textureSample(noise_tex, repeat_samp, v.uv * 0.31 + vec2<f32>(f32(v.face) * 0.37, 0.11)).a;
    // a chalk line: uneven width, slightly broken
    // up close it stays a line and does not grow into a white bar across the view
    let wdt = (0.022 + 0.018 * n1) * clamp(length(v.rel) * 0.4, 0.1, 1.0);
    let line = (1.0 - smoothstep(wdt * 0.5, wdt, e)) * smoothstep(0.12, 0.3, n1 + 0.25);
    // cracks grow from fine to wide as digging goes on
    let cr = textureSample(patterns, repeat_samp, v.uv * 0.42 + vec2<f32>(f32(v.face) * 0.21, 0.4), 6).r;
    let crack = smoothstep(0.93 - dig * 0.62, 0.99 - dig * 0.5, cr) * step(0.02, dig);
    let dark = max(crack * 0.82, 0.0);
    let light = line * 0.5;
    let glow = (G.ambient_sky.rgb + G.key_color.rgb * 0.3 + vec3<f32>(0.25)) * 1.2;
    // premultiplied: darken with the cracks, add the chalk
    let a = clamp(dark + light * 0.25, 0.0, 1.0);
    return vec4<f32>(glow * light * (1.0 - dark) + vec3<f32>(0.02, 0.018, 0.03) * dark, a) * (1.0 - fog_amount(v.rel));
}

// Weather: every particle's position is a pure function of its index and the time, wrapped in a box around the camera.
// The rain map is a top-down depth picture of what is overhead near the camera: a drop under a roof, a crown or a cave
// ceiling is not drawn.
@group(2) @binding(0) var rain_map: texture_depth_2d;
const RAIN_RANGE: f32 = 600.0;
struct WOut { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) @interpolate(flat) shade: vec4<f32>, @location(2) rel: vec3<f32> };
const BOX: vec3<f32> = vec3<f32>(36.0, 28.0, 36.0);

@vertex fn vs_weather(@builtin(vertex_index) vi: u32) -> WOut {
    var o: WOut;
    let id = vi / 6u;
    let c = (3492u >> (2u * (vi % 6u))) & 3u;
    let cu = f32(c & 1u) - 0.5; let cv = f32(c >> 1u);
    let kind = u32(G.misc.x);
    let t = G.cam_frac.w;
    let fi = f32(id);
    let seed = vec3<f32>(hash11(fi * 0.731 + 0.17), hash11(fi * 1.377 + 3.1), hash11(fi * 0.913 + 7.7));
    var speed = 15.0 + 5.0 * seed.x; var len = 0.55; var width = 0.014;
    if (kind == 1u) { speed = 1.3 + 0.7 * seed.x; len = 0.05; width = 0.05; }
    if (kind == 2u) { speed = 0.7 + 0.5 * seed.x; len = 0.035; width = 0.035; }
    var vel = vec3<f32>(G.wind.x * 0.6, -speed, G.wind.y * 0.6);
    if (kind != 0u) { vel += vec3<f32>(sin(t * 0.9 + fi), 0.0, cos(t * 0.7 + fi * 1.3)) * 0.5 + vec3<f32>(G.wind.x, 0.0, G.wind.y) * 0.8; }
    // world-anchored: subtract the camera so drops do not travel with the player
    let world = seed * BOX + vel * t - vec3<f32>(G.cam_wrap.x, f32(G.cam_block.y & 255) + G.cam_frac.y, G.cam_wrap.z);
    let p = (fract(world / BOX) - 0.5) * BOX;
    let dir = normalize(vel);
    let side = normalize(cross(dir, p + dir * 0.01));
    let rel = p + side * (cu * width) + dir * (-cv * len);
    o.rel = rel;
    o.uv = vec2<f32>(cu + 0.5, cv);
    let edge = 1.0 - smoothstep(0.34, 0.5, max(abs(p.x) / BOX.x, max(abs(p.y) / BOX.y, abs(p.z) / BOX.z)));
    let near = smoothstep(0.4, 1.6, length(p));
    o.shade = vec4<f32>(f32(kind), edge * near, seed.z, 0.0);
    o.clip = G.main_view_proj * vec4<f32>(rel, 1.0);
    var dead = f32(id) >= G.misc.y;
    if (G.rain.z > 0.0) {
        let uv = vec2<f32>(0.5) - (p.xz - G.rain.xy) / (2.0 * G.rain.z);
        if (uv.x > 0.0 && uv.x < 1.0 && uv.y > 0.0 && uv.y < 1.0) {
            let dim = vec2<f32>(textureDimensions(rain_map));
            let roof = G.rain.w - textureLoad(rain_map, vec2<i32>(uv * dim), 0) * RAIN_RANGE;
            if (p.y < roof + 0.1) { dead = true; }
        }
    }
    if (dead) { o.clip = vec4<f32>(0.0, 0.0, -1.0, 1.0); }
    return o;
}
@fragment fn fs_weather(v: WOut) -> @location(0) vec4<f32> {
    let kind = u32(v.shade.x);
    let light = G.ambient_sky.rgb * 1.6 + G.key_color.rgb * 0.35 * G.key_dir.w + vec3<f32>(0.5, 0.65, 1.0) * G.ambient_ground.w * 2.0;
    var a = v.shade.y;
    var c = light;
    if (kind == 0u) {
        a *= (1.0 - abs(v.uv.x - 0.5) * 2.0) * smoothstep(0.0, 0.25, v.uv.y) * smoothstep(1.0, 0.6, v.uv.y) * (0.16 + 0.16 * v.shade.z);
        c = light * vec3<f32>(0.75, 0.85, 1.0);
    } else {
        let r = length(v.uv - vec2<f32>(0.5));
        a *= smoothstep(0.5, 0.22, r) * select(0.55, 0.85, kind == 1u);
        if (kind == 2u) { c = mix(vec3<f32>(0.10, 0.09, 0.09), vec3<f32>(1.6, 0.6, 0.15), step(0.82, v.shade.z)) * mix(light, vec3<f32>(1.0), step(0.82, v.shade.z)); }
    }
    a *= (1.0 - G.post.w) * (1.0 - fog_amount(v.rel) * 0.7);
    return vec4<f32>(c * a, a);
}

// Mist at the foot of waterfalls. The falls are found in the water meshes on upload; each one here is a foot position,
// the width of the fall and its height. Soft puffs rise and drift from the foot, a few hang in the lower fall as spray.
struct Mist { count: vec4<f32>, e: array<vec4<f32>, 48> };
@group(2) @binding(1) var<uniform> MIST: Mist;
@group(3) @binding(0) var mist_depth: texture_depth_2d;
const MIST_PARTS: u32 = 40u;
struct MOut { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) rel: vec3<f32>, @location(2) @interpolate(flat) fade: f32 };

@vertex fn vs_mist(@builtin(vertex_index) vi: u32) -> MOut {
    var o: MOut;
    let id = vi / 6u;
    let c = (3492u >> (2u * (vi % 6u))) & 3u;
    let corner = vec2<f32>(f32(c & 1u), f32(c >> 1u)) - 0.5;
    let e = id / MIST_PARTS;
    let a = MIST.e[e * 2u];
    let b = MIST.e[e * 2u + 1u];
    let fi = f32(id) * 0.6180339 + b.y;
    let r = vec3<f32>(hash11(fi + 0.13), hash11(fi * 1.31 + 4.7), hash11(fi * 0.77 + 9.1));
    let t = G.cam_frac.w;
    let life = fract(t * (0.16 + 0.12 * r.x) + r.y);
    let tall = clamp(b.x / 20.0, 0.25, 1.5);
    let spray = step(0.72, r.z);                       // about a quarter of them ride the falling water
    let ang = r.y * 6.2831853;
    let out_dir = vec2<f32>(cos(ang), sin(ang));
    var p = a.xyz + vec3<f32>(out_dir.x * (1.6 + a.w * 1.5) * r.x, 0.15, out_dir.y * (1.6 + a.w * 1.5) * r.x);
    // rise and spread from the foot, pushed a little by the wind
    p += vec3<f32>(out_dir.x * 1.6 + G.wind.x * 0.5, 1.2 + 2.6 * tall, out_dir.y * 1.6 + G.wind.y * 0.5) * (life * (1.0 - 0.45 * life));
    // spray starts some way up the fall and comes down with it
    p = mix(p, a.xyz + vec3<f32>(out_dir.x * a.w * 0.35, min(b.x, 14.0) * r.x * (1.0 - life), out_dir.y * a.w * 0.35), spray);
    let size = mix((1.1 + 3.0 * life) * (0.7 + 0.5 * tall), 0.5 + 0.7 * life, spray);
    let rel = p + (G.cam_right.xyz * corner.x + G.cam_up.xyz * corner.y) * size;
    o.rel = rel;
    o.uv = corner * 2.0;
    o.fade = sin(life * 3.14159265) * mix(0.13, 0.26, spray) * (1.0 - smoothstep(70.0, 110.0, length(p))) * smoothstep(0.6, 2.0, length(p));
    o.clip = G.main_view_proj * vec4<f32>(rel, 1.0);
    if (f32(e) >= MIST.count.x) { o.clip = vec4<f32>(0.0, 0.0, -1.0, 1.0); }
    return o;
}
@fragment fn fs_mist(v: MOut) -> @location(0) vec4<f32> {
    let r2 = dot(v.uv, v.uv);
    if (r2 >= 1.0) { discard; }
    // soft where the puff meets the ground or the rock behind it
    let scene = linear_depth(textureLoad(mist_depth, vec2<i32>(v.clip.xy), 0));
    let here = dot(v.rel, G.cam_fwd.xyz);
    let soft = clamp((scene - here) / 1.2, 0.0, 1.0);
    let torn = textureSample(noise_tex, repeat_samp, v.uv * 0.16 + v.rel.xz * 0.05 + vec2<f32>(v.fade * 3.0, G.cam_frac.w * 0.01)).b;
    let a = (1.0 - r2) * (1.0 - r2) * v.fade * soft * smoothstep(0.15, 0.65, torn);
    let light = G.ambient_sky.rgb * 1.5 + G.key_color.rgb * 0.42 * G.key_dir.w * cloud_shadow(v.rel) + vec3<f32>(0.5, 0.65, 1.0) * G.ambient_ground.w * 2.0 + dynamic_light(v.rel, vec3<f32>(0.0, 1.0, 0.0)) * 0.6;
    return vec4<f32>(apply_fog(light, v.rel) * a, a);
}

// What drifts in the air of a biome: pollen, fireflies, petals, leaves, embers, frost glitter, spores, dust. Like the weather, each
// one is a pure function of its number and the time, wrapped in a box round the camera.
struct NOut { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) @interpolate(flat) look: vec4<f32>, @location(2) rel: vec3<f32> };
@vertex fn vs_mote(@builtin(vertex_index) vi: u32) -> NOut {
    var o: NOut;
    let id = vi / 6u;
    let c = (3492u >> (2u * (vi % 6u))) & 3u;
    let q = vec2<f32>(f32(c & 1u), f32(c >> 1u)) - 0.5;
    let kind = u32(G.mote.x);
    let t = G.cam_frac.w;
    let fi = f32(id);
    let r = vec3<f32>(hash11(fi * 0.731 + 0.17), hash11(fi * 1.377 + 3.1), hash11(fi * 0.913 + 7.7));
    var box = vec3<f32>(26.0, 14.0, 26.0);
    var size = 0.018 + 0.016 * r.x;
    var vel = vec3<f32>(G.wind.x * 0.5, 0.05, G.wind.y * 0.5);
    var roam = 0.5; var beat = 0.7 + r.y;
    if (kind == 2u) { size = 0.030; vel = vec3<f32>(0.0); roam = 1.5; beat = 0.5 + 0.5 * r.y; box = vec3<f32>(34.0, 7.0, 34.0); }
    if (kind == 3u || kind == 4u) { size = select(0.045, 0.075, kind == 4u) * (0.8 + 0.5 * r.x); vel = vec3<f32>(G.wind.x * 0.9 + 0.2, -0.55 - 0.35 * r.y, G.wind.y * 0.9); roam = 0.6; }
    if (kind == 5u) { size = 0.020 + 0.02 * r.x; vel = vec3<f32>(G.wind.x * 0.7, 0.55 + 0.6 * r.y, G.wind.y * 0.7); roam = 0.5; }
    if (kind == 6u) { size = 0.020; vel = vec3<f32>(G.wind.x * 0.5, -0.25, G.wind.y * 0.5); }
    if (kind == 7u) { size = 0.026 + 0.022 * r.x; vel = vec3<f32>(G.wind.x * 0.12, 0.10 + 0.1 * r.y, G.wind.y * 0.12); roam = 0.8; }
    let seed = vec3<f32>(r.x, r.y, r.z) * box;
    let way = vec3<f32>(sin(t * beat + fi), sin(t * beat * 0.7 + fi * 2.1) * 0.5, cos(t * beat * 0.9 + fi * 1.3)) * roam;
    let world = seed + vel * t + way - vec3<f32>(G.cam_wrap.x, f32(G.cam_block.y & 255) + G.cam_frac.y, G.cam_wrap.z);
    let p = (fract(world / box) - 0.5) * box;
    let len = length(p);
    var spin = 0.0; var thin = 1.0;
    if (kind == 3u || kind == 4u) { spin = t * (1.0 + r.y * 2.0) + fi; thin = 0.35 + 0.65 * abs(sin(t * (1.4 + r.z) + fi)); }
    let rq = vec2<f32>(q.x * cos(spin) - q.y * sin(spin), (q.x * sin(spin) + q.y * cos(spin)) * thin);
    // never thinner than a pixel or so: far ones fade instead of flickering
    let px = len * G.cam_right.w * 2.0 / G.screen.y;
    let wide = max(size, px * 1.4);
    let glow = select(1.0, 3.2, kind == 2u || kind == 5u || kind == 7u);
    let rel = p + (G.cam_right.xyz * rq.x + G.cam_up.xyz * rq.y) * wide * glow * 2.0;
    o.rel = rel;
    o.uv = q * 2.0;
    var a = smoothstep(0.5, 1.8, len) * (1.0 - smoothstep(0.36, 0.5, max(abs(p.x) / box.x, max(abs(p.y) / box.y, abs(p.z) / box.z)))) * min(size * size / (wide * wide), 1.0);
    if (kind == 2u) { a *= pow(max(sin(t * (0.7 + r.z) + fi * 3.0), 0.0), 3.0) * (0.15 + 0.85 * smoothstep(0.75, 0.2, G.ambient_sky.w)); }
    if (kind == 6u) { a *= pow(max(sin(t * (2.0 + 3.0 * r.z) + fi * 5.0), 0.0), 12.0) * 1.6; }
    o.look = vec4<f32>(f32(kind), a, r.z, glow);
    o.clip = G.main_view_proj * vec4<f32>(rel, 1.0);
    if (f32(id) >= G.mote.y) { o.clip = vec4<f32>(0.0, 0.0, -1.0, 1.0); }
    return o;
}
@fragment fn fs_mote(v: NOut) -> @location(0) vec4<f32> {
    let kind = u32(v.look.x);
    let r = length(v.uv);
    if (r > 1.0) { discard; }
    let clear = 1.0 - fog_amount(v.rel);
    if (kind == 2u || kind == 5u || kind == 7u) {
        // things with a light of their own: a hot point in a soft halo
        let g = (smoothstep(0.34, 0.12, r) * 2.6 + exp(-r * r * 5.0) * 0.30) * smoothstep(1.0, 0.7, r);
        let day = mix(1.0, 0.35, G.ambient_sky.w * (1.0 - G.post.w));
        return vec4<f32>(G.mote_color.rgb * g * v.look.y * day * clear * 1.3, 0.0);
    }
    let toward = pow(max(dot(normalize(v.rel), G.key_dir.xyz), 0.0), 4.0);
    let sun = G.key_color.rgb * G.key_dir.w * shadow_at(v.rel, vec3<f32>(0.0, 1.0, 0.0));
    if (kind == 3u || kind == 4u) {
        // a petal or a leaf: pointed at one end, light comes through it
        if (r > 0.95 - 0.35 * v.uv.x) { discard; }
        let c = G.mote_color.rgb * (0.75 + 0.35 * v.look.z) * (G.ambient_sky.rgb * 1.1 + sun * (0.55 + 0.5 * toward)) * (1.0 - G.post.w);
        let a = min(v.look.y, 1.0) * clear;
        return vec4<f32>(c * a, a);
    }
    let soft = smoothstep(1.0, 0.2, r) * v.look.y * clear * (1.0 - G.post.w);
    return vec4<f32>(G.mote_color.rgb * (G.ambient_sky.rgb * 0.5 + sun * (0.35 + 2.2 * toward)) * soft * 0.8, soft * 0.15);
}
