// The whole interface in one instanced draw. Plain style: rounded boxes, shadows, glass, glyphs, icons, images, previews.
// Valley style (docs/ART_UI.md, docs/build/ui-materials.md): sheets of paper, leather, canvas, wood, stone, hide, brass, cloth,
// ink strokes, blots, wax seals, turned glyphs, vignettes. Everything is generated from noise and lit from the upper left.
// Positions are device pixels, origin top-left; material maths runs in the item's own canvas points so nothing swims.
// Output is premultiplied linear colour for an sRGB target.
struct Ui { size: vec4<f32>, misc: vec4<f32>, };   // size: xy target px, z 1 = sRGB target, w time.  misc: x px per pt
@group(0) @binding(0) var<uniform> U: Ui;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var glyphs: texture_2d<f32>;
@group(0) @binding(3) var glyphs2: texture_2d<f32>;
@group(0) @binding(4) var icons: texture_2d<f32>;
@group(0) @binding(5) var people: texture_2d<f32>;
@group(0) @binding(6) var backdrop: texture_2d<f32>;
@group(1) @binding(0) var image: texture_2d<f32>;

struct VIn {
    @builtin(vertex_index) vi: u32,
    @location(0) rect: vec4<f32>,     // centre xy, drawn half size xy (px, before rot and transform)
    @location(1) clip: vec4<f32>,
    @location(2) a: vec4<f32>,
    @location(3) params: vec4<f32>,
    @location(4) b: vec4<f32>,
    @location(5) xf0: vec4<f32>,      // m0 m1 m2 m3
    @location(6) xf1: vec4<f32>,      // m4 m5 (px), cos rot, sin rot
    @location(7) cols: vec4<u32>,     // colour, colour2 or seed, colour3 or bits, kind
};
struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) p: vec2<f32>,                      // px from the rect centre, in the item's own frame
    @location(1) uv: vec2<f32>,
    @location(2) @interpolate(flat) half: vec2<f32>,
    @location(3) @interpolate(flat) clip: vec4<f32>,
    @location(4) @interpolate(flat) params: vec4<f32>,
    @location(5) @interpolate(flat) cols: vec4<u32>,
    @location(6) t: vec2<f32>,
    @location(7) @interpolate(flat) a: vec4<f32>,
    @location(8) @interpolate(flat) b: vec4<f32>,
};

@vertex fn vs(v: VIn) -> VOut {
    var o: VOut;
    var corners = array<vec2<f32>, 6>(vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0));
    let c = corners[v.vi];
    let l = (c * 2.0 - 1.0) * v.rect.zw;
    // rot is clockwise on a y-down screen
    let r = vec2<f32>(l.x * v.xf1.z - l.y * v.xf1.w, l.x * v.xf1.w + l.y * v.xf1.z) + v.rect.xy;
    let px = vec2<f32>(v.xf0.x * r.x + v.xf0.z * r.y + v.xf1.x, v.xf0.y * r.x + v.xf0.w * r.y + v.xf1.y);
    o.pos = vec4<f32>(px.x / U.size.x * 2.0 - 1.0, 1.0 - px.y / U.size.y * 2.0, 0.0, 1.0);
    o.p = l;
    o.uv = mix(v.a.xy, v.a.zw, c);
    o.half = v.rect.zw;
    o.clip = v.clip; o.params = v.params; o.cols = v.cols; o.t = c; o.a = v.a; o.b = v.b;
    return o;
}

fn unpack(u: u32) -> vec4<f32> { return vec4<f32>(f32(u & 255u), f32((u >> 8u) & 255u), f32((u >> 16u) & 255u), f32(u >> 24u)) / 255.0; }
fn lin(c: vec3<f32>) -> vec3<f32> { return select(c, pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2)), U.size.z > 0.5); }
fn hex(c: u32) -> vec3<f32> { return vec3<f32>(f32((c >> 16u) & 255u), f32((c >> 8u) & 255u), f32(c & 255u)) / 255.0; }
// Blending happens in linear light, which makes dark tints look thinner than designed; thicken them to match.
fn fix_alpha(c: vec4<f32>) -> f32 { let l = dot(c.rgb, vec3<f32>(0.3, 0.6, 0.1)); return mix(1.0 - pow(1.0 - c.a, 2.2), c.a, clamp(l * 1.5, 0.0, 1.0)); }
fn premul(c: vec3<f32>, a: f32) -> vec4<f32> { let fa = fix_alpha(vec4<f32>(c, clamp(a, 0.0, 1.0))); return vec4<f32>(lin(c) * fa, fa); }
fn over(top: vec4<f32>, under: vec4<f32>) -> vec4<f32> { return top + under * (1.0 - top.a); }

