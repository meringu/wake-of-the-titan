//! Shove the Tortoise in the browser. The page around it (web/) has the menus, the touch controls, the sound and the
//! connections. This program has the rules and draws the island.

mod creatures;
mod game;
mod shapes;
mod sparks;
mod world;

use bevy::{
    asset::uuid_handle,
    camera::{Hdr, visibility::NoFrustumCulling},
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap, NotShadowCaster, ShadowFilteringMethod},
    log::LogPlugin,
    post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
    window::PrimaryWindow,
};
use game::{Game, Order};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

thread_local! {
    /// Shared with the page, which also needs it while the page is hidden and nothing is drawn.
    static GAME: RefCell<Game> = RefCell::new(Game::default());
}

fn now() -> u64 {
    web_sys::window().and_then(|w| w.performance()).map_or(0, |p| p.now() as u64)
}

/// An order from the page, as JSON. Returns what was wrong with it, if anything.
#[wasm_bindgen]
pub fn order(json: &str) -> Option<String> {
    match serde_json::from_str::<Order>(json) {
        Ok(o) => GAME.with_borrow_mut(|g| g.order(o, now())),
        Err(e) => return Some(e.to_string()),
    }
    None
}

/// The numbers the page shows, as JSON.
#[wasm_bindgen]
pub fn hud() -> String {
    GAME.with_borrow_mut(|g| serde_json::to_string(&g.hud()).unwrap_or_default())
}

/// A message from another phone.
#[wasm_bindgen]
pub fn receive(from: u8, bytes: &[u8]) {
    GAME.with_borrow_mut(|g| {
        if let Some(s) = &mut g.session {
            s.receive(from, bytes, now());
        }
    });
}

/// The next message for another phone: its slot, then the message. Empty when there are no more.
#[wasm_bindgen]
pub fn outbox() -> Vec<js_sys::Uint8Array> {
    let all = GAME.with_borrow_mut(|g| g.session.as_mut().map(|s| s.take_messages()).unwrap_or_default());
    all.into_iter()
        .map(|(to, mut bytes)| {
            bytes.insert(0, to);
            js_sys::Uint8Array::from(bytes.as_slice())
        })
        .collect()
}

macro_rules! look {
    ($name:ident, $handle:ident, $id:literal, $file:literal, $alpha:expr, $shadows:literal, $vertex:literal) => {
        const $handle: Handle<Shader> = uuid_handle!($id);

        impl Material for $name {
            fn fragment_shader() -> ShaderRef {
                $handle.into()
            }
            fn vertex_shader() -> ShaderRef {
                if $vertex { $handle.into() } else { ShaderRef::Default }
            }
            fn alpha_mode(&self) -> AlphaMode {
                $alpha
            }
            fn enable_prepass() -> bool {
                false
            }
            fn enable_shadows() -> bool {
                $shadows
            }
        }

        impl $name {
            fn load(app: &mut App) {
                app.add_plugins(MaterialPlugin::<$name>::default());
                let source = concat!(include_str!("look/common.wesl"), include_str!($file));
                let mut shaders = app.world_mut().resource_mut::<Assets<Shader>>();
                let _ = shaders.insert($handle.id(), Shader::from_wesl(source, $file));
            }
        }
    };
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Default)]
struct Solid {}
#[derive(Asset, TypePath, AsBindGroup, Clone, Default)]
struct Ground {
    #[uniform(0)]
    lamps: Lamps,
}
#[derive(Asset, TypePath, AsBindGroup, Clone, Default)]
struct Water {}
#[derive(Asset, TypePath, AsBindGroup, Clone, Default)]
struct Sky {}
#[derive(Asset, TypePath, AsBindGroup, Clone, Default)]
struct Spark {}

#[derive(ShaderType, Clone, Copy, Default)]
struct Lamps {
    at: [Vec4; 12],
    color: [Vec4; 12],
}

look!(Solid, SOLID, "5b0a7e52-0a34-4d8e-9f0c-2a3e6b1c0001", "look/solid.wesl", AlphaMode::Opaque, true, true);
look!(Ground, GROUND, "5b0a7e52-0a34-4d8e-9f0c-2a3e6b1c0002", "look/ground.wesl", AlphaMode::Opaque, false, false);
look!(Water, WATER, "5b0a7e52-0a34-4d8e-9f0c-2a3e6b1c0003", "look/water.wesl", AlphaMode::Opaque, false, false);
look!(Sky, SKY, "5b0a7e52-0a34-4d8e-9f0c-2a3e6b1c0004", "look/sky.wesl", AlphaMode::Opaque, false, false);
look!(Spark, SPARK, "5b0a7e52-0a34-4d8e-9f0c-2a3e6b1c0005", "look/spark.wesl", AlphaMode::Add, false, false);

#[derive(Resource)]
struct Moving {
    stage: Handle<Mesh>,
    sparks: Handle<Mesh>,
    ground: Handle<Ground>,
}

