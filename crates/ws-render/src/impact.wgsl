// Impact frame: for one to three frames the whole picture becomes an ink drawing of itself.
// Paper and ink, or a third tone in the colour of the blow; figures near the blow go solid, lines of speed run in from the edges.
// Drawn in the Ui stage over the finished image, under the interface. Reads scene depth (crisp shapes) and the blurred scene (tone).
struct U {
    inv_view_proj: mat4x4<f32>,
    focus: vec4<f32>,       // render space, w = radius inside which standing things go solid
    focus_px: vec4<f32>,    // xy = focus on screen 0..1, zw = direction of the blow on screen
    paper: vec4<f32>,
    ink: vec4<f32>,
    accent: vec4<f32>,
    misc: vec4<f32>,        // x = which frame of the run (0, 1, 2), y = seed, z = aspect, w = 1 when the target is not sRGB (encode here)
    size: vec4<f32>,        // output w, h, scene w, h
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var depth_tex: texture_depth_2d;
@group(0) @binding(2) var blur_tex: texture_2d<f32>;
@group(0) @binding(3) var samp: sampler;

const TAU: f32 = 6.2831853;
struct VOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs(@builtin(vertex_index) vi: u32) -> VOut {
    var o: VOut;
    let p = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2<f32>(p.x, 1.0 - p.y);
    return o;
}
fn hash11(x: f32) -> f32 { return fract(sin(x * 127.1 + 3.7) * 43758.5453); }
fn hash21(p: vec2<f32>) -> f32 { var q = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031); q += dot(q, q.yzx + 33.33); return fract((q.x + q.y) * q.z); }
fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p); let f = fract(p); let w = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash21(i), hash21(i + vec2<f32>(1.0, 0.0)), w.x), mix(hash21(i + vec2<f32>(0.0, 1.0)), hash21(i + vec2<f32>(1.0, 1.0)), w.x), w.y);
}
fn depth_at(uv: vec2<f32>) -> f32 {
    let px = clamp(vec2<i32>(uv * u.size.zw), vec2<i32>(0), vec2<i32>(u.size.zw) - vec2<i32>(1));
    return textureLoad(depth_tex, px, 0);
}
fn world_at(uv: vec2<f32>, d: f32) -> vec3<f32> {
    let h = u.inv_view_proj * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, max(d, 1e-6), 1.0);
    return h.xyz / h.w;
}

