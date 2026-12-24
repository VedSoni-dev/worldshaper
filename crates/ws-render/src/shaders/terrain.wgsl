// ---- terrain.wgsl : vertex-pulled section quads. Format: docs/build/quad-format.md ----
struct SectionRec { origin: vec3<i32>, fade_t0: f32 };
@group(2) @binding(0) var<storage, read> quads: array<u32>;
@group(2) @binding(1) var<storage, read> section_table: array<SectionRec>;
@group(3) @binding(0) var scene_depth: texture_depth_2d;

const F_EDGES: u32 = 15u;      // bits 0-3 convex edges U-, U+, V-, V+
const F_CELL: u32 = 240u;      // bits 4-7 Burning, Wet, Charged, Hexed
const F_DETAIL: u32 = 256u;
const F_ALPHA: u32 = 512u;
const F_TWO_SIDED: u32 = 1024u;
const F_WATER_TOP: u32 = 2048u;
const F_FLOW: u32 = 16384u;        // water whose surface slopes: it is running
const F_SHELL_SHIFT: u32 = 12u;  // bits 12-13: foliage shell number (0 = the block face itself)
const FADE_TIME: f32 = 0.45;

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) rel: vec3<f32>,
    @location(1) wp: vec3<f32>,
    @location(2) quv: vec2<f32>,
    @location(3) light: vec3<f32>,
    @location(4) @interpolate(flat) n: vec3<f32>,
    @location(5) @interpolate(flat) info: vec2<u32>,
    @location(6) @interpolate(flat) qsize: vec3<f32>,
};

struct Decoded { local: vec3<f32>, n: vec3<f32>, quv: vec2<f32>, light: vec3<f32>, mat: u32, flags: u32, qsize: vec2<f32>, cull_ref: vec3<f32>, no_shadow: bool, sway: f32, sway_w: f32 };

fn i6(v: u32) -> f32 { return f32(i32(v << 26u) >> 26u); }

fn decode(vi: u32, water: bool) -> Decoded {
    var d: Decoded;
    let q = vi / 6u;
    let i = vi % 6u;
    let w0 = quads[q * 3u];
    let w1 = quads[q * 3u + 1u];
    let w2 = quads[q * 3u + 2u];
    d.no_shadow = false; d.sway = 0.0; d.sway_w = 0.0;
    if ((w0 >> 31u) == 0u) {
        let p = vec3<f32>(f32(w0 & 31u), f32((w0 >> 5u) & 31u), f32((w0 >> 10u) & 31u));
        let w = f32(((w0 >> 15u) & 31u) + 1u);
        let h = f32(((w0 >> 20u) & 31u) + 1u);
        let face = (w0 >> 25u) & 7u;
        let flip = ((w0 >> 28u) & 1u) == 1u;
        let rev = face == 0u || face == 2u || face == 5u;
        // tri_corners(flip, rev) packed 2 bits per vertex
        let row = select(select(3492u, 2868u, flip), select(1944u, 3612u, flip), rev);
        let c = (row >> (2u * i)) & 3u;
        let cu = f32(c & 1u);
        let cv = f32(c >> 1u);
        let axis = face >> 1u;
        var nn = vec3<f32>(1.0, 0.0, 0.0); var uu = vec3<f32>(0.0, 0.0, 1.0); var vv = vec3<f32>(0.0, 1.0, 0.0);
        if (axis == 1u) { nn = vec3<f32>(0.0, 1.0, 0.0); uu = vec3<f32>(1.0, 0.0, 0.0); vv = vec3<f32>(0.0, 0.0, 1.0); }
        if (axis == 2u) { nn = vec3<f32>(0.0, 0.0, 1.0); uu = vec3<f32>(1.0, 0.0, 0.0); vv = vec3<f32>(0.0, 1.0, 0.0); }
        let pos_side = (face & 1u) == 0u;
        d.local = p + uu * (cu * w) + vv * (cv * h) + nn * select(0.0, 1.0, pos_side);
        d.n = nn * select(-1.0, 1.0, pos_side);
        d.quv = vec2<f32>(cu * w, cv * h);
        d.qsize = vec2<f32>(w, h);
        let lb = (w1 >> (8u * c)) & 255u;
        d.mat = w2 & 0x1FFFu;
        d.flags = ((w2 >> 25u) & 15u) << 4u;
        var ao = 1.0;
        if (water) {
            let code = (w2 >> (13u + 3u * c)) & 7u;
            d.local.y -= f32(7u - code) / 8.0;
            let all = (w2 >> 13u) & 0xFFFu;
            if (face == 2u || all != 0xFFFu) { d.flags |= F_WATER_TOP; }
            let c0 = all & 7u;
            if (((all >> 3u) & 7u) != c0 || ((all >> 6u) & 7u) != c0 || ((all >> 9u) & 7u) != c0) { d.flags |= F_FLOW; }
        } else {
            ao = f32((w2 >> (13u + 2u * c)) & 3u) / 3.0;
            d.flags |= (w2 >> 21u) & 15u;
        }
        d.light = vec3<f32>(f32(lb >> 4u) / 15.0, f32(lb & 15u) / 15.0, ao);
        d.cull_ref = p + nn * select(0.0, 1.0, pos_side);
    } else {
        let o = (vec3<f32>(f32(w0 & 1023u), f32((w0 >> 10u) & 1023u), f32((w0 >> 20u) & 1023u)) - 64.0) / 16.0;
        let tri = f32((w0 >> 30u) & 1u);
        let uu = vec3<f32>(i6(w1), i6(w1 >> 6u), i6(w1 >> 12u)) / 16.0;
        let vv = vec3<f32>(i6(w2), i6(w2 >> 6u), i6(w2 >> 12u)) / 16.0;
        let c = (3492u >> (2u * i)) & 3u;
        let cu = f32(c & 1u);
        let cv = f32(c >> 1u);
        d.local = o + uu * (cu * (1.0 - tri * cv)) + vv * cv;
        d.n = normalize(cross(uu, vv));
        d.quv = vec2<f32>(cu, cv);
        d.qsize = vec2<f32>(length(uu), length(vv));
        d.light = vec3<f32>(f32((w1 >> 20u) & 15u) / 15.0, f32((w1 >> 24u) & 15u) / 15.0, f32(w1 >> 30u) / 3.0);
        d.mat = (w2 >> 18u) & 0x1FFFu;
        d.flags = F_DETAIL | (((w1 >> 28u) & 1u) * F_TWO_SIDED) | (((w1 >> 29u) & 1u) * F_ALPHA);
        d.no_shadow = (w2 >> 31u) == 1u;
        d.sway = f32((w1 >> 18u) & 3u);
        d.sway_w = cv;
        d.cull_ref = o + (uu + vv) * 0.5;
    }
    return d;
}

