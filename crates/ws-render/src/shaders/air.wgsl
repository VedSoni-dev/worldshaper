// ---- air.wgsl : what happens between surfaces. Contact darkness (half resolution), lit air (quarter resolution), and the mirrors
// in puddles. Group 2 = view (scene depth, a picture, sampler); the air and puddle passes also read group 1. ----
@group(2) @binding(0) var scene_depth: texture_depth_2d;
@group(2) @binding(1) var scene_color: texture_2d<f32>;
@group(2) @binding(2) var view_samp: sampler;

@vertex fn vs_air(@builtin(vertex_index) vi: u32) -> FsTri { return fullscreen(vi); }

fn place(uv: vec2<f32>, lin: f32) -> vec3<f32> { let r = view_ray(uv); return r * (lin / max(dot(r, G.cam_fwd.xyz), 1e-3)); }
fn place_px(px: vec2<i32>) -> vec3<f32> {
    let dim = vec2<i32>(G.screen.xy);
    let q = clamp(px, vec2<i32>(0), dim - 1);
    return place((vec2<f32>(q) + 0.5) * G.screen.zw, linear_depth(textureLoad(scene_depth, q, 0)));
}
// The flat normal of what stands at a pixel, from the nearer neighbour on each side so edges do not smear.
fn face_at(px: vec2<i32>, p: vec3<f32>) -> vec3<f32> {
    let r = place_px(px + vec2<i32>(1, 0)) - p; let l = p - place_px(px - vec2<i32>(1, 0));
    let d = place_px(px + vec2<i32>(0, 1)) - p; let u = p - place_px(px - vec2<i32>(0, 1));
    let x = select(l, r, dot(r, r) < dot(l, l)); let y = select(u, d, dot(d, d) < dot(u, u));
    let n = cross(y, x);
    return n / max(length(n), 1e-9);
}

const AO_REACH: f32 = 1.1;
@fragment fn fs_contact(v: FsTri) -> @location(0) vec4<f32> {
    let px = vec2<i32>(v.pos.xy) * 2;
    let raw = textureLoad(scene_depth, px, 0);
    let lin = linear_depth(raw);
    // nothing behind the horizon, nothing for the hand in front of the eye
    if (raw <= 0.0 || lin < 0.3 || lin > 90.0) { return vec4<f32>(1.0); }
    let p = place_px(px);
    let n = face_at(px, p);
    let e = -normalize(p);
    // reach in full-resolution pixels
    let reach = clamp(AO_REACH / (lin * G.cam_right.w * 2.0) * G.screen.y, 6.0, 150.0);
    let turn = dither(v.pos.xy) * PI;
    let start = fract(dither(v.pos.yx + 31.0) * 7.0);
    var occ = 0.0;
    for (var a = 0; a < 3; a++) {
        let ang = turn + f32(a) * PI / 3.0;
        let dir = vec2<f32>(cos(ang), sin(ang));
        for (var side = -1.0; side < 2.0; side += 2.0) {
            var top = 0.0;
            for (var k = 0; k < 3; k++) {
                let r = (f32(k) + 0.35 + 0.65 * start) / 3.0;
                let q = place_px(px + vec2<i32>(dir * side * (r * r * reach + 1.5))) - p;
                let d2 = dot(q, q);
                let up = dot(q, n) / max(sqrt(d2), 1e-3);
                top = max(top, (up - 0.10) * clamp(1.0 - d2 / (AO_REACH * AO_REACH), 0.0, 1.0));
            }
            occ += top;
        }
    }
    let _e = e;
    return vec4<f32>(clamp(1.0 - occ / 6.0 * 1.75, 0.0, 1.0));
}
// 4 x 4 box over the noise tile, keeping to the same surface.
@fragment fn fs_contact_soft(v: FsTri) -> @location(0) vec4<f32> {
    let px = vec2<i32>(v.pos.xy);
    let here = linear_depth(textureLoad(scene_depth, px * 2, 0));
    let dim = vec2<i32>(textureDimensions(scene_color));
    var sum = 0.0; var w = 0.0;
    for (var y = -2; y < 2; y++) { for (var x = -2; x < 2; x++) {
        let q = clamp(px + vec2<i32>(x, y), vec2<i32>(0), dim - 1);
        let d = linear_depth(textureLoad(scene_depth, q * 2, 0));
        let k = exp(-abs(d - here) / (0.04 * here + 0.05)) + 1e-4;
        sum += textureLoad(scene_color, q, 0).r * k; w += k;
    } }
    return vec4<f32>(sum / w);
}
// Multiplied into the scene: cool, never black, gone where the haze has taken over.
@fragment fn fs_contact_apply(v: FsTri) -> @location(0) vec4<f32> {
    let px = vec2<i32>(v.pos.xy);
    let raw = textureLoad(scene_depth, px, 0);
    let lin = linear_depth(raw);
    if (raw <= 0.0 || lin > 90.0) { discard; }
    let base = (v.pos.xy - 1.0) * 0.5;
    let q0 = vec2<i32>(floor(base)); let f = fract(base);
    let dim = vec2<i32>(textureDimensions(scene_color)) - 1;
    var sum = 0.0; var w = 0.0;
    for (var i = 0; i < 4; i++) {
        let o = vec2<i32>(i & 1, i >> 1u);
        let q = clamp(q0 + o, vec2<i32>(0), dim);
        let b = mix(1.0 - f.x, f.x, f32(o.x)) * mix(1.0 - f.y, f.y, f32(o.y));
        let d = linear_depth(textureLoad(scene_depth, q * 2, 0));
        let k = (b + 0.02) * exp(-abs(d - lin) / (0.03 * lin + 0.04));
        sum += textureLoad(scene_color, q, 0).r * k; w += k;
    }
    let ao = mix(sum / max(w, 1e-5), 1.0, step(w, 1e-4));
    let far = smoothstep(45.0, 90.0, lin);
    let p = place((v.pos.xy) * G.screen.zw, lin);
    let k = mix(ao, 1.0, max(far, fog_amount(p)));
    return vec4<f32>(mix(vec3<f32>(0.20, 0.23, 0.33), vec3<f32>(1.0), k), 1.0);
}