@fragment fn fs(i: VOut) -> @location(0) vec4<f32> {
    let uv = i.uv; let seed = u.misc.y; let frame = u.misc.x;
    let px = 1.0 / u.size.zw;
    let d = depth_at(uv);
    let sky = d <= 0.0;
    let p = world_at(uv, d);
    let dist = length(p);
    // outline: where depth breaks, measured against distance so far hills do not turn black
    let e = 1.6;
    let dl = depth_at(uv - vec2<f32>(px.x * e, 0.0)); let dr = depth_at(uv + vec2<f32>(px.x * e, 0.0));
    let du = depth_at(uv - vec2<f32>(0.0, px.y * e)); let dd = depth_at(uv + vec2<f32>(0.0, px.y * e));
    // reverse-Z: 1 / depth is distance along the view
    let zc = 1.0 / max(d, 1e-5); let zl = 1.0 / max(dl, 1e-5); let zr = 1.0 / max(dr, 1e-5); let zu = 1.0 / max(du, 1e-5); let zd = 1.0 / max(dd, 1e-5);
    let zmin = min(min(zl, zr), min(zu, zd)); let zmax = max(max(zl, zr), max(zu, zd));
    var edge = smoothstep(0.035, 0.09, (zmax - zmin) / max(zmin, 1e-4));
    edge *= 1.0 - smoothstep(0.004, 0.0005, max(max(dl, dr), max(du, dd)));
    // crease: where the surface turns sharply (block edges near the camera)
    let pl = world_at(uv - vec2<f32>(px.x * e, 0.0), dl); let pr = world_at(uv + vec2<f32>(px.x * e, 0.0), dr);
    let pu = world_at(uv - vec2<f32>(0.0, px.y * e), du); let pd = world_at(uv + vec2<f32>(0.0, px.y * e), dd);
    let n1 = normalize(cross(pr - p, pd - p)); let n2 = normalize(cross(pl - p, pu - p));
    let crease = (1.0 - smoothstep(0.2, 0.75, dot(n1, n2))) * (1.0 - smoothstep(10.0, 28.0, dist)) * (1.0 - edge);
    let nrm = normalize(n1 + n2);
    // tone of the scene, softened so it breaks into shapes rather than noise
    let c = textureSampleLevel(blur_tex, samp, uv, 0.0).rgb;
    let lum = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));

    // figures: whatever stands up within reach of the blow goes solid
    let rel = p - u.focus.xyz;
    let reach = u.focus.w;
    let flat_ground = smoothstep(0.7, 0.88, abs(nrm.y)) * step(rel.y, 0.35 - reach * 0.25 + 0.0);
    var figure = (1.0 - smoothstep(reach * 0.82, reach, length(rel * vec3<f32>(1.0, 0.7, 1.0)))) * (1.0 - flat_ground);
    if (sky) { figure = 0.0; }
    // a shadow pool under them
    let pool = (1.0 - smoothstep(reach * 0.5, reach * 0.62, length(rel.xz))) * flat_ground * step(-reach, rel.y) * step(vnoise(rel.xz * 9.0 + seed), 0.72);

    // lines of speed: wedges from the edge of the page toward the blow, thicker along the way it went
    let asp = vec2<f32>(u.misc.z, 1.0);
    let q = (uv - u.focus_px.xy) * asp;
    let r = length(q); let an = atan2(q.y, q.x);
    let dirn = normalize(u.focus_px.zw * asp + vec2<f32>(1e-4, 0.0));
    let along = abs(dot(q / max(r, 1e-4), dirn));
    let n = 46.0;
    let cell = an / TAU * n + seed * 13.0; let id = floor(cell); let f = abs(fract(cell) - 0.5) * 2.0;
    let h1 = hash11(id + floor(frame) * 17.0); let h2 = hash11(id * 1.7 + 5.0 + seed);
    let start = mix(0.16, 0.62, h2) * mix(1.0, 0.6, along);
    let grow = clamp((r - start) / max(1.25 - start, 1e-3), 0.0, 1.0);
    let wide = grow * mix(0.35, 0.95, h1) * mix(0.75, 1.25, along);
    let present = step(mix(0.52, 0.2, along), h1);
    var lines = present * smoothstep(0.0, 0.08, wide - f) * step(start, r);
    // a ragged, loaded-brush edge
    lines *= step(0.18, vnoise(vec2<f32>(r * 22.0, id * 3.1)) + grow * 0.6);

    // the star at the point of the blow
    let sn = 13.0; let scell = an / TAU * sn + seed * 5.0; let sid = floor(scell); let sf = abs(fract(scell) - 0.5) * 2.0;
    let slen = mix(0.045, 0.16, hash11(sid + seed * 31.0)) * (1.0 + 0.35 * frame);
    let star = smoothstep(0.0, 0.1, (1.0 - r / slen) * 0.8 - sf) * step(r, slen);

    // dry-brush texture for every edge of ink
    let grain = vnoise(uv * u.size.xy * 0.035) * 0.6 + vnoise(uv * u.size.xy * 0.11 + 7.0) * 0.4;
    let dark = (1.0 - smoothstep(0.035, 0.075, lum + (grain - 0.5) * 0.03)) * f32(!sky);
    let mid = (1.0 - smoothstep(0.16, 0.2, lum + (grain - 0.5) * 0.05)) * f32(!sky);
    let line = max(edge, crease * 0.85) * smoothstep(0.12, 0.3, grain + 0.25);

    var ink = max(max(figure, line), max(dark, pool));
    ink = max(ink, lines);
    // hatch the middle tone: one direction of quick strokes
    let hv = (uv.x * u.size.x + uv.y * u.size.y) * 0.09;
    let hatch = step(0.55, fract(hv + (vnoise(uv * u.size.xy * 0.01) - 0.5) * 1.5)) * mid * (1.0 - ink);

    let paper_tex = 1.0 + (hash21(floor(uv * u.size.xy * 0.5)) - 0.5) * 0.05 + (vnoise(uv * u.size.xy * 0.006) - 0.5) * 0.05;
    var paper = u.paper.rgb * paper_tex; var inkc = u.ink.rgb;
    var col = paper;
    if (frame > 0.5 && frame < 1.5) {
        // the negative: ink page, the figures left as bare paper, the blow in its own colour
        col = inkc;
        col = mix(col, paper, max(figure * (1.0 - line), lines * 0.9));
        col = mix(col, u.accent.rgb, max(star, hatch * 0.9));
        col = mix(col, u.accent.rgb, pool * 0.0);
    } else {
        col = mix(col, u.accent.rgb, hatch * step(1.5, frame + u.accent.a));
        col = mix(col, mix(paper, inkc, 0.42), hatch * (1.0 - step(1.5, frame + u.accent.a)));
        col = mix(col, inkc, ink);
        col = mix(col, u.accent.rgb, star);
    }
    if (u.misc.w > 0.5) { col = pow(col, vec3<f32>(1.0 / 2.2)); }
    return vec4<f32>(col, 1.0);
}