fn main() {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    canvas: Some("#game".into()),
                    fit_canvas_to_parent: true,
                    prevent_default_event_handling: false,
                    ..default()
                }),
                ..default()
            })
            .set(LogPlugin { level: bevy::log::Level::WARN, filter: String::new(), ..default() }),
    )
    .insert_resource(ClearColor(Color::srgb(0.10, 0.07, 0.14)))
    .insert_resource(DirectionalLightShadowMap { size: 2048 });
    Solid::load(&mut app);
    Ground::load(&mut app);
    Water::load(&mut app);
    Sky::load(&mut app);
    Spark::load(&mut app);
    app.add_systems(Startup, setup).add_systems(Update, (frame, quality)).run();
}

#[allow(clippy::too_many_arguments)]
fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut solids: ResMut<Assets<Solid>>,
    mut grounds: ResMut<Assets<Ground>>,
    mut waters: ResMut<Assets<Water>>,
    mut skies: ResMut<Assets<Sky>>,
    mut sparks: ResMut<Assets<Spark>>,
) {
    let solid = solids.add(Solid {});
    let ground = grounds.add(Ground::default());
    let mut still = world::scenery();
    for team in 0..2 {
        still = still.and(world::plinth().put(bevy::math::Affine3A::from_translation(world::place(sim::map::core(team)))));
    }
    commands.spawn((Mesh3d(meshes.add(still.mesh())), MeshMaterial3d(solid.clone())));
    commands.spawn((Mesh3d(meshes.add(world::ground().mesh())), MeshMaterial3d(ground.clone())));
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(1400.0, 1400.0))),
        MeshMaterial3d(waters.add(Water {})),
        Transform::from_xyz(0.0, -0.36, 0.0),
    ));
    // Seen from the inside.
    let dome = shapes::ball(Vec3::splat(-900.0), 2, [1.0; 4]);
    commands.spawn((
        Mesh3d(meshes.add(dome.mesh())),
        MeshMaterial3d(skies.add(Sky {})),
        NoFrustumCulling,
        NotShadowCaster,
    ));

    let moving = Moving {
        stage: meshes.add(shapes::mesh_of(&[], 3)),
        sparks: meshes.add(sparks::Sparks::default().mesh()),
        ground,
    };
    commands.spawn((Mesh3d(moving.stage.clone()), MeshMaterial3d(solid), NoFrustumCulling));
    commands.spawn((
        Mesh3d(moving.sparks.clone()),
        MeshMaterial3d(sparks.add(Spark {})),
        NoFrustumCulling,
        NotShadowCaster,
    ));
    commands.insert_resource(moving);

    commands.spawn((
        DirectionalLight { shadow_maps_enabled: true, shadow_normal_bias: 1.2, ..default() },
        CascadeShadowConfigBuilder { num_cascades: 1, minimum_distance: 1.0, maximum_distance: 46.0, ..default() }.build(),
        Transform::from_xyz(-5.0, 8.0, -7.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection { fov: game::FOV, near: 0.3, far: 1000.0, ..default() }),
        // The shaders have their own curve. This one only dithers.
        Tonemapping::Linear,
        DebandDither::Enabled,
        ShadowFilteringMethod::Gaussian,
        Msaa::Sample4,
    ));
}

fn frame(
    time: Res<Time<Real>>,
    moving: Res<Moving>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut camera: Single<&mut Transform, With<Camera3d>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut grounds: ResMut<Assets<Ground>>,
) {
    let aspect = (window.width() / window.height().max(1.0)).clamp(0.2, 5.0);
    GAME.with_borrow_mut(|g| {
        let dt = time.delta_secs();
        if dt < 0.2 {
            g.ms += (dt * 1000.0 - g.ms) * 0.05;
        }
        g.frame(now(), dt.min(0.1), aspect);
        **camera = Transform::from_translation(g.eye.0).looking_at(g.eye.1, Vec3::Y);
        let room = g.stage.corners.len().max(1).next_multiple_of(6144);
        let _ = meshes.insert(moving.stage.id(), shapes::mesh_of(&g.stage.corners, room));
        let _ = meshes.insert(moving.sparks.id(), g.sparks.mesh());
        if let Some(mut m) = grounds.get_mut(&moving.ground) {
            for (i, (at, radius, paint)) in g.lamps.iter().enumerate() {
                m.lamps.at[i] = at.extend(*radius);
                m.lamps.color[i] = Vec4::from(*paint);
            }
        }
    });
}

/// Three levels: with bloom, without, and without smooth edges too. The page chooses.
fn quality(
    mut commands: Commands,
    mut last: Local<Option<(u8, f32)>>,
    camera: Single<Entity, With<Camera3d>>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
) {
    let want = GAME.with_borrow(|g| (g.quality, g.ratio));
    if *last == Some(want) {
        return;
    }
    *last = Some(want);
    window.resolution.set_scale_factor_override(Some(want.1));
    let mut camera = commands.entity(*camera);
    if want.0 >= 2 {
        camera.insert((
            Hdr,
            Bloom {
                intensity: 0.10,
                low_frequency_boost: 0.45,
                low_frequency_boost_curvature: 0.9,
                high_pass_frequency: 1.0,
                prefilter: BloomPrefilter { threshold: 1.0, threshold_softness: 0.25 },
                composite_mode: BloomCompositeMode::Additive,
                max_mip_dimension: 256,
                ..default()
            },
        ));
    } else {
        camera.remove::<(Hdr, Bloom)>();
    }
    camera.insert(if want.0 >= 1 { Msaa::Sample4 } else { Msaa::Off });
}