// Superellipse (n = 5) rounded rectangle; r0 is the visual corner radius. Fully round shapes (pills, dots) stay circular.
fn sd_box(p: vec2<f32>, half: vec2<f32>, r0: f32) -> f32 {
    let m0 = min(half.x, half.y);
    let t = clamp((m0 - r0) / max(r0, 1e-3) * 2.0, 0.0, 1.0);
    let n = mix(2.0, 5.0, t);
    let r = min(r0 * mix(1.0, 1.18, t), m0);
    let q = abs(p) - half + vec2<f32>(r);
    let m = max(q, vec2<f32>(0.0));
    let k = m / max(r, 1e-4);
    let corner = pow(pow(k.x, n) + pow(k.y, n), 1.0 / n) * r;
    return corner + min(max(q.x, q.y), 0.0) - r;
}
fn sd_round(p: vec2<f32>, half: vec2<f32>, r: f32) -> f32 { let q = abs(p) - half + vec2<f32>(r); return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r; }
// Outward unit normal of the rounded box at p.
fn box_normal(p: vec2<f32>, half: vec2<f32>, r: f32) -> vec2<f32> {
    let q = abs(p) - half + vec2<f32>(r); let s = sign(p + vec2<f32>(1e-5));
    if (q.x > 0.0 && q.y > 0.0) { return normalize(q) * s; }
    if (q.x > q.y) { return vec2<f32>(s.x, 0.0); }
    return vec2<f32>(0.0, s.y);
}

// ---- noise in local points ----
fn hash2(p: vec2<f32>) -> f32 { var q = fract(vec3<f32>(p.x, p.y, p.x) * vec3<f32>(0.1031, 0.1030, 0.0973)); q += dot(q, q.yzx + 33.33); return fract((q.x + q.y) * q.z); }
fn hash1(x: f32) -> f32 { return fract(sin(x * 127.1 + 311.7) * 43758.5453); }
fn vnoise(p: vec2<f32>) -> f32 { let i = floor(p); let f = fract(p); let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash2(i), hash2(i + vec2<f32>(1.0, 0.0)), u.x), mix(hash2(i + vec2<f32>(0.0, 1.0)), hash2(i + vec2<f32>(1.0, 1.0)), u.x), u.y); }
fn fbm(p: vec2<f32>) -> f32 { return (vnoise(p) * 0.5 + vnoise(p * 2.0 + vec2<f32>(17.0, 9.0)) * 0.25 + vnoise(p * 4.0 + vec2<f32>(3.0, 41.0)) * 0.125 + vnoise(p * 8.0 + vec2<f32>(29.0, 5.0)) * 0.0625) / 0.9375; }
fn cell1(p: vec2<f32>) -> f32 { let i = floor(p); let f = fract(p); var d = 9.0;
    for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) { let g = vec2<f32>(f32(x), f32(y)); let o = vec2<f32>(hash2(i + g), hash2(i + g + vec2<f32>(57.0, 113.0))); d = min(d, length(g + o - f)); } }
    return d; }
fn seed_off(seed: u32) -> vec2<f32> { return vec2<f32>(f32(seed & 1023u), f32((seed >> 10u) & 1023u)) * 1.37; }
const L: vec2<f32> = vec2<f32>(-0.52999894, -0.8479983);   // towards the light, y down

