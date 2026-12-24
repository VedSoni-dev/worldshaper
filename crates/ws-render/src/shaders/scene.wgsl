// ---- scene.wgsl : group 1 = shadows, patterns, noise, material table; the gouache lighting model ----
struct Material {
    color_a: vec4<f32>,   // rgb linear, w pattern layer
    color_b: vec4<f32>,   // rgb linear, w pattern contrast 0..1
    color_top: vec4<f32>, // rgb linear, w 1 when the top face has its own colour
    emissive: vec4<f32>,  // rgb linear * strength, w pulse amount
    params: vec4<f32>,    // x surface class, y roughness 0..1, z sway 0..1, w alpha 0..1
    params2: vec4<f32>,   // x pattern tiles per metre, y living green (takes grass tint) 0..1, z cut-out mask kind, w snow/wet response 0..1
    params3: vec4<f32>,   // x relief depth in metres, y lamp kind, z foliage pattern layer, w how much rain it drinks
};
@group(1) @binding(0) var shadow_map: texture_depth_2d_array;
@group(1) @binding(1) var shadow_samp: sampler_comparison;
@group(1) @binding(2) var patterns: texture_2d_array<f32>;
@group(1) @binding(3) var repeat_samp: sampler;
@group(1) @binding(4) var noise_tex: texture_2d<f32>;
@group(1) @binding(5) var<storage, read> materials: array<Material>;
struct DynLight { pos: vec4<f32>, color: vec4<f32> };   // xyz render space, w reach; rgb radiance at the source
struct LightGrid {
    origin: vec4<f32>,                 // xy = render-space xz of the grid corner, z = cell size in metres, w = light count
    lights: array<DynLight, 32>,
    cells: array<u32, 1024>,           // 32 x 32 cells around the camera, one bit per light that reaches the cell
};
@group(1) @binding(6) var<storage, read> LG: LightGrid;
@group(1) @binding(7) var paint_tex: texture_2d<f32>;       // brush strokes, 4 m a side: blades, broad strokes, daubs, bristle
@group(1) @binding(8) var lamp_tint: texture_3d<f32>;       // 4 m cells round the camera: hue of the lamps near, glow in the air
@group(1) @binding(9) var lamp_way: texture_3d<f32>;        // the way to the middle of those lamps, metres

const SURF_MATTE: u32 = 0u; const SURF_METAL: u32 = 1u; const SURF_CRYSTAL: u32 = 2u; const SURF_FUR: u32 = 3u; const SURF_LIQUID: u32 = 4u;
const SURF_GLOW: u32 = 5u; const SURF_GOO: u32 = 6u; const SURF_LEAFY: u32 = 7u; const SURF_EMBER: u32 = 8u; const SURF_ICE: u32 = 9u;
const LAYER_BRUSH: f32 = 24.0; // shared brush-stroke layer after the 24 material patterns

@group(1) @binding(10) var land_tints: texture_2d<f32>;     // green of every 16 m square, wrapped at 1024 m; a = known

// The tint of living greens at the place being drawn. Set with `green_at` where the place is known.
var<private> GREEN: vec3<f32> = vec3<f32>(-1.0, 0.0, 0.0);
fn green_at(rel: vec3<f32>) -> vec3<f32> {
    if (G.land.z < 0.5) { return G.grass_tint.rgb; }
    let t = textureSampleLevel(land_tints, repeat_samp, (rel.xz + G.land.xy) / 1024.0, 0.0);
    let far = smoothstep(440.0, 500.0, max(abs(rel.x), abs(rel.z)));
    return mix(G.grass_tint.rgb, t.rgb * 3.0 / max(t.a, 1e-3), t.a * (1.0 - far));
}
// Cool shadow tint: occluded corners go blue-grey, never black.
const AO_TINT: vec3<f32> = vec3<f32>(0.44, 0.52, 0.67);
fn ao_level(v: f32) -> f32 { return mix(0.5, 1.0, v * v * (3.0 - 2.0 * v)); }

// Two fbm fields, world anchored. xz in world metres (wrapped coordinates are fine: the texture tiles every 256 texels).
fn noise2(xz: vec2<f32>, metres_per_tile: f32) -> vec4<f32> { return textureSampleLevel(noise_tex, repeat_samp, xz / metres_per_tile, 0.0); }

