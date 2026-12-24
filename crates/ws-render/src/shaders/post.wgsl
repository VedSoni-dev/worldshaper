// ---- post.wgsl : bloom, tonemap + grade, anti-aliasing, blits. Group 1 here is (source, second source, sampler) ----
@group(1) @binding(0) var src: texture_2d<f32>;
@group(1) @binding(1) var src2: texture_2d<f32>;
@group(1) @binding(2) var samp: sampler;

@vertex fn vs_post(@builtin(vertex_index) vi: u32) -> FsTri { return fullscreen(vi); }

fn tap(uv: vec2<f32>) -> vec3<f32> { return textureSampleLevel(src, samp, uv, 0.0).rgb; }

// 13-tap downsample: wide and stable, so small bright things bloom without flicker.
fn down13(uv: vec2<f32>, spread: f32) -> vec3<f32> {
    let px = spread / vec2<f32>(textureDimensions(src));
    let a = tap(uv + px * vec2<f32>(-2.0, -2.0)); let b = tap(uv + px * vec2<f32>(0.0, -2.0)); let c = tap(uv + px * vec2<f32>(2.0, -2.0));
    let d = tap(uv + px * vec2<f32>(-2.0, 0.0)); let e = tap(uv); let f = tap(uv + px * vec2<f32>(2.0, 0.0));
    let g = tap(uv + px * vec2<f32>(-2.0, 2.0)); let h = tap(uv + px * vec2<f32>(0.0, 2.0)); let i = tap(uv + px * vec2<f32>(2.0, 2.0));
    let j = tap(uv + px * vec2<f32>(-1.0, -1.0)); let k = tap(uv + px * vec2<f32>(1.0, -1.0));
    let l = tap(uv + px * vec2<f32>(-1.0, 1.0)); let m = tap(uv + px * vec2<f32>(1.0, 1.0));
    return e * 0.125 + (a + c + g + i) * 0.03125 + (b + d + f + h) * 0.0625 + (j + k + l + m) * 0.125;
}
@fragment fn fs_bloom_first(v: FsTri) -> @location(0) vec4<f32> {
    // the first level is a quarter of the scene: taps spread twice as wide to cover it
    var c = down13(v.uv, 2.0) * G.post.x;
    if (!(c.r + c.g + c.b < 1.0e6)) { c = vec3<f32>(0.0); }
    // soft knee: only what is brighter than paper white feeds the bloom
    let br = max(c.r, max(c.g, c.b));
    let knee = clamp(br - 0.75, 0.0, 0.8);
    let w = max(br - 1.15, knee * knee / 1.6) / max(br, 1e-4);
    // very bright things give their colour, not their whole power: a lamp bleeds, it does not burn a hole
    c = c * w; c = c / (1.0 + max(c.r, max(c.g, c.b)) * 0.16);
    return vec4<f32>(c, 1.0);
}
@fragment fn fs_down(v: FsTri) -> @location(0) vec4<f32> { return vec4<f32>(down13(v.uv, 1.0), 1.0); }
// 3x3 tent upsample; blended additively onto the next larger level.
@fragment fn fs_up(v: FsTri) -> @location(0) vec4<f32> {
    let px = 1.0 / vec2<f32>(textureDimensions(src));
    var c = tap(v.uv) * 4.0;
    c += (tap(v.uv + px * vec2<f32>(-1.0, 0.0)) + tap(v.uv + px * vec2<f32>(1.0, 0.0)) + tap(v.uv + px * vec2<f32>(0.0, -1.0)) + tap(v.uv + px * vec2<f32>(0.0, 1.0))) * 2.0;
    c += tap(v.uv + px * vec2<f32>(-1.0, -1.0)) + tap(v.uv + px * vec2<f32>(1.0, -1.0)) + tap(v.uv + px * vec2<f32>(-1.0, 1.0)) + tap(v.uv + px * vec2<f32>(1.0, 1.0));
    return vec4<f32>(c / 16.0, 1.0);
}

