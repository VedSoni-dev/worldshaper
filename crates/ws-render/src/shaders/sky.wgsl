// ---- sky.wgsl : sky dome (sun, moon, stars) at the far plane, and the cloud layer in the translucent stage ----
@group(2) @binding(0) var scene_depth: texture_depth_2d;

@vertex fn vs_sky(@builtin(vertex_index) vi: u32) -> FsTri { return fullscreen(vi); }

// How much a lightning flash lifts the sky along `d`: the whole sky a little, the side where the bolt stands much more.
fn flash_glow(d: vec3<f32>) -> f32 {
    if (G.weather.w <= 0.0) { return 0.0; }
    let hl = max(length(d.xz), 1e-3);
    let toward = max(dot(d.xz / hl, G.bolt.xy), 0.0);
    return G.weather.w * (0.05 + 0.42 * pow(toward, 6.0) * (1.0 - 0.5 * clamp(d.y, 0.0, 1.0)));
}

fn disc(d: vec3<f32>, to: vec3<f32>, radius: f32) -> vec2<f32> {
    // position inside a disc of angular `radius` (radians) around `to`: xy in -1..1, or outside
    let up = normalize(cross(cross(to, vec3<f32>(0.0, 1.0, 0.001)), to));
    let right = normalize(cross(up, to));
    let k = dot(d, to);
    if (k <= 0.0) { return vec2<f32>(9.0); }
    return vec2<f32>(dot(d, right), dot(d, up)) / (k * tan(radius));
}

fn stars(dv: vec3<f32>) -> f32 {
    // the star field turns with the hours, about the axis the sun goes round
    let turn = vec2<f32>(cos(G.sky_fx.z), sin(G.sky_fx.z));
    let d = vec3<f32>(dv.x * turn.x + dv.y * turn.y, dv.y * turn.x - dv.x * turn.y, dv.z);
    let dens = G.sky_fx.y;
    // a river of small stars across the sky, a pale wash at the usual density and a blaze when the law crowds the sky
    let axis = vec3<f32>(0.55, 0.31, 0.775);
    let off = dot(d, axis);
    let wisp = textureSampleLevel(noise_tex, repeat_samp, d.xy * 0.9 + d.z * 0.37, 0.0).g;
    let river = exp(-off * off * 26.0) * (0.35 + 0.65 * wisp);
    // hash points on a cube-face grid: no stretching at the poles
    let a = abs(d);
    var uv: vec2<f32>; var face: f32;
    if (a.y >= a.x && a.y >= a.z) { uv = d.xz / a.y; face = select(1.0, 2.0, d.y > 0.0); }
    else if (a.x >= a.z) { uv = d.zy / a.x; face = select(3.0, 4.0, d.x > 0.0); }
    else { uv = d.xy / a.z; face = select(5.0, 6.0, d.z > 0.0); }
    let g = uv * 70.0;
    let id = floor(g);
    let rnd = hash22(id + face * 37.0);
    let rnd2 = hash21(id * 1.7 + face * 11.0);
    let wash = river * (0.030 + 0.035 * dens) * min(dens, 1.5);
    if (rnd2 > (0.13 + 0.30 * river) * dens) { return wash; }
    let p = fract(g) - 0.5 - (rnd - 0.5) * 0.7;
    let size = 0.04 + 0.11 * rnd.x * rnd.x * rnd.x;
    let tw = 0.7 + 0.3 * sin(G.cam_frac.w * (2.0 + rnd.y * 9.0) + rnd.x * 40.0);
    return wash + smoothstep(size, size * 0.3, length(p)) * (0.35 + 1.5 * rnd.y * rnd.y) * tw;
}

