// ---- lod.wgsl : distant heightfield tiles. Format: docs/build/quad-format.md section 4 ----
struct TileRec { origin: vec2<i32>, fade_t0: f32, y_off: f32 };
@group(2) @binding(0) var<storage, read> lod_quads: array<u32>;
@group(2) @binding(1) var<storage, read> tiles: array<TileRec>;

const FADE_TIME: f32 = 0.45;

struct LOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) rel: vec3<f32>,
    @location(1) wp: vec3<f32>,
    @location(2) @interpolate(flat) n: vec3<f32>,
    @location(3) @interpolate(flat) albedo: vec3<f32>,
    @location(4) @interpolate(flat) misc: vec3<f32>, // x cover fade, y water, z canopy
    @location(5) shade: f32,
};

@vertex fn vs_lod(@builtin(vertex_index) vi: u32, @builtin(instance_index) slot: u32) -> LOut {
    var o: LOut;
    let q = vi / 6u;
    let i = vi % 6u;
    let w0 = lod_quads[q * 2u];
    let w1 = lod_quads[q * 2u + 1u];
    let tile = tiles[slot];
    let x = f32(w0 & 31u); let z = f32((w0 >> 5u) & 31u); let y = f32((w0 >> 10u) & 511u);
    let w = f32(((w0 >> 19u) & 15u) + 1u); let h = f32(((w0 >> 23u) & 15u) + 1u);
    let face = (w0 >> 27u) & 7u;
    let water = (w0 >> 30u) & 1u;
    let canopy = w0 >> 31u;
    let mat = w1 & 0x1FFFu;
    // skirts reach 3 m further down than asked, so lowered crown corners (below) never open a gap under a neighbour
    let drop = f32((w1 >> 13u) & 511u) + 3.0;
    let rev = face == 0u || face == 2u || face == 5u;
    let row = select(3492u, 1944u, rev);
    let c = (row >> (2u * i)) & 3u;
    let cu = f32(c & 1u); let cv = f32(c >> 1u);
    var local: vec3<f32>;
    var n: vec3<f32>;
    if (face == 2u) { local = vec3<f32>(2.0 * (x + cu * w), y, 2.0 * (z + cv * h)); n = vec3<f32>(0.0, 1.0, 0.0); }
    else if (face < 2u) { local = vec3<f32>(2.0 * x, y - (1.0 - cv) * drop, 2.0 * (z + cu * w)); n = vec3<f32>(select(-1.0, 1.0, face == 0u), 0.0, 0.0); }
    else { local = vec3<f32>(2.0 * (x + cu * w), y - (1.0 - cv) * drop, 2.0 * z); n = vec3<f32>(0.0, 0.0, select(-1.0, 1.0, face == 4u)); }
    let rel = vec3<f32>(f32(tile.origin.x - G.cam_block.x) + local.x, local.y + tile.y_off - f32(G.cam_block.y), f32(tile.origin.y - G.cam_block.z) + local.z) - G.cam_frac.xyz;
    o.rel = rel;
    o.wp = local + vec3<f32>(f32(tile.origin.x & 255), 0.0, f32(tile.origin.y & 255));
    o.n = n;
    let m = materials[mat];
    var a = m.color_a.rgb;
    if (face == 2u && m.color_top.w > 0.5) { a = m.color_top.rgb; }
    var col = mix(a, m.color_b.rgb, 0.46 * m.color_b.w);
    col = mix(col, col * green_at(rel), m.params2.y * G.grass_tint.w);
    // a crown seen whole is darker than one lit leaf: it shades itself
    if (canopy == 1u) { col *= 0.74; }
    o.albedo = col;
    o.misc = vec3<f32>(clamp((G.cam_frac.w - tile.fade_t0) / FADE_TIME, 0.0, 1.0), f32(water), f32(canopy));
    // skirts darken towards their foot, standing in for the occlusion full detail would have
    o.shade = select(1.0, 0.80 + 0.20 * cv, face != 2u);
    if (canopy == 1u && face != 2u) { o.shade = 0.38 + 0.62 * smoothstep(0.55, 1.0, cv); }
    o.clip = G.view_proj * vec4<f32>(rel, 1.0);
    return o;
}

