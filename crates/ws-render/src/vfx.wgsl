// Drawn effects: brush strokes, arcs, sigils that ink themselves, impact bursts, sky marks (entry `vs` / `fs`),
// and marks projected onto whatever the depth buffer holds: telegraphs, shockwaves, splats, cracks (`vs_decal` / `fs_decal`).
// Paint, not glow: flat tones with hard edges, bristle gaps, ink pooling. Output is premultiplied; alpha 0 adds light.
struct U {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    cam_right: vec4<f32>,   // xyz, w = time
    cam_up: vec4<f32>,      // xyz, w = 1 / exposure
    cam_fwd: vec4<f32>,     // xyz, w = gain of added light
    screen: vec4<f32>,      // scene target w, h, 1/w, 1/h
    tone: vec4<f32>,        // x = paint gain, y = fog density, zw unused
    fog: vec4<f32>,         // rgb fog colour, scene linear
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var depth_tex: texture_depth_2d;

const TAU: f32 = 6.2831853;
const INK: vec3<f32> = vec3<f32>(0.0122, 0.0105, 0.0185);

struct VIn {
    @builtin(vertex_index) vi: u32,
    @location(0) a: vec4<f32>,
    @location(1) b: vec4<f32>,
    @location(2) c: vec4<f32>,
    @location(3) p: vec4<f32>,
    @location(4) q: vec4<f32>,
    @location(5) col: vec4<f32>,
    @location(6) col2: vec4<f32>,
    @location(7) k: vec4<u32>,
};
struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) p: vec4<f32>,
    @location(2) @interpolate(flat) q: vec4<f32>,
    @location(3) @interpolate(flat) col: vec4<f32>,
    @location(4) @interpolate(flat) col2: vec4<f32>,
    @location(5) @interpolate(flat) k: vec4<u32>,
    @location(6) @interpolate(flat) t: vec4<f32>,   // head, length in widths, fog, unused
    @location(7) @interpolate(flat) a: vec3<f32>,
    @location(8) @interpolate(flat) b: vec3<f32>,
    @location(9) @interpolate(flat) c: vec3<f32>,
    @location(10) @interpolate(flat) h: f32,
};

fn hash11(x: f32) -> f32 { return fract(sin(x * 127.1 + 3.7) * 43758.5453); }
fn hash21(p: vec2<f32>) -> f32 { var q = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031); q += dot(q, q.yzx + 33.33); return fract((q.x + q.y) * q.z); }
fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p); let f = fract(p); let w = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash21(i), hash21(i + vec2<f32>(1.0, 0.0)), w.x), mix(hash21(i + vec2<f32>(0.0, 1.0)), hash21(i + vec2<f32>(1.0, 1.0)), w.x), w.y);
}
fn to_lin(c: vec3<f32>) -> vec3<f32> { return pow(c, vec3<f32>(2.2)); }
// Scene value that the tonemap curve turns back into `c` (linear display), so paint keeps its colour at any exposure.
fn paint(c: vec3<f32>) -> vec3<f32> {
    // paper stays paper: above this it would feed the bloom and glow
    let y = clamp(c, vec3<f32>(0.0), vec3<f32>(0.72));
    let qa = vec3<f32>(2.51) - y * 2.43; let qb = vec3<f32>(0.03) - y * 0.59;
    let x = (-qb + sqrt(qb * qb + 4.0 * qa * y * 0.14)) / (2.0 * qa);
    return x * u.cam_up.w * u.tone.x;
}

@vertex fn vs(v: VIn) -> VOut {
    var o: VOut;
    var corners = array<vec2<f32>, 6>(vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0));
    let cn = corners[v.vi];
    let kind = v.k.x; let flags = v.k.y;
    var pos = vec3<f32>(0.0);
    o.uv = cn; o.t = vec4<f32>(v.c.w, 1.0, 1.0, 0.0);
    if (kind == 0u) {
        // ribbon from a to b, turned to face the camera around its own axis
        let s = cn.x * 0.5 + 0.5;
        let axis = v.b.xyz - v.a.xyz;
        let len = max(length(axis), 1e-4);
        let w = mix(v.a.w, v.b.w, s);
        let mid = mix(v.a.xyz, v.b.xyz, s);
        var side = cross(axis / len, normalize(mid + vec3<f32>(1e-4)));
        let sl = length(side);
        if (sl < 1e-3) { side = u.cam_right.xyz; } else { side = side / sl; }
        pos = mid + side * cn.y * w;
        o.uv = vec2<f32>(s, cn.y);
        o.t.y = len / max(max(v.a.w, v.b.w), 1e-4);
        o.clip = u.view_proj * vec4<f32>(pos, 1.0);
    } else if (kind == 3u) {
        // sky mark: the whole screen at the far plane, kept only where nothing was drawn
        o.clip = vec4<f32>(cn, 0.0, 1.0);
        pos = vec3<f32>(0.0);
    } else {
        var ext = 1.0;
        if (kind == 1u) { ext = 1.0 + abs(v.p.z) * 1.15; } else if (kind == 2u) { ext = 1.32; }
        var bx = v.b.xyz; var cy = v.c.xyz;
        if ((flags & 4u) != 0u) { bx = u.cam_right.xyz * length(v.b.xyz); cy = u.cam_up.xyz * length(v.c.xyz); }
        pos = v.a.xyz + bx * cn.x * ext + cy * cn.y * ext;
        o.uv = cn * ext;
        o.clip = u.view_proj * vec4<f32>(pos, 1.0);
    }
    let fd = length(pos) * u.tone.y;
    o.t.z = exp(-fd * fd);
    o.p = v.p; o.q = v.q; o.col = vec4<f32>(to_lin(v.col.rgb), v.col.a); o.col2 = vec4<f32>(to_lin(v.col2.rgb), v.col2.a); o.k = v.k;
    o.a = v.a.xyz; o.b = v.b.xyz; o.c = v.c.xyz; o.h = v.a.w;
    return o;
}

