// Box-part shader: every creature, person, held item and icon is made of these.
// One rounded-box mesh, 64-byte instances. Face features are SDF decals on thin boxes.
struct Scene {
    view_proj: mat4x4<f32>,
    sun_dir: vec4<f32>,
    sun_col: vec4<f32>,
    sky_col: vec4<f32>,
    bounce_col: vec4<f32>,
    block_col: vec4<f32>,
    fog_col: vec4<f32>,
    cam_right: vec4<f32>,
    cam_up: vec4<f32>,
    misc: vec4<f32>,
    shadow_vp: array<mat4x4<f32>, 2>,
    shadow: vec4<f32>,
};
@group(0) @binding(0) var<uniform> scene: Scene;

struct VIn {
    @location(0) pos: vec3<f32>,
    @location(1) tr: u32,
    @location(2) quat: vec4<f32>,
    @location(3) half: vec3<f32>,
    @location(4) params: u32,
    @location(5) packed: vec4<u32>,
    @location(6) corner: vec4<f32>,
    @location(7) normal: vec4<f32>,
};
struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) wpos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uvw: vec3<f32>,
    @location(3) lpos: vec3<f32>,
    @location(4) lnorm: vec3<f32>,
    @location(5) @interpolate(flat) color: vec4<f32>,
    @location(6) @interpolate(flat) color2: vec4<f32>,
    @location(7) @interpolate(flat) flags: u32,
    @location(8) @interpolate(flat) light: vec4<f32>,
    @location(9) @interpolate(flat) params: vec4<f32>,
};

fn rot(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> { return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v); }
fn lin(c: vec3<f32>) -> vec3<f32> { return pow(c, vec3<f32>(2.2)); }
fn unpack8(u: u32) -> vec4<f32> { return vec4<f32>(f32(u & 255u), f32((u >> 8u) & 255u), f32((u >> 16u) & 255u), f32(u >> 24u)) / 255.0; }
fn snorm8(u: u32) -> vec4<f32> {
    let v = vec4<i32>(bitcast<i32>(u << 24u) >> 24u, bitcast<i32>(u << 16u) >> 24u, bitcast<i32>(u << 8u) >> 24u, bitcast<i32>(u) >> 24u);
    return vec4<f32>(v) / 127.0;
}

fn place(v: VIn) -> VOut {
    var o: VOut;
    let taper = f32(v.tr & 0xffffu) / 4096.0;
    let round = f32(v.tr >> 16u) / 65535.0;
    let flags = v.packed.z;
    let h = v.half;
    let r = round * min(h.x, min(h.y, h.z));
    var l = v.corner.xyz * (h - vec3<f32>(r)) + v.normal.xyz * r;
    o.uvw = l / max(h, vec3<f32>(1e-5));
    o.lpos = l;
    let ax = (flags >> 8u) & 3u;
    var n = v.normal.xyz;
    if (taper != 1.0) {
        if (ax == 0u) { let k = mix(1.0, taper, o.uvw.y * 0.5 + 0.5); l = vec3<f32>(l.x * k, l.y, l.z * k); n.y += (1.0 - taper) * 0.5 * max(h.x, h.z) / h.y * (1.0 - abs(n.y)); }
        else if (ax == 1u) { let k = mix(1.0, taper, o.uvw.z * 0.5 + 0.5); l = vec3<f32>(l.x * k, l.y * k, l.z); n.z += (1.0 - taper) * 0.5 * max(h.x, h.y) / h.z * (1.0 - abs(n.z)); }
        else { let k = mix(1.0, taper, o.uvw.x * 0.5 + 0.5); l = vec3<f32>(l.x, l.y * k, l.z * k); n.x += (1.0 - taper) * 0.5 * max(h.y, h.z) / h.x * (1.0 - abs(n.x)); }
    }
    o.wpos = v.pos + rot(v.quat, l);
    o.normal = rot(v.quat, normalize(n));
    o.lnorm = v.normal.xyz;
    o.clip = scene.view_proj * vec4<f32>(o.wpos, 1.0);
    let c1 = unpack8(v.packed.x);
    let c2 = unpack8(v.packed.y);
    o.color = vec4<f32>(lin(c1.rgb), c1.a);
    o.color2 = vec4<f32>(lin(c2.rgb), c2.a);
    o.flags = flags;
    o.light = unpack8(v.packed.w);
    o.params = snorm8(v.params);
    return o;
}