fn section_rel(sec: SectionRec, local: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(sec.origin - G.cam_block.xyz) + local - G.cam_frac.xyz;
}

fn make(vi: u32, slot: u32, water: bool, cull_back: bool) -> VOut {
    var o: VOut;
    var d = decode(vi, water);
    let sec = section_table[slot];
    let wrap = vec3<f32>(sec.origin & vec3<i32>(255));
    let t = G.cam_frac.w;
    if (d.sway > 0.0) {
        // Plants lean with the wind; the free edge moves, the anchored edge stays.
        let ph = dot(floor(d.cull_ref + wrap), vec3<f32>(1.7, 0.3, 2.3));
        let gust = sin(t * 1.6 + ph) + 0.5 * sin(t * 3.1 + ph * 1.7);
        let wd = G.wind.xy;
        let amp = d.sway * 0.028 * (0.6 + 0.5 * length(wd)) * d.sway_w;
        d.local += vec3<f32>(wd.x + 0.3, 0.0, wd.y + 0.2) * (amp * gust);
    }
    let rel = section_rel(sec, d.local);
    o.rel = rel;
    o.wp = d.local + wrap;
    o.quv = d.quv;
    o.light = d.light;
    o.n = d.n;
    o.info = vec2<u32>(d.mat, d.flags);
    o.qsize = vec3<f32>(d.qsize, clamp((t - sec.fade_t0) / FADE_TIME, 0.0, 1.0));
    o.clip = G.view_proj * vec4<f32>(rel, 1.0);
    // Leaf blocks keep their back faces: through the bites in a crown's outline you see its shaded inside, not the sky.
    let keep_back = cull_back && (d.flags & F_DETAIL) == 0u && u32(materials[d.mat].params2.z) == 1u;
    if (cull_back && !keep_back && (d.flags & F_TWO_SIDED) == 0u) {
        // One-sided quads in a pipeline without back-face culling: drop the ones facing away.
        if (dot(d.n, section_rel(sec, d.cull_ref)) > 0.0) { o.clip = vec4<f32>(0.0, 0.0, -1.0, 1.0); }
    }
    return o;
}

@vertex fn vs_main(@builtin(vertex_index) vi: u32, @builtin(instance_index) slot: u32) -> VOut { return make(vi, slot, false, false); }
@vertex fn vs_cutout(@builtin(vertex_index) vi: u32, @builtin(instance_index) slot: u32) -> VOut { return make(vi, slot, false, true); }
@vertex fn vs_water(@builtin(vertex_index) vi: u32, @builtin(instance_index) slot: u32) -> VOut { return make(vi, slot, true, false); }
// Thin-leaved trees are meshed into the see-through stream. Their leaves are drawn solid with the other foliage (depth,
// shells, shadows); only real glass, ice and crystal are blended.
fn leaf_cube(info: vec2<u32>) -> bool { return (info.y & F_DETAIL) == 0u && u32(materials[info.x].params2.z) == 1u; }
@vertex fn vs_leaf(@builtin(vertex_index) vi: u32, @builtin(instance_index) slot: u32) -> VOut {
    var o = make(vi, slot, false, true);
    if (!leaf_cube(o.info)) { o.clip = vec4<f32>(0.0, 0.0, -1.0, 1.0); }
    return o;
}
@vertex fn vs_glass(@builtin(vertex_index) vi: u32, @builtin(instance_index) slot: u32) -> VOut {
    var o = make(vi, slot, false, true);
    if (leaf_cube(o.info)) { o.clip = vec4<f32>(0.0, 0.0, -1.0, 1.0); }
    return o;
}