// One loaded brush dragged along: `s` runs along the stroke in widths, `v` across it (-1..1), `k` 0 at the tail .. 1 at the head.
// Returns coverage and which of the two tones.
fn brush(s: f32, v: f32, k: f32, dry: f32, seed: f32) -> vec2<f32> {
    let bristle = vnoise(vec2<f32>(s * 0.42 + seed * 37.0, v * 6.5 + seed * 11.0));
    let fine = vnoise(vec2<f32>(s * 1.9 - seed * 5.0, v * 21.0 + seed));
    let n = bristle * 0.68 + fine * 0.32;
    let ragged = (vnoise(vec2<f32>(s * 1.1 + seed * 3.0, sign(v) * 4.0 + seed)) - 0.3) * 0.34;
    let edge = 1.0 - abs(v) - ragged * (1.0 - 0.6 * k);
    // the tail runs dry and the bristles part
    let thr = mix(0.74, -0.3, smoothstep(0.0, 0.5, k)) + dry * 1.25;
    let body = smoothstep(thr - 0.05, thr + 0.05, n + 0.22 * (1.0 - abs(v)));
    let cov = body * smoothstep(0.0, 0.07, edge);
    let tone = smoothstep(0.50, 0.56, n * 0.6 + v * 0.42 + 0.3);
    return vec2<f32>(cov, tone);
}

fn sd_seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> vec2<f32> { let pa = p - a; let ba = b - a; let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0); return vec2<f32>(length(pa - ba * h), h); }
// Circle outline; the pen starts at the top and goes clockwise.
fn sd_circ(p: vec2<f32>, c: vec2<f32>, r: f32) -> vec2<f32> { let d = p - c; return vec2<f32>(abs(length(d) - r), fract(atan2(d.x, d.y) / TAU + 1.0)); }
// Keep the nearest stroke that the pen has already reached: `dh` = (distance, place along the stroke), drawn between t0 and t1.
fn ink(acc: f32, dh: vec2<f32>, t0: f32, t1: f32, t: f32) -> f32 { return min(acc, select(9.0, dh.x, t0 + dh.y * (t1 - t0) <= t)); }
fn rot2(p: vec2<f32>, a: f32) -> vec2<f32> { let c = cos(a); let s = sin(a); return vec2<f32>(p.x * c - p.y * s, p.x * s + p.y * c); }

