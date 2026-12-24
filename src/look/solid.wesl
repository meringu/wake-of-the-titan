/// Everything made of clay: scenery and creatures. The colour's alpha says how much it glows.
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let color = film(lit(in.color.rgb, in.world_position, in.world_normal, in.position.xy));
    let glow = in.color.rgb * in.color.a;
    return vec4<f32>(haze(color * (1.0 - min(in.color.a, 1.0) * 0.6), in.world_position.xyz) + glow, 1.0);
}

/// `uv.x` is how far the wind moves a point.
@vertex
fn vertex(vertex_in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(vertex_in, vertex_in.instance_index);
    let to_world = mesh_functions::get_world_from_local(vertex_in.instance_index);
    var world = mesh_functions::mesh_position_local_to_world(to_world, vec4<f32>(v.position, 1.0));
    let t = globals.time;
    let gust = sin(t * 1.3 + world.x * 0.5 + world.z * 0.35) + 0.5 * sin(t * 3.1 + world.x * 1.7 - world.z);
    world.x += v.uv.x * gust * 0.10;
    world.z += v.uv.x * gust * 0.05;
    out.world_position = world;
    out.position = position_world_to_clip(world.xyz);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, vertex_in.instance_index);
    out.uv = v.uv;
    out.color = v.color;
    return out;
}
