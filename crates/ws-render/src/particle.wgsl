// Pooled particles: camera-facing (or ground-flat) quads with SDF shapes. Premultiplied output; alpha 0 = additive light.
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
    @location(0) pos: vec3<f32>,
    @location(1) size: f32,
    @location(2) vel: vec3<f32>,
    @location(3) rot: f32,
    @location(4) color: vec4<f32>,
    @location(5) params: vec4<u32>,
};
struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) color: vec4<f32>,
    @location(2) @interpolate(flat) params: vec4<u32>,
    @location(3) fog: f32,
    @location(4) @interpolate(flat) seed: f32,
};

@vertex fn vs(v: VIn) -> VOut {
    var o: VOut;
    var corners = array<vec2<f32>, 6>(vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0));
    let c = corners[v.vi];
    let flags = v.params.y;
    var right = scene.cam_right.xyz; var up = scene.cam_up.xyz;
    var q = c;
    if ((flags & 4u) != 0u) { right = vec3<f32>(1.0, 0.0, 0.0); up = vec3<f32>(0.0, 0.0, 1.0); }
    else if ((flags & 8u) != 0u) { up = vec3<f32>(0.0, 1.0, 0.0); right = normalize(cross(up, -normalize(v.pos + vec3<f32>(0.0, 1e-4, 1e-4)))); }
    if ((flags & 2u) != 0u) {
        // stretch along the motion as seen by the camera
        let sv = vec2<f32>(dot(v.vel, right), dot(v.vel, up));
        let sp = length(sv);
        if (sp > 1e-3) { let d = sv / sp; let k = 1.0 + sp * f32(v.params.z) * 0.02; q = d * c.x * k + vec2<f32>(-d.y, d.x) * c.y; }
    } else if (v.rot != 0.0) { let cs = cos(v.rot); let sn = sin(v.rot); q = vec2<f32>(c.x * cs - c.y * sn, c.x * sn + c.y * cs); }
    let stretch = select(1.0, f32(v.params.z) * 0.125, (flags & 8u) != 0u);
    let p = v.pos + right * q.x * v.size + up * q.y * v.size * stretch;
    o.clip = scene.view_proj * vec4<f32>(p, 1.0);
    o.uv = c;
    o.color = vec4<f32>(pow(v.color.rgb, vec3<f32>(2.2)), v.color.a);
    o.params = v.params;
    let fd = length(p) * scene.fog_col.a;
    o.fog = exp(-fd * fd);
    o.seed = f32(v.params.w) / 255.0;
    return o;
}

fn hash2(p: vec2<f32>) -> f32 { var q = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031); q += dot(q, q.yzx + 33.33); return fract((q.x + q.y) * q.z); }
fn vnoise2(p: vec2<f32>) -> f32 { let i = floor(p); let f = fract(p); let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash2(i), hash2(i + vec2<f32>(1.0, 0.0)), u.x), mix(hash2(i + vec2<f32>(0.0, 1.0)), hash2(i + vec2<f32>(1.0, 1.0)), u.x), u.y); }

