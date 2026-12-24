import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_functions,
    mesh_view_bindings::{globals, lights, view},
    shadows::fetch_directional_shadow,
    view_transformations::position_world_to_clip,
};

const SUN_COLOR = vec3<f32>(2.05, 0.98, 0.50);
const SKY_LIGHT = vec3<f32>(0.21, 0.24, 0.56);
const GROUND_LIGHT = vec3<f32>(0.24, 0.10, 0.20);
const SUN_IN_SKY = vec3<f32>(-0.30, 0.105, -0.948);

fn sky(dir: vec3<f32>) -> vec3<f32> {
    let y = max(dir.y, 0.0);
    var c = mix(vec3<f32>(0.62, 0.22, 0.12), vec3<f32>(0.24, 0.075, 0.17), smoothstep(0.0, 0.17, y));
    c = mix(c, vec3<f32>(0.050, 0.038, 0.15), smoothstep(0.10, 0.52, y));
    c = mix(c, vec3<f32>(0.012, 0.014, 0.060), smoothstep(0.45, 1.0, y));
    let s = max(dot(dir, SUN_IN_SKY), 0.0);
    return c + vec3<f32>(1.0, 0.50, 0.20) * (pow(s, 10.0) * 0.14 + pow(s, 90.0) * 0.40);
}

fn hash2(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030) + 0.07);
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash2(i), hash2(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(hash2(i + vec2<f32>(0.0, 1.0)), hash2(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y,
    );
}

/// A film-like curve, so highlights roll off whether or not the screen buffer can hold more than 1.
fn film(x: vec3<f32>) -> vec3<f32> {
    return clamp(x * (2.51 * x + 0.03) / (x * (2.43 * x + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn haze(color: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let away = world - view.world_position;
    let d = length(away);
    let dir = away / max(d, 0.001);
    let amount = smoothstep(38.0, 190.0, d);
    return mix(color, film(sky(normalize(vec3<f32>(dir.x, max(dir.y, 0.015), dir.z)))), amount);
}

fn sunlight(world: vec4<f32>, normal: vec3<f32>, frag: vec2<f32>) -> f32 {
    let view_z = dot(vec4<f32>(
        view.view_from_world[0].z, view.view_from_world[1].z, view.view_from_world[2].z, view.view_from_world[3].z,
    ), world);
    return fetch_directional_shadow(0u, world, normal, view_z, frag);
}

/// Low warm sun, violet sky light, and a bright edge where a surface turns away from the camera.
fn lit(base: vec3<f32>, world: vec4<f32>, normal: vec3<f32>, frag: vec2<f32>) -> vec3<f32> {
    let n = normalize(normal);
    let to_sun = lights.directional_lights[0].direction_to_light;
    let to_eye = normalize(view.world_position - world.xyz);
    let facing = dot(n, to_sun);
    let direct = clamp(facing * 0.85 + 0.15, 0.0, 1.0) * sunlight(world, n, frag);
    let ambient = mix(GROUND_LIGHT, SKY_LIGHT, n.y * 0.5 + 0.5);
    let edge = pow(1.0 - clamp(dot(n, to_eye), 0.0, 1.0), 3.0);
    // A little light from the camera keeps faces readable when the sun is behind them.
    let fill = vec3<f32>(0.42, 0.30, 0.32) * max(dot(n, to_eye), 0.0);
    return base * (SUN_COLOR * direct + ambient + fill) + edge * vec3<f32>(0.16, 0.08, 0.12) * (0.3 + base);
}