// Low mist lying in the hollows, sunlight and moonlight caught in it between shadows, and the glow that hangs round lamps.
const AIR_STEPS: i32 = 14;
@fragment fn fs_air(v: FsTri) -> @location(0) vec4<f32> {
    let px = vec2<i32>(v.pos.xy) * 4 + 2;
    let dim = vec2<i32>(G.screen.xy);
    let uv = v.uv;
    let ray = view_ray(uv);
    let raw = textureLoad(scene_depth, clamp(px, vec2<i32>(0), dim - 1), 0);
    var far = 130.0;
    if (raw > 0.0) { far = min(far, linear_depth(raw) / max(dot(ray, G.cam_fwd.xyz), 1e-3)); }
    let l = G.key_dir.xyz;
    let toward = max(dot(ray, l), 0.0);
    let phase = 0.34 + 0.75 * pow(toward, 5.0) + 0.7 * pow(toward, 36.0);
    let sun = G.key_color.rgb * G.key_dir.w * phase;
    let open = 1.0 - 0.94 * G.post.w;
    let soft = (G.ambient_sky.rgb * 0.95 + G.sky_horizon.rgb * 0.16) * open + vec3<f32>(0.4, 0.6, 0.9) * G.ambient_ground.w * 0.8;
    let jit = dither(v.pos.xy);
    var sum = vec3<f32>(0.0); var seen = 1.0; var last = 0.0;
    for (var i = 0; i < AIR_STEPS; i++) {
        let k = (f32(i) + jit) / f32(AIR_STEPS);
        let t = far * k * (0.35 + 0.65 * k);
        let step_len = max(far * (f32(i + 1) / f32(AIR_STEPS)) * (0.35 + 0.65 * f32(i + 1) / f32(AIR_STEPS)) - last, 0.0);
        last += step_len;
        let p = ray * t;
        // mist: full below its top, thinning above, in slow drifts
        let w = p.xz + G.cam_wrap.xz;
        let drift = noise2(w + G.wind.xy * G.cam_frac.w * 1.2, 64.0).r * 0.65 + noise2(w - vec2<f32>(G.cam_frac.w * 0.35, 0.0), 32.0).g * 0.35;
        let mist = G.air.x * 0.034 * exp(-max(p.y - G.air.y, 0.0) / G.air.z) * smoothstep(0.22, 0.72, drift);
        var sh = 1.0;
        if (G.shadow.w > 0.5 && G.key_dir.w > 0.01) {
            let layer = select(1, 0, t < G.shadow.x);
            if (t < G.shadow.y) {
                let c = G.shadow_vp[layer] * vec4<f32>(p, 1.0);
                sh = textureSampleCompareLevel(shadow_map, shadow_samp, vec2<f32>(c.x * 0.5 + 0.5, 0.5 - c.y * 0.5), layer, c.z);
            }
        }
        let lamp = textureSampleLevel(lamp_tint, repeat_samp, (p + G.cam_wrap.xyz) / 256.0, 0.0);
        let glow = lamp.rgb * lamp.a * lamp.a * (1.0 - smoothstep(80.0, 104.0, max(abs(p.x), abs(p.z)))) * (1.0 - 0.85 * G.ambient_sky.w * open);
        var light = sun * sh * open;
        if (G.post.z > 0.5) {
            // under water: beams fall in moving curtains and lose their red
            let q = p.xz + G.cam_wrap.xz - l.xz / max(l.y, 0.25) * p.y;
            let b = noise2(q + vec2<f32>(G.cam_frac.w * 0.25, G.cam_frac.w * 0.15), 16.0).b * noise2(q - vec2<f32>(G.cam_frac.w * 0.2, 0.0), 10.6666667).r;
            light *= smoothstep(0.20, 0.42, b) * G.water_tint.rgb * 9.0 * exp(-t * 0.02);
        }
        let add = mist * (light * 0.9 + soft + glow * 0.45) + G.air.w * (light * 0.0062 * exp(-t * 0.045) + glow * 0.0085);
        let pass_k = exp(-mist * step_len);
        sum += seen * add * step_len * 0.5 * (1.0 + pass_k);
        seen *= pass_k;
    }
    return vec4<f32>(sum, 1.0 - seen);
}
@fragment fn fs_air_apply(v: FsTri) -> @location(0) vec4<f32> {
    let px = 1.0 / vec2<f32>(textureDimensions(scene_color));
    var c = textureSampleLevel(scene_color, view_samp, v.uv, 0.0) * 0.36;
    c += (textureSampleLevel(scene_color, view_samp, v.uv + px * vec2<f32>(1.1, 0.4), 0.0) + textureSampleLevel(scene_color, view_samp, v.uv + px * vec2<f32>(-0.4, 1.1), 0.0)
        + textureSampleLevel(scene_color, view_samp, v.uv + px * vec2<f32>(-1.1, -0.4), 0.0) + textureSampleLevel(scene_color, view_samp, v.uv + px * vec2<f32>(0.4, -1.1), 0.0)) * 0.16;
    return vec4<f32>(undither(c.rgb, v.pos.xy), c.a);
}