// The film curve used for ACES (Stephen Hill's fit): colours stay deep in the middle, highlights roll off calmly towards paper.
fn curve(x: vec3<f32>) -> vec3<f32> {
    let c = x / 0.66;
    let v = vec3<f32>(dot(c, vec3<f32>(0.59719, 0.35458, 0.04823)), dot(c, vec3<f32>(0.07600, 0.90834, 0.01566)), dot(c, vec3<f32>(0.02840, 0.13383, 0.83777)));
    let f = (v * (v + 0.0245786) - 0.000090537) / (v * (0.983729 * v + 0.4329510) + 0.238081);
    return clamp(vec3<f32>(dot(f, vec3<f32>(1.60475, -0.53108, -0.07367)), dot(f, vec3<f32>(-0.10208, 1.10813, -0.00605)), dot(f, vec3<f32>(-0.00327, -0.07276, 1.07602))), vec3<f32>(0.0), vec3<f32>(1.0));
}
@fragment fn fs_tonemap(v: FsTri) -> @location(0) vec4<f32> {
    var uv = v.uv;
    if (G.post.z > 0.5) {
        // underwater: slow wobble
        let t = G.cam_frac.w;
        uv += vec2<f32>(sin(uv.y * 18.0 + t * 1.7), cos(uv.x * 15.0 + t * 1.3)) * 0.0022;
    }
    var c = textureSampleLevel(src, samp, uv, 0.0).rgb * G.post.x;
    let bloom = textureSampleLevel(src2, samp, uv, 0.0).rgb;
    c += bloom * G.post.y;
    if (G.sun_screen.z > 0.0) {
        // shafts of low sun: the blurred bright sky smeared along the line to the sun, so whatever stands in the way cuts them
        let to_sun = G.sun_screen.xy - uv;
        let jit = hash21(floor(v.pos.xy)) / 10.0;
        var acc = vec3<f32>(0.0);
        for (var i = 1; i <= 10; i++) {
            let k = (f32(i) / 10.0 + jit) * 0.9;
            acc += textureSampleLevel(src2, samp, uv + to_sun * k, 0.0).rgb * (1.0 - k * 0.6);
        }
        let reach = 1.0 - smoothstep(0.25, 1.15, length(to_sun * vec2<f32>(G.cam_up.w, 1.0)));
        c += acc * (G.sun_screen.z * reach * 0.1);
    }
    // the biome's grade, before the curve: contrast about a middle grey, darks and lights each leaning their own way
    let l = luma(c);
    let piv = 0.16;
    c *= pow(clamp(l, 0.045, 2.0) / piv, G.grade_lo.w - 1.0);
    c *= mix(G.grade_lo.rgb * vec3<f32>(0.95, 1.0, 1.06), G.grade_hi.rgb * vec3<f32>(1.04, 1.0, 0.95), smoothstep(0.03, 0.8, l));
    // lift the deep shadows a little: what stands in shade stays readable
    c += c * 0.45 * (1.0 - smoothstep(0.0, 0.16, l));
    var m = curve(c);
    let ml = luma(m);
    m = max(mix(vec3<f32>(ml), m, G.grade_hi.w * 1.10), vec3<f32>(0.0));
    // vignette and paper grain
    let q = (v.uv - 0.5) * vec2<f32>(1.0, 0.82);
    m *= 1.0 - 0.10 * smoothstep(0.32, 0.95, length(q) * 1.25);
    let gr = hash21(floor(v.pos.xy * 0.75) + vec2<f32>(f32(G.cam_block.w & 63), 0.0)) - 0.5;
    let paper = hash21(floor(v.pos.xy * 0.5)) - 0.5;
    m += (gr * 0.004 + paper * 0.003) * (0.25 + 0.75 * smoothstep(0.02, 0.35, ml));
    // half a step of noise so 8 bits show no bands in the dark
    m += (vec3<f32>(gr, paper, -gr) * m + vec3<f32>(gr) * 0.02) * 0.012;
    // brightness setting: gamma around the default
    m = pow(max(m, vec3<f32>(0.0)), vec3<f32>(G.extra.x));
    return vec4<f32>(m, 1.0);
}