// One moon: a flat disc with a painted terminator. `vis` 0..1 fades it in, `ph` is its phase, `tint` its paint.
fn moon(c_in: vec3<f32>, d: vec3<f32>, dir: vec3<f32>, rad: f32, ph: f32, tint: vec3<f32>, vis: f32, night: f32) -> vec3<f32> {
    var c = c_in;
    if (vis <= 0.0) { return c; }
    let mp = disc(d, dir, rad);
    let mr = length(mp);
    if (mr >= 1.6) { return c; }
    let k = cos(ph * 6.2831853);
    // lit side is where x exceeds the terminator ellipse
    let term = k * sqrt(max(1.0 - mp.y * mp.y, 0.0));
    let lit = select(smoothstep(-term - 0.06, -term + 0.06, -mp.x), smoothstep(term - 0.06, term + 0.06, mp.x), ph < 0.5);
    let in_disc = smoothstep(1.0, 0.94, mr);
    let seas = textureSampleLevel(noise_tex, repeat_samp, mp * 0.11 + dir.xz * 3.1 + vec2<f32>(0.3, 0.6), 0.0).b;
    let pits = textureSampleLevel(noise_tex, repeat_samp, mp * 0.31 + dir.zx * 5.3, 0.0).g;
    let mare = 0.80 + 0.17 * seas + 0.06 * pits;
    let up = smoothstep(-0.05, 0.05, dir.y) * (0.25 + 0.75 * night) * vis;
    let face = mix(vec3<f32>(0.035, 0.045, 0.08), vec3<f32>(0.92, 0.95, 1.0) * tint * mare * mare * 0.92, lit);
    c = mix(c, face, in_disc * up);
    c += vec3<f32>(0.5, 0.6, 0.9) * tint * smoothstep(1.6, 1.0, mr) * (1.0 - in_disc) * 0.10 * up * (0.3 + 0.7 * lit);
    return c;
}
const MOON_PAINT: array<vec3<f32>, 4> = array<vec3<f32>, 4>(vec3<f32>(1.0, 0.78, 0.70), vec3<f32>(0.72, 1.0, 0.86), vec3<f32>(1.0, 0.90, 0.62), vec3<f32>(0.74, 0.80, 1.0));

// Curtains of cold light: folded bands on a plane high up, brightest at their lower hem.
fn aurora(d: vec3<f32>) -> vec3<f32> {
    let t = G.cam_frac.w;
    var sum = vec3<f32>(0.0);
    for (var i = 0; i < 9; i++) {
        let k = f32(i) / 9.0;
        let p = d.xz / (d.y + 0.22) * (1.0 + k * 0.42);
        let warp = textureSampleLevel(noise_tex, repeat_samp, p * 0.11 + vec2<f32>(t * 0.0016, 0.0), 0.0).rg - 0.5;
        let band = textureSampleLevel(noise_tex, repeat_samp, vec2<f32>(p.x * 0.05 + warp.x * 0.5, p.y * 0.21 + warp.y * 0.7 + t * 0.0011), 0.0).r;
        let fold = pow(1.0 - clamp(abs(band - 0.52) * 7.5, 0.0, 1.0), 2.0);
        let rays = 0.55 + 0.45 * textureSampleLevel(noise_tex, repeat_samp, vec2<f32>(p.x * 0.9 + warp.x * 3.0, t * 0.004), 0.0).a;
        sum += mix(vec3<f32>(0.10, 0.95, 0.52), vec3<f32>(0.42, 0.18, 0.90), k) * fold * rays * (1.0 - k) * (1.0 - k);
    }
    return sum * 0.055 * smoothstep(0.02, 0.22, d.y) * smoothstep(0.98, 0.55, d.y);
}