@vertex fn vs(v: VIn) -> VOut { return place(v); }

@vertex fn vs_shadow(v: VIn) -> @builtin(position) vec4<f32> {
    // decals and no-shadow parts collapse to nothing
    if ((v.packed.z & 255u) != 0u || (v.packed.z & (1u << 25u)) != 0u) { return vec4<f32>(0.0, 0.0, 2.0, 1.0); }
    return place(v).clip;
}

fn hash3(p: vec3<f32>) -> f32 {
    var q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.x + q.y) * q.z);
}
fn vnoise(p: vec3<f32>) -> f32 {
    let i = floor(p); let f = fract(p); let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(mix(hash3(i), hash3(i + vec3<f32>(1.0, 0.0, 0.0)), u.x), mix(hash3(i + vec3<f32>(0.0, 1.0, 0.0)), hash3(i + vec3<f32>(1.0, 1.0, 0.0)), u.x), u.y),
               mix(mix(hash3(i + vec3<f32>(0.0, 0.0, 1.0)), hash3(i + vec3<f32>(1.0, 0.0, 1.0)), u.x), mix(hash3(i + vec3<f32>(0.0, 1.0, 1.0)), hash3(i + vec3<f32>(1.0, 1.0, 1.0)), u.x), u.y), u.z);
}
// 0..1 amount of the accent colour. `p` is metres in the part's own frame, so marks stick to the body.
fn pattern(id: u32, p: vec3<f32>, n: vec3<f32>) -> f32 {
    // face-aligned 2D coordinate for the tile-like ones
    let an = abs(n);
    var q = p.xy;
    if (an.x > an.y && an.x > an.z) { q = p.zy; } else if (an.y > an.z) { q = p.xz; }
    switch id {
        case 0u: { return 0.0; }
        case 1u, 16u: { return vnoise(p * 22.0) * 0.6 + vnoise(p * 61.0) * 0.4; }                       // grain, ash
        case 2u: { return smoothstep(0.35, 0.65, fract(p.y * 5.0 + vnoise(p * 4.0) * 0.6)); }           // strata -> stripes
        case 3u, 17u: { let s = fract(q.x * 4.0); return max(smoothstep(0.9, 0.98, s), vnoise(vec3<f32>(q.x * 4.0, q.y * 30.0, 1.0)) * 0.5); } // planks, bark
        case 4u: { let c = step(0.5, fract(q.x * 9.0)) + step(0.5, fract(q.y * 9.0)); return abs(c - 1.0) * 0.8; } // weave
        case 5u, 22u: { let g = q * 7.0; let c = floor(g); let o = vec2<f32>(hash3(vec3<f32>(c, 1.0)), hash3(vec3<f32>(c, 2.0))) * 0.5 + 0.25;
                        return 1.0 - smoothstep(0.16, 0.24, length(fract(g) - o) * (0.6 + hash3(vec3<f32>(c, 3.0)))); }                 // speckle, dots -> spots
        case 6u, 8u: { let v = abs(vnoise(p * 9.0) - 0.5) * 2.0; return 1.0 - smoothstep(0.03, 0.12, v); }  // cracks, veins
        case 7u: { let g = vec2<f32>(q.x * 10.0 + step(1.0, fract(q.y * 5.0) * 2.0) * 0.5, q.y * 10.0); let f = fract(g) - vec2<f32>(0.5, 0.0);
                   return smoothstep(0.38, 0.5, length(f)); }                                             // scales
        case 9u, 23u: { let row = floor(q.y * 6.0); let g = vec2<f32>(q.x * 3.0 + fract(row * 0.5), q.y * 6.0); let f = abs(fract(g) - 0.5);
                        return smoothstep(0.42, 0.47, max(f.x, f.y)); }                                   // bricks, tiles
        case 10u, 21u: { return smoothstep(0.4, 0.6, fract(length(q) * 9.0 + vnoise(p * 5.0))); }       // rings, swirl
        case 11u, 18u: { return smoothstep(0.42, 0.58, vnoise(p * 7.0) * 0.7 + vnoise(p * 19.0) * 0.3); } // moss, leaves -> blotches
        case 12u, 15u: { let c = floor(p * 6.0 + vnoise(p * 3.0)); return hash3(c); }                    // frost, facets
        case 13u: { return sin(q.y * 40.0 + sin(q.x * 9.0) * 2.0) * 0.5 + 0.5; }                         // ripples
        case 14u: { return 1.0 - smoothstep(0.1, 0.2, abs(vnoise(p * 16.0) - 0.3)); }                    // pores
        case 19u: { return vnoise(vec3<f32>(p.x * 40.0, p.y * 9.0, p.z * 40.0)); }                       // fur
        case 20u: { let g = fract(q * 5.0) - 0.5; let c = floor(q * 5.0); let k = hash3(vec3<f32>(c, 7.0));
                    let d = min(abs(g.x + (k - 0.5) * 0.4), abs(g.y)) ; return (1.0 - smoothstep(0.04, 0.08, d)) * step(max(abs(g.x), abs(g.y)), 0.36); } // runes
        default: { return vnoise(p * 22.0); }
    }
}