// Colour-vision assistance: daltonise by shifting the lost contrast into channels the viewer keeps.
fn daltonize(c: vec3<f32>, mode: u32) -> vec3<f32> {
    let lms = vec3<f32>(17.8824 * c.r + 43.5161 * c.g + 4.11935 * c.b, 3.45565 * c.r + 27.1554 * c.g + 3.86714 * c.b, 0.0299566 * c.r + 0.184309 * c.g + 1.46709 * c.b);
    var s = lms;
    if (mode == 1u) { s.x = 2.02344 * lms.y - 2.52581 * lms.z; }
    else if (mode == 2u) { s.y = 0.494207 * lms.x + 1.24827 * lms.z; }
    else { s.z = -0.395913 * lms.x + 0.801109 * lms.y; }
    let sim = vec3<f32>(0.0809444479 * s.x - 0.130504409 * s.y + 0.116721066 * s.z, -0.0102485335 * s.x + 0.0540193266 * s.y - 0.113614708 * s.z, -0.000365296938 * s.x - 0.00412161469 * s.y + 0.693511405 * s.z);
    let err = c - sim;
    return clamp(c + vec3<f32>(0.0, 0.7 * err.r + err.g, 0.7 * err.r + err.b), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn pl(c: vec3<f32>) -> f32 { return sqrt(max(dot(c, vec3<f32>(0.299, 0.587, 0.114)), 0.0)); }
// Edge-directed anti-aliasing on the tonemapped image (FXAA family), plus the upscale when the scene is rendered smaller.
@fragment fn fs_aa(v: FsTri) -> @location(0) vec4<f32> {
    let px = 1.0 / vec2<f32>(textureDimensions(src));
    let uv = v.uv;
    let cm = tap(uv);
    var out = cm;
    if (G.misc.z > 0.5) {
        let ln = pl(tap(uv + vec2<f32>(0.0, -px.y))); let ls = pl(tap(uv + vec2<f32>(0.0, px.y)));
        let lw = pl(tap(uv + vec2<f32>(-px.x, 0.0))); let le = pl(tap(uv + vec2<f32>(px.x, 0.0)));
        let lm = pl(cm);
        let lo = min(lm, min(min(ln, ls), min(lw, le)));
        let hi = max(lm, max(max(ln, ls), max(lw, le)));
        let range = hi - lo;
        if (range > max(0.035, hi * 0.11)) {
            let lnw = pl(tap(uv + vec2<f32>(-px.x, -px.y))); let lne = pl(tap(uv + vec2<f32>(px.x, -px.y)));
            let lsw = pl(tap(uv + vec2<f32>(-px.x, px.y))); let lse = pl(tap(uv + vec2<f32>(px.x, px.y)));
            let eh = abs(lnw + lsw - 2.0 * lw) + 2.0 * abs(ln + ls - 2.0 * lm) + abs(lne + lse - 2.0 * le);
            let ev = abs(lnw + lne - 2.0 * ln) + 2.0 * abs(lw + le - 2.0 * lm) + abs(lsw + lse - 2.0 * ls);
            let horz = eh >= ev;
            let l1 = select(lw, ln, horz); let l2 = select(le, ls, horz);
            let g1 = abs(l1 - lm); let g2 = abs(l2 - lm);
            let steep1 = g1 >= g2;
            var step_len = select(px.x, px.y, horz);
            if (steep1) { step_len = -step_len; }
            let grad = 0.25 * max(g1, g2);
            let lavg = select(0.5 * (l2 + lm), 0.5 * (l1 + lm), steep1);
            var cuv = uv;
            if (horz) { cuv.y += step_len * 0.5; } else { cuv.x += step_len * 0.5; }
            let off = select(vec2<f32>(0.0, px.y), vec2<f32>(px.x, 0.0), horz);
            var uv1 = cuv - off; var uv2 = cuv + off;
            var e1 = pl(tap(uv1)) - lavg; var e2 = pl(tap(uv2)) - lavg;
            var done1 = abs(e1) >= grad; var done2 = abs(e2) >= grad;
            for (var i = 0; i < 7; i++) {
                if (done1 && done2) { break; }
                let stp = 1.0 + f32(i) * 0.75;
                if (!done1) { uv1 -= off * stp; e1 = pl(tap(uv1)) - lavg; done1 = abs(e1) >= grad; }
                if (!done2) { uv2 += off * stp; e2 = pl(tap(uv2)) - lavg; done2 = abs(e2) >= grad; }
            }
            let d1 = select(uv.y - uv1.y, uv.x - uv1.x, horz);
            let d2 = select(uv2.y - uv.y, uv2.x - uv.x, horz);
            let near1 = d1 < d2;
            let dmin = min(d1, d2);
            let span = max(d1 + d2, 1e-6);
            var pix = 0.5 - dmin / span;
            let end_e = select(e2, e1, near1);
            if ((end_e < 0.0) == (lm - lavg < 0.0)) { pix = 0.0; }
            // sub-pixel blend for lone bright pixels
            let avg = (2.0 * (ln + ls + lw + le) + lnw + lne + lsw + lse) / 12.0;
            let sub = clamp(abs(avg - lm) / range, 0.0, 1.0);
            let subk = smoothstep(0.0, 1.0, sub);
            pix = max(pix, subk * subk * 0.6);
            var fuv = uv;
            if (horz) { fuv.y += pix * step_len; } else { fuv.x += pix * step_len; }
            out = tap(fuv);
        }
    }
    if (G.misc.w > 0.0) {
        // light sharpen after an upscale
        let b = (tap(uv + vec2<f32>(px.x, 0.0)) + tap(uv - vec2<f32>(px.x, 0.0)) + tap(uv + vec2<f32>(0.0, px.y)) + tap(uv - vec2<f32>(0.0, px.y))) * 0.25;
        out = clamp(out + (out - b) * G.misc.w, vec3<f32>(0.0), vec3<f32>(1.0));
    }
    let cv = u32(G.post2.x);
    if (cv != 0u) { out = daltonize(out, cv); }
    if (G.extra.z < 0.5) { out = pow(out, vec3<f32>(1.0 / 2.2)); }
    return vec4<f32>(out, 1.0);
}

// Plain bilinear copy; 2x2 taps make it a fair box filter for reductions up to 4x.
@fragment fn fs_copy(v: FsTri) -> @location(0) vec4<f32> {
    let px = 0.5 / vec2<f32>(textureDimensions(src));
    let s = f32(textureDimensions(src).x) * abs(dpdx(v.uv).x);
    let k = clamp(s * 0.5, 0.0, 2.0);
    let c = tap(v.uv + px * vec2<f32>(-k, -k)) + tap(v.uv + px * vec2<f32>(k, -k)) + tap(v.uv + px * vec2<f32>(-k, k)) + tap(v.uv + px * vec2<f32>(k, k));
    return vec4<f32>(c * 0.25, 1.0);
}