// The twelve verbs, each a small drawing inside radius 0.6.
fn glyph(p: vec2<f32>, verb: u32, t: f32) -> f32 {
    var d = 9.0;
    switch verb {
        case 0u, 1u: {
            // Raise: a stem and two chevrons pointing up. Lower: the same, pointing down.
            var g = p; if (verb == 1u) { g.y = -g.y; }
            d = ink(d, sd_seg(g, vec2<f32>(0.0, -0.52), vec2<f32>(0.0, 0.5)), 0.0, 0.45, t);
            d = ink(d, sd_seg(g, vec2<f32>(-0.34, 0.16), vec2<f32>(0.0, 0.54)), 0.4, 0.62, t);
            d = ink(d, sd_seg(g, vec2<f32>(0.34, 0.16), vec2<f32>(0.0, 0.54)), 0.5, 0.72, t);
            d = ink(d, sd_seg(g, vec2<f32>(-0.26, -0.16), vec2<f32>(0.0, 0.12)), 0.68, 0.86, t);
            d = ink(d, sd_seg(g, vec2<f32>(0.26, -0.16), vec2<f32>(0.0, 0.12)), 0.78, 1.0, t);
        }
        case 2u: {
            // Give: an open hand, five rays from a low palm
            let c = vec2<f32>(0.0, -0.34);
            d = ink(d, sd_circ(p, c, 0.11), 0.0, 0.25, t);
            for (var i = 0; i < 5; i++) {
                let an = -0.96 + 0.48 * f32(i); let dir = vec2<f32>(sin(an), cos(an));
                d = ink(d, sd_seg(p, c + dir * 0.2, c + dir * (0.78 - 0.1 * abs(f32(i) - 2.0))), 0.2 + 0.13 * f32(i), 0.5 + 0.13 * f32(i), t);
            }
        }
        case 3u: {
            // Steal: a hook that winds inward
            let th = fract(atan2(p.x, p.y) / TAU + 1.0); let r = length(p);
            for (var n = 0; n < 3; n++) {
                let w = (th + f32(n)) / 3.0; let rr = 0.58 - 0.5 * w;
                d = ink(d, vec2<f32>(abs(r - rr), w), 0.0, 0.85, t);
            }
            d = ink(d, sd_seg(p, vec2<f32>(0.0, 0.58), vec2<f32>(-0.2, 0.44)), 0.85, 1.0, t);
        }
        case 4u: {
            // Swap: two halves chasing each other, a dot in each
            let up = sd_circ(p, vec2<f32>(0.0, 0.27), 0.27); let dn = sd_circ(p, vec2<f32>(0.0, -0.27), 0.27);
            d = ink(d, vec2<f32>(select(9.0, up.x, p.x >= 0.0), up.y * 2.0), 0.0, 0.4, t);
            d = ink(d, vec2<f32>(select(9.0, dn.x, p.x <= 0.0), dn.y * 2.0 - 1.0), 0.3, 0.7, t);
            d = ink(d, sd_circ(p, vec2<f32>(0.0, 0.27), 0.05), 0.7, 0.85, t);
            d = ink(d, sd_circ(p, vec2<f32>(0.0, -0.27), 0.05), 0.85, 1.0, t);
            d = ink(d, sd_seg(p, vec2<f32>(0.3, 0.5), vec2<f32>(0.46, 0.3)), 0.6, 0.8, t);
            d = ink(d, sd_seg(p, vec2<f32>(-0.3, -0.5), vec2<f32>(-0.46, -0.3)), 0.7, 0.9, t);
        }
        case 5u: {
            // Fix: a square frame nailed through
            let h = 0.4;
            d = ink(d, sd_seg(p, vec2<f32>(-h, h), vec2<f32>(h, h)), 0.0, 0.2, t); d = ink(d, sd_seg(p, vec2<f32>(h, h), vec2<f32>(h, -h)), 0.15, 0.35, t);
            d = ink(d, sd_seg(p, vec2<f32>(h, -h), vec2<f32>(-h, -h)), 0.3, 0.5, t); d = ink(d, sd_seg(p, vec2<f32>(-h, -h), vec2<f32>(-h, h)), 0.45, 0.65, t);
            d = ink(d, sd_seg(p, vec2<f32>(-0.56, -0.56), vec2<f32>(0.56, 0.56)), 0.6, 0.82, t);
            d = ink(d, sd_seg(p, vec2<f32>(0.56, -0.56), vec2<f32>(-0.56, 0.56)), 0.78, 1.0, t);
        }
        case 6u: {
            // Call: a beacon, rings widening from a dot
            d = ink(d, sd_circ(p, vec2<f32>(0.0), 0.07), 0.0, 0.2, t);
            d = ink(d, sd_circ(p, vec2<f32>(0.0), 0.24), 0.15, 0.5, t);
            let o = sd_circ(p, vec2<f32>(0.0), 0.44);
            d = ink(d, vec2<f32>(select(9.0, o.x, abs(p.x) > 0.16), o.y), 0.4, 0.8, t);
            d = ink(d, sd_seg(p, vec2<f32>(0.0, 0.5), vec2<f32>(0.0, 0.64)), 0.8, 1.0, t);
        }
        case 7u: {
            // Send: an arrow thrown up and away
            d = ink(d, sd_seg(p, vec2<f32>(-0.44, -0.44), vec2<f32>(0.42, 0.42)), 0.0, 0.5, t);
            d = ink(d, sd_seg(p, vec2<f32>(0.42, 0.42), vec2<f32>(0.04, 0.4)), 0.5, 0.7, t);
            d = ink(d, sd_seg(p, vec2<f32>(0.42, 0.42), vec2<f32>(0.4, 0.04)), 0.6, 0.8, t);
            d = ink(d, sd_seg(p, vec2<f32>(-0.5, -0.14), vec2<f32>(-0.26, 0.1)), 0.75, 0.9, t);
            d = ink(d, sd_seg(p, vec2<f32>(-0.14, -0.5), vec2<f32>(0.1, -0.26)), 0.85, 1.0, t);
        }
        case 8u: {
            // Turn: three arms wheeling round
            for (var i = 0; i < 3; i++) {
                let g = rot2(p, f32(i) * TAU / 3.0);
                let o = sd_circ(g, vec2<f32>(0.0, 0.26), 0.26);
                d = ink(d, vec2<f32>(select(9.0, o.x, g.x >= -0.02), o.y * 2.0), 0.3 * f32(i), 0.3 * f32(i) + 0.4, t);
            }
        }
        case 9u: {
            // Reveal: an eye
            let up = sd_circ(p, vec2<f32>(0.0, -0.34), 0.66); let dn = sd_circ(p, vec2<f32>(0.0, 0.34), 0.66);
            d = ink(d, vec2<f32>(select(9.0, up.x, p.y > 0.0), fract(up.y + 0.5)), 0.0, 0.35, t);
            d = ink(d, vec2<f32>(select(9.0, dn.x, p.y < 0.0), dn.y), 0.2, 0.55, t);
            d = ink(d, sd_circ(p, vec2<f32>(0.0), 0.15), 0.5, 0.8, t);
            d = ink(d, sd_circ(p, vec2<f32>(0.0), 0.04), 0.8, 1.0, t);
        }
        case 10u: {
            // Bind: two loops knotted and a bar through them
            d = ink(d, sd_circ(p, vec2<f32>(-0.2, 0.0), 0.3), 0.0, 0.4, t);
            d = ink(d, sd_circ(p, vec2<f32>(0.2, 0.0), 0.3), 0.3, 0.7, t);
            d = ink(d, sd_seg(p, vec2<f32>(-0.58, 0.0), vec2<f32>(0.58, 0.0)), 0.7, 1.0, t);
        }
        default: {
            // Unbind: a ring broken open, the pieces flying
            let o = sd_circ(p, vec2<f32>(0.0), 0.36);
            let gap = abs(fract(o.y * 3.0 + 0.13) - 0.5);
            d = ink(d, vec2<f32>(select(9.0, o.x, gap < 0.36), o.y), 0.0, 0.6, t);
            for (var i = 0; i < 3; i++) {
                let an = (f32(i) + 0.29) * TAU / 3.0; let dir = vec2<f32>(sin(an), cos(an));
                d = ink(d, sd_seg(p, dir * 0.44, dir * 0.62), 0.6 + 0.1 * f32(i), 0.8 + 0.1 * f32(i), t);
            }
        }
    }
    return d;
}
// The form: a mark on the rim.
fn form_mark(p: vec2<f32>, form: u32, t: f32) -> f32 {
    var d = 9.0;
    switch form {
        case 0u: { d = ink(d, sd_circ(p, vec2<f32>(0.0, -0.92), 0.1), 0.5, 0.8, t); }
        case 1u: { d = ink(d, sd_seg(p, vec2<f32>(-0.13, 0.98), vec2<f32>(0.0, 1.24)), 0.5, 0.7, t); d = ink(d, sd_seg(p, vec2<f32>(0.13, 0.98), vec2<f32>(0.0, 1.24)), 0.6, 0.8, t); }
        case 2u: { let an = atan2(p.x, p.y); let seg = TAU / 8.0; let a = (fract(an / seg + 0.5) - 0.5) * seg; let g = vec2<f32>(sin(a), cos(a)) * length(p); d = ink(d, sd_seg(g, vec2<f32>(0.0, 1.0), vec2<f32>(0.0, 1.2)), 0.45, 0.9, t); }
        case 3u: { let o = sd_circ(p, vec2<f32>(0.0), 1.12); d = ink(d, vec2<f32>(select(9.0, o.x, fract(o.y * 16.0) < 0.6), o.y), 0.4, 1.0, t); }
        case 4u: { for (var i = -1; i <= 1; i++) { let x = f32(i) * 0.3; d = ink(d, sd_seg(p, vec2<f32>(x, -1.0 + 0.04 * abs(f32(i))), vec2<f32>(x - 0.04, -1.22)), 0.5 + 0.1 * f32(i + 1), 0.8 + 0.1 * f32(i + 1), t); } }
        case 5u: { d = ink(d, sd_seg(p, vec2<f32>(-0.66, -1.08), vec2<f32>(0.66, -1.08)), 0.5, 0.9, t); d = ink(d, sd_seg(p, vec2<f32>(-0.5, -1.2), vec2<f32>(0.5, -1.2)), 0.7, 1.0, t); }
        case 6u: { d = ink(d, sd_circ(p, vec2<f32>(0.0, 0.0), 0.66), 0.5, 1.0, t); }
        default: { for (var i = 0; i < 3; i++) { let an = f32(i) * TAU / 3.0; d = ink(d, sd_circ(p, vec2<f32>(sin(an), cos(an)) * 1.1, 0.09), 0.5 + 0.12 * f32(i), 0.75 + 0.12 * f32(i), t); } }
    }
    return d;
}
// Whole sigil: two rings, the subject as ticks between them, the verb inside, the form on the rim. Distance to the nearest wet line.
fn sigil(p: vec2<f32>, verb: u32, form: u32, subj: u32, t: f32) -> f32 {
    var d = 9.0;
    d = ink(d, sd_circ(p, vec2<f32>(0.0), 0.94), 0.0, 0.42, t);
    let inner = sd_circ(p, vec2<f32>(0.0), 0.76);
    d = ink(d, vec2<f32>(inner.x, 1.0 - inner.y), 0.12, 0.5, t);
    // subject: its count and cut of tick
    let n = 3.0 + f32(subj % 7u); let style = (subj / 7u) % 3u;
    let an = atan2(p.x, p.y); let seg = TAU / n; let cell = floor(an / seg + 0.5); let a = an - cell * seg;
    let g = vec2<f32>(sin(a), cos(a)) * length(p);
    let order = fract(cell / n + 1.0);
    if (style == 0u) { d = ink(d, sd_seg(g, vec2<f32>(0.0, 0.79), vec2<f32>(0.0, 0.91)), 0.3 + order * 0.4, 0.4 + order * 0.4, t); }
    else if (style == 1u) { d = ink(d, sd_circ(g, vec2<f32>(0.0, 0.85), 0.035), 0.3 + order * 0.4, 0.4 + order * 0.4, t); }
    else { d = ink(d, sd_seg(g, vec2<f32>(-0.05, 0.8), vec2<f32>(0.0, 0.9)), 0.3 + order * 0.4, 0.38 + order * 0.4, t); d = ink(d, sd_seg(g, vec2<f32>(0.05, 0.8), vec2<f32>(0.0, 0.9)), 0.34 + order * 0.4, 0.42 + order * 0.4, t); }
    d = min(d, glyph(p, verb, clamp((t - 0.3) / 0.7, 0.0, 1.0)));
    d = min(d, form_mark(p, form, t));
    return d;
}
// Sigil as paint: line coverage and the faint wash inside the ring.
fn sigil_paint(uv: vec2<f32>, p: vec4<f32>, t: f32, dissolve: f32, seed: f32, aa: f32) -> vec2<f32> {
    let wob = vec2<f32>(vnoise(uv * 2.6 + seed * 9.0), vnoise(uv * 2.6 + 31.0 - seed * 5.0)) - 0.5;
    let pp = uv + wob * 0.045;
    let d = sigil(pp, u32(p.x + 0.5), u32(p.y + 0.5), u32(p.z + 0.5), t);
    let lw = 0.03 * (0.7 + 0.75 * vnoise(pp * 8.0 + seed * 3.0));
    var line = 1.0 - smoothstep(lw - aa, lw + aa, d);
    let grain = vnoise(pp * 26.0 + seed * 17.0);
    line *= smoothstep(dissolve * 1.25 - 0.12, dissolve * 1.25 + 0.02, grain + 0.12 * (1.0 - dissolve));
    let r = length(pp);
    let wash = (1.0 - smoothstep(0.92, 0.94, r)) * smoothstep(0.35, 1.0, t) * (0.55 + 0.45 * vnoise(pp * 3.2 + seed)) * (1.0 - dissolve);
    return vec2<f32>(line, wash);
}