@fragment fn fs_sky(v: FsTri) -> @location(0) vec4<f32> {
    let d = view_ray(v.uv);
    var c = sky_base(d);
    // a hand-laid wash: very soft horizontal streaks
    let az = atan2(d.z, d.x);
    let streak = textureSampleLevel(noise_tex, repeat_samp, vec2<f32>(az * 0.35, d.y * 2.2), 0.0).r - 0.5;
    c *= 1.0 + streak * 0.07 * (1.0 - smoothstep(0.0, 0.8, abs(d.y)));
    let night = G.sky_zenith.w;
    if (night > 0.01 && d.y > -0.05) {
        c += vec3<f32>(0.85, 0.9, 1.0) * stars(d) * night * smoothstep(-0.05, 0.25, d.y) * 0.9;
    }
    // sun: a warm core, a paler band, then glow
    let sp = disc(d, G.sun_dir.xyz, 0.0235);
    let sr = length(sp);
    if (sr < 3.0) {
        let low = 1.0 - smoothstep(0.0, 0.35, G.sun_dir.w);
        let sun_col = mix(vec3<f32>(1.0, 0.93, 0.78), vec3<f32>(1.0, 0.55, 0.26), low);
        let core = smoothstep(1.0, 0.86, sr);
        let band = smoothstep(1.55, 1.05, sr) * 0.22;
        let up = smoothstep(-0.09, 0.02, G.sun_dir.w) * G.key_dir.w;
        c += sun_col * (core * 14.0 + band * 3.0) * up;
    }
    // moons: the far, small ones first, so the first moon passes in front. A moon that a law adds grows as it fades in.
    let mrad = 0.0227 * G.sky_glow.w;
    for (var i = 3; i >= 0; i--) {
        let vis = clamp(G.sky_fx.x - 1.0 - f32(i), 0.0, 1.0);
        if (vis > 0.0) {
            c = moon(c, d, G.moons[i].xyz, mrad * G.moons[i].w * (0.55 + 0.45 * vis), fract(G.moon_dir.w + 0.31 * f32(i + 1)), MOON_PAINT[i], vis, night);
        }
    }
    let vis0 = clamp(G.sky_fx.x, 0.0, 1.0);
    c = moon(c, d, G.moon_dir.xyz, mrad * (0.55 + 0.45 * vis0), G.moon_dir.w, vec3<f32>(1.0), vis0, night);
    if (G.mote.z > 0.01 && night > 0.05 && d.y > 0.02) { c += aurora(d) * (G.mote.z * night); }
    c += vec3<f32>(0.5, 0.58, 0.8) * flash_glow(d);
    return vec4<f32>(undither(c, v.pos.xy), 1.0);
}

// Cut-paper clouds on a plane, drawn over whatever is farther away than the layer.
@vertex fn vs_clouds(@builtin(vertex_index) vi: u32) -> FsTri { return fullscreen(vi); }
// A lightning bolt as seen along view ray `d`: a thin jagged line from the cloud base to the ground with one fork, and a glow.
fn bolt(d: vec3<f32>) -> f32 {
    let strength = G.bolt.w;
    if (strength <= 0.02) { return 0.0; }
    let hl = length(d.xz);
    if (hl < 1e-3) { return 0.0; }
    let dh = d.xz / hl;
    let to = G.bolt.xy;
    if (dot(dh, to) < 0.6) { return 0.0; }
    let el = d.y / hl;                       // tangent of the elevation
    if (el < -0.03 || el > 0.8) { return 0.0; }
    let side = dh.x * to.y - dh.y * to.x;    // sine of the angle off the bolt's bearing
    let seed = G.bolt.z;
    let y = el * 7.0;
    let n1 = textureSampleLevel(noise_tex, repeat_samp, vec2<f32>(y * 0.13 + seed, seed * 0.37), 0.0).r - 0.5;
    let n2 = textureSampleLevel(noise_tex, repeat_samp, vec2<f32>(y * 0.61 + seed * 1.7, 0.21), 0.0).g - 0.5;
    let n3 = textureSampleLevel(noise_tex, repeat_samp, vec2<f32>(y * 2.3 + seed * 2.9, 0.63), 0.0).a - 0.5;
    let down = 0.8 - el;                     // the path wanders more the further it has come
    let path = (n1 * 0.20 + n2 * 0.07 + n3 * 0.02) * (0.25 + down);
    let x = side - path;
    var b = exp(-abs(x) * 520.0) + exp(-abs(x) * 42.0) * 0.14;
    // a fork leaves the trunk part way down and dies out
    let fork_at = 0.38 + 0.2 * fract(seed * 7.3);
    if (el < fork_at) {
        let fd = fork_at - el;
        let fx = side - path - fd * (0.35 + 0.3 * fract(seed * 3.1)) * sign(fract(seed * 5.7) - 0.5) - n3 * 0.05 * fd;
        b += (exp(-abs(fx) * 700.0) * 0.6 + exp(-abs(fx) * 60.0) * 0.05) * smoothstep(0.34, 0.0, fd);
    }
    return b * strength * smoothstep(0.8, 0.6, el);
}

