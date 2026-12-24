@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let dir = normalize(in.world_position.xyz - view.world_position);
    var c = sky(dir);
    let s = dot(dir, SUN_IN_SKY);
    c += vec3<f32>(1.0, 0.72, 0.42) * smoothstep(0.9975, 0.9982, s) * 1.6;
    // Long thin clouds, lit from below.
    let q = vec2<f32>(atan2(dir.x, -dir.z) * 3.0 + globals.time * 0.004, dir.y * 26.0);
    let cloud = smoothstep(0.52, 0.80, noise(q) * 0.65 + noise(q * vec2<f32>(3.1, 2.0) + 7.0) * 0.35);
    let band = smoothstep(0.03, 0.10, dir.y) * (1.0 - smoothstep(0.22, 0.42, dir.y));
    c = mix(c, vec3<f32>(0.62, 0.17, 0.16) + pow(max(s, 0.0), 12.0) * 0.35, cloud * band * 0.6);
    // The first stars.
    let g = dir.xz / (dir.y + 0.4) * 42.0;
    let star = step(0.985, hash2(floor(g))) * smoothstep(0.32, 0.05, length(fract(g) - 0.5));
    c += star * smoothstep(0.30, 0.65, dir.y) * (0.5 + 0.4 * sin(globals.time * 2.0 + g.x));
    return vec4<f32>(film(c) + max(c - 1.0, vec3<f32>(0.0)) * 0.4, 1.0);
}