// Cloud cover 0..1 above a point given as render-space xz. `G.wind.zw` carries the camera position and the wind scroll,
// wrapped at the cloud field's own period, so the sky never jumps. Shared by the cloud layer, its shadow and reflections.
fn cloud_cover_at(rel_xz: vec2<f32>) -> f32 {
    let p = rel_xz + G.wind.zw;
    var n = textureSampleLevel(noise_tex, repeat_samp, p / 1536.0, 0.0).r * 0.72 + textureSampleLevel(noise_tex, repeat_samp, p / 384.0 + vec2<f32>(0.37, 0.11), 0.0).g * 0.28;
    if (G.mote.w > 0.01) {
        // drawn out by high wind: the same field squeezed one way (whole multiples keep it seamless)
        let q = vec2<f32>(p.x + p.y, (p.y - p.x) * 3.0) / 1536.0;
        n = mix(n, textureSampleLevel(noise_tex, repeat_samp, q, 0.0).r * 0.66 + textureSampleLevel(noise_tex, repeat_samp, q * 3.0 + vec2<f32>(0.2, 0.7), 0.0).g * 0.34, G.mote.w);
    }
    let cover = G.sky_horizon.w;
    return smoothstep(1.0 - cover - 0.06, 1.0 - cover + 0.10, n * 1.08);
}
fn cloud_shadow(rel: vec3<f32>) -> f32 {
    if (G.sky_horizon.w <= 0.01) { return 1.0; }
    let l = G.key_dir.xyz;
    let t = (G.extra.w - rel.y) / max(l.y, 0.12);
    return 1.0 - cloud_cover_at(rel.xz + l.xz * t) * 0.55 * G.key_dir.w;
}

fn shadow_tap(uv: vec2<f32>, layer: i32, z: f32) -> f32 { return textureSampleCompareLevel(shadow_map, shadow_samp, uv, layer, z); }
fn shadow_cascade(rel: vec3<f32>, layer: i32) -> f32 {
    let c = G.shadow_vp[layer] * vec4<f32>(rel, 1.0);
    let uv = vec2<f32>(c.x * 0.5 + 0.5, 0.5 - c.y * 0.5);
    let t = G.shadow.z * 0.75;
    let z = c.z;
    return 0.25 * (shadow_tap(uv + vec2<f32>(-t, -t), layer, z) + shadow_tap(uv + vec2<f32>(t, -t), layer, z) + shadow_tap(uv + vec2<f32>(-t, t), layer, z) + shadow_tap(uv + vec2<f32>(t, t), layer, z));
}
// 1 = lit by the key light, 0 = in shadow. `n` is the geometric normal.
fn shadow_at(rel: vec3<f32>, n: vec3<f32>) -> f32 {
    if (G.shadow.w < 0.01) { return 1.0; }
    let d = length(rel);
    if (d > G.shadow.y) { return 1.0; }
    let r0 = G.shadow.x;
    let slope = 1.0 - max(dot(n, G.key_dir.xyz), 0.0);
    var s: f32;
    if (d < r0) {
        s = shadow_cascade(rel + n * (0.04 + 0.06 * slope), 0);
        let k = smoothstep(r0 * 0.85, r0, d);
        if (k > 0.0 && G.shadow.y > r0 + 1.0) { s = mix(s, shadow_cascade(rel + n * (0.12 + 0.22 * slope), 1), k); }
    } else {
        s = shadow_cascade(rel + n * (0.12 + 0.22 * slope), 1);
    }
    return mix(1.0, mix(s, 1.0, smoothstep(G.shadow.y * 0.82, G.shadow.y, d)), G.shadow.w);
}

struct Surf {
    albedo: vec3<f32>,
    emissive: vec3<f32>,
    rough: f32,
    kind: u32,
    alpha: f32,
    bump: vec3<f32>,   // add to the normal: which way the relief leans here
    hollow: f32,       // 1 = open, less in joints and pits
};

fn face_uv(p: vec3<f32>, n: vec3<f32>) -> vec2<f32> {
    let a = abs(n);
    if (a.y >= a.x && a.y >= a.z) { return p.xz; }
    if (a.x >= a.z) { return vec2<f32>(p.z, -p.y); }
    return vec2<f32>(p.x, -p.y);
}

