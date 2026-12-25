// Weft shader: write `fn shade(in: ShadeIn) -> vec4<f32>`.
// in.uv (0..1), in.size (pixels), in.time (seconds), in.params = p1..p4.
fn shade(in: ShadeIn) -> vec4<f32> {
    let p = (in.uv - 0.5) * vec2<f32>(in.size.x / in.size.y, 1.0);
    let t = in.time * in.params.x;
    let v = sin(p.x * 10.0 + t) + sin(p.y * 12.0 - t * 1.3) + sin(length(p) * 16.0 - t * 2.0);
    let c = 0.5 + 0.5 * cos(vec3<f32>(0.0, 2.1, 4.2) + v * 1.4);
    return vec4<f32>(c * 0.9, 1.0);
}