struct CloudHit { color: vec3<f32>, alpha: f32 };
fn cloud_layer(d: vec3<f32>, scene: f32) -> CloudHit {
    var o: CloudHit;
    o.color = vec3<f32>(0.0); o.alpha = 0.0;
    let hgt = G.extra.w;
    if (G.sky_horizon.w <= 0.01 || abs(d.y) < 0.004 || hgt * d.y <= 0.0) { return o; }
    let t = hgt / d.y;
    let fwd = dot(d, G.cam_fwd.xyz);
    var over = 1.0;
    if (t * fwd > scene) {
        // Terrain is in front of the cloud. Show the cloud through it only as far as that terrain has dissolved into the distance.
        over = smoothstep(G.fog_params.z, G.fog_params.w, length(d.xz) * scene / max(fwd, 1e-3));
        if (over <= 0.0) { return o; }
    }
    let xz = d.xz * t;
    let detail = G.quality.y;
    var cov = cloud_cover_at(xz);
    var edge = cov;
    if (detail > 0.5) {
        // finer scallops along the edge only
        let fine = textureSampleLevel(noise_tex, repeat_samp, (xz + G.wind.zw) / 192.0, 0.0).b;
        edge = smoothstep(0.25, 0.62, cov + (fine - 0.5) * 0.55 * (1.0 - abs(cov * 2.0 - 1.0) * 0.4));
    }
    if (edge < 0.004) { return o; }
    // thickness towards the light: two flat tones, like layered paper
    let l = G.key_dir.xyz;
    let toward = cloud_cover_at(xz + l.xz / max(l.y, 0.25) * 34.0 * sign(hgt));
    let thick = clamp(cov * 1.2 - 0.15, 0.0, 1.0);
    let shade = clamp(0.35 + 0.65 * (1.0 - toward * 0.85), 0.0, 1.0);
    let from_below = hgt > 0.0;
    let lit = G.ambient_sky.rgb * 2.2 + G.key_color.rgb * 0.95 * G.key_dir.w + vec3<f32>(0.55, 0.7, 1.0) * G.ambient_ground.w * 3.0;
    let dark = G.ambient_sky.rgb * 1.35 + G.ambient_ground.rgb * 0.4 + G.key_color.rgb * 0.16 * G.key_dir.w + vec3<f32>(0.55, 0.7, 1.0) * G.ambient_ground.w * 1.5;
    var tone = smoothstep(0.38, 0.52, shade);
    if (from_below) { tone = tone * (1.0 - 0.75 * smoothstep(0.25, 0.75, thick)); }
    var c = mix(dark, lit, tone);
    // silver lining towards the sun
    let s = max(dot(d, G.sun_dir.xyz), 0.0);
    c += G.sky_glow.rgb * pow(s, 10.0) * (1.0 - thick) * 0.55;
    c += vec3<f32>(0.6, 0.68, 0.9) * flash_glow(d) * (1.4 - thick * 0.6);
    let dist = length(d.xz * t);
    let haze = 1.0 - exp(-dist * dist * 0.0000022);
    o.color = mix(c, sky_base(d) * G.fog_color.rgb, clamp(haze, 0.0, 1.0));
    o.alpha = edge * (1.0 - smoothstep(1500.0, 3200.0, dist)) * 0.96 * over;
    return o;
}

@fragment fn fs_clouds(v: FsTri) -> @location(0) vec4<f32> {
    let d = view_ray(v.uv);
    let scene = linear_depth(textureLoad(scene_depth, vec2<i32>(v.pos.xy), 0));
    let cloud = cloud_layer(d, scene);
    // lightning strikes far off: in front of the clouds, behind anything nearer than the storm
    let flash = bolt(d) * step(350.0, scene);
    if (cloud.alpha < 0.004 && flash < 0.002) { discard; }
    return vec4<f32>(undither(cloud.color, v.pos.xy) * cloud.alpha + vec3<f32>(0.75, 0.82, 1.0) * flash * 7.0, cloud.alpha);
}