// ---- sheet ----
// Which side of the box p is nearest to: bit 0 top, 1 right, 2 bottom, 3 left.
fn side_bit(p: vec2<f32>, h: vec2<f32>) -> u32 { if (h.x - abs(p.x) < h.y - abs(p.y)) { return select(8u, 2u, p.x > 0.0); } return select(1u, 4u, p.y > 0.0); }
fn edge_offset(edge: u32, p: vec2<f32>, h: vec2<f32>, sides: u32, n: vec2<f32>) -> f32 {
    let sb = side_bit(p, h);
    if ((sides & sb) == 0u && edge != 6u) { return 0.0; }
    let u = select(p.y, p.x, (sb & 5u) != 0u) + n.x;
    switch edge {
        case 1u: { return 1.2 * (2.0 * fbm(p * 0.35 + n) - 1.0); }
        case 2u: { return 2.6 * (2.0 * fbm(p * 0.22 + n) - 1.0) + 0.8 * (2.0 * vnoise(p * 1.3 + n) - 1.0); }
        case 3u: { return 4.5 * (2.0 * abs(fract(u * 0.09 + vnoise(vec2<f32>(u * 0.05, n.y))) - 0.5) - 0.5) + 1.5 * (2.0 * vnoise(vec2<f32>(u * 0.6, n.y)) - 1.0); }
        case 5u: { return max(0.0, 12.0 * (vnoise(vec2<f32>(u * 0.11, n.y)) - 0.62)); }
        case 6u: { if ((sides & 4u) == 0u) { return 0.0; } return max(0.0, (p.y - (h.y - 1.2 * h.x * (1.0 - abs(p.x) / h.x))) * 0.75 + (h.y - abs(p.y)) * 0.0) * step(0.0, p.y); }
        case 7u: { let e = min(h.x - abs(p.x), h.y - abs(p.y)); let w = (fract((u - n.x) / 4.5) - 0.5) * 4.5; return max(0.0, 1.1 - length(vec2<f32>(w, e))) * 2.0; }
        default: { return 0.0; }
    }
}
fn sheet_d(p: vec2<f32>, h: vec2<f32>, r: f32, edge: u32, sides: u32, n: vec2<f32>) -> f32 {
    let d0 = sd_round(p, h, r);
    if (edge == 0u || edge == 4u || d0 < -9.0) { return d0; }
    return d0 + edge_offset(edge, p, h, sides, n);
}
fn albedo(stuff: u32, p: vec2<f32>, h: vec2<f32>, n: vec2<f32>, d0: f32) -> vec3<f32> {
    let q = p + n;
    switch stuff {
        case 0u: {
            let f = 0.5 * fbm(q * 0.9) + 0.5 * vnoise(vec2<f32>(q.x * 0.15, q.y * 2.2));
            var c = hex(0xEFE6D2u) * (1.0 + 0.035 * (2.0 * f - 1.0)) * (1.0 + 0.03 * (2.0 * fbm(q * 0.03) - 1.0));
            if (hash2(floor(q * 0.7)) > 0.985) { c *= 0.94; }
            return c;
        }
        case 1u: {
            var c = hex(0x5A2E22u);
            if (cell1(q * 0.55) < 0.18) { c *= 0.82; }
            c *= 1.0 + 0.10 * (1.0 - 2.0 * abs(2.0 * fbm(q * 0.05) - 1.0));
            let corner = length(max(abs(p) - h + vec2<f32>(14.0), vec2<f32>(0.0)));
            let worn = max(clamp(corner / 14.0, 0.0, 1.0), clamp(1.0 + d0 / 3.0, 0.0, 1.0));
            return mix(c, hex(0x9A6A4Eu), 0.35 * worn * vnoise(q * 0.3));
        }
        case 2u: {
            let w = 0.90 + 0.14 * (0.5 + 0.5 * sin(3.14159 * q.x / 0.8) * sin(3.14159 * q.y / 0.8));
            return hex(0xCDBE9Cu) * w * (1.0 + 0.05 * (2.0 * vnoise(vec2<f32>(q.x * 0.08, q.y * 1.5)) - 1.0));
        }
        case 3u: {
            let g = fbm(vec2<f32>(q.x * 0.02, q.y * 0.6));
            var c = hex(0xB58D5Cu) * (0.92 + 0.08 * sin((q.y + 8.0 * g) * 0.9));
            c *= 1.0 - 0.02 * step(0.92, fract((q.x + q.y) / 9.0));
            return c * (1.0 + 0.05 * (2.0 * vnoise(vec2<f32>(q.x * 0.006, q.y * 0.05)) - 1.0));
        }
        case 4u: {
            var c = hex(0x5B6166u) * (1.0 + 0.08 * (2.0 * fbm(q * 0.08) - 1.0)) * (1.0 + 0.05 * (2.0 * vnoise(q * 1.7) - 1.0));
            let s = vnoise(vec2<f32>(q.x * 0.03, q.y * 0.9));
            return c * (1.0 + 0.12 * smoothstep(0.82, 0.9, s));
        }
        case 5u: {
            var c = mix(hex(0xD9C49Au), hex(0xC2A878u), fbm(q * 0.02));
            c *= 1.0 - 0.12 * clamp(1.0 + d0 / 20.0, 0.0, 1.0);
            return c * (1.0 - 0.03 * step(0.8, vnoise(q * 1.9)));
        }
        case 6u: {
            var c = hex(0xB8923Au) * (1.0 + 0.10 * (2.0 * vnoise(vec2<f32>(q.x * 0.05, q.y * 3.0)) - 1.0));
            let band = (p.x / max(h.x, 1.0) + p.y / max(h.y, 1.0)) * 0.5;
            return c * (1.0 + 0.35 * smoothstep(-0.2, -0.55, band) * smoothstep(-0.95, -0.6, band));
        }
        default: {
            let s = sin(3.14159 * (p.x / (2.0 * max(h.x, 1.0)) + 0.5));
            return vec3<f32>(1.0) * (0.85 + 0.25 * s * s) * (1.0 - 0.03 * step(0.5, fract(q.y / 0.8)));
        }
    }
}
fn sheet(i: VOut) -> vec4<f32> {
    let sc = U.misc.x;
    let p = i.p / sc;
    let h = i.a.xy; let lift = i.a.z; let thick = i.a.w;
    let radius = i.params.x; let curl = i.params.y;
    let stuff = u32(i.params.z); let edge = u32(i.params.w);
    let sides = u32(i.b.x);
    let seed = i.cols.y;
    let n = seed_off(seed);
    let tint = unpack(i.cols.x);
    let d0 = sd_round(p, h, radius);
    let d = sheet_d(p, h, radius, edge, sides, n);
    var a = clamp(0.5 - d * sc, 0.0, 1.0);
    if (edge == 1u) { a = clamp(0.5 - d, 0.0, 1.0); if (d > -1.5) { a *= smoothstep(0.15, 0.55, vnoise((p + n) * 1.6) + clamp(-d / 1.5, 0.0, 1.0) * 0.6); } }
    var out = vec4<f32>(0.0);
    if (a < 0.999) {
        // contact shadow, then the visible side of a thick slab
        if (lift > 0.0 || thick > 0.0) {
            let corner = smoothstep(2.0 - 0.6 * curl - 0.4, 2.0, p.x / h.x + p.y / h.y) * curl;
            let lf = lift + 4.0 * corner;
            let sh = vec2<f32>(0.4 * lf + 0.45 * thick, 0.8 * lf + thick);
            let blur = 1.0 + 0.9 * lf;
            let ds = sd_round(p - sh, h, radius);
            out = premul(hex(0x1A120Au), select(0.30, 0.40, lift > 6.0) * (1.0 - smoothstep(-blur, blur, ds)));
        }
        if (thick > 0.0) {
            let dir = vec2<f32>(0.45, 1.0) * thick;
            let dsd = min(min(sheet_d(p - dir, h, radius, edge, sides, n), sheet_d(p - dir * 0.5, h, radius, edge, sides, n)), d);
            let as = clamp(0.5 - dsd * sc, 0.0, 1.0);
            if (as > 0.0) {
                var sc_col = albedo(stuff, p - dir, h, n, -4.0) * tint.rgb;
                if (stuff == 0u) { let along = dot(p, normalize(vec2<f32>(1.0, -0.45))); sc_col *= 0.86 * (1.0 - 0.10 * step(0.5, fract(along / 1.1))); } else { sc_col *= 0.6; }
                out = over(premul(sc_col, as), out);
            }
        }
    }
    if (a > 0.0) {
        var rgb = albedo(stuff, p, h, n, d0) * tint.rgb;
        // bevel: the rim catches the light on the upper left and falls into shade on the lower right
        var bev = 0.7; var gain = 0.10;
        switch stuff { case 1u: { bev = 2.4; gain = 0.30; } case 2u: { bev = 1.6; gain = 0.16; } case 3u: { bev = 1.6; gain = 0.22; } case 4u: { bev = 2.2; gain = 0.28; } case 5u: { bev = 1.0; gain = 0.12; } case 6u: { bev = 1.4; gain = 0.50; } case 7u: { bev = 0.8; gain = 0.14; } default: {} }
        if (edge == 5u) { bev *= 2.0; }
        let nrm = box_normal(p, h, radius);
        let k = clamp(1.0 + d / bev, 0.0, 1.0);
        rgb *= 1.0 + gain * dot(nrm, L) * k * k;
        if (curl > 0.0) {
            rgb *= 1.0 + 0.06 * curl * (2.0 * fbm((p + n) * 0.012) - 1.0);
            let c = p.x / h.x + p.y / h.y - (2.0 - 0.5 * curl);
            rgb *= 1.0 + 0.10 * curl * (smoothstep(-0.16, -0.04, c) * (1.0 - smoothstep(-0.04, 0.02, c)) - smoothstep(0.0, 0.12, c) * 0.9);
        }
        if (stuff == 0u) {
            let fx = (hash1(f32(seed & 4095u)) - 0.5) * 0.6 * h.x; let dx = p.x - fx;
            rgb *= 1.0 - 0.05 * exp(-dx * dx / 1.44) + 0.03 * exp(-(dx + 1.6) * (dx + 1.6) / 2.0);
        }
        if ((edge == 2u || edge == 3u) && (sides & side_bit(p, h)) != 0u) { rgb = mix(rgb, hex(0xFBF7ECu), 0.55 * smoothstep(-2.2, -0.4, d)); }
        if (edge == 4u) {
            let sb = side_bit(p, h);
            if ((sides & sb) != 0u) {
                // a row of waxed stitches 4.5 pt inside the edge
                let e = -d0 - 4.5; let u = select(p.y, p.x, (sb & 5u) != 0u);
                let f = fract(u / 7.0) * 7.0;
                let light = dot(rgb, vec3<f32>(0.3, 0.6, 0.1)) > 0.45;
                let thread = select(hex(0xE9DFC8u), hex(0x6B5238u), light);
                let dash = max(abs(e) - 0.65, abs(f - 2.0) - 2.0);
                let hole = min(length(vec2<f32>(f, e)), length(vec2<f32>(f - 4.0, e))) - 0.55;
                rgb = mix(rgb, rgb * 0.45, clamp(0.5 - hole * sc, 0.0, 1.0));
                rgb = mix(rgb, rgb * 0.7, clamp(0.5 - (max(abs(e - 0.5) - 0.65, abs(f - 2.3) - 2.0)) * sc, 0.0, 1.0) * 0.6);
                rgb = mix(rgb, thread * (1.0 - 0.3 * clamp(e / 0.65, -1.0, 1.0) * select(1.0, -1.0, (sb & 9u) != 0u)), clamp(0.5 - dash * sc, 0.0, 1.0));
            }
        }
        out = over(premul(rgb, a), out);
    }
    return out * tint.a;
}