// A slope along face_uv's two directions as a vector in the face.
fn face_vec(n: vec3<f32>, d: vec2<f32>) -> vec3<f32> {
    let a = abs(n);
    if (a.y >= a.x && a.y >= a.z) { return vec3<f32>(d.x, 0.0, d.y); }
    if (a.x >= a.z) { return vec3<f32>(0.0, -d.y, d.x); }
    return vec3<f32>(d.x, -d.y, 0.0);
}

// The painted look of a block material at pattern position `p` (metres, continuous across blocks) on a face with normal `n`.
// `h` is the voxel hash (cell_hash). `top` selects the top-face colour. Used by terrain, and by anything that shows a block
// somewhere else (held items, falling blocks, icons) so it matches.
fn material_surface(id: u32, p: vec3<f32>, n: vec3<f32>, h: u32, top: bool) -> Surf {
    let m = materials[id];
    var s: Surf;
    let uv = face_uv(p, n);
    let sheet = textureSample(patterns, repeat_samp, uv * m.params2.x, i32(m.color_a.w));
    var pat = sheet.r;
    // bedding and grain show on cut sides; lying flat they would read as boards
    let lying = n.y > 0.5 && m.params2.w > 0.9 && (m.color_a.w == 1.0 || m.color_a.w == 2.0);
    if (lying) { pat = 0.42; }
    // Everything is laid in with a brush. Two looks at the same sheet of strokes, one turned and shifted, change places in
    // drifts so its repeat never shows. Every scale here divides 256 m, the period positions are wrapped at: no seam there.
    let wash = textureSampleLevel(noise_tex, repeat_samp, (uv + vec2<f32>(p.y * 0.375)) / 64.0, 0.0).rg;
    let gx = dpdx(uv) * 0.25; let gy = dpdy(uv) * 0.25;
    let turn = smoothstep(0.46, 0.54, wash.y);
    var dab = vec4<f32>(0.0);
    // (beyond the point where strokes blur into their mean there is nothing to fetch, and mostly one of the two looks is enough)
    if (max(dot(gx, gx), dot(gy, gy)) < 0.0025) {
        if (turn < 1.0) { dab += (textureSampleGrad(paint_tex, repeat_samp, uv * 0.25, gx, gy) - 0.5) * (1.0 - turn); }
        if (turn > 0.0) { dab += (textureSampleGrad(paint_tex, repeat_samp, vec2<f32>(uv.x * 0.21875 + uv.y * 0.125, uv.y * 0.21875 - uv.x * 0.125) + vec2<f32>(0.31, 0.77), gx, gy) - 0.5) * turn; }
    }
    let covered = top && m.color_top.w > 0.5;
    let grassy = m.params2.y > 0.5 && (covered || n.y > 0.5);
    let drink = m.params3.w;
    // which strokes: blades on grass, daubs and broad strokes on earth, sand and snow, dry bristle on what people made
    var tone = 0.0;
    if (grassy) { tone = dab.r * 0.62 + dab.g * 0.24; }
    else if (m.params2.w > 0.9) { tone = dab.g * 0.34 + dab.b * 0.20 * drink + dab.a * 0.10; }
    else { tone = dab.g * 0.16 + dab.a * 0.18; }
    var a = m.color_a.rgb;
    if (covered) { a = m.color_top.rgb; pat = mix(pat, 0.42, 0.6); }
    let k = clamp((pat - 0.5) * 1.3 + 0.5 + tone * 0.9, 0.0, 1.0) * m.color_b.w;
    var c = mix(a, m.color_b.rgb, k);
    let j = u01(h) - 0.5;
    let j2 = u01(h >> 16u) - 0.5;
    // drifts of a lighter and a darker mix with brushed borders, as if the field had been painted in patches
    let w = wash.x + dab.g * 0.16;
    let patches = smoothstep(0.38, 0.45, w) + smoothstep(0.55, 0.62, w) - 1.0;
    c *= max(1.0 - (pat - 0.42) * 0.62 * m.color_b.w + j * 0.05 + tone * 0.62 + patches * 0.085, 0.05);
    // temperature follows the brush: light strokes warm, dark ones cool
    c += c * vec3<f32>(0.10, 0.015, -0.12) * (j2 * 0.5 + (wash.y - 0.5) * 1.5 + tone * 1.6 + patches * 0.35);
    let live = m.params2.y * G.grass_tint.w;
    c = mix(c, c * select(GREEN, G.grass_tint.rgb, GREEN.x < 0.0), live);
    s.albedo = max(c, vec3<f32>(0.0));
    // relief: slope per texel back to metres per metre; the painted strokes stand up a hair too
    var slope = (sheet.gb - 0.50196) * (0.3333 * 256.0) * m.params2.x * m.params3.x;
    if (covered) { slope *= 0.35; }
    if (lying) { slope = vec2<f32>(0.0); }
    s.bump = -face_vec(n, slope);
    s.hollow = 1.0 + min((sheet.a - 0.50196) * 2.4, 0.0) * smoothstep(0.0, 0.012, m.params3.x);
    s.rough = clamp(m.params.y + (dab.a * 0.10 + (pat - 0.4) * 0.12), 0.05, 1.0);
    s.kind = u32(m.params.x);
    s.alpha = m.params.w;
    var e = m.emissive.rgb * (0.40 + 1.15 * pat * pat + tone * 0.4);
    if (m.emissive.w > 0.0) { e *= 1.0 + m.emissive.w * sin(G.cam_frac.w * 1.9 + u01(h) * 6.283); }
    s.emissive = e;
    return s;
}

