// ---- scene.wgsl : group 1 = shadows, patterns, noise, material table; the gouache lighting model ----
struct Material {
    color_a: vec4<f32>,   // rgb linear, w pattern layer
    color_b: vec4<f32>,   // rgb linear, w pattern contrast 0..1
    color_top: vec4<f32>, // rgb linear, w 1 when the top face has its own colour
    emissive: vec4<f32>,  // rgb linear * strength, w pulse amount
    params: vec4<f32>,    // x surface class, y roughness 0..1, z sway 0..1, w alpha 0..1
    params2: vec4<f32>,   // x pattern tiles per metre, y living green (takes grass tint) 0..1, z cut-out mask kind, w snow/wet response 0..1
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

const SURF_MATTE: u32 = 0u; const SURF_METAL: u32 = 1u; const SURF_CRYSTAL: u32 = 2u; const SURF_FUR: u32 = 3u; const SURF_LIQUID: u32 = 4u;
const SURF_GLOW: u32 = 5u; const SURF_GOO: u32 = 6u; const SURF_LEAFY: u32 = 7u; const SURF_EMBER: u32 = 8u; const SURF_ICE: u32 = 9u;
const LAYER_BRUSH: f32 = 24.0; // shared brush-stroke layer after the 24 material patterns

// Cool shadow tint: occluded corners go blue-grey, never black.
const AO_TINT: vec3<f32> = vec3<f32>(0.44, 0.52, 0.67);
fn ao_level(v: f32) -> f32 { return mix(0.5, 1.0, v * v * (3.0 - 2.0 * v)); }

// Two fbm fields, world anchored. xz in world metres (wrapped coordinates are fine: the texture tiles every 256 texels).
fn noise2(xz: vec2<f32>, metres_per_tile: f32) -> vec4<f32> { return textureSampleLevel(noise_tex, repeat_samp, xz / metres_per_tile, 0.0); }

// Cloud cover 0..1 above a point given as render-space xz. `G.wind.zw` carries the camera position and the wind scroll,
// wrapped at the cloud field's own period, so the sky never jumps. Shared by the cloud layer, its shadow and reflections.
fn cloud_cover_at(rel_xz: vec2<f32>) -> f32 {
    let p = rel_xz + G.wind.zw;
    let n = textureSampleLevel(noise_tex, repeat_samp, p / 1536.0, 0.0).r * 0.72 + textureSampleLevel(noise_tex, repeat_samp, p / 384.0 + vec2<f32>(0.37, 0.11), 0.0).g * 0.28;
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
    if (G.shadow.w < 0.5) { return 1.0; }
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
    return mix(s, 1.0, smoothstep(G.shadow.y * 0.82, G.shadow.y, d));
}

struct Surf {
    albedo: vec3<f32>,
    emissive: vec3<f32>,
    rough: f32,
    kind: u32,
    alpha: f32,
};

fn face_uv(p: vec3<f32>, n: vec3<f32>) -> vec2<f32> {
    let a = abs(n);
    if (a.y >= a.x && a.y >= a.z) { return p.xz; }
    if (a.x >= a.z) { return vec2<f32>(p.z, -p.y); }
    return vec2<f32>(p.x, -p.y);
}

// The painted look of a block material at pattern position `p` (metres, continuous across blocks) on a face with normal `n`.
// `h` is the voxel hash (cell_hash). `top` selects the top-face colour. Used by terrain, and by anything that shows a block
// somewhere else (held items, falling blocks, icons) so it matches.
fn material_surface(id: u32, p: vec3<f32>, n: vec3<f32>, h: u32, top: bool) -> Surf {
    let m = materials[id];
    var s: Surf;
    let uv = face_uv(p, n);
    let pat = textureSample(patterns, repeat_samp, uv * m.params2.x, i32(m.color_a.w)).r;
    // Broad brush strokes and a slow wash break up flat fields without any pixel grid.
    // every scale here divides 256 m, the period positions are wrapped at, so nothing shows a seam there
    let brush = textureSample(patterns, repeat_samp, uv * 0.1875 + vec2<f32>(0.13, 0.57), i32(LAYER_BRUSH)).r;
    let wash = textureSampleLevel(noise_tex, repeat_samp, (uv + vec2<f32>(p.y * 0.375)) / 64.0, 0.0).rg;
    var a = m.color_a.rgb;
    if (top && m.color_top.w > 0.5) { a = m.color_top.rgb; }
    let k = clamp((pat - 0.5) * 1.3 + 0.5 + (brush - 0.5) * 0.5, 0.0, 1.0) * m.color_b.w;
    var c = mix(a, m.color_b.rgb, k);
    let j = u01(h) - 0.5;
    let j2 = u01(h >> 16u) - 0.5;
    // value: the pattern itself, long brush strokes, a slow wash, and a little per block
    c *= 1.0 - (pat - 0.42) * 0.62 * m.color_b.w + j * 0.075 + (brush - 0.5) * 0.34 + (wash.x - 0.5) * 0.55;
    // temperature: warm and cool patches drift across the field
    c += c * vec3<f32>(0.10, 0.0, -0.12) * (j2 * 0.6 + (wash.y - 0.5) * 2.6 + (brush - 0.5) * 0.8);
    let live = m.params2.y * G.grass_tint.w;
    c = mix(c, c * G.grass_tint.rgb, live);
    s.albedo = max(c, vec3<f32>(0.0));
    s.rough = m.params.y;
    s.kind = u32(m.params.x);
    s.alpha = m.params.w;
    var e = m.emissive.rgb * (0.65 + 0.7 * pat);
    if (m.emissive.w > 0.0) { e *= 1.0 + m.emissive.w * sin(G.cam_frac.w * 1.9 + u01(h) * 6.283); }
    s.emissive = e;
    return s;
}

struct LightIn {
    sky: f32,    // 0..1 sky light reaching the surface
    block: f32,  // 0..1 block light
    ao: f32,     // 0..1, 1 = open
    shadow: f32, // 1 = lit
};

// The gouache lighting model: warm key light, cool hemisphere ambient, warm block light, cool occlusion.
// `v` is the unit vector from the surface to the eye.
fn light_surface(s: Surf, n: vec3<f32>, v: vec3<f32>, li: LightIn) -> vec3<f32> {
    let l = G.key_dir.xyz;
    let sky = pow(li.sky, 1.5);
    let blk = pow(li.block, 2.0) * G.block_light.w;
    let ao3 = mix(AO_TINT, vec3<f32>(1.0), li.ao);
    var ndl = dot(n, l);
    var wrap = 0.0;
    if (s.kind == SURF_LEAFY || s.kind == SURF_FUR || s.kind == SURF_GOO) { wrap = 0.35; }
    let diff = clamp((ndl + wrap) / (1.0 + wrap), 0.0, 1.0);
    let lit = li.shadow * sky * G.key_dir.w;
    var direct = G.key_color.rgb * diff * lit * mix(0.75, 1.0, li.ao);
    let hemi = mix(G.ambient_ground.rgb, G.ambient_sky.rgb, n.y * 0.5 + 0.5);
    // Faces turned away from the key light pick up a little of its colour bounced back: shadows stay luminous.
    let bounce = G.key_color.rgb * 0.06 * max(-ndl, 0.0) * sky * G.key_dir.w;
    var amb = (hemi + bounce) * sky * ao3 + vec3<f32>(0.55, 0.68, 1.0) * G.ambient_ground.w * ao3;
    let torch = G.block_light.rgb * blk * ao3;
    var c = s.albedo * (direct + amb + torch);
    var spec = 0.0;
    let hv = normalize(l + v);
    let ndh = max(dot(n, hv), 0.0);
    let fres = pow(1.0 - max(dot(n, v), 0.0), 4.0);
    if (s.kind == SURF_LEAFY) {
        // Light through leaves: a warm glow on the far side.
        c += s.albedo * G.key_color.rgb * vec3<f32>(1.0, 0.95, 0.45) * max(-ndl, 0.0) * 0.30 * lit;
    } else if (s.kind == SURF_METAL) {
        let r = reflect(-v, n);
        let env = sky_base(r) * sky;
        let gloss = 1.0 - s.rough;
        c = mix(c, s.albedo * env * 1.3, 0.25 + 0.45 * gloss);
        spec = pow(ndh, mix(12.0, 180.0, gloss)) * (0.6 + 2.4 * gloss);
        c += s.albedo * G.key_color.rgb * spec * lit;
        spec = 0.0;
    } else if (s.kind == SURF_CRYSTAL || s.kind == SURF_ICE) {
        spec = pow(ndh, 90.0) * 1.6 + fres * 0.25;
        c += sky_base(reflect(-v, n)) * fres * 0.35 * sky;
    } else if (s.kind == SURF_GOO || s.kind == SURF_LIQUID) {
        spec = pow(ndh, 40.0) * 0.8;
    } else if (s.kind == SURF_FUR) {
        c += s.albedo * hemi * fres * 0.6 * sky;
    }
    // Rain makes everything a little darker and glossier where the sky can reach it.
    let wet = G.weather.x * sky;
    if (wet > 0.0) {
        c *= 1.0 - 0.18 * wet;
        spec += pow(ndh, 60.0) * 0.5 * wet + fres * 0.08 * wet * luma(hemi);
    }
    c += G.key_color.rgb * spec * lit;
    c += s.emissive;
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
    return G.block_light.rgb * (a * a * facing * fl * 1.3);
}

// Moving lights (glowing creatures, spells, fire, blasts): what reaches a surface at `rel` with normal `n`.
// Multiply by albedo and add. One word read; the loop runs once per light that actually reaches this cell.
fn dynamic_light(rel: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    if (LG.origin.w < 0.5) { return vec3<f32>(0.0); }
    let g = (rel.xz - LG.origin.xy) / LG.origin.z;
    if (g.x < 0.0 || g.y < 0.0 || g.x >= 32.0 || g.y >= 32.0) { return vec3<f32>(0.0); }
    var mask = LG.cells[u32(g.x) + u32(g.y) * 32u];
    var sum = vec3<f32>(0.0);
    while (mask != 0u) {
        let i = countTrailingZeros(mask);
        mask &= mask - 1u;
        let l = LG.lights[i];
        let to = l.pos.xyz - rel;
        let d2 = dot(to, to);
        if (d2 < l.pos.w * l.pos.w) {
            let d = sqrt(d2);
            let a = 1.0 - d / l.pos.w;
            sum += l.color.rgb * (a * a * (0.3 + 0.7 * max(dot(n, to / max(d, 1e-3)), 0.0)));
        }
    }
    return sum;
}

// Expanding ring of a law taking hold: adds its colour where the wave front passes.
fn law_ripple(rel: vec3<f32>) -> vec3<f32> {
    if (G.ripple.w <= 0.0) { return vec3<f32>(0.0); }
    let d = distance(rel, G.ripple.xyz) - G.ripple.w;
    let ring = exp(-d * d * 0.08) + 0.35 * exp(-(d + 9.0) * (d + 9.0) * 0.02);
    return G.ripple_color.rgb * ring * G.ripple_color.w;
}