// ---- ink ----
// Distance to a quadratic Bezier A -> C with control B, and the parameter of the nearest point (after Inigo Quilez).
fn sd_bezier(pos: vec2<f32>, A: vec2<f32>, B: vec2<f32>, C: vec2<f32>) -> vec2<f32> {
    let a = B - A; let b = A - 2.0 * B + C; let c = a * 2.0; let d = A - pos;
    if (dot(b, b) < 1e-4) { let ac = C - A; let t = clamp(dot(pos - A, ac) / max(dot(ac, ac), 1e-6), 0.0, 1.0); return vec2<f32>(length(pos - A - ac * t), t); }
    let kk = 1.0 / dot(b, b); let kx = kk * dot(a, b); let ky = kk * (2.0 * dot(a, a) + dot(d, b)) / 3.0; let kz = kk * dot(d, a);
    let p = ky - kx * kx; let p3 = p * p * p; let q = kx * (2.0 * kx * kx - 3.0 * ky) + kz; var h = q * q + 4.0 * p3;
    var res = 0.0; var tt = 0.0;
    if (h >= 0.0) {
        h = sqrt(h); let x = (vec2<f32>(h, -h) - q) / 2.0; let uv = sign(x) * pow(abs(x), vec2<f32>(1.0 / 3.0));
        tt = clamp(uv.x + uv.y - kx, 0.0, 1.0); let e = d + (c + b * tt) * tt; res = dot(e, e);
    } else {
        let z = sqrt(-p); let v = acos(clamp(q / (p * z * 2.0), -1.0, 1.0)) / 3.0; let m = cos(v); let n = sin(v) * 1.732050808;
        let t3 = clamp(vec3<f32>(m + m, -n - m, n - m) * z - kx, vec3<f32>(0.0), vec3<f32>(1.0));
        let e1 = d + (c + b * t3.x) * t3.x; let e2 = d + (c + b * t3.y) * t3.y; let d1 = dot(e1, e1); let d2 = dot(e2, e2);
        if (d1 < d2) { res = d1; tt = t3.x; } else { res = d2; tt = t3.y; }
    }
    return vec2<f32>(sqrt(res), tt);
}
fn ink(i: VOut) -> vec4<f32> {
    let sc = U.misc.x;
    let p = i.p / sc;
    let A = i.a.xy / sc; let B = i.a.zw / sc; let C = i.b.xy / sc;
    let width = i.b.z / sc; let len = max(i.b.w / sc, 0.01);
    let u0 = i.params.x; let kind = u32(i.params.y); let ends = u32(i.params.z);
    let col = unpack(i.cols.x); let n = seed_off(i.cols.y);
    let bz = sd_bezier(p, A, B, C);
    let s = u0 + bz.y * len;
    var w = 0.5 * width * (0.82 + 0.30 * vnoise(vec2<f32>(s * 0.18, n.x)));
    var alpha = col.a; var rgb = col.rgb;
    let to_end = min(select(1e6, bz.y * len, (ends & 1u) != 0u), select(1e6, (1.0 - bz.y) * len, (ends & 2u) != 0u));
    let wp = p + n;
    var under = vec4<f32>(0.0);
    switch kind {
        case 1u: { w *= 0.8; alpha *= 0.55 * step(0.35, vnoise(wp * 2.2)); }
        case 3u: { w += (vnoise(wp * 0.9) - 0.5) * 0.4 * width; alpha *= smoothstep(0.25, 0.6, vnoise(wp * 1.4)); }
        case 4u, 5u: {
            // cord: a round section lit from the upper left, twisted, casting a little shadow
            let ds = sd_bezier(p - vec2<f32>(0.4, 0.7), A, B, C);
            var on = 1.0;
            if (kind == 5u) { let f = fract(s / (5.4 * width)) * 5.4 * width; on = step(f, 3.2 * width);
                let e = min(f, abs(f - 3.2 * width)); under = premul(vec3<f32>(0.05, 0.03, 0.02), 0.5 * clamp(0.5 - (length(vec2<f32>(e, bz.x)) - 0.45 * width) * sc, 0.0, 1.0)); }
            under = over(under, premul(vec3<f32>(0.1, 0.07, 0.04), 0.35 * on * (1.0 - smoothstep(w - 0.6, w + 0.6, ds.x))));
            let tp = 2.0 * bz.y * (1.0 - bz.y) * B + bz.y * bz.y * C + (1.0 - bz.y) * (1.0 - bz.y) * A;
            let across = clamp(dot(normalize(p - tp + vec2<f32>(1e-5)), L) * bz.x / max(w, 0.01), -1.0, 1.0);
            rgb *= 1.0 + 0.25 * across;
            rgb *= 1.0 + 0.12 * sin((s + bz.x * sign(across)) * 6.2832 / (1.6 * width));
            alpha *= on;
        }
        case 6u: { alpha *= 0.86 + 0.14 * vnoise(vec2<f32>(s * 0.5, n.y)); rgb = mix(rgb, vec3<f32>(1.0), 0.45 * smoothstep(0.6, 0.75, vnoise(vec2<f32>(s * 0.9, bz.x * 2.0 + n.x)))); }
        case 7u: {
            let tp = 2.0 * bz.y * (1.0 - bz.y) * B + bz.y * bz.y * C + (1.0 - bz.y) * (1.0 - bz.y) * A;
            let side = dot(normalize(p - tp + vec2<f32>(1e-5)), L);
            rgb *= 1.0 - 0.2 * smoothstep(0.0, 1.0, side) * smoothstep(w * 0.3, w, bz.x);
            under = premul(mix(rgb, vec3<f32>(1.0), 0.3), 0.6 * col.a * smoothstep(0.2, 1.0, -side) * (1.0 - smoothstep(w, w + 0.7, bz.x)) * step(w, bz.x + 0.3));
        }
        default: {
            alpha *= 0.86 + 0.14 * vnoise(vec2<f32>(s * 0.5, n.y));
            if (to_end < 1.5 * width) { w *= 1.15; alpha = min(alpha * 1.1, 1.0); }
            if (kind == 2u) {
                // damp paper: a halo, and runs where the ink was heaviest
                under = premul(rgb, col.a * 0.25 * (1.0 - smoothstep(0.0, 1.25 * width, bz.x)));
                let cell = floor(s / 6.0); let hc = hash2(vec2<f32>(cell, n.x));
                if (hc > 0.8) {
                    let tc = clamp(((cell + 0.5) * 6.0 - u0) / len, 0.0, 1.0);
                    let q = 2.0 * tc * (1.0 - tc) * B + tc * tc * C + (1.0 - tc) * (1.0 - tc) * A;
                    let run = (4.0 + 6.0 * hash2(vec2<f32>(cell, n.y))) * width; let dy = p.y - q.y;
                    if (dy > 0.0 && dy < run) { under = over(premul(rgb, col.a * 0.8 * (1.0 - dy / run) * clamp(0.5 - (abs(p.x - q.x) - 0.3 * width * (1.0 - 0.5 * dy / run)) * sc, 0.0, 1.0)), under); }
                }
            }
        }
    }
    let cov = clamp(0.5 - (bz.x - w) * sc, 0.0, 1.0);
    return over(premul(rgb, alpha * cov), under);
}

