// ---- mirror.wgsl : what a flat bright surface shows of the scene. Needs scene_depth, scene_color and view_samp of group "view". ----
struct Mirror { color: vec3<f32>, hit: f32 };
fn screen_of(p: vec3<f32>) -> vec3<f32> { let c = G.main_view_proj * vec4<f32>(p, 1.0); return vec3<f32>(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5, c.w); }
fn depth_at(uv: vec2<f32>) -> f32 { return linear_depth(textureLoad(scene_depth, vec2<i32>(clamp(uv, vec2<f32>(0.0), vec2<f32>(0.9999)) * G.screen.xy), 0)); }
// March from `from` along `dir` (render space, unit) through the depth of the opaque scene. hit = 0 when the ray leaves the
// picture or passes behind something: the caller falls back to the sky.
fn mirror(origin: vec3<f32>, dir: vec3<f32>, jitter: f32) -> Mirror {
    var o: Mirror; o.color = vec3<f32>(0.0); o.hit = 0.0;
    var t0 = 0.05; var t = 0.35 + 0.35 * jitter;
    for (var i = 0; i < 26; i++) {
        let p = origin + dir * t;
        let s = screen_of(p);
        if (s.z < 0.1 || s.x < 0.0 || s.x > 1.0 || s.y < 0.0 || s.y > 1.0) { return o; }
        let d = depth_at(s.xy);
        let behind = s.z - d;
        if (behind > 0.0) {
            if (behind > 0.6 + (t - t0) * 1.6) { t0 = t; t *= 1.24; continue; }
            var a = t0; var b = t;
            for (var k = 0; k < 5; k++) { let m = (a + b) * 0.5; let q = screen_of(origin + dir * m); if (q.z > depth_at(q.xy)) { b = m; } else { a = m; } }
            let q = screen_of(origin + dir * b);
            let e = min(min(q.x, 1.0 - q.x) * 8.0, min(q.y * 6.0, (1.0 - q.y) * 8.0));
            o.color = min(textureSampleLevel(scene_color, view_samp, q.xy, 0.0).rgb, vec3<f32>(12.0));
            o.hit = clamp(e, 0.0, 1.0) * (1.0 - smoothstep(150.0, 260.0, b));
            return o;
        }
        t0 = t; t = t * 1.24 + 0.08;
        if (t > 320.0) { return o; }
    }
    return o;
}