// Moss and thin turf on level rock under the open sky, in brushed patches: 0 = bare. Near and far ground both ask here.
fn moss_at(xz: vec2<f32>) -> f32 {
    let n = noise2(xz, 32.0).g * 0.6 + noise2(xz + vec2<f32>(9.0, 4.0), 10.6666667).r * 0.4;
    return smoothstep(0.44, 0.60, n);
}
const MOSS: vec3<f32> = vec3<f32>(0.150, 0.215, 0.075);

// Rain gathers in drifts on level ground: 0 = none, 1 = standing water. `xz` = world metres, wrapped. Puddles and the mirror
// pass that draws what they reflect both ask here.
fn puddle_at(xz: vec2<f32>) -> f32 {
    let n = noise2(xz, 32.0).r * 0.55 + noise2(xz + vec2<f32>(5.0, 3.0), 8.0).g * 0.45;
    let edge = 1.10 - 0.56 * G.weather.x;
    return smoothstep(edge, edge + 0.05, n);
}

// The lamps near a place: their hue, and the way to them. Set by `find_lamp`, read by `light_surface`.
var<private> LAMP: vec4<f32> = vec4<f32>(1.0, 0.62, 0.30, 0.0);
var<private> LAMP_WAY: vec3<f32> = vec3<f32>(0.0, 0.0, 0.0);
// Sun reaching the far side of thin things (a bough): how lit the place a little way towards the light is. Below 0: use the surface's own.
var<private> BEHIND: f32 = -1.0;
fn find_lamp(rel: vec3<f32>, n: vec3<f32>) {
    let p = (rel + n * 0.5 + G.cam_wrap.xyz) / 256.0;
    let near = 1.0 - smoothstep(80.0, 104.0, max(abs(rel.x), abs(rel.z)));
    if (near <= 0.0) { LAMP = vec4<f32>(1.0, 0.62, 0.30, 0.0); LAMP_WAY = vec3<f32>(0.0); return; }
    LAMP = mix(vec4<f32>(1.0, 0.62, 0.30, 0.0), textureSampleLevel(lamp_tint, repeat_samp, p, 0.0), near);
    LAMP_WAY = textureSampleLevel(lamp_way, repeat_samp, p, 0.0).xyz * near;
}

// How a surface shines towards the eye from a light in direction `l` (GGX), times n.l. `f0` = reflectance head on.
fn shine(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, rough: f32, f0: f32) -> f32 {
    let nl = dot(n, l);
    if (nl <= 0.0) { return 0.0; }
    let hv = l + v;
    let h = hv / max(length(hv), 1e-4);
    let nh = clamp(dot(n, h), 0.0, 1.0);
    let nv = max(dot(n, v), 0.05);
    let a = max(rough * rough, 0.012);
    let d = nh * nh * (a * a - 1.0) + 1.0;
    let dist = a * a / (PI * d * d);
    let f = f0 + (1.0 - f0) * pow(1.0 - clamp(dot(h, v), 0.0, 1.0), 5.0);
    return min(dist * f * 0.25 / mix(nv * 1.2, 1.0, rough) * nl, 24.0);
}