fn sd_ellipse(p: vec2<f32>, r: vec2<f32>) -> f32 { let k = length(p / r); return (k - 1.0) * min(r.x, r.y); }

// Returns (coverage, mix towards colour2, extra white). uv is -1..1 on the decal face, y up.
fn decal(shape: u32, uv: vec2<f32>, pr: vec4<f32>, aa: f32) -> vec3<f32> {
    var d = 1.0; var m = 0.0; var w = 0.0;
    switch shape {
        case 1u: { d = length(uv) - 1.0; }
        case 2u, 3u: {
            // eye. pr = look x, look y, lid 0..1, lid tilt
            d = length(uv) - 1.0;
            let lid = mix(1.3, -0.25, pr.z) + pr.w * uv.x * 0.9;
            d = max(d, uv.y - lid);
            let look = pr.xy * 0.3;
            if (shape == 3u) {
                // white with coloured iris: colour2 = white, colour = iris
                let ir = length(uv - look) - 0.62;
                m = smoothstep(-aa, aa, ir);
                let pu = length(uv - look) - 0.3;
                w = -0.75 * (1.0 - smoothstep(-aa, aa, pu));
            }
            let g1 = length(uv - look * 0.5 - vec2<f32>(-0.3, 0.36)) - 0.27;
            let g2 = length(uv - look * 0.5 - vec2<f32>(0.34, -0.3)) - 0.11;
            w = max(w, 1.0 - smoothstep(-aa, aa, min(g1, g2)));
            if (min(g1, g2) < 0.0) { m = 0.0; }
        }
        case 4u: {
            // arc: pr.x curvature (+ = ends up), pr.y thickness
            let y = uv.y - pr.x * (uv.x * uv.x - 0.5) * 0.8;
            let th = 0.12 + pr.y * 0.5;
            d = max(abs(y) - th, abs(uv.x) - 0.92);
            let e = length(vec2<f32>((abs(uv.x) - 0.92) , y)) - th;
            d = min(d, e);
        }
        case 5u: {
            // open mouth: pr.x smile (+) / frown (-) / 0 = round o. colour2 = tongue.
            if (abs(pr.x) < 0.05) { d = length(uv) - 0.95; }
            else {
                let s = sign(pr.x);
                let y = uv.y * s;
                d = max(sd_ellipse(vec2<f32>(uv.x, y - 0.55), vec2<f32>(0.95, 1.5)), y - 0.55);
            }
            m = 1.0 - smoothstep(-aa, aa, length(uv - vec2<f32>(0.1, -0.95)) - 0.75);
        }
        case 6u: { d = -1.0; m = smoothstep(0.25, 1.0, length(uv)); }
        case 7u: {
            // heart
            let p = vec2<f32>(abs(uv.x) * 0.62, uv.y * 0.56 + 0.52);
            if (p.y + p.x > 1.0) { d = length(p - vec2<f32>(0.25, 0.75)) - 0.35355; }
            else { let q = p - vec2<f32>(0.0, 1.0); let k = p - vec2<f32>(0.5 * max(p.x + p.y, 0.0)); d = sqrt(min(dot(q, q), dot(k, k))) * sign(p.x - p.y); }
            d = d * 1.7;
        }
        case 8u: {
            // five-point star
            let an = atan2(uv.x, uv.y); let seg = 6.2831853 / 5.0;
            let a = abs(fract(an / seg + 0.5) - 0.5) * seg;
            let rr = length(uv);
            d = rr * cos(a) + rr * sin(a) * 1.35 - 0.92;
        }
        case 9u: { d = abs(length(uv) - 0.78) - 0.16 - pr.y * 0.2; }
        case 10u: {
            // rune: ring plus three strokes picked by pr.x
            let k = pr.x * 127.0;
            d = abs(length(uv) - 0.84) - 0.07;
            let a1 = k * 0.7; let a2 = k * 1.9 + 2.0;
            let d1 = abs(dot(uv, vec2<f32>(cos(a1), sin(a1)))) - 0.07;
            let d2 = abs(dot(uv - vec2<f32>(0.2, 0.0), vec2<f32>(cos(a2), sin(a2)))) - 0.07;
            let d3 = abs(length(uv - vec2<f32>(0.0, 0.2)) - 0.3) - 0.06;
            d = min(d, max(min(min(d1, d2), d3), length(uv) - 0.62));
        }
        case 11u: { d = max(abs(uv.x) * 1.7 + uv.y - 0.9, -uv.y - 0.9); }
        case 12u: {
            // leaf / drop: pointed at +y
            let p = vec2<f32>(abs(uv.x), uv.y);
            d = max(length(p - vec2<f32>(-0.55, -0.05)) - 1.2, -p.y - 0.95);
        }
        default: { d = max(abs(uv.x), abs(uv.y)) - 1.0; }
    }
    return vec3<f32>(1.0 - smoothstep(-aa, aa, d), m, w);
}

