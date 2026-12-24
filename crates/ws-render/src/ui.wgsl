// The whole interface in one instanced draw: rounded boxes, shadows, glass, glyphs, icons, images, person previews.
// Positions are device pixels, origin top-left. Output is premultiplied linear colour for an sRGB target.
struct Ui { size: vec4<f32>, };   // xy = target px, z = 1 when the target is sRGB, w = time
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
    @location(0) rect: vec4<f32>,
    @location(1) clip: vec4<f32>,
    @location(2) uv: vec4<f32>,
    @location(3) params: vec4<f32>,
    @location(4) cols: vec4<u32>,
};
struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) p: vec2<f32>,                      // px from the rect centre
    @location(1) uv: vec2<f32>,
    @location(2) @interpolate(flat) half: vec2<f32>,
    @location(3) @interpolate(flat) clip: vec4<f32>,
    @location(4) @interpolate(flat) params: vec4<f32>,
    @location(5) @interpolate(flat) cols: vec4<u32>,
    @location(6) t: vec2<f32>,                      // 0..1 across the rect
};

@vertex fn vs(v: VIn) -> VOut {
    var o: VOut;
    var corners = array<vec2<f32>, 6>(vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0));
    let c = corners[v.vi];
    let kind = v.cols.w & 255u;
    // shadows spill outside their rect
    let grow = select(0.0, v.params.z * 1.6 + 1.0, kind == 1u);
    let px = v.rect.xy + c * v.rect.zw + (c * 2.0 - 1.0) * grow;
    o.pos = vec4<f32>(px.x / U.size.x * 2.0 - 1.0, 1.0 - px.y / U.size.y * 2.0, 0.0, 1.0);
    o.p = px - (v.rect.xy + v.rect.zw * 0.5);
    o.uv = mix(v.uv.xy, v.uv.zw, c);
    o.half = v.rect.zw * 0.5;
    o.clip = v.clip; o.params = v.params; o.cols = v.cols; o.t = c;
    return o;
}

fn unpack(u: u32) -> vec4<f32> { return vec4<f32>(f32(u & 255u), f32((u >> 8u) & 255u), f32((u >> 16u) & 255u), f32(u >> 24u)) / 255.0; }
fn lin(c: vec3<f32>) -> vec3<f32> { return select(c, pow(c, vec3<f32>(2.2)), U.size.z > 0.5); }
// Blending happens in linear light, which makes dark tints look thinner than designed; thicken them to match.
fn fix_alpha(c: vec4<f32>) -> f32 { let l = dot(c.rgb, vec3<f32>(0.3, 0.6, 0.1)); return mix(1.0 - pow(1.0 - c.a, 2.2), c.a, clamp(l * 1.5, 0.0, 1.0)); }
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

@fragment fn fs(i: VOut) -> @location(0) vec4<f32> {
    let kind = i.cols.w & 255u;
    let px = i.pos.xy;
    let cl = min(min(px.x - i.clip.x, i.clip.z - px.x), min(px.y - i.clip.y, i.clip.w - px.y));
    let clipk = clamp(cl + 0.5, 0.0, 1.0);
    if (clipk <= 0.0) { discard; }
    let d = sd_box(i.p, i.half, i.params.x);
    let cov = clamp(0.5 - d, 0.0, 1.0);
    var out = vec4<f32>(0.0);
    switch kind {
        case 0u: {
            // box: vertical gradient + inner border
            let a = unpack(i.cols.x); let b = unpack(i.cols.y); let bd = unpack(i.cols.z);
            var c = mix(a, b, i.t.y);
            let fa = fix_alpha(c);
            out = vec4<f32>(lin(c.rgb) * fa, fa);
            if (i.params.y > 0.0 && bd.a > 0.0) { let k = clamp(d + i.params.y + 0.5, 0.0, 1.0) * fix_alpha(bd); out = out * (1.0 - k) + vec4<f32>(lin(bd.rgb) * k, k); }
            out *= cov;
        }
        case 1u: {
            let c = unpack(i.cols.x); let s = max(i.params.z, 0.5);
            let k = 1.0 - smoothstep(-s, s, d);
            let fa = fix_alpha(vec4<f32>(c.rgb, c.a * k * k * (3.0 - 2.0 * k)));
            out = vec4<f32>(lin(c.rgb) * fa, fa);
        }
        case 2u: {
            // glass: the blurred scene, calmed down, under a tint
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
            let t = textureSampleLevel(image, samp, i.uv, 0.0);
            let c = unpack(i.cols.x);
            out = vec4<f32>(t.rgb * t.a, t.a) * cov * c.a;
        }
        default: {}
    }
    return out * clipk;
}
