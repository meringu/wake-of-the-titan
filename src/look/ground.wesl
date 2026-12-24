struct Lamps {
    /// Position and radius.
    at: array<vec4<f32>, 12>,
    color: array<vec4<f32>, 12>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> lamps: Lamps;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xz;
    // Large soft patches and a fine grain, so the flat triangles don't look like plastic.
    let patch_tone = noise(p * 0.55) * 0.30 + noise(p * 2.3) * 0.16 + noise(p * 11.0) * 0.12;
    let base = in.color.rgb * (0.60 + patch_tone);
    var color = lit(base, in.world_position, in.world_normal, in.position.xy);
    for (var i = 0u; i < 12u; i++) {
        let r = lamps.at[i].w;
        let away = lamps.at[i].xyz - in.world_position.xyz;
        let d2 = dot(away, away);
        let fall = clamp(1.0 - d2 / (r * r + 0.0001), 0.0, 1.0);
        color += (base + 0.03) * lamps.color[i].rgb * fall * fall;
    }
    return vec4<f32>(haze(film(color), in.world_position.xyz) + in.color.rgb * in.color.a, 1.0);
}