// Returns coverage 0..1.
fn shape(id: u32, uv: vec2<f32>, seed: f32, aa: f32, stretch: f32) -> f32 {
    let r = length(uv);
    switch id {
        case 0u: { let k = clamp(1.0 - r, 0.0, 1.0); return k * k; }                                  // soft glow
        case 1u: { return 1.0 - smoothstep(0.86 - aa, 0.86 + aa, r); }                              // disc
        case 2u: { let d = max(abs(uv.x), abs(uv.y) * (1.0 + seed * 0.6)) - 0.8; return 1.0 - smoothstep(-aa, aa, d); } // chip
        case 3u: { let d = abs(uv.y) * 4.0 + max(abs(uv.x) - 0.2, 0.0) * 1.2; return clamp(1.0 - d, 0.0, 1.0); }  // streak
        case 4u: { let p = vec2<f32>(abs(uv.x), uv.y); let d = max(length(p - vec2<f32>(-0.55, 0.0)) - 1.18, abs(uv.y) - 0.95); return 1.0 - smoothstep(-aa, aa, d); } // leaf
        case 5u: { let p = vec2<f32>(uv.x, uv.y + 0.25); let d = min(length(p) - 0.5, max(abs(p.x) * 1.9 + p.y - 1.15, -p.y)); return 1.0 - smoothstep(-aa, aa, d); } // drop
        case 6u: {
            let p = vec2<f32>(abs(uv.x) * 0.62, uv.y * 0.56 + 0.52); var d = 0.0;
            if (p.y + p.x > 1.0) { d = length(p - vec2<f32>(0.25, 0.75)) - 0.35355; } else { let q = p - vec2<f32>(0.0, 1.0); let k = p - vec2<f32>(0.5 * max(p.x + p.y, 0.0)); d = sqrt(min(dot(q, q), dot(k, k))) * sign(p.x - p.y); }
            return 1.0 - smoothstep(-aa, aa, d * 1.7);
        }
        case 7u: { let a = abs(uv); let d = pow(a.x, 0.5) + pow(a.y, 0.5) - 0.92; return clamp(1.0 - smoothstep(-0.25, 0.05, d), 0.0, 1.0) + clamp(0.3 - r, 0.0, 1.0); } // glint
        case 8u: { let w = max(stretch * 0.25, aa * 0.75); return (1.0 - smoothstep(w - aa, w + aa, abs(r - 0.86))) * min(1.0, stretch * 0.25 / max(aa * 0.75, 1e-4)); } // ring
        case 9u: {
            let k = seed * 20.0; var d = abs(r - 0.8) - 0.07;
            let d1 = abs(dot(uv, vec2<f32>(cos(k), sin(k)))) - 0.07; let d2 = abs(dot(uv - vec2<f32>(0.2, 0.0), vec2<f32>(cos(k * 2.3 + 2.0), sin(k * 2.3 + 2.0)))) - 0.07; let d3 = abs(length(uv - vec2<f32>(0.0, 0.2)) - 0.3) - 0.06;
            d = min(d, max(min(min(d1, d2), d3), r - 0.6)); return 1.0 - smoothstep(-aa, aa, d);
        }
        case 10u: { let p = vec2<f32>(uv.x * (1.3 + uv.y * 0.6), uv.y); let n = vnoise2(vec2<f32>(uv.x * 3.0 + seed * 9.0, uv.y * 2.0 - seed * 30.0)); let k = clamp(1.0 - length(p) - n * 0.35 * (uv.y + 1.0), 0.0, 1.0); return smoothstep(0.0, 0.5, k); } // flame
        case 11u: { let n = vnoise2(uv * 2.2 + seed * 17.0) * 0.5 + vnoise2(uv * 5.0 - seed * 9.0) * 0.25; let k = clamp(1.0 - r - n * 0.5 + 0.2, 0.0, 1.0); return smoothstep(0.0, 0.45, k); }  // puff
        case 12u: {
            // anger mark: four curved ticks
            let a = abs(uv); let p = vec2<f32>(max(a.x, a.y), min(a.x, a.y));
            let d = max(abs(length(a - vec2<f32>(0.95, 0.95)) - 0.62) - 0.11, -(p.y - 0.12)); return 1.0 - smoothstep(-aa, aa, d);
        }
        case 13u: { let an = atan2(uv.y, uv.x); let d = r - 0.35 - 0.5 * pow(abs(cos(an * 3.0)), 6.0); return 1.0 - smoothstep(-aa, aa, d); }   // frost flake
        case 14u: { let z = abs(fract(uv.y * 1.5 + 0.25) - 0.5) * 0.9 - 0.22; let d = max(abs(uv.x - z) - 0.14, abs(uv.y) - 0.95); return 1.0 - smoothstep(-aa, aa, d); } // bolt
        case 15u: { let an = atan2(uv.x, uv.y); let seg = 6.2831853 / 5.0; let a = abs(fract(an / seg + 0.5) - 0.5) * seg; let d = r * cos(a) + r * sin(a) * 1.35 - 0.92; return 1.0 - smoothstep(-aa, aa, d); } // star
        default: { return 1.0 - smoothstep(0.9 - aa, 0.9 + aa, max(abs(uv.x), abs(uv.y))); }
    }
}

@fragment fn fs(i: VOut) -> @location(0) vec4<f32> {
    let aa = max(fwidth(i.uv.x), fwidth(i.uv.y)) + 1e-4;
    let cov = shape(i.params.x, i.uv, i.seed, aa, f32(i.params.z) / 255.0) * i.color.a;
    if (cov <= 0.003) { discard; }
    let flags = i.params.y;
    var col = i.color.rgb;
    var a = cov;
    if ((flags & 1u) != 0u) {
        // light: added, never darkens
        col = col * cov * 1.8 * i.fog; a = 0.0;
    } else {
        let lightk = scene.sun_col.rgb * 0.45 + scene.sky_col.rgb * 0.8 + vec3<f32>(scene.misc.x);
        col = mix(scene.fog_col.rgb, col * lightk, i.fog) * cov;
    }
    if (scene.cam_up.w > 0.5) { let x = col * scene.misc.y; col = clamp(min(x, vec3<f32>(0.8) + 0.2 * (vec3<f32>(1.0) - exp(-(max(x, vec3<f32>(0.8)) - vec3<f32>(0.8)) / 0.2))), vec3<f32>(0.0), vec3<f32>(1.0)); }
    return vec4<f32>(col, a);
}