fn lod_color(v: LOut) -> vec3<f32> {
    let dist = length(v.rel);
    let vdir = -v.rel / max(dist, 1e-4);
    let wash = textureSample(noise_tex, repeat_samp, (v.wp.xz + vec2<f32>(v.wp.y * 0.375)) / 64.0).rg;
    let fine = textureSample(noise_tex, repeat_samp, v.wp.xz / 8.0).a;
    var c: vec3<f32>;
    if (v.misc.y > 0.5) {
        let fres = 0.03 + 0.97 * pow(1.0 - max(vdir.y, 0.0), 5.0);
        let deep = G.water_tint.rgb * vec3<f32>(0.45, 0.62, 0.72) * (G.ambient_sky.rgb * 1.1 + G.key_color.rgb * 0.22 * G.key_dir.w);
        let rdir = reflect(-vdir, vec3<f32>(0.0, 1.0, 0.0));
        let hv = normalize(G.key_dir.xyz + vdir);
        c = mix(deep, sky_base(rdir), fres) + G.key_color.rgb * pow(max(hv.y, 0.0), 220.0) * 3.0 * G.key_dir.w;
    } else {
        // the same painted patches as underfoot
        let patches = smoothstep(0.38, 0.45, wash.x) + smoothstep(0.55, 0.62, wash.x) - 1.0;
        var albedo = v.albedo * (0.97 + 0.085 * patches + 0.12 * (fine - 0.5));
        albedo += albedo * vec3<f32>(0.06, 0.0, -0.07) * ((wash.y - 0.5) * 1.2);
        if (G.weather.y > 0.0 && v.n.y > 0.5) { albedo = mix(albedo, vec3<f32>(0.80, 0.85, 0.93), smoothstep(1.0 - G.weather.y * 1.15, 1.08 - G.weather.y * 1.05, 0.25 + 0.75 * fine)); }
        var s: Surf;
        s.albedo = albedo; s.emissive = vec3<f32>(0.0); s.rough = 1.0; s.alpha = 1.0;
        s.kind = select(SURF_MATTE, SURF_LEAFY, v.misc.z > 0.5); s.bump = vec3<f32>(0.0); s.hollow = 1.0;
        var li: LightIn;
        li.sky = 1.0; li.block = 0.0; li.ao = v.shade * 0.93;
        li.shadow = cloud_shadow(v.rel);
        // tree tops are bumpy: soften the top face of canopy so it does not read as a flat slab
        var n = v.n;
        if (v.misc.z > 0.5) {
            // light each sloping facet of a crown by its own tilt
            if (v.n.y > 0.5) { let f = cross(dpdy(v.rel), dpdx(v.rel)); let fl = length(f); if (fl > 1e-9) { n = f / fl; if (n.y < 0.0) { n = -n; } } }
            n = normalize(n + vec3<f32>(wash.x - 0.5, 0.35, wash.y - 0.5) * 0.6);
        }
        // risers of far terraces light like the slope they are part of
        if (v.n.y < 0.5) { n = normalize(mix(n, vec3<f32>(0.0, 1.0, 0.0), 0.86)); }
        c = light_surface(s, n, vdir, li);
    }
    c += law_ripple(v.rel);
    return apply_fog(c, v.rel);
}

@fragment fn fs_lod(v: LOut) -> @location(0) vec4<f32> { return vec4<f32>(undither(lod_color(v), v.clip.xy), 1.0); }
// Tiles being replaced by full detail: thin out with the same dither the sections thicken with.
@fragment fn fs_lod_fade(v: LOut) -> @location(0) vec4<f32> {
    let c = lod_color(v);
    if (dither(v.clip.xy) < v.misc.x) { discard; }
    return vec4<f32>(c, 1.0);
}