fn dither(px: vec2<f32>) -> f32 { return fract(52.9829189 * fract(dot(floor(px), vec2<f32>(0.06711056, 0.00583715)))); }

fn tonemap(c: vec3<f32>) -> vec3<f32> {
    let x = c * scene.misc.y;
    return clamp(min(x, vec3<f32>(0.8) + 0.2 * (vec3<f32>(1.0) - exp(-(max(x, vec3<f32>(0.8)) - vec3<f32>(0.8)) / 0.2))), vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment fn fs(i: VOut) -> @location(0) vec4<f32> {
    let flags = i.flags;
    let shape = flags & 255u;
    if (i.light.w < 0.999 && dither(i.clip.xy) >= i.light.w) { discard; }
    var albedo = i.color.rgb;
    var alpha = 1.0;
    var white = 0.0;
    if (shape != 0u) {
        if (abs(i.lnorm.z) < 0.5) { discard; }
        let uv = i.uvw.xy * vec2<f32>(sign(i.lnorm.z), 1.0);
        let aa = max(fwidth(uv.x), fwidth(uv.y)) * 0.75 + 1e-4;
        let dc = decal(shape, uv, i.params, aa);
        if (dc.x <= 0.004) { discard; }
        alpha = dc.x;
        albedo = mix(albedo, i.color2.rgb, dc.y);
        if (dc.z > 0.0) { albedo = mix(albedo, vec3<f32>(1.0), dc.z); white = dc.z; } else { albedo *= 1.0 + dc.z; }
    } else {
        let pid = (flags >> 12u) & 31u;
        if (pid != 0u) { albedo = mix(albedo, i.color2.rgb, pattern(pid, i.lpos, i.lnorm) * i.color2.a); }
    }
    let n = normalize(i.normal);
    let dist = length(i.wpos);
    let v = -i.wpos / max(dist, 1e-4);
    let l = scene.sun_dir.xyz;
    let ndl = dot(n, l);
    let fur = f32((flags >> 10u) & 1u);
    // gouache: one soft terminator, cool fill, warm key
    let sh = mix(1.0, sun_shadow(i.wpos, n), 0.9);
    let lit = smoothstep(-0.3 - fur * 0.25, 0.5, ndl) * sh;
    let sky = pow(i.light.x, 1.5);
    let blk = pow(i.light.y, 2.0) * 1.6;
    let amb = mix(scene.bounce_col.rgb, scene.sky_col.rgb, n.y * 0.5 + 0.5) * sky + vec3<f32>(scene.misc.x) * vec3<f32>(0.8, 0.9, 1.3);
    var col = albedo * (scene.sun_col.rgb * lit * sky + amb + scene.block_col.rgb * blk);
    let fres = pow(1.0 - clamp(dot(n, v), 0.0, 1.0), 3.0);
    // a soft edge of light that lifts a body off what stands behind it: the sky's, the lamps', and the sun's when it is behind
    let behind = smoothstep(-0.2, 0.9, dot(-v, l)) * sh;
    col += (albedo * 0.8 + 0.06) * fres * (scene.sky_col.rgb * sky * (0.50 + fur * 0.5) + scene.block_col.rgb * blk * 0.45 + scene.sun_col.rgb * sky * behind * 0.75);
    // fur, ears and wings let some of the light behind them through
    col += albedo * scene.sun_col.rgb * vec3<f32>(1.0, 0.72, 0.5) * sky * sh * max(-ndl, 0.0) * (0.10 + 0.22 * fur);
    if ((flags & (1u << 26u)) != 0u) {
        let hv = normalize(l + v);
        col += scene.sun_col.rgb * sky * pow(max(dot(n, hv), 0.0), 48.0) * 0.6 * step(0.0, ndl) * sh;
    }
    if ((flags & (1u << 11u)) != 0u) { col = albedo; }
    col += albedo * i.light.z * 8.0;
    col = mix(col, max(col, albedo * 0.9), white);
    let flash = f32((flags >> 17u) & 255u) / 255.0;
    col = mix(col, vec3<f32>(1.6, 0.55, 0.45), flash * 0.75);
    let fd = dist * scene.fog_col.a;
    col = mix(scene.fog_col.rgb, col, exp(-fd * fd));
    if (scene.cam_up.w > 0.5) { col = tonemap(col); }
    return vec4<f32>(col, alpha);
}

// Soft blob shadow under each body: instanced flat boxes with shape 1, multiplied into the scene.
@fragment fn fs_blob(i: VOut) -> @location(0) vec4<f32> {
    if (i.lnorm.y < 0.5) { discard; }
    let r = length(i.uvw.xz);
    let a = (1.0 - smoothstep(0.2, 1.0, r)) * i.color.a * i.light.w;
    let fd = length(i.wpos) * scene.fog_col.a;
    return vec4<f32>(vec3<f32>(0.10, 0.12, 0.22), a * exp(-fd * fd));
}