// Foliage shells: the leaf faces of near crowns drawn again, lifted off the block and spread over its outer edges, with only
// some of the leaves on each layer. That gives a crown depth and a leafy outline instead of flat patterned boxes.
// The instance index carries the section slot in its low 16 bits and the shell number above.
@vertex fn vs_shell(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VOut {
    var o: VOut;
    let slot = ii & 0xFFFFu;
    let shell = ii >> 16u;
    var d = decode(vi, false);
    let sec = section_table[slot];
    let wrap = vec3<f32>(sec.origin & vec3<i32>(255));
    let t = G.cam_frac.w;
    let leafy = (d.flags & F_DETAIL) == 0u && u32(materials[d.mat].params2.z) == 1u;
    let lift = 0.10 * f32(shell);
    var uax = vec3<f32>(0.0, 0.0, 1.0); var vax = vec3<f32>(0.0, 1.0, 0.0);
    if (abs(d.n.y) > 0.5) { uax = vec3<f32>(1.0, 0.0, 0.0); vax = vec3<f32>(0.0, 0.0, 1.0); }
    if (abs(d.n.z) > 0.5) { uax = vec3<f32>(1.0, 0.0, 0.0); }
    let edges = d.flags & F_EDGES;
    var grow = vec2<f32>(0.0);
    if (d.quv.x < 0.5) { grow.x = -f32(edges & 1u); } else { grow.x = f32((edges >> 1u) & 1u); }
    if (d.quv.y < 0.5) { grow.y = -f32((edges >> 2u) & 1u); } else { grow.y = f32((edges >> 3u) & 1u); }
    var local = d.local + d.n * lift + (uax * grow.x + vax * grow.y) * lift;
    // leaves stir: outer layers move more, each part of the crown in its own time
    let ph = dot(local + wrap, vec3<f32>(0.9, 0.7, 1.1));
    let gust = sin(t * 1.7 + ph) + 0.5 * sin(t * 2.9 + ph * 1.6);
    local += vec3<f32>(G.wind.x + 0.4, 0.25, G.wind.y + 0.3) * (gust * 0.012 * f32(shell) * (0.6 + 0.5 * length(G.wind.xy)));
    let rel = section_rel(sec, local);
    o.rel = rel;
    o.wp = local + wrap;
    o.quv = d.quv + grow * lift;
    o.light = d.light;
    o.n = d.n;
    o.info = vec2<u32>(d.mat, d.flags | (shell << F_SHELL_SHIFT));
    o.qsize = vec3<f32>(d.qsize, 1.0);
    o.clip = G.view_proj * vec4<f32>(rel, 1.0);
    if (!leafy) { o.clip = vec4<f32>(0.0, 0.0, -1.0, 1.0); }
    return o;
}

struct ShadowOut { @builtin(position) clip: vec4<f32> };
@vertex fn vs_shadow(@builtin(vertex_index) vi: u32, @builtin(instance_index) slot: u32) -> ShadowOut {
    var o: ShadowOut;
    let d = decode(vi, false);
    let sec = section_table[slot];
    o.clip = G.view_proj * vec4<f32>(section_rel(sec, d.local), 1.0);
    if (d.no_shadow) { o.clip = vec4<f32>(0.0, 0.0, -1.0, 1.0); }
    return o;
}
// Casters from the see-through stream: leaves only.
@vertex fn vs_shadow_leaf(@builtin(vertex_index) vi: u32, @builtin(instance_index) slot: u32) -> ShadowOut {
    var o: ShadowOut;
    let d = decode(vi, false);
    let sec = section_table[slot];
    o.clip = G.view_proj * vec4<f32>(section_rel(sec, d.local), 1.0);
    if (!leaf_cube(vec2<u32>(d.mat, d.flags))) { o.clip = vec4<f32>(0.0, 0.0, -1.0, 1.0); }
    return o;
}

// ---------- fragment ----------
// Silhouettes for cut-out plants. uv.y = 0 at the anchored edge. Returns (coverage, accent amount, stem-and-leaf green).
fn plant_mask(kind: u32, uv: vec2<f32>, h: u32) -> vec3<f32> {
    let r0 = u01(h); let r1 = u01(h >> 8u); let r2 = u01(h >> 16u);
    let y = uv.y;
    if (kind == 2u || kind == 5u || kind == 6u) {
        // blades / stalks
        let n = select(7.0, 4.0, kind == 5u);
        let bx = uv.x * n;
        let id = floor(bx);
        let hh = 0.45 + 0.55 * hash21(vec2<f32>(id, r0 * 61.0));
        let lean = (hash21(vec2<f32>(id + 9.0, r1 * 37.0)) - 0.5) * 0.9 * y;
        let f = abs(fract(bx) - 0.5 - lean);
        let wdt = select(0.34, 0.16, kind == 5u) * (1.0 - 0.85 * y / hh);
        var a = step(f, wdt) * step(y, hh);
        var accent = 0.0;
        if (kind == 5u) {
            let head = length(vec2<f32>((fract(bx) - 0.5 - lean) * 1.3, (y - hh * 0.9) * n * 0.55));
            if (head < 0.36) { a = 1.0; accent = 1.0; }
        }
        return vec3<f32>(a, accent, 0.0);
    }
    if (kind == 3u) {
        // flowers: two or three stems with a blossom each
        var a = 0.0; var accent = 0.0; var green = 0.0;
        for (var k = 0; k < 3; k++) {
            let fk = f32(k);
            let sx = 0.2 + 0.3 * fk + (hash21(vec2<f32>(fk, r0 * 53.0)) - 0.5) * 0.16;
            let hh = 0.42 + 0.42 * hash21(vec2<f32>(fk + 3.0, r1 * 29.0));
            let x = sx + (y / hh) * (hash21(vec2<f32>(fk + 7.0, r2 * 19.0)) - 0.5) * 0.2;
            if (abs(uv.x - x) < 0.02 && y < hh) { a = 1.0; green = 1.0; }
            let leaf = length(vec2<f32>((uv.x - x - 0.07) * 1.0, (y - hh * 0.4) * 2.2));
            if (leaf < 0.075) { a = 1.0; green = 1.0; }
            // five soft petals around a small centre
            let d = vec2<f32>(uv.x - x, y - hh);
            let b = length(d);
            let petal = 0.085 + 0.03 * cos(atan2(d.y, d.x) * 5.0 + fk * 2.0);
            if (b < petal) { a = 1.0; green = 0.0; accent = select(0.0, 1.0, b < 0.032); }
        }
        return vec3<f32>(a, accent, green);
    }
    if (kind == 7u) {
        // mushroom: stem and cap
        let stem = step(abs(uv.x - 0.5), 0.07 + 0.03 * (1.0 - y)) * step(y, 0.55);
        let cap = step(length(vec2<f32>((uv.x - 0.5) * 1.15, max(y - 0.5, 0.0) * 2.0)), 0.36) * step(0.48, y);
        return vec3<f32>(max(stem, cap), cap, 0.0);
    }
    // bushy dome with leaf lobes (ferns, saplings, brambles, anything else)
    let p = vec2<f32>(uv.x - 0.5, y);
    let ang = atan2(p.y, p.x);
    let rad = length(p * vec2<f32>(1.0, 0.62));
    let lobes = 0.40 + 0.085 * sin(ang * 9.0 + r0 * 6.283) + 0.05 * sin(ang * 17.0 + r1 * 6.283);
    let stem = step(abs(p.x), 0.03) * step(y, 0.3);
    return vec3<f32>(max(step(rad, lobes) * step(0.06, y + 0.02 * sin(uv.x * 40.0)), stem), 0.0, 0.0);
}

struct Shaded { color: vec3<f32>, alpha: f32, cover: f32 };

fn shade(v: VOut, facing: bool) -> Shaded {
    var out: Shaded;
    let mat = v.info.x;
    let flags = v.info.y;
    let detail = (flags & F_DETAIL) != 0u;
    var ng = v.n;
    if ((flags & F_TWO_SIDED) != 0u && !facing) { ng = -ng; }
    let cell = vec3<i32>(floor(v.wp - ng * 0.5));
    let h = cell_hash(cell);
    let m2 = materials[mat].params2;
    // loose bits growing out of a topped block (grass blades on turf) take the top colour
    let top = ng.y > 0.5 || detail;
    var s = material_surface(mat, v.wp, ng, h, top);
    let rim_noise = textureSample(noise_tex, repeat_samp, (face_uv(v.wp, ng)) / 4.0).a;
    let dist = length(v.rel);
    out.cover = 1.0;
    var n = ng;
    if (detail) {
        if ((flags & F_ALPHA) != 0u) {
            let pm = plant_mask(u32(m2.z), v.quv, h);
            out.cover = pm.x;
            s.albedo = mix(s.albedo, materials[mat].color_b.rgb, pm.y);
            s.albedo = mix(s.albedo, vec3<f32>(0.20, 0.33, 0.13) * mix(vec3<f32>(1.0), G.grass_tint.rgb, G.grass_tint.w), pm.z);
        }
        if (m2.y > 0.5 || (flags & F_ALPHA) != 0u) {
            // plants are lit as if they faced the sky (no dark back sides) and darken towards the root
            n = normalize(ng * 0.3 + vec3<f32>(0.0, 1.0, 0.0));
            s.albedo *= 0.66 + 0.44 * v.quv.y;
        }
    } else {
        let edges = flags & F_EDGES;
        let leafy = u32(m2.z) == 1u;
        var leaf_gap = 0.0;
        var clump = 1.0;
        if (leafy) {
            // The block face is the inside of the crown: the gaps between leaves go dark instead of see-through, so the
            // shells in front read as leaves over shade.
            let luv = face_uv(v.wp, ng);
            let lm = textureSample(patterns, repeat_samp, luv * m2.x, 18).r;
            // the same leaf shapes four times larger stand for clumps of foliage once single leaves are too small to see
            let c1 = textureSample(patterns, repeat_samp, luv * 0.25 + vec2<f32>(0.31, 0.17), 18).r;
            let c2 = textureSample(patterns, repeat_samp, luv * 0.5 + vec2<f32>(0.73, 0.41), 18).r;
            clump = smoothstep(0.08, 0.62, c1 * 0.55 + c2 * 0.45);
            let near = 1.0 - smoothstep(30.0, 64.0, dist);
            let mid = smoothstep(18.0, 46.0, dist) * (1.0 - smoothstep(130.0, 220.0, dist));
            leaf_gap = (1.0 - smoothstep(0.10, 0.24, lm)) * near;
            s.albedo *= mix(1.0, 0.36, leaf_gap) * mix(1.0, 0.86, near) * mix(1.0, 0.78 + 0.32 * clump, mid);
            // whole boughs differ in tone, in patches larger than a block, so a far crown is not a sheet of equal tiles
            let bough = textureSample(noise_tex, repeat_samp, luv / 16.0 + vec2<f32>(0.13, 0.57)).r;
            s.albedo *= mix(1.0, 0.72 + 0.56 * bough, smoothstep(14.0, 44.0, dist));
            // through a bite you see shade up close; further off that shade would rule dark lines between the blocks
            if (!facing) { s.albedo *= mix(0.45, 0.88, smoothstep(16.0, 48.0, dist)); }
        }
        var uax = vec3<f32>(0.0, 0.0, 1.0); var vax = vec3<f32>(0.0, 1.0, 0.0);
        if (abs(ng.y) > 0.5) { uax = vec3<f32>(1.0, 0.0, 0.0); vax = vec3<f32>(0.0, 0.0, 1.0); }
        if (abs(ng.z) > 0.5) { uax = vec3<f32>(1.0, 0.0, 0.0); }
        if (edges != 0u && dist < 96.0) {
            // chipped, slightly rounded edges where two faces meet: the normal leans over the edge and the paint thins
            let rw = (0.05 + 0.07 * rim_noise) * (1.0 - smoothstep(48.0, 96.0, dist));
            let e0 = f32(edges & 1u) * (1.0 - smoothstep(0.0, rw, v.quv.x));
            let e1 = f32((edges >> 1u) & 1u) * (1.0 - smoothstep(0.0, rw, v.qsize.x - v.quv.x));
            let e2 = f32((edges >> 2u) & 1u) * (1.0 - smoothstep(0.0, rw, v.quv.y));
            let e3 = f32((edges >> 3u) & 1u) * (1.0 - smoothstep(0.0, rw, v.qsize.y - v.quv.y));
            let bend = uax * (e1 - e0) + vax * (e3 - e2);
            n = normalize(ng + bend * 0.95);
            let rim = max(max(e0, e1), max(e2, e3));
            s.albedo = mix(s.albedo, s.albedo * 1.16 + vec3<f32>(0.018), rim * 0.55);
        }
        if (leafy && edges != 0u && facing && dist < 240.0) {
            // A crown should not end in the straight edges and square corners of its blocks. Along every outer edge the
            // outline is bitten back: leaf by leaf up close, clump by clump further off, and the corners are rounded.
            let du = min(mix(9.0, v.quv.x, f32(edges & 1u)), mix(9.0, v.qsize.x - v.quv.x, f32((edges >> 1u) & 1u)));
            let dv = min(mix(9.0, v.quv.y, f32((edges >> 2u) & 1u)), mix(9.0, v.qsize.y - v.quv.y, f32((edges >> 3u) & 1u)));
            let de = min(du, dv);
            let far = smoothstep(18.0, 40.0, dist);
            // a crown's surface is all small steps, each with its own edges: with distance the bites shrink, or they draw a grid
            let bite = mix(0.17 * step(0.3, leaf_gap), (0.02 + 0.20 * (1.0 - clump)) * (1.0 - 0.75 * smoothstep(36.0, 100.0, dist)), far);
            let r = 0.44 * (1.0 - far);
            let corner = r > 0.12 && du < r && dv < r && length(vec2<f32>(r - du, r - dv)) > r - 0.10 * clump;
            if (de < bite || corner) { out.cover = 0.0; }
        }
        // turf and other topped blocks let their top colour hang over the side
        if (materials[mat].color_top.w > 0.5 && abs(ng.y) < 0.5 && ((edges >> 3u) & 1u) == 1u) {
            let along = dot(v.wp, uax);
            let lip = 0.10 + 0.13 * rim_noise + 0.05 * sin(along * 9.0 + rim_noise * 9.0);
            let k = 1.0 - smoothstep(lip - 0.025, lip, v.qsize.y - v.quv.y);
            let tc = materials[mat].color_top.rgb * mix(vec3<f32>(1.0), G.grass_tint.rgb, m2.y * G.grass_tint.w);
            s.albedo = mix(s.albedo, tc * (0.86 + 0.2 * rim_noise), k);
        }
        // far away a stepped hillside should read as one green slope, not as stripes of soil
        if (materials[mat].color_top.w > 0.5 && abs(ng.y) < 0.5) {
            let tc = materials[mat].color_top.rgb * mix(vec3<f32>(1.0), G.grass_tint.rgb, m2.y * G.grass_tint.w);
            s.albedo = mix(s.albedo, tc * 0.8, smoothstep(20.0, 90.0, dist) * 0.85);
        }
        // and shade like one: the risers of natural ground lean towards the sky with distance, so a far terrace is a soft
        // change of tone instead of a ruled dark line
        if (abs(ng.y) < 0.5 && m2.w > 0.9) { n = normalize(mix(n, vec3<f32>(0.0, 1.0, 0.0), smoothstep(24.0, 110.0, dist) * 0.82)); }
    }
    // snow settles on what the sky can see
    let snow = G.weather.y * m2.w;
    if (snow > 0.0) {
        let k = smoothstep(0.55, 0.75, n.y) * smoothstep(0.75, 0.95, v.light.x) * smoothstep(1.0 - snow * 1.15, 1.08 - snow * 1.05, 0.25 + 0.75 * rim_noise);
        s.albedo = mix(s.albedo, vec3<f32>(0.80, 0.85, 0.93), k);
    }
    let cellf = (flags & F_CELL) >> 4u;
    if (cellf != 0u) {
        let t = G.cam_frac.w;
        if ((cellf & 1u) != 0u) { s.emissive += vec3<f32>(1.6, 0.55, 0.1) * (0.6 + 0.4 * sin(t * 11.0 + u01(h) * 6.283)) * (0.4 + rim_noise); s.albedo *= 0.6; }
        if ((cellf & 2u) != 0u) { s.albedo *= 0.78; s.rough *= 0.5; }
        if ((cellf & 4u) != 0u) { s.emissive += vec3<f32>(0.35, 0.6, 1.4) * step(0.86, fract(rim_noise * 7.0 + t * 3.0)); }
        if ((cellf & 8u) != 0u) { s.emissive += vec3<f32>(0.5, 0.12, 0.7) * (0.35 + 0.3 * sin(t * 2.1 + u01(h) * 6.283)); }
    }
    var li: LightIn;
    // corner shading relaxes with distance so far hillsides are not ruled with dark lines
    li.sky = v.light.x; li.block = v.light.y; li.ao = mix(v.light.z, 1.0, smoothstep(28.0, 120.0, dist) * 0.8);
    li.shadow = 1.0;
    if (li.sky > 0.02 && G.key_dir.w > 0.01) {
        if (dot(n, G.key_dir.xyz) > -0.2 || detail) { li.shadow = shadow_at(v.rel, ng); }
        li.shadow *= cloud_shadow(v.rel);
    }
    let vdir = -v.rel / max(dist, 1e-4);
    var c = light_surface(s, n, vdir, li);
    c += s.albedo * (held_light(v.rel, n) + dynamic_light(v.rel, n)) * mix(AO_TINT, vec3<f32>(1.0), li.ao);
    c += law_ripple(v.rel);
    out.color = apply_fog(c, v.rel);
    out.alpha = s.alpha;
    return out;
}

@fragment fn fs_main(v: VOut) -> @location(0) vec4<f32> {
    return vec4<f32>(shade(v, true).color, 1.0);
}
// Sections that are still fading in, and everything with holes.
@fragment fn fs_cutout(v: VOut, @builtin(front_facing) facing: bool) -> @location(0) vec4<f32> {
    let s = shade(v, facing);
    if (s.cover < 0.5) { discard; }
    if (v.qsize.z < 1.0 && dither(v.clip.xy) >= v.qsize.z) { discard; }
    return vec4<f32>(s.color, 1.0);
}
@fragment fn fs_shell(v: VOut) -> @location(0) vec4<f32> {
    let mat = v.info.x;
    let shell = f32((v.info.y >> F_SHELL_SHIFT) & 3u);
    let dist = length(v.rel);
    let m2 = materials[mat].params2;
    let cell = vec3<i32>(floor(v.wp - v.n * 0.5));
    let h = cell_hash(cell);
    var s = material_surface(mat, v.wp, v.n, h, false);
    // each layer keeps fewer leaves than the one below, from its own part of the pattern; all thin out with distance
    let uv = face_uv(v.wp, v.n) * m2.x + vec2<f32>(0.37, 0.61) * shell;
    let lm = textureSample(patterns, repeat_samp, uv, 18).r;
    let thin = smoothstep(30.0, 50.0, dist);
    // seen edge-on a layer of leaves would stack up into a solid sheet: let it thin out instead
    let vd = -v.rel / max(dist, 1e-4);
    let graze = 1.0 - smoothstep(0.08, 0.42, abs(dot(v.n, vd)));
    if (lm < mix(0.56, 0.78, shell - 1.0) + thin * 0.6 + graze * 0.45) { discard; }
    s.albedo *= 1.0 + 0.09 * shell;
    var li: LightIn;
    li.sky = v.light.x; li.block = v.light.y; li.ao = mix(v.light.z, 1.0, 0.4 * shell);
    li.shadow = 1.0;
    if (li.sky > 0.02 && G.key_dir.w > 0.01) { li.shadow = shadow_at(v.rel, v.n) * cloud_shadow(v.rel); }
    let vdir = vd;
    // leaves tilt every way: light them as if half turned to the sky
    let n = normalize(v.n + vec3<f32>(0.0, 0.7, 0.0));
    var c = light_surface(s, n, vdir, li);
    c += s.albedo * (held_light(v.rel, n) + dynamic_light(v.rel, n));
    c += law_ripple(v.rel);
    return vec4<f32>(apply_fog(c, v.rel), 1.0);
}

// Glass, ice, clear crystal: premultiplied over the scene.
@fragment fn fs_translucent(v: VOut, @builtin(front_facing) facing: bool) -> @location(0) vec4<f32> {
    let s = shade(v, facing);
    if (v.qsize.z < 1.0 && dither(v.clip.xy) >= v.qsize.z) { discard; }
    let vdir = normalize(-v.rel);
    let fres = pow(1.0 - abs(dot(v.n, vdir)), 3.0);
    var a = clamp(s.alpha + fres * 0.45, 0.0, 0.96) * s.cover;
    // a lit room behind the pane: windows glow warm once the daylight goes
    let lamp = pow(v.light.y, 1.5) * (1.0 - 0.8 * G.ambient_sky.w) * (1.0 - fog_amount(v.rel));
    a = max(a, lamp * 0.85 * s.cover);
    return vec4<f32>(s.color * a + vec3<f32>(1.0, 0.60, 0.28) * lamp * 1.15 * s.cover, a);
}

@fragment fn fs_water(v: VOut, @builtin(front_facing) facing: bool) -> @location(0) vec4<f32> {
    if (v.qsize.z < 1.0 && dither(v.clip.xy) >= v.qsize.z) { discard; }
    let dist = length(v.rel);
    let vdir = -v.rel / max(dist, 1e-4);
    let top = (v.info.y & F_WATER_TOP) != 0u && abs(v.n.y) > 0.5;
    let wxz = v.rel.xz + G.cam_wrap.xz;
    let t = G.cam_frac.w;
    // ripples: two scrolling fields; calm by default, rougher in wind and rain
    let rough = 0.35 + 0.5 * length(G.wind.xy) + 1.4 * G.weather.z;
    let r1 = textureSample(noise_tex, repeat_samp, wxz / 32.0 + vec2<f32>(t * 0.011, t * 0.007)).rg - 0.5;
    let r2 = textureSample(noise_tex, repeat_samp, wxz / 8.0 - vec2<f32>(t * 0.019, -t * 0.015)).ga - 0.5;
    let fade = 1.0 / (1.0 + dist * 0.025);
    var n = v.n;
    if (top) { n = normalize(vec3<f32>((r1.x + r2.x * 0.6) * 0.34 * rough * fade, 1.0, (r1.y + r2.y * 0.6) * 0.34 * rough * fade)); }
    if (!facing) { n = -n; }
    // how much water the eye looks through
    let scene = linear_depth(textureLoad(scene_depth, vec2<i32>(v.clip.xy), 0));
    let here = dot(v.rel, G.cam_fwd.xyz);
    let thick = max(scene - here, 0.0) * dist / max(here, 0.05);
    let sky_l = pow(v.light.x, 1.5);
    let tint = G.water_tint.rgb;
    let shallow = tint * vec3<f32>(1.25, 1.45, 1.30) + vec3<f32>(0.02, 0.06, 0.05);
    let deep = tint * vec3<f32>(0.16, 0.34, 0.52);
    // depth straight down, so shore effects keep their width at any view angle
    let vdepth = thick * max(abs(vdir.y), 0.12);
    let depth_k = 1.0 - exp(-thick * 0.16);
    let amb = (G.ambient_sky.rgb * 1.1 + G.key_color.rgb * 0.22 * G.key_dir.w) * sky_l + G.block_light.rgb * pow(v.light.y, 2.0) * 0.6 + vec3<f32>(0.5, 0.65, 1.0) * G.ambient_ground.w;
    let moving = dynamic_light(v.rel, vec3<f32>(0.0, 1.0, 0.0));
    var body = mix(shallow, deep, depth_k) * (amb + (held_light(v.rel, vec3<f32>(0.0, 1.0, 0.0)) + moving) * 0.5);
    var alpha = clamp(1.0 - exp(-thick * 0.42), 0.0, 1.0) * 0.93 + 0.06;
    var col = body;
    if (facing) {
        let ndv = max(dot(n, vdir), 0.0);
        let fres = 0.03 + 0.97 * pow(1.0 - ndv, 5.0);
        let rdir = reflect(-vdir, n);
        var refl = sky_base(vec3<f32>(rdir.x, abs(rdir.y), rdir.z));
        // clouds mirrored in still water
        if (G.sky_horizon.w > 0.01 && rdir.y > 0.03) {
            let tc = (G.extra.w - v.rel.y) / rdir.y;
            let cc = cloud_cover_at(v.rel.xz + rdir.xz * tc) * exp(-tc * 0.0012);
            refl = mix(refl, (G.ambient_sky.rgb + G.key_color.rgb * 0.35 * G.key_dir.w) * 0.95, cc * 0.7);
        }
        refl *= sky_l;
        let sh = shadow_at(v.rel, vec3<f32>(0.0, 1.0, 0.0));
        let hv = normalize(G.key_dir.xyz + vdir);
        let glint = pow(max(dot(n, hv), 0.0), 220.0) * 5.0 + pow(max(dot(n, hv), 0.0), 30.0) * 0.12;
        col = mix(body, refl, fres) + G.key_color.rgb * glint * sh * G.key_dir.w * sky_l;
        alpha = max(alpha, fres * 0.9);
        if (top) {
            // sunlight gathered by the ripples, drawn on the bed where the water is shallow and clear
            let bed = (v.rel * (scene / max(here, 0.05))).xz + G.cam_wrap.xz;
            let k1 = textureSample(noise_tex, repeat_samp, bed / 4.0 + vec2<f32>(t * 0.045, t * 0.03)).b;
            let k2 = textureSample(noise_tex, repeat_samp, bed / 4.0 + vec2<f32>(0.5 - t * 0.035, 0.25 + t * 0.05)).b;
            let web = smoothstep(0.085, 0.0, abs(k1 - k2)) * smoothstep(0.08, 0.5, vdepth) * exp(-vdepth * 0.55);
            col += G.key_color.rgb * vec3<f32>(0.75, 1.0, 0.9) * web * 0.22 * sh * G.key_dir.w * sky_l * (1.0 - fres);
            // foam where the water meets land: a thin bright line at the edge, then broken bands that lap in and out
            let lap = smoothstep(0.25, 0.6, 0.5 + r2.x + r1.y * 0.6 + 0.3 * sin(vdepth * 11.0 - t * 1.6));
            let foam = max((1.0 - smoothstep(0.0, 0.7, vdepth)) * lap, 1.0 - smoothstep(0.03, 0.14, vdepth));
            let fcs = (G.ambient_sky.rgb + G.key_color.rgb * 0.5 * sh * G.key_dir.w) * sky_l * 0.9 + vec3<f32>(0.02);
            col = mix(col, fcs, foam * 0.85);
            alpha = max(alpha, foam * 0.85);
        }
        let fc = (G.ambient_sky.rgb + G.key_color.rgb * 0.5 * sh * G.key_dir.w) * sky_l * 0.9 + vec3<f32>(0.02);
        if (abs(v.n.y) < 0.5) {
            // the open side of water is water falling: streaks running down, white where it lands
            let fu = face_uv(v.wp, v.n);
            // long thin threads at two speeds; nearer the foot they break up into white
            let s1 = textureSample(noise_tex, repeat_samp, vec2<f32>(fu.x / 2.0, fu.y / 32.0 - t * 0.30)).a;
            let s2 = textureSample(noise_tex, repeat_samp, vec2<f32>(fu.x + 0.3, fu.y / 16.0 - t * 0.47)).r;
            let s3 = textureSample(noise_tex, repeat_samp, vec2<f32>(fu.x / 4.0 + 0.7, fu.y / 64.0 - t * 0.19)).g;
            let fall = clamp(1.0 - v.quv.y / max(v.qsize.y, 1.0), 0.0, 1.0);          // 0 at the lip, 1 at the foot
            let streak = smoothstep(0.50, 0.66, s1 * 0.5 + s2 * 0.35 + s3 * 0.3 + fall * 0.10);
            let foot = (1.0 - smoothstep(0.0, 2.2, v.quv.y)) * (0.6 + 0.4 * s2);
            let lip = 1.0 - smoothstep(0.0, 0.35, v.qsize.y - v.quv.y);
            let white = clamp(max(0.22 + streak * 0.62, max(foot, lip * 0.8)), 0.0, 1.0);
            col = mix(col, fc * 1.08, white);
            alpha = max(alpha, 0.62 + 0.36 * white);
        } else if (top && (v.info.y & F_FLOW) != 0u) {
            // a sloping surface is running water: broken white riding on it
            let churn = smoothstep(0.52, 0.8, 0.5 + r2.x * 1.3 + r1.y * 0.8 + 0.2 * sin(dot(wxz, vec2<f32>(3.1, 2.3)) - t * 5.0));
            col = mix(col, fc, churn * 0.8);
            alpha = max(alpha, churn * 0.85);
        }
    } else {
        // seen from below: a bright window to the sky
        col = mix(body, sky_base(vec3<f32>(0.0, 1.0, 0.0)) * 0.8, 0.45);
        alpha = 0.55;
    }
    col += law_ripple(v.rel);
    col = apply_fog(col, v.rel);
    return vec4<f32>(col * alpha, alpha);
}