// Far trees: one card each, turned to the eye, with the outline of its kind of tree, a round light on it and a trunk.
// Packed by lod.rs `trees_of`: w0 = x, z (6 bits, half metres), ground y (9), height (6), radius (5, half metres);
// w1 = leaf material (13), TreeShape (4), hash (15).
struct TOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) rel: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) @interpolate(flat) albedo: vec3<f32>,
    @location(3) @interpolate(flat) misc: vec4<f32>,   // fade, shape, hash 0..1, height over width
    @location(4) @interpolate(flat) side: vec3<f32>,
    @location(5) @interpolate(flat) up: vec3<f32>,
    @location(6) @interpolate(flat) glow: vec3<f32>,
};
@vertex fn vs_tree(@builtin(vertex_index) vi: u32, @builtin(instance_index) slot: u32) -> TOut {
    var o: TOut;
    let q = vi / 6u;
    let c = (3492u >> (2u * (vi % 6u))) & 3u;
    let w0 = lod_quads[q * 2u]; let w1 = lod_quads[q * 2u + 1u];
    let tile = tiles[slot];
    let x = f32(w0 & 63u) * 0.5; let z = f32((w0 >> 6u) & 63u) * 0.5; let y = f32((w0 >> 12u) & 511u);
    let h = f32((w0 >> 21u) & 63u) + 0.6; let r = f32(w0 >> 27u) * 0.5;
    let base = vec3<f32>(f32(tile.origin.x - G.cam_block.x) + x, y - 0.6 + tile.y_off * 2.0 - f32(G.cam_block.y), f32(tile.origin.y - G.cam_block.z) + z) - G.cam_frac.xyz;
    let mid = base + vec3<f32>(0.0, h * 0.5, 0.0);
    let to = -mid / max(length(mid), 1e-3);
    let side = normalize(vec3<f32>(to.z, 0.0, -to.x) + vec3<f32>(1e-5, 0.0, 0.0));
    // seen from above the card leans back, so a wood seen from a hill is crowns, not edges
    let up = normalize(mix(vec3<f32>(0.0, 1.0, 0.0), cross(to, side), clamp(to.y * 1.1, 0.0, 0.9)));
    let u = f32(c & 1u) * 2.0 - 1.0; let v = f32(c >> 1u);
    let rel = base + side * (u * r * 1.25) + up * (v * h * 1.06);
    o.rel = rel;
    o.uv = vec2<f32>(u * 1.25, v * 1.06);
    let m = materials[w1 & 0x1FFFu];
    var col = mix(m.color_a.rgb, m.color_b.rgb, 0.40 * m.color_b.w);
    col = mix(col, col * green_at(rel), m.params2.y * G.grass_tint.w);
    let hs = f32((w1 >> 17u) & 0x7FFFu) / 32767.0;
    o.albedo = col * (0.74 + 0.26 * fract(hs * 7.7)) + col * vec3<f32>(0.10, 0.0, -0.08) * (fract(hs * 3.1) - 0.5) * 2.0;
    o.glow = m.emissive.rgb * 0.6;
    o.misc = vec4<f32>(clamp((G.cam_frac.w - tile.fade_t0) / FADE_TIME, 0.0, 1.0), f32((w1 >> 13u) & 15u), hs, h / max(2.0 * r, 0.5));
    o.side = side; o.up = up;
    o.clip = G.view_proj * vec4<f32>(rel, 1.0);
    return o;
}
// Half width of a crown at height y, 0 = no leaves there. Numbers follow ws_types::TreeShape.
fn crown(shape: u32, y: f32, h: f32) -> f32 {
    let el = 0.0;
    switch shape {
        case 1u: { if (y < 0.10) { return 0.0; } let k = 1.0 - (y - 0.10) / 0.90; return pow(max(k, 0.0), 0.85) * (0.70 + 0.34 * fract(y * 6.5 + h)); }                         // cone, in tiers
        case 2u, 10u: { let t = (y - 0.57) / 0.43; return sqrt(max(1.0 - t * t, 0.0)) * 0.72; }                            // tall, columnar
        case 3u: { let t = (y - 0.84) / select(0.20, 0.13, y > 0.84); return sqrt(max(1.0 - t * t, 0.0)); }                // umbrella
        case 4u: { if (y < 0.16) { return 0.0; } let t = max((y - 0.66) / 0.34, 0.0); return sqrt(max(1.0 - t * t, 0.0)) * (0.90 + 0.10 * y); } // weeping
        case 5u: { return 0.0; }
        case 7u: { let t = (y - 0.86) / 0.13; return sqrt(max(1.0 - t * t, 0.0)); }                                        // palm
        case 8u: { if (y < 0.15) { return 0.0; } return (1.0 - y * 0.75) * (0.55 + 0.45 * abs(sin(y * 11.0 + h * 6.0))); } // spiral
        case 9u: { let t = y - 0.12; return sqrt(max(1.0 - t * t / 0.80, 0.0)); }                                          // shrub
        default: { let t = (y - 0.63) / 0.37; return sqrt(max(1.0 - t * t, 0.0)) + el; }                                   // round, giant
    }
}
fn tree_color(v: TOut) -> vec4<f32> {
    let shape = u32(v.misc.y); let hs = v.misc.z;
    let px = v.uv; let y = px.y;
    let at = vec2<f32>(px.x * 0.5, y * v.misc.w) * 0.55 + vec2<f32>(hs * 13.0, hs * 29.0);
    let big = textureSample(noise_tex, repeat_samp, at * 0.33).rga - 0.5;
    let clumps = textureSample(noise_tex, repeat_samp, at * 0.62).b;
    let small = textureSample(paint_tex, repeat_samp, at * 1.2).b - 0.5;
    var half = crown(shape, y + big.g * 0.10, hs);
    half *= 0.92 + big.r * 0.75 + (clumps - 0.45) * 0.62 + small * 0.22;
    let crown_in = half > 0.02 && abs(px.x) < half;
    let bare = shape == 5u || shape == 11u;
    var trunk = abs(px.x + big.r * 0.06) < mix(0.10, 0.055, y) && y < select(0.62, 0.95, bare);
    if (bare) { let lim = fract(abs(px.x) * 1.4 + y * 2.4 + hs * 5.0); trunk = trunk || (lim < 0.13 && abs(px.x) < 0.9 * (1.05 - y) + 0.1 && y > 0.3); }
    if (!crown_in && !trunk) { return vec4<f32>(0.0); }
    let dist = length(v.rel);
    let toward = -v.rel / max(dist, 1e-3);
    var s: Surf;
    s.emissive = vec3<f32>(0.0); s.rough = 1.0; s.alpha = 1.0; s.bump = vec3<f32>(0.0); s.hollow = 1.0; s.kind = SURF_LEAFY;
    var n: vec3<f32>; var li: LightIn;
    li.sky = 1.0; li.block = 0.0; li.shadow = cloud_shadow(v.rel);
    if (crown_in) {
        let nx = clamp(px.x / max(half, 0.05), -1.0, 1.0) * 0.85; let ny = clamp((y - 0.55) * 1.7, -0.7, 0.95);
        n = normalize(v.side * nx + v.up * ny + toward * sqrt(max(1.0 - nx * nx - ny * ny * 0.6, 0.05)) + (v.side * big.r + v.up * big.g) * 1.6);
        s.albedo = v.albedo * (0.55 + 0.66 * clumps + small * 0.36);
        s.emissive = v.glow * clumps;
        li.ao = clamp(0.35 + 0.75 * clumps + 0.35 * (y - 0.4), 0.0, 1.0);
    } else {
        n = normalize(toward + v.side * px.x * 6.0);
        s.albedo = vec3<f32>(0.115, 0.082, 0.060) * (1.0 + small);
        s.kind = SURF_MATTE; li.ao = 0.55;
    }
    let c = light_surface(s, n, toward, li) + law_ripple(v.rel);
    return vec4<f32>(undither(apply_fog(c, v.rel), v.clip.xy), 1.0);
}
@fragment fn fs_tree(v: TOut) -> @location(0) vec4<f32> { let c = tree_color(v); if (c.a < 0.5) { discard; } return c; }
@fragment fn fs_tree_fade(v: TOut) -> @location(0) vec4<f32> { let c = tree_color(v); if (c.a < 0.5 || dither(v.clip.xy) < v.misc.x) { discard; } return c; }