struct LightIn {
    sky: f32,    // 0..1 sky light reaching the surface
    block: f32,  // 0..1 block light
    ao: f32,     // 0..1, 1 = open
    shadow: f32, // 1 = lit
};

// The gouache lighting model: warm key light, cool hemisphere ambient, lamplight from where the lamps are, cool occlusion, and a
// shine that depends on how rough and how wet the surface is. `v` is the unit vector from the surface to the eye.
fn light_surface(s: Surf, n: vec3<f32>, v: vec3<f32>, li: LightIn) -> vec3<f32> {
    let l = G.key_dir.xyz;
    let sky = pow(li.sky, 1.2);
    let blk = pow(li.block, 1.9) * G.block_light.w;
    let ao = li.ao * s.hollow;
    let ao3 = mix(AO_TINT, vec3<f32>(1.0), ao);
    let ndl = dot(n, l);
    let ndv = clamp(dot(n, v), 0.0, 1.0);
    var wrap = 0.0;
    var through = 0.0;       // how much light from behind comes out in front
    if (s.kind == SURF_LEAFY) { wrap = 0.35; through = 0.62; }
    if (s.kind == SURF_FUR || s.kind == SURF_GOO) { wrap = 0.30; through = 0.22; }
    let diff = clamp((ndl + wrap) / (1.0 + wrap), 0.0, 1.0);
    let lit = li.shadow * sky * G.key_dir.w;
    let direct = G.key_color.rgb * diff * lit * mix(0.62, 1.0, ao);
    let hemi = mix(G.ambient_ground.rgb, G.ambient_sky.rgb, n.y * 0.5 + 0.5);
    // Faces turned away from the key light pick up a little of its colour bounced back: shadows stay luminous.
    let bounce = G.key_color.rgb * 0.075 * max(-ndl, 0.0) * sky * G.key_dir.w;
    let amb = (hemi + bounce) * sky * ao3 + vec3<f32>(0.55, 0.68, 1.0) * G.ambient_ground.w * ao3;
    // Lamplight: the voxel light says how much, the lamp grid says what colour and from which side.
    let away = length(LAMP_WAY);
    let ldir = LAMP_WAY / max(away, 1e-3);
    let known = smoothstep(0.05, 0.8, away) * step(1e-4, blk);
    let nlamp = dot(n, ldir);
    let side = mix(0.95, 0.34 + 1.05 * clamp((nlamp + 0.25 + wrap) / (1.25 + wrap), 0.0, 1.0), known);
    let lamp = LAMP.rgb * blk;
    var c = s.albedo * (direct + amb + lamp * ao3 * side);
    if (through > 0.0) {
        // light through leaves, cloth, petals: a warm glow on the far side
        c += s.albedo * through * (G.key_color.rgb * vec3<f32>(1.0, 0.95, 0.50) * max(-ndl, 0.0) * select(lit, BEHIND * sky * G.key_dir.w, BEHIND >= 0.0) + lamp * vec3<f32>(1.1, 0.95, 0.6) * max(-nlamp, 0.0) * known);
    }
    // rain films over what does not drink it (the caller lowers `rough` for that); smooth things mirror the sky as well
    let metal = s.kind == SURF_METAL;
    let clear = s.kind == SURF_CRYSTAL || s.kind == SURF_ICE || s.kind == SURF_LIQUID;
    let f0 = select(select(0.045, 0.08, clear), 0.62, metal);
    let hue = select(vec3<f32>(1.0), s.albedo * 1.7 + 0.12, metal);
    let gloss = 1.0 - s.rough;
    if (lit > 0.0) { c += hue * G.key_color.rgb * shine(n, v, l, s.rough, f0) * lit; }
    if (known > 0.0) { c += hue * lamp * known * shine(n, v, ldir, max(s.rough, 0.14), f0) * 1.6; }
    if (gloss > 0.35) {
        let r = reflect(-v, n);
        let fr = f0 + (1.0 - f0) * pow(1.0 - ndv, 5.0);
        let k = smoothstep(0.35, 0.9, gloss);
        c = mix(c, c * 0.45, select(0.0, k, metal));
        c += hue * (sky_base(r) * sky + LAMP.rgb * blk * 0.22) * fr * k * ao;
    }
    // a soft light edge where a surface turns from the eye
    let rim = pow(1.0 - ndv, 3.5);
    c += s.albedo * (hemi * sky + lamp * 0.5) * rim * select(0.22, 0.55, s.kind == SURF_FUR || s.kind == SURF_LEAFY) * ao;
    // by day a lamp is only a lamp: its own light shows when the sky does not outshine it
    c += s.emissive * mix(1.0, 0.55, G.ambient_sky.w * sky);
    // lightning: for the instant of the flash a cold light from where the bolt stands catches the sides turned to it
    if (G.weather.w > 0.0) {
        let bolt_dir = normalize(vec3<f32>(G.bolt.x * 0.85, 0.5, G.bolt.y * 0.85));
        let toward = max(dot(n, bolt_dir), 0.0);
        let rim = pow(1.0 - max(dot(n, v), 0.0), 2.0) * max(dot(n, bolt_dir) + 0.35, 0.0);
        c += s.albedo * vec3<f32>(0.62, 0.74, 1.0) * (G.weather.w * sky * (0.08 + 0.6 * toward + 0.55 * rim));
    }
    return c;
}