struct Paint { rgb: vec3<f32>, a: f32, add: f32 };

@fragment fn fs(i: VOut) -> @location(0) vec4<f32> {
    let kind = i.k.x; let flags = i.k.y; let seed = f32(i.k.z) / 255.0;
    let head = i.t.x; let tail = i.q.x; let dry = i.q.y;
    let aa = max(fwidth(i.uv.x), fwidth(i.uv.y)) + 1e-4;
    var cov = 0.0; var rgb = i.col.rgb; var lit = 0.0;
    if (kind == 0u) {
        // ---- ribbon ----
        let s = i.uv.x; var v = i.uv.y;
        if (s > head || s < tail) { discard; }
        // place along the whole stroke (a path is many ribbons end to end): 0 at the tail, 1 at the head
        let k = clamp(i.q.w + s * i.p.w, 0.0, 1.0);
        let len = i.t.y;
        let su = i.q.z + s * len * 2.0;
        if (i.p.x > 0.0) { v += (vnoise(vec2<f32>(su * 0.9, seed * 40.0 + floor(u.cam_right.w * 24.0) * 7.0)) - 0.5) * i.p.x * 2.0; }
        if (i.p.y > 0.0) { v += sin(su * 0.7 + u.cam_right.w * 6.0 + seed * 20.0) * i.p.y; }
        // taper both ends of the whole stroke when it stands alone
        // thin where the brush lifts off, full behind the head, a rounded nose
        let tip = pow(smoothstep(0.0, 0.55, k), 0.7) * (1.0 - 0.55 * smoothstep(0.88, 1.0, k));
        v = v / max(tip, 0.05);
        if (abs(v) > 1.0) { discard; }
        let b = brush(su, v, mix(k, 1.0, i.p.z), dry, seed);
        cov = b.x;
        rgb = mix(i.col.rgb, i.col2.rgb, b.y);
        rgb = mix(rgb, INK, smoothstep(0.82, 0.9, abs(v)) * 0.55 * (1.0 - b.y));
    } else if (kind == 1u) {
        // ---- arc: a crescent swept through angle p.x .. p.y ----
        let r = length(i.uv); let ang = atan2(i.uv.y, i.uv.x);
        let span = i.p.y - i.p.x;
        var d = ang - i.p.x; d = d - TAU * floor(d / TAU);
        if (span < 0.0) { d = d - TAU; }
        let s = d / span;
        if (s > head || s < tail || s > 1.0) { discard; }
        let k = (s - tail) / max(head - tail, 1e-3);
        let width = abs(i.p.z);
        var prof = 1.0;
        if (i.p.w < 0.5) { prof = pow(k, 0.5) * sqrt(clamp((1.0 - k) * 9.0, 0.0, 1.0)) * (0.35 + 0.65 * smoothstep(0.0, 0.3, s)); }
        let th = width * prof;
        // the blade's outer edge is the true circle; the paint is laid inside it
        let v = (r - 1.0 + th * 0.2) / max(th, 1e-4);
        if (abs(v) > 1.0) { discard; }
        let su = s * abs(span) / max(width, 1e-3) * 1.6;
        let b = brush(su, v, select(k, 0.75, i.p.w > 0.5), dry, seed);
        cov = b.x;
        if (i.p.w > 1.5) { cov *= step(fract(s * i.p.w * 3.0), 0.62); }
        rgb = mix(i.col.rgb, i.col2.rgb, b.y);
        rgb = mix(rgb, INK, smoothstep(0.7, 0.86, v) * 0.7);
    } else if (kind == 2u) {
        // ---- sigil ----
        let sp = sigil_paint(i.uv, i.p, head, dry, seed, aa);
        cov = max(sp.x, sp.y * i.col2.a * 0.3);
        rgb = mix(i.col2.rgb, i.col.rgb, clamp(sp.x / max(cov, 1e-4), 0.0, 1.0));
    } else if (kind == 4u) {
        // ---- burst: an ink star that opens ----
        let r = length(i.uv); let ang = atan2(i.uv.y, i.uv.x) + seed * 9.0;
        let n = max(i.p.x, 3.0);
        let cell = ang / TAU * n; let id = floor(cell); let f = abs(fract(cell) - 0.5) * 2.0;
        let hsh = hash11(id + seed * 91.0);
        let len = mix(0.42, 1.0, hsh * hsh);
        let hole = i.p.y * (0.55 + 0.45 * hash11(id * 3.1 + 7.0));
        let rr = r / len;
        let wd = (1.0 - rr) * (0.55 + 0.4 * hsh);
        let spike = smoothstep(0.0, aa * n * 0.6 + 0.03, wd - f) * step(hole, rr) * step(rr, 1.0);
        let core = 1.0 - smoothstep(i.p.z - aa, i.p.z + aa, r + (vnoise(vec2<f32>(ang * 3.0, seed * 5.0)) - 0.5) * 0.12);
        cov = max(spike, core * step(i.p.y, 0.5));
        rgb = mix(i.col.rgb, i.col2.rgb, max(core, step(rr, 0.42 + hole * 0.4) * (1.0 - step(i.p.y, 0.02)) * 0.0));
        rgb = mix(rgb, i.col2.rgb, step(rr, i.p.w));
    } else {
        // ---- sky mark: a sigil the size of the weather, with the sky drawn toward it ----
        let ndc = vec2<f32>(i.clip.x * u.screen.z * 2.0 - 1.0, 1.0 - i.clip.y * u.screen.w * 2.0);
        let hp = u.inv_view_proj * vec4<f32>(ndc, 0.5, 1.0);
        let dir = normalize(hp.xyz / hp.w);
        let n = normalize(i.a);
        let dn = dot(dir, n);
        if (dn < 0.05) { discard; }
        let bx = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), n) + vec3<f32>(1e-4, 0.0, 0.0)); let by = cross(n, bx);
        let pl = vec2<f32>(dot(dir, bx), dot(dir, by)) / dn / max(i.p.w, 0.05);
        let r = length(pl);
        let sp = sigil_paint(rot2(pl, i.q.z), i.p, head, dry, seed, aa * 3.0 + 0.004);
        // bands of brushed cloud pulled round the mark
        let an = atan2(pl.y, pl.x);
        let swirl = vnoise(vec2<f32>(an * 2.5 + log(r + 0.3) * 4.0 - u.cam_right.w * 0.35 + seed * 9.0, r * 1.6 - u.cam_right.w * 0.2));
        let streak = vnoise(vec2<f32>(an * 9.0 + seed * 3.0, r * 0.7 - u.cam_right.w * 0.5));
        let reach = smoothstep(7.0, 1.2, r) * smoothstep(0.9, 1.5, r);
        let band = smoothstep(0.52, 0.6, swirl * 0.7 + streak * 0.3) * reach * head * (1.0 - dry);
        let wash = (1.0 - smoothstep(1.0, 6.0, r)) * 0.4 * head * (1.0 - dry);
        cov = max(max(sp.x, band * 0.8), max(wash, sp.y * 0.5));
        rgb = mix(i.col2.rgb, i.col.rgb, max(sp.x, band * 0.6));
        let c = paint(rgb) * cov * i.col.a;
        return vec4<f32>(c, cov * i.col.a);
    }
    let a = cov * i.col.a;
    if (a <= 0.004) { discard; }
    if ((flags & 1u) != 0u) { return vec4<f32>(paint(rgb) * a * u.cam_fwd.w * i.t.z, 0.0); }
    let c = mix(u.fog.rgb, paint(rgb), i.t.z);
    return vec4<f32>(c * a, a);
}

