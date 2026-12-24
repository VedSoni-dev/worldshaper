// The "forming" ghost: a lattice of light around something that is about to exist. Additive, both faces.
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
};
@group(0) @binding(0) var<uniform> scene: Scene;

struct VIn {
    @builtin(vertex_index) vi: u32,
    @location(0) center: vec3<f32>,
    @location(1) progress: f32,
    @location(2) half: vec3<f32>,
    @location(3) seed: f32,
    @location(4) color: vec4<f32>,
    @location(5) state: vec4<f32>,
};
struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) local: vec3<f32>,
    @location(1) @interpolate(flat) half: vec3<f32>,
    @location(2) @interpolate(flat) color: vec4<f32>,
    @location(3) @interpolate(flat) ps: vec4<f32>,
    @location(4) wpos: vec3<f32>,
};

@vertex fn vs(v: VIn) -> VOut {
    var o: VOut;
    var ix = array<u32, 36>(0u, 2u, 1u, 1u, 2u, 3u, 4u, 5u, 6u, 5u, 7u, 6u, 0u, 1u, 4u, 1u, 5u, 4u, 2u, 6u, 3u, 3u, 6u, 7u, 0u, 4u, 2u, 2u, 4u, 6u, 1u, 3u, 5u, 3u, 7u, 5u);
    let i = ix[v.vi];
    let c = vec3<f32>(f32(i & 1u), f32((i >> 1u) & 1u), f32((i >> 2u) & 1u)) * 2.0 - 1.0;
    // breathing while it gathers, collapsing when it fizzles
    let k = 1.0 + 0.03 * sin(scene.cam_right.w * 4.0 + v.seed * 6.0) - v.state.y * 0.9;
    let l = c * v.half * max(k, 0.02);
    o.local = l;
    o.half = v.half;
    o.wpos = v.center + l;
    o.clip = scene.view_proj * vec4<f32>(o.wpos, 1.0);
    o.color = vec4<f32>(pow(v.color.rgb, vec3<f32>(2.2)), v.color.a);
    o.ps = vec4<f32>(v.progress, v.seed, v.state.x, v.state.y);
    return o;
}

fn hash3(p: vec3<f32>) -> f32 { var q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973)); q += dot(q, q.yxz + 33.33); return fract((q.x + q.y) * q.z); }

@fragment fn fs(i: VOut) -> @location(0) vec4<f32> {
    let t = scene.cam_right.w;
    let h = i.half;
    // cells: about a third of a metre, at least three across
    let cells = max(vec3<f32>(3.0), ceil(h * 2.0 * 3.0));
    let g = (i.local / h * 0.5 + 0.5) * cells;
    let cell = floor(g - 0.0001);
    let f = abs(fract(g) - 0.5);
    // distance to the nearest lattice line on this face: the second largest of the three axis distances
    let m = max(max(min(f.x, f.y), min(f.y, f.z)), min(f.x, f.z));
    let w = fwidth(m) * 1.5 + 0.02;
    let line = smoothstep(0.5 - w * 2.0, 0.5, m);
    let p = i.ps.x; let flash = i.ps.z;
    // cells fill bottom-up in hash order as the thing resolves
    let order = hash3(cell + vec3<f32>(i.ps.y * 91.0)) * 0.6 + (cell.y / cells.y) * 0.4;
    let filled = smoothstep(order - 0.05, order + 0.05, p * 1.15 - 0.1);
    let shimmer = 0.6 + 0.4 * sin(t * 6.0 + order * 20.0);
    let outer = max(max(abs(i.local.x) / h.x, abs(i.local.y) / h.y), abs(i.local.z) / h.z);
    var a = line * (0.25 + 0.75 * p) * shimmer + filled * 0.22 * (0.6 + 0.4 * shimmer) + flash * 1.2;
    a *= smoothstep(0.0, 0.1, p + 0.05) * (1.0 - i.ps.w);
    a *= step(0.5, outer);
    let fd = length(i.wpos) * scene.fog_col.a;
    var col = i.color.rgb * a * 2.2 * exp(-fd * fd) * i.color.a;
    if (scene.cam_up.w > 0.5) { let x = col * scene.misc.y; col = clamp(min(x, vec3<f32>(0.8) + 0.2 * (vec3<f32>(1.0) - exp(-(max(x, vec3<f32>(0.8)) - vec3<f32>(0.8)) / 0.2))), vec3<f32>(0.0), vec3<f32>(1.0)); }
    return vec4<f32>(col, 0.0);
}