fn blot(i: VOut) -> vec4<f32> {
    let sc = U.misc.x; let p = i.p / sc; let h = max(i.a.xy, vec2<f32>(0.5));
    let col = unpack(i.cols.x); let n = seed_off(i.cols.y); let soft = clamp(i.params.x, 0.0, 1.0);
    var q = length(p / h) + 0.18 * (2.0 * fbm((p + n) * 0.08) - 1.0);
    var a = col.a * (1.0 - smoothstep(1.0 - max(soft, 0.02), 1.0, q)) * (1.0 + 0.15 * (2.0 * fbm((p + n) * 0.2) - 1.0));
    var rgb = col.rgb;
    if (soft < 0.3) { rgb *= 1.0 - 0.2 * smoothstep(0.88, 0.96, q); }
    if (i.params.y > 0.5) { return vec4<f32>(lin(rgb) * clamp(a, 0.0, 1.0), 0.0); }
    return premul(rgb, a);
}
fn seal(i: VOut) -> vec4<f32> {
    let sc = U.misc.x; let p = i.p / sc; let R = i.a.x; let press = clamp(i.params.x, 0.0, 1.0);
    let col = unpack(i.cols.x); let seed = i.cols.y; let n = seed_off(seed);
    let ang = atan2(p.y, p.x);
    var edge = R * (1.0 + 0.08 * (2.0 * fbm(vec2<f32>(cos(ang), sin(ang)) * 2.2 + n) - 1.0));
    for (var k = 0u; k < 2u; k++) { let da = ang - hash1(f32(seed % 977u) + f32(k) * 7.0) * 6.2832; let w = atan2(sin(da), cos(da)); edge += 0.12 * R * exp(-w * w * 9.0) * step(f32(k), hash1(f32(seed % 313u)) * 2.0); }
    let r = length(p);
    let sh = length(p - vec2<f32>(0.8, 1.4));
    var out = premul(hex(0x1A120Au), 0.35 * (1.0 - smoothstep(edge - 1.5, edge + 1.5, sh)));
    let a = clamp(0.5 - (r - edge) * sc, 0.0, 1.0);
    if (a > 0.0) {
        // height: a rim between 0.72 R and the edge, a face inside it (domed when fresh, flat and lower when pressed)
        let t = r / max(edge, 0.01);
        let rim = sin(clamp((t - 0.72) / 0.28, 0.0, 1.0) * 3.14159);
        let dome = (1.0 - press) * (1.0 - clamp(t / 0.72, 0.0, 1.0) * clamp(t / 0.72, 0.0, 1.0));
        // slope of that height field along the radius
        let slope = cos(clamp((t - 0.72) / 0.28, 0.0, 1.0) * 3.14159) * step(0.72, t) * 1.2 - (1.0 - press) * 1.4 * t * step(t, 0.72) + 0.25 * (2.0 * vnoise((p + n) * 0.6) - 1.0);
        let dirv = p / max(r, 0.01);
        let shade = 0.75 + 0.35 * clamp(-slope * dot(dirv, L) + 0.35, -0.6, 1.0);
        var rgb = col.rgb * shade * (1.0 - 0.10 * press * step(t, 0.7));
        let spec = exp(-dot(p / R - vec2<f32>(-0.48, -0.62), p / R - vec2<f32>(-0.48, -0.62)) * 60.0) * (0.4 + 0.6 * rim);
        rgb = mix(rgb, vec3<f32>(1.0), 0.45 * spec + 0.08 * dome * exp(-dot(p / R + vec2<f32>(0.2, 0.25), p / R + vec2<f32>(0.2, 0.25)) * 14.0));
        out = over(premul(rgb, a * col.a), out);
    }
    return out;
}

