/// The same outline as `world::outline`.
fn shore(p: vec2<f32>) -> f32 {
    let z = abs(p.y);
    let y = min(z, 26.5);
    let w = 5.6 + 3.6 * (1.0 - y * y / 702.25) + 1.8 + 0.28 * sin(p.y * 1.1 + sign(p.x)) + 0.16 * sin(p.y * 2.7);
    // The ends are half ellipses.
    let q = vec2<f32>(abs(p.x) / w, max(z - 23.5, 0.0) / 5.4);
    let l = max(length(q), 0.001);
    return (l - 1.0) * mix(w, 5.4, q.y / l);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xz;
    let t = globals.time;
    let away = in.world_position.xyz - view.world_position;
    let distance = length(away);
    let dir = away / distance;
    let calm = 1.0 / (1.0 + distance * 0.02);

    // Slopes of two layers of slow waves.
    let e = 0.12;
    let q1 = p * 0.55 + vec2<f32>(t * 0.16, t * 0.10);
    let q2 = p * vec2<f32>(1.3, 1.9) + vec2<f32>(-t * 0.22, t * 0.30);
    let h1 = noise(q1);
    let h2 = noise(q2);
    let slope = vec2<f32>(noise(q1 + vec2<f32>(e, 0.0)) - h1, noise(q1 + vec2<f32>(0.0, e)) - h1) / e * 0.16
        + vec2<f32>(noise(q2 + vec2<f32>(e, 0.0)) - h2, noise(q2 + vec2<f32>(0.0, e)) - h2) / e * 0.09;
    let n = normalize(vec3<f32>(-slope.x * calm, 1.0, -slope.y * calm));
    let swell = h1 + h2 * 0.5 - 0.75;

    let d = shore(p);
    let shallow = exp(-max(d, 0.0) * 0.45);
    var color = mix(vec3<f32>(0.020, 0.050, 0.120), vec3<f32>(0.050, 0.26, 0.30), shallow);
    color += vec3<f32>(0.020, 0.045, 0.060) * swell;

    var bounce = reflect(dir, n);
    bounce.y = abs(bounce.y);
    let fresnel = 0.05 + 0.95 * pow(1.0 - clamp(dot(-dir, n), 0.0, 1.0), 5.0);
    color = mix(color, film(sky(bounce)), fresnel);
    // Sparkles in the path of the sun.
    let glint = pow(max(dot(bounce, normalize(vec3<f32>(-0.30, 0.45, -0.84))), 0.0), 160.0);
    color += vec3<f32>(1.0, 0.62, 0.36) * glint * 0.7;

    // Two lines of foam that roll in, and a wet edge.
    let wobble = noise(p * 1.6 + t * 0.1) * 0.9;
    let roll = fract(d * 0.55 + t * 0.16 + wobble * 0.5);
    let line = smoothstep(0.80, 0.90, roll) * (1.0 - smoothstep(0.93, 1.0, roll)) * smoothstep(3.4, 0.4, d);
    let edge = 1.0 - smoothstep(0.10, 0.34, d + wobble * 0.25);
    let foam = clamp(line * 0.55 + edge * 0.75, 0.0, 1.0) * step(-0.8, d);
    color = mix(color, vec3<f32>(0.80, 0.66, 0.74), foam);

    let far = smoothstep(60.0, 330.0, distance);
    let horizon = film(sky(normalize(vec3<f32>(dir.x, 0.012, dir.z))));
    return vec4<f32>(mix(color, horizon, far), 1.0);
}
