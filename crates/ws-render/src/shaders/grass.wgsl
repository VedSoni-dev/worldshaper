// ---- grass.wgsl : blades and small flowers on the turf near the camera. One record per square metre, see grass.rs ----
struct Square { at: vec3<i32>, info: u32 };
@group(2) @binding(0) var<storage, read> squares: array<Square>;
const BLADES: u32 = 9u;
const REACH: f32 = 30.0;
struct GOut { @builtin(position) clip: vec4<f32>, @location(0) rel: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) @interpolate(flat) flower: vec4<f32>, @location(3) color: vec3<f32>, @location(4) @interpolate(flat) light: vec2<f32>, @location(5) n: vec3<f32> };

@vertex fn vs_grass(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> GOut {
    var o: GOut;
    o.clip = vec4<f32>(0.0, 0.0, -1.0, 1.0);
    let sq = squares[ii];
    let base = vec3<f32>(sq.at - G.cam_block.xyz) - G.cam_frac.xyz;
    let tri = vi / 3u; let corner = vi % 3u;
    let h0 = cell_hash(sq.at + vec3<i32>(i32(tri) * 7, 0, i32(tri) * 13));
    let h1 = cell_hash(sq.at + vec3<i32>(0, i32(tri) + 5, 0));
    let r = vec4<f32>(f32(h0 & 1023u), f32((h0 >> 10u) & 1023u), f32((h0 >> 20u) & 1023u), f32(h1 & 1023u)) / 1023.0;
    let r2 = f32((h1 >> 10u) & 1023u) / 1023.0;
    let mat = sq.info & 0x1FFFu;
    let mid = base + vec3<f32>(0.5, 0.0, 0.5);
    let d = length(mid);
    let near = 1.0 - smoothstep(REACH * 0.55, REACH, d);
    // fewer blades far off, each a little wider, so the turf keeps its cover
    if (near <= 0.0 || (tri < BLADES && f32(tri) > mix(3.0, f32(BLADES), 1.0 - smoothstep(6.0, REACH * 0.7, d)))) { return o; }
    // drifts of longer and shorter grass
    let xz = mid.xz + G.cam_wrap.xz;
    let drift = noise_at(xz, 16.0);
    let t = G.cam_frac.w;
    let gust = 0.5 + 0.5 * sin(dot(xz, vec2<f32>(0.35, 0.22)) - t * (1.1 + length(G.wind.xy))) ;
    let wind = (G.wind.xy + vec2<f32>(0.12, 0.05)) * (0.10 + 0.22 * gust) + vec2<f32>(sin(t * 2.3 + r.x * 6.3), cos(t * 1.9 + r.y * 6.3)) * 0.02;
    o.light = vec2<f32>(f32((sq.info >> 13u) & 15u), f32((sq.info >> 17u) & 15u)) / 15.0;
    let m = materials[mat];
    let green = m.color_top.rgb * mix(vec3<f32>(1.0), green_at(mid), G.grass_tint.w);
    if (tri < BLADES) {
        let tall = G.land.w * 0.7 * (0.55 + 0.7 * r.z) * (0.55 + 0.9 * drift) * near;
        if (tall < 0.02) { return o; }
        let root = base + vec3<f32>(r.x, -0.02, r.y);
        let ang = r.w * 6.2832;
        let across = vec3<f32>(cos(ang), 0.0, sin(ang)) * (0.013 + 0.012 * r2 + 0.0011 * d);
        let lean = vec3<f32>(-sin(ang), 0.0, cos(ang)) * (r2 - 0.3) * 0.55 * tall + vec3<f32>(wind.x, 0.0, wind.y) * tall;
        var p = root;
        if (corner == 0u) { p -= across; } else if (corner == 1u) { p += across; } else { p += lean + vec3<f32>(0.0, tall, 0.0); }
        let up = select(0.0, 1.0, corner == 2u);
        o.uv = vec2<f32>(0.5, up);
        o.flower = vec4<f32>(0.0);
        // dark at the root among the others, light and a little yellow at the tip; some blades are dry
        let dry = smoothstep(0.90, 1.0, r.z * 0.5 + r2 * 0.5);
        o.color = green * mix(0.85, 1.12 + 0.12 * (r.x - 0.5), up) * mix(vec3<f32>(1.0), vec3<f32>(1.12, 1.03, 0.72), up * (0.5 + 0.5 * drift)) + green.ggg * vec3<f32>(0.5, 0.25, 0.0) * dry * up;
        o.n = normalize(vec3<f32>(-sin(ang) * 0.35, 1.0, cos(ang) * 0.35));
        o.rel = p;
    } else {
        // one square in a few carries a flower, more in some drifts
        let pick = cell_hash(sq.at + vec3<i32>(3, 1, 9));
        if (u01(pick) > G.bloom.w * 0.4 * (0.3 + 1.6 * smoothstep(0.45, 0.75, noise_at(xz + vec2<f32>(40.0, 11.0), 32.0))) || d > REACH * 0.8) { return o; }
        let q = vec2<f32>(f32((pick >> 16u) & 255u), f32(pick >> 24u)) / 255.0;
        let size = (0.030 + 0.022 * q.x) * near;
        let c = array<vec2<f32>, 6>(vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(-1.0, 1.0), vec2<f32>(-1.0, 1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0))[(vi - BLADES * 3u) % 6u];
        let tall = G.land.w * (0.75 + 0.5 * q.y);
        // the head looks up and a little towards the light
        let head = base + vec3<f32>(0.15 + 0.7 * q.x, tall, 0.15 + 0.7 * q.y) + vec3<f32>(wind.x, 0.0, wind.y) * tall;
        let face = normalize(vec3<f32>(G.key_dir.x * 0.5, 1.0, G.key_dir.z * 0.5) - normalize(head) * 0.6);
        let side = normalize(cross(face, vec3<f32>(0.3, 0.1, 1.0)));
        o.rel = head + (side * c.x + cross(side, face) * c.y) * size;
        o.uv = c;
        let which = (pick >> 9u) % 3u;
        o.color = select(select(G.bloom.rgb, vec3<f32>(0.86, 0.84, 0.76), which == 1u), G.bloom.gbr * 0.9 + 0.08, which == 2u);
        o.flower = vec4<f32>(1.0, 5.0 + f32(which), 0.0, 0.0);
        o.n = vec3<f32>(0.0, 1.0, 0.0);
    }
    o.clip = G.view_proj * vec4<f32>(o.rel, 1.0);
    return o;
}
// Smooth value noise for the vertex stage (the noise texture is only bound for fragments). `metres` divides 256.
fn noise_at(xz: vec2<f32>, metres: f32) -> f32 {
    let p = xz / metres * 4.0; let i = floor(p); let f = fract(p); let u = f * f * (3.0 - 2.0 * f);
    let n = 1024.0 / metres;
    let a = i - floor(i / n) * n; let b = (i + 1.0) - floor((i + 1.0) / n) * n;
    return mix(mix(hash21(a), hash21(vec2<f32>(b.x, a.y)), u.x), mix(hash21(vec2<f32>(a.x, b.y)), hash21(b), u.x), u.y);
}
@fragment fn fs_grass(v: GOut) -> @location(0) vec4<f32> {
    var albedo = v.color;
    if (v.flower.x > 0.5) {
        let r = length(v.uv); let a = atan2(v.uv.y, v.uv.x);
        if (r > 0.72 + 0.28 * cos(a * v.flower.y)) { discard; }
        if (r < 0.30) { albedo = vec3<f32>(0.80, 0.52, 0.10); }
    }
    let l = G.key_dir.xyz;
    let sky = pow(v.light.x, 1.2);
    var sh = 0.0;
    if (sky > 0.05 && G.key_dir.w > 0.01) { sh = shadow_at(v.rel, vec3<f32>(0.0, 1.0, 0.0)) * cloud_shadow(v.rel); }
    let e = -normalize(v.rel);
    let ndl = clamp(dot(v.n, l) * 0.75 + 0.25, 0.0, 1.0);
    // blades against the sun glow
    let back = pow(clamp(dot(-e, l), 0.0, 1.0), 3.0) * v.uv.y * (1.0 - v.flower.x);
    var c = albedo * (G.key_color.rgb * G.key_dir.w * sh * sky * (ndl + back * 0.9) + G.ambient_sky.rgb * sky * mix(0.55, 1.0, select(v.uv.y, 1.0, v.flower.x > 0.5)) + vec3<f32>(0.55, 0.68, 1.0) * G.ambient_ground.w);
    if (v.light.y > 0.02) { find_lamp(v.rel, vec3<f32>(0.0, 1.0, 0.0)); c += albedo * LAMP.rgb * pow(v.light.y, 1.9) * G.block_light.w * 0.8; }
    c += albedo * (held_light(v.rel, v.n) + dynamic_light(v.rel, v.n));
    if (G.weather.y > 0.0) { c = mix(c, (G.ambient_sky.rgb + G.key_color.rgb * sh * 0.5) * 0.8, G.weather.y * v.uv.y * 0.7); }
    return vec4<f32>(undither(apply_fog(c + law_ripple(v.rel), v.rel), v.clip.xy), 1.0);
}
