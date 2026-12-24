/// Flat shapes for light, rings and bars. `uv` runs from -1 to 1. `uv_b.x` is the shape and `uv_b.y` its setting.
/// The colour's alpha is how much it covers what is behind: 0 only adds light.
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.uv;
    let r = length(p);
    let shape = i32(in.uv_b.x + 0.5);
    let k = in.uv_b.y;
    let soft = fwidth(r) * 1.2 + 0.0001;
    var m = 0.0;
    if (shape == 0) { // glow
        let f = max(1.0 - r, 0.0);
        m = f * f * f;
    } else if (shape == 1) { // ring, k is its width
        m = smoothstep(1.0, 1.0 - soft, r) * smoothstep(1.0 - k - soft, 1.0 - k, r);
    } else if (shape == 2) { // bar, k is width divided by height
        let q = max(abs(p) * vec2<f32>(k, 1.0) - vec2<f32>(k - 0.8, 0.2), vec2<f32>(0.0));
        let d = length(q) - 0.8;
        m = clamp(0.5 - d / (fwidth(p.y) * 1.2 + 0.002), 0.0, 1.0);
    } else if (shape == 3) { // disc with a brighter edge
        m = smoothstep(1.0, 1.0 - soft, r) * (0.35 + 0.65 * smoothstep(0.55, 1.0, r));
    } else if (shape == 4) { // slash: a crescent, k is how far it has faded
        let a = atan2(p.x, p.y) / 1.9;
        let band = smoothstep(1.0, 0.92, r) * smoothstep(0.55 + 0.35 * abs(a), 0.95, r);
        m = band * smoothstep(1.0, 0.7, abs(a)) * (1.0 - k);
    } else if (shape == 5) { // dashed ring that turns
        let a = fract(atan2(p.y, p.x) / 6.2831853 * 18.0 + globals.time * 0.6);
        m = smoothstep(1.0, 1.0 - soft, r) * smoothstep(1.0 - k - soft, 1.0 - k, r) * smoothstep(0.60, 0.52, a);
    } else if (shape == 6) { // petal
        let d = abs(p.x) - (1.0 - p.y * p.y) * 0.55;
        m = smoothstep((fwidth(d) * 1.2 + 0.002), 0.0, d);
    } else { // arrow head, pointing up
        let d = max(abs(p.x) * 1.1 + p.y * 0.75 - 0.62, -p.y - 0.55 + abs(p.x) * 0.55);
        m = smoothstep((fwidth(d) * 1.2 + 0.002), 0.0, d);
    }
    return vec4<f32>(in.color.rgb * m, in.color.a * m);
}