@fragment fn fs(i: VOut) -> @location(0) vec4<f32> {
    let kind = i.cols.w & 255u;
    let px = i.pos.xy;
    let cl = min(min(px.x - i.clip.x, i.clip.z - px.x), min(px.y - i.clip.y, i.clip.w - px.y));
    let clipk = clamp(cl + 0.5, 0.0, 1.0);
    if (clipk <= 0.0) { discard; }
    var out = vec4<f32>(0.0);
    switch kind {
        case 0u: {
            // box: vertical gradient + inner border
            let d = sd_box(i.p, i.half, i.params.x); let cov = clamp(0.5 - d, 0.0, 1.0);
            let a = unpack(i.cols.x); let b = unpack(i.cols.y); let bd = unpack(i.cols.z);
            let c = mix(a, b, i.t.y);
            let fa = fix_alpha(c);
            out = vec4<f32>(lin(c.rgb) * fa, fa);
            if (i.params.y > 0.0 && bd.a > 0.0) { let k = clamp(d + i.params.y + 0.5, 0.0, 1.0) * fix_alpha(bd); out = out * (1.0 - k) + vec4<f32>(lin(bd.rgb) * k, k); }
            out *= cov;
        }
        case 1u: {
            let d = sd_box(i.p, i.a.xy, i.params.x);
            let c = unpack(i.cols.x); let s = max(i.params.z, 0.5);
            let k = 1.0 - smoothstep(-s, s, d);
            out = premul(c.rgb, c.a * k * k * (3.0 - 2.0 * k));
        }
        case 2u: {
            // glass: the blurred scene, calmed down, under a tint
            let d = sd_box(i.p, i.half, i.params.x); let cov = clamp(0.5 - d, 0.0, 1.0);
            let c = unpack(i.cols.x);
            var b = textureSampleLevel(backdrop, samp, px / U.size.xy, 0.0).rgb;
            let l = dot(b, vec3<f32>(0.2126, 0.7152, 0.0722));
            b = mix(vec3<f32>(l), b, 1.15) * min(1.0, 0.17 / max(l, 1e-4));
            let fa = fix_alpha(c);
            out = vec4<f32>(mix(max(b, vec3<f32>(0.0)), lin(c.rgb), fa), 1.0) * cov * select(1.0, c.a * 4.0, c.a < 0.25);
        }
        case 3u, 4u: {
            let c = unpack(i.cols.x);
            var g = 0.0;
            if (kind == 3u) { g = textureSampleLevel(glyphs, samp, i.uv, 0.0).r; } else { g = textureSampleLevel(glyphs2, samp, i.uv, 0.0).r; }
            let a = g * c.a;
            out = vec4<f32>(lin(c.rgb) * a, a);
        }
        case 5u, 7u: {
            var t = vec4<f32>(0.0);
            if (kind == 5u) { t = textureSampleLevel(icons, samp, i.uv, 0.0); } else { t = textureSampleLevel(people, samp, i.uv, 0.0); }
            let c = unpack(i.cols.x);
            if (i.params.w > 0.5) { let l = dot(t.rgb, vec3<f32>(0.3, 0.6, 0.1)); t = vec4<f32>(mix(t.rgb, vec3<f32>(l), 0.85) * 0.55, t.a) * 0.5; }
            out = t * c.a;
        }
        case 6u: {
            let d = sd_box(i.p, i.half, i.params.x); let cov = clamp(0.5 - d, 0.0, 1.0);
            let t = textureSampleLevel(image, samp, i.uv, 0.0);
            let c = unpack(i.cols.x);
            out = vec4<f32>(t.rgb * t.a, t.a) * cov * c.a;
        }
        case 8u: { out = sheet(i); }
        case 9u: { out = ink(i); }
        case 10u: { out = blot(i); }
        case 11u: { out = seal(i); }
        case 12u: {
            let q = length(i.p / max(i.half, vec2<f32>(1.0)));
            let c = unpack(i.cols.x);
            out = premul(c.rgb, c.a * smoothstep(i.params.x, max(i.params.y, i.params.x + 1e-3), q));
        }
        default: {}
    }
    return out * clipk;
}
