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
    if (canopy == 1u && (face == 2u || cv > 0.5)) {
        // Tree tops arrive as flat-topped boxes. Every top corner sinks by its own amount (the same for each quad that
        // shares it, so nothing tears): crowns become uneven, sloping facets instead of slabs.
        let hh = hash31(vec3<f32>(f32(tile.origin.x & 1023) + local.x, local.y, f32(tile.origin.y & 1023) + local.z));
        local.y -= 0.3 + 2.7 * hh;
    }
    let rel = vec3<f32>(f32(tile.origin.x - G.cam_block.x) + local.x, local.y + tile.y_off - f32(G.cam_block.y), f32(tile.origin.y - G.cam_block.z) + local.z) - G.cam_frac.xyz;
    o.rel = rel;
    o.wp = local + vec3<f32>(f32(tile.origin.x & 255), 0.0, f32(tile.origin.y & 255));
    o.n = n;
    let m = materials[mat];
    var a = m.color_a.rgb;
    if (face == 2u && m.color_top.w > 0.5) { a = m.color_top.rgb; }
    var col = mix(a, m.color_b.rgb, 0.42 * m.color_b.w);
    col = mix(col, col * G.grass_tint.rgb, m.params2.y * G.grass_tint.w);
    // a crown seen whole is darker than one lit leaf: it shades itself
    if (canopy == 1u) { col *= 0.74; }
    o.albedo = col;
    o.misc = vec3<f32>(clamp((G.cam_frac.w - tile.fade_t0) / FADE_TIME, 0.0, 1.0), f32(water), f32(canopy));
    // skirts darken towards their foot, standing in for the occlusion full detail would have
    o.shade = select(1.0, 0.62 + 0.38 * cv, face != 2u);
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
        let deep = G.water_tint.rgb * vec3<f32>(0.45, 0.72, 0.80) * (G.ambient_sky.rgb * 1.1 + G.key_color.rgb * 0.22 * G.key_dir.w);
        let rdir = reflect(-vdir, vec3<f32>(0.0, 1.0, 0.0));
        let hv = normalize(G.key_dir.xyz + vdir);
        c = mix(deep, sky_base(rdir), fres) + G.key_color.rgb * pow(max(hv.y, 0.0), 220.0) * 3.0 * G.key_dir.w;
    } else {
        var albedo = v.albedo * (0.90 + 0.14 * wash.x + 0.10 * (fine - 0.5));
        albedo += albedo * vec3<f32>(0.06, 0.0, -0.07) * ((wash.y - 0.5) * 1.2);
        if (G.weather.y > 0.0 && v.n.y > 0.5) { albedo = mix(albedo, vec3<f32>(0.80, 0.85, 0.93), smoothstep(1.0 - G.weather.y * 1.15, 1.08 - G.weather.y * 1.05, 0.25 + 0.75 * fine)); }
        var s: Surf;
        s.albedo = albedo; s.emissive = vec3<f32>(0.0); s.rough = 1.0; s.alpha = 1.0;
        s.kind = select(SURF_MATTE, SURF_LEAFY, v.misc.z > 0.5);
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
        c = light_surface(s, n, vdir, li);
    }
    c += law_ripple(v.rel);
    return apply_fog(c, v.rel);
}

@fragment fn fs_lod(v: LOut) -> @location(0) vec4<f32> { return vec4<f32>(lod_color(v), 1.0); }
// Tiles being replaced by full detail: thin out with the same dither the sections thicken with.
@fragment fn fs_lod_fade(v: LOut) -> @location(0) vec4<f32> {
    let c = lod_color(v);
    if (dither(v.clip.xy) < v.misc.x) { discard; }
    return vec4<f32>(c, 1.0);
}