// ---------- marks on the ground ----------
fn cube_corner(vi: u32) -> vec3<f32> {
    var idx = array<u32, 36>(0u, 2u, 3u, 0u, 3u, 1u, 4u, 5u, 7u, 4u, 7u, 6u, 0u, 1u, 5u, 0u, 5u, 4u, 2u, 7u, 3u, 2u, 6u, 7u, 0u, 4u, 6u, 0u, 6u, 2u, 1u, 3u, 7u, 1u, 7u, 5u);
    let i = idx[vi];
    return vec3<f32>(f32(i & 1u), f32((i >> 1u) & 1u), f32((i >> 2u) & 1u)) * 2.0 - 1.0;
}
@vertex fn vs_decal(v: VIn) -> VOut {
    var o: VOut;
    let cn = cube_corner(v.vi);
    let up = normalize(cross(v.c.xyz, v.b.xyz));
    let pos = v.a.xyz + v.b.xyz * cn.x + up * cn.y * v.a.w + v.c.xyz * cn.z;
    o.clip = u.view_proj * vec4<f32>(pos, 1.0);
    o.uv = cn.xz;
    o.p = v.p; o.q = v.q; o.col = vec4<f32>(to_lin(v.col.rgb), v.col.a); o.col2 = vec4<f32>(to_lin(v.col2.rgb), v.col2.a); o.k = v.k;
    let fd = length(v.a.xyz) * u.tone.y;
    o.t = vec4<f32>(v.c.w, 1.0, exp(-fd * fd), 0.0);
    o.a = v.a.xyz; o.b = v.b.xyz; o.c = v.c.xyz; o.h = v.a.w;
    return o;
}
// Voronoi edges: distance to the nearest cell border, for cracks.
fn crack_d(p: vec2<f32>) -> f32 {
    let ip = floor(p); let fp = fract(p);
    var f1 = 9.0; var f2 = 9.0;
    for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
        let g = vec2<f32>(f32(x), f32(y));
        let o = vec2<f32>(hash21(ip + g), hash21(ip + g + 17.3));
        let d = length(g + o - fp);
        if (d < f1) { f2 = f1; f1 = d; } else if (d < f2) { f2 = d; }
    } }
    return f2 - f1;
}
@fragment fn fs_decal(i: VOut) -> @location(0) vec4<f32> {
    let kind = i.k.x; let flags = i.k.y; let seed = f32(i.k.z) / 255.0;
    let dz = textureLoad(depth_tex, vec2<i32>(i.clip.xy), 0);
    if (dz <= 0.0) { discard; }
    let ndc = vec2<f32>(i.clip.x * u.screen.z * 2.0 - 1.0, 1.0 - i.clip.y * u.screen.w * 2.0);
    let hp = u.inv_view_proj * vec4<f32>(ndc, dz, 1.0);
    let rel = hp.xyz / hp.w - i.a;
    let up = normalize(cross(i.c, i.b));
    // marks lie on the ground: they do not climb walls or paint the people standing in them
    let face = cross(dpdx(rel), dpdy(rel)); let flat_on = abs(dot(face, up)) / max(length(face), 1e-9);
    if (kind != 4u && flat_on < 0.45) { discard; }
    let l = vec3<f32>(dot(rel, i.b) / dot(i.b, i.b), dot(rel, up) / max(i.h, 1e-3), dot(rel, i.c) / dot(i.c, i.c));
    if (max(abs(l.x), max(abs(l.y), abs(l.z))) > 1.0) { discard; }
    let uv = l.xz; let r = length(uv);
    let prog = i.t.x; let dry = i.q.y;
    let size = length(i.b);
    let aa = 0.02 / max(size, 0.25) + 0.004;
    var cov = 0.0; var rgb = i.col.rgb;
    let edge_fade = 1.0 - smoothstep(0.7, 1.0, abs(l.y));
    if (kind == 4u) {
        // ---- cracks on a block: pick the face, grow from its middle ----
        let al = abs(l);
        var f = l.xz; var depth_in = 1.0 - al.y;
        if (al.x > al.y && al.x > al.z) { f = l.zy; depth_in = 1.0 - al.x; } else if (al.z > al.y) { f = l.xy; depth_in = 1.0 - al.z; }
        if (depth_in > 0.12) { discard; }
        let g = f * 2.3 + vec2<f32>(seed * 7.0, seed * 3.0);
        let e = crack_d(g + (vnoise(g * 3.0) - 0.5) * 0.25);
        let reach = prog * 1.75 - length(f - (i.p.yz)) * 0.9;
        let wdt = 0.035 + 0.07 * clamp(reach, 0.0, 1.0);
        cov = (1.0 - smoothstep(wdt * 0.5, wdt, e)) * smoothstep(0.0, 0.25, reach);
        // the fresh blow: pale chipped rim that fades
        let hit = i.p.x * (1.0 - smoothstep(0.0, 0.5, length(f - i.p.yz) - 0.1));
        let chips = smoothstep(wdt, wdt * 2.2, e) * (1.0 - smoothstep(wdt * 2.2, wdt * 3.4, e)) * smoothstep(0.1, 0.4, reach) * 0.5;
        rgb = mix(i.col.rgb, i.col2.rgb, clamp(chips / max(cov + chips, 1e-3) + hit * 0.5, 0.0, 1.0));
        cov = max(cov, chips) * (0.75 + 0.25 * prog) + hit * 0.16;
    } else if (kind == 3u) {
        // ---- splat: what the blow or the spell leaves behind ----
        let an = atan2(uv.y, uv.x);
        let lobes = vnoise(vec2<f32>(an * 2.2 + seed * 31.0, seed * 7.0)) * 0.34 + pow(vnoise(vec2<f32>(an * 7.0, seed * 13.0)), 3.0) * i.p.x;
        let body = 1.0 - smoothstep(-0.03, 0.03, r - (0.42 + lobes) * prog);
        let drops = step(0.83, vnoise(uv * 7.0 + seed * 19.0)) * (1.0 - smoothstep(0.5, 0.98, r)) * step(r, prog * 1.1);
        let grain = vnoise(uv * 13.0 + seed * 5.0);
        cov = max(body, drops) * smoothstep(dry * 1.3 - 0.15, dry * 1.3 + 0.05, grain + 0.15);
        rgb = mix(i.col.rgb, i.col2.rgb, smoothstep(0.45, 0.5, vnoise(uv * 3.0 - seed * 9.0)) * i.p.y);
    } else if (kind == 5u) {
        // ---- shockwave ring: brushed, with spokes thrown ahead of it ----
        let an = atan2(uv.y, uv.x);
        let width = i.p.x;
        let v = (r - (1.0 - width)) / max(width, 1e-3) * 2.0 - 1.0;
        let b = brush(an * 2.6 / max(width, 0.02), clamp(v, -1.0, 1.0), 0.8, dry, seed);
        let spokes = step(0.62, vnoise(vec2<f32>(an * 14.0, seed * 3.0))) * smoothstep(1.0 - width * 3.0, 1.0 - width, r) * step(r, 1.0 - width) * i.p.y * (1.0 - dry);
        cov = max(b.x * step(abs(v), 1.0), spokes);
        rgb = mix(i.col.rgb, i.col2.rgb, b.y);
    } else if (kind == 6u) {
        // ---- sigil laid on the ground ----
        let sp = sigil_paint(rot2(uv * 1.32, i.q.z), i.p, prog, dry, seed, aa * 1.5);
        cov = max(sp.x, sp.y * i.col2.a * 0.35);
        rgb = mix(i.col2.rgb, i.col.rgb, clamp(sp.x / max(cov, 1e-4), 0.0, 1.0));
    } else {
        // ---- telegraph: disc / ring (0), cone (1), lane (2) ----
        var inside = 0.0; var rim = 9.0; var fill = 0.0; var along = r;
        let an = atan2(uv.y, uv.x);
        if (kind == 0u) {
            let inner = i.p.x;
            inside = step(r, 1.0) * step(inner, r);
            rim = min(abs(r - 0.96), select(9.0, abs(r - inner - 0.03), inner > 0.01));
            along = (r - inner) / max(1.0 - inner, 1e-3);
        } else if (kind == 1u) {
            let half = i.p.x;
            inside = step(r, 1.0) * step(abs(an), half);
            let side = abs(abs(an) - half) * r;
            rim = min(select(9.0, abs(r - 0.96), abs(an) < half), select(9.0, side, r < 0.98));
        } else {
            // lane runs from x = -1 to +1
            inside = 1.0;
            rim = min(1.0 - abs(uv.y), 1.0 - abs(uv.x)) - 0.04;
            rim = abs(rim);
            along = uv.x * 0.5 + 0.5;
        }
        // the wash floods outward as the blow nears; hatched like a quick brush fill
        let hatch_dir = rot2(uv, 0.6 + seed * 3.0);
        let hatch = smoothstep(0.3, 0.42, vnoise(vec2<f32>(hatch_dir.x * 2.0 * size + seed * 9.0, hatch_dir.y * 22.0 * size)));
        fill = inside * step(along, prog) * (0.34 + 0.36 * hatch + 0.3 * i.p.y);
        // a bright front runs ahead of the flood
        let front = inside * (1.0 - smoothstep(0.0, 0.07, abs(along - prog))) * step(prog, 0.995);
        let lw = (0.028 + 0.02 * vnoise(vec2<f32>(an * 5.0 + uv.x * 3.0, seed * 11.0))) * (1.0 + i.p.y * 1.2) / max(size * 0.55, 0.6);
        let line = (1.0 - smoothstep(lw, lw + aa * 1.5, rim)) * step(vnoise(vec2<f32>(an * 9.0 + uv.x * 7.0 + uv.y * 5.0, seed * 5.0)), 0.9);
        var chev = 0.0;
        if (kind == 2u) { let c = fract(uv.x * 2.0 - abs(uv.y) * 0.6 - u.cam_right.w * 1.6); chev = step(c, 0.16) * step(abs(uv.y), 0.8) * 0.5; }
        cov = max(max(fill, line), max(front * 0.9, chev * inside));
        rgb = mix(i.col2.rgb, i.col.rgb, max(line, front));
        rgb = mix(rgb, vec3<f32>(1.0, 0.97, 0.9), i.p.y * 0.55 * inside);
        cov *= 1.0 - dry;
    }
    let a = cov * i.col.a * edge_fade;
    if (a <= 0.004) { discard; }
    if ((flags & 1u) != 0u) { return vec4<f32>(paint(rgb) * a * u.cam_fwd.w * i.t.z, 0.0); }
    let c = mix(u.fog.rgb, paint(rgb), i.t.z);
    return vec4<f32>(c * a, a);
}