// Light the player carries (a torch in the hand, a glowing cloak): warm, close, falling off to nothing at its reach.
// Multiply by albedo and add. `rel` is the surface in render space.
fn held_light(rel: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let reach = G.held_light.w;
    if (reach <= 0.0) { return vec3<f32>(0.0); }
    let to = G.held_light.xyz - rel;
    let d = length(to);
    if (d >= reach) { return vec3<f32>(0.0); }
    let a = 1.0 - d / reach;
    let facing = 0.35 + 0.65 * max(dot(n, to / max(d, 1e-3)), 0.0);
    // a slow uneven flicker, so it reads as flame
    let t = G.cam_frac.w;
    let fl = 0.93 + 0.07 * sin(t * 9.0) * sin(t * 5.3 + 1.0);
    return vec3<f32>(1.0, 0.66, 0.34) * (a * a * facing * fl * 1.5);
}

// Moving lights (glowing creatures, spells, fire, blasts): what reaches a surface at `rel` with normal `n`.
// Multiply by albedo and add. One word read; the loop runs once per light that actually reaches this cell.
fn dynamic_light(rel: vec3<f32>, n: vec3<f32>) -> vec3<f32> { return moving_light(rel, n, vec3<f32>(0.0, 1.0, 0.0), 1.0).c; }
struct Moving { c: vec3<f32>, shine: vec3<f32> };
// The same with what it makes a surface of roughness `rough` shine towards the eye (add that without albedo).
fn moving_light(rel: vec3<f32>, n: vec3<f32>, v: vec3<f32>, rough: f32) -> Moving {
    var none: Moving; none.c = vec3<f32>(0.0); none.shine = vec3<f32>(0.0);
    if (LG.origin.w < 0.5) { return none; }
    let g = (rel.xz - LG.origin.xy) / LG.origin.z;
    if (g.x < 0.0 || g.y < 0.0 || g.x >= 32.0 || g.y >= 32.0) { return none; }
    var mask = LG.cells[u32(g.x) + u32(g.y) * 32u];
    var sum = vec3<f32>(0.0); var sp = vec3<f32>(0.0);
    while (mask != 0u) {
        let i = countTrailingZeros(mask);
        mask &= mask - 1u;
        let l = LG.lights[i];
        let to = l.pos.xyz - rel;
        let d2 = dot(to, to);
        if (d2 < l.pos.w * l.pos.w) {
            let d = sqrt(d2);
            let a = 1.0 - d / l.pos.w;
            let ld = to / max(d, 1e-3);
            sum += l.color.rgb * (a * a * (0.3 + 0.7 * max(dot(n, ld), 0.0)));
            if (rough < 0.7) { sp += l.color.rgb * (a * a * shine(n, v, ld, max(rough, 0.12), 0.045)); }
        }
    }
    var o: Moving; o.c = sum; o.shine = sp;
    return o;
}

// Expanding ring of a law taking hold: adds its colour where the wave front passes.
fn law_ripple(rel: vec3<f32>) -> vec3<f32> {
    if (G.ripple.w <= 0.0) { return vec3<f32>(0.0); }
    let d = distance(rel, G.ripple.xyz) - G.ripple.w;
    let ring = exp(-d * d * 0.08) + 0.35 * exp(-(d + 9.0) * (d + 9.0) * 0.02);
    return G.ripple_color.rgb * ring * G.ripple_color.w;
}