// Standing rain mirrors what stands over it. The ground has already darkened, smoothed and taken the sky's reflection there.
@group(3) @binding(0) var rain_map: texture_depth_2d;
@fragment fn fs_puddles(v: FsTri) -> @location(0) vec4<f32> {
    let px = vec2<i32>(v.pos.xy);
    let raw = textureLoad(scene_depth, px, 0);
    if (raw <= 0.0) { discard; }
    let p = place(v.pos.xy * G.screen.zw, linear_depth(raw));
    let dist = length(p);
    if (dist > 60.0 || p.y > -0.2) { discard; }
    let pud = puddle_at(p.xz + G.cam_wrap.xz) * (1.0 - smoothstep(40.0, 60.0, dist));
    if (pud < 0.02) { discard; }
    let n = face_at(px, p);
    if (n.y < 0.985) { discard; }
    if (G.rain.z > 0.0) {
        let uv = vec2<f32>(0.5) - (p.xz - G.rain.xy) / (2.0 * G.rain.z);
        if (uv.x > 0.0 && uv.x < 1.0 && uv.y > 0.0 && uv.y < 1.0) {
            let roof = G.rain.w - textureLoad(rain_map, vec2<i32>(uv * vec2<f32>(textureDimensions(rain_map))), 0) * 600.0;
            if (p.y < roof - 0.6) { discard; }
        }
    }
    let e = p / dist;
    let t = G.cam_frac.w;
    let w = p.xz + G.cam_wrap.xz;
    let r1 = noise2(w + vec2<f32>(t * 0.05, t * 0.04), 4.0).ra - 0.5;
    let up = normalize(vec3<f32>(r1.x * 0.02 + r1.y * 0.02 * G.weather.z, 1.0, r1.y * 0.02));
    let fr = 0.05 + 0.95 * pow(1.0 - clamp(dot(up, -e), 0.0, 1.0), 5.0);
    let m = mirror(p + vec3<f32>(0.0, 0.03, 0.0), reflect(e, up), dither(v.pos.xy));
    let k = m.hit * pud * clamp(fr * 1.5, 0.0, 0.95) * (1.0 - fog_amount(p));
    return vec4<f32>(m.color * k, k);
}
