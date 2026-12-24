// Appended to part.wgsl when the pipeline receives the renderer's sun shadow cascades (same maths as shaders/scene.wgsl `shadow_at`).
@group(1) @binding(0) var shadow_map: texture_depth_2d_array;
@group(1) @binding(1) var shadow_samp: sampler_comparison;
fn shadow_cascade(rel: vec3<f32>, layer: i32) -> f32 {
    let c = scene.shadow_vp[layer] * vec4<f32>(rel, 1.0);
    let uv = vec2<f32>(c.x * 0.5 + 0.5, 0.5 - c.y * 0.5);
    let t = scene.shadow.z * 0.75;
    return 0.25 * (textureSampleCompareLevel(shadow_map, shadow_samp, uv + vec2<f32>(-t, -t), layer, c.z) + textureSampleCompareLevel(shadow_map, shadow_samp, uv + vec2<f32>(t, -t), layer, c.z)
        + textureSampleCompareLevel(shadow_map, shadow_samp, uv + vec2<f32>(-t, t), layer, c.z) + textureSampleCompareLevel(shadow_map, shadow_samp, uv + vec2<f32>(t, t), layer, c.z));
}
// 1 = lit by the key light, 0 = in shadow.
fn sun_shadow(rel: vec3<f32>, n: vec3<f32>) -> f32 {
    if (scene.shadow.w < 0.5) { return 1.0; }
    let d = length(rel);
    if (d > scene.shadow.y) { return 1.0; }
    let r0 = scene.shadow.x;
    let slope = 1.0 - max(dot(n, scene.sun_dir.xyz), 0.0);
    var s: f32;
    if (d < r0) {
        // parts also cast into cascade 0, so push a little further off the surface than terrain does
        s = shadow_cascade(rel + n * (0.07 + 0.08 * slope), 0);
        let k = smoothstep(r0 * 0.85, r0, d);
        if (k > 0.0 && scene.shadow.y > r0 + 1.0) { s = mix(s, shadow_cascade(rel + n * (0.12 + 0.22 * slope), 1), k); }
    } else {
        s = shadow_cascade(rel + n * (0.12 + 0.22 * slope), 1);
    }
    return mix(s, 1.0, smoothstep(scene.shadow.y * 0.82, scene.shadow.y, d));
}
