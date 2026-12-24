//! Everyone who moves: models made of a few parts, and how the parts move.

use crate::shapes::*;
use bevy::{math::Affine3A, prelude::*};
use sim::Kind;
use std::f32::consts::{PI, TAU};

/// What a creature is doing, for its pose.
#[derive(Clone, Copy, Default)]
pub struct Pose {
    pub time: f32,
    /// Distance walked, which moves the legs.
    pub steps: f32,
    /// 0 standing to 1 at full speed.
    pub speed: f32,
    /// 0 to 1 through an attack, or 0 for none.
    pub swing: f32,
    /// 1 at the moment of casting, falling to 0.
    pub cast: f32,
    pub storm: f32,
    pub dash: bool,
}

/// The clay for one frame.
#[derive(Default)]
pub struct Stage {
    pub corners: Vec<Corner>,
}

impl Stage {
    /// `tint` colours the part by its alpha.
    pub fn draw(&mut self, clay: &Clay, at: Affine3A, tint: Paint) {
        let normals = at.matrix3.inverse().transpose();
        self.corners.extend(clay.corners.iter().map(|c| {
            let mut paint = c.paint;
            if tint[3] > 0.0 {
                paint = mix(paint, [tint[0], tint[1], tint[2], paint[3].max(tint[3] * GLOW)], tint[3]);
            }
            Corner { at: at.transform_point3(c.at), normal: (normals * c.normal).normalize_or_zero(), paint, sway: 0.0 }
        }));
    }
}

/// How much a full tint glows by itself.
const GLOW: f32 = 0.35;

fn bone(at: Vec3, turn: Quat) -> Affine3A {
    Affine3A::from_rotation_translation(turn, at)
}

fn rx(a: f32) -> Quat {
    Quat::from_rotation_x(a)
}
fn ry(a: f32) -> Quat {
    Quat::from_rotation_y(a)
}
fn rz(a: f32) -> Quat {
    Quat::from_rotation_z(a)
}

fn eyes(x: f32, y: f32, z: f32, r: f32) -> Clay {
    let ink = rgb(0x1d1424);
    ball(vec3(r, r * 1.25, r * 0.6), 1, ink)
        .and(ball(Vec3::splat(r * 0.34), 0, glow(0xffffff, 0.9)).at(r * 0.25, r * 0.5, r * 0.5))
        .at(x, y, z)
        .and(
            ball(vec3(r, r * 1.25, r * 0.6), 1, ink)
                .and(ball(Vec3::splat(r * 0.34), 0, glow(0xffffff, 0.9)).at(r * 0.25, r * 0.5, r * 0.5))
                .at(-x, y, z),
        )
}

pub struct Models {
    ember: [Clay; 6],
    cairn: [Clay; 5],
    fern: [Clay; 6],
    gale: [Clay; 6],
    beast: [Clay; 6],
    creep: [Clay; 2],
    pub crystal: Clay,
    pub shard: Clay,
    pub bloom: [Clay; 3],
    pub meteor: Clay,
    pub sprout: Clay,
}

impl Default for Models {
    fn default() -> Self {
        Models {
            ember: ember(),
            cairn: cairn(),
            fern: fern(),
            gale: gale(),
            beast: beast(),
            creep: creep(),
            crystal: crystal(),
            shard: lathe(&[(-0.25, 0.0), (0.0, 0.10), (0.35, 0.0)], 5, glow(0xffffff, 0.9)),
            bloom: healing_flower(),
            meteor: ball(Vec3::splat(0.75), 1, rgb(0x5a3040)).rough(0.12, 3).top(glow(0xff7a30, 2.0), -2.0).rough(0.05, 5),
            sprout: leaf(0.5, 0.26, 0.1, glow(0x9df07a, 0.5)).turn(rx(-1.1)),
        }
    }
}

fn ember() -> [Clay; 6] {
    let (fur, cream, dark) = (rgb(0xe8703a), rgb(0xffe6c8), rgb(0x4a2632));
    let torso = ball(vec3(0.33, 0.40, 0.29), 1, fur)
        .and(ball(vec3(0.23, 0.30, 0.16), 1, cream).at(0.0, -0.02, 0.17))
        // A scarf.
        .and(lathe(&[(0.24, 0.27), (0.31, 0.31), (0.38, 0.24)], 8, rgb(0xffc24a)));
    let head = ball(vec3(0.42, 0.34, 0.36), 1, fur)
        .and(ball(vec3(0.33, 0.20, 0.20), 1, cream).at(0.0, -0.10, 0.20))
        .and(lathe(&[(0.0, 0.17), (0.26, 0.045)], 6, cream).turn(rx(PI / 2.0)).at(0.0, -0.10, 0.28))
        .and(ball(Vec3::splat(0.055), 0, dark).at(0.0, -0.07, 0.56))
        .and(
            lathe(&[(0.0, 0.17), (0.24, 0.10)], 4, fur)
                .and(lathe(&[(0.24, 0.10), (0.44, 0.0)], 4, dark))
                .and(lathe(&[(0.04, 0.10), (0.28, 0.0)], 3, rgb(0xffb9a0)).at(0.0, 0.0, 0.09))
                .turn(rz(-0.34))
                .at(0.24, 0.20, -0.02)
                .both(),
        )
        .and(eyes(0.17, 0.03, 0.315, 0.062));
    let tail = tube(
        &[(Vec3::ZERO, 0.08), (vec3(0.0, 0.08, -0.25), 0.17), (vec3(0.0, 0.32, -0.50), 0.25), (vec3(0.0, 0.62, -0.60), 0.20)],
        7,
        fur,
    )
    .and(ball(vec3(0.21, 0.26, 0.21), 1, glow(0xff9a3c, 1.6)).rough(0.03, 2).at(0.0, 0.72, -0.60))
    .and(lathe(&[(0.0, 0.15), (0.42, 0.0)], 5, glow(0xffd76a, 2.6)).at(0.0, 0.80, -0.60));
    let foot = ball(vec3(0.13, 0.10, 0.19), 1, dark).at(0.0, 0.08, 0.04);
    let arm = tube(&[(Vec3::ZERO, 0.08), (vec3(0.0, -0.16, 0.06), 0.085)], 6, fur)
        .and(ball(Vec3::splat(0.10), 1, dark).at(0.0, -0.22, 0.09));
    let flame = ball(Vec3::splat(0.13), 1, glow(0xffa040, 2.2)).and(lathe(&[(0.04, 0.10), (0.34, 0.0)], 5, glow(0xffdf80, 3.0)));
    [torso, head, tail, foot, arm, flame]
}

fn cairn() -> [Clay; 5] {
    let (stone, moss, vein) = (rgb(0x8f8799), rgb(0x62a05e), glow(0x58e6e0, 2.2));
    let torso = ball(vec3(0.62, 0.55, 0.50), 1, stone)
        .rough(0.05, 11)
        .top(moss, 0.62)
        .and(block(vec3(0.07, 0.42, 0.05), vein).turn(rz(0.5)).at(0.08, 0.02, 0.47))
        .and(block(vec3(0.06, 0.26, 0.05), vein).turn(rz(-0.7)).at(-0.12, 0.05, 0.46));
    let head = ball(vec3(0.32, 0.26, 0.28), 1, shade(stone, 1.12))
        .rough(0.03, 21)
        .top(moss, 0.7)
        .and(block(vec3(0.10, 0.05, 0.04), vein).at(0.12, 0.0, 0.26).both())
        // A sapling grows on it.
        .and(tube(&[(vec3(0.05, 0.2, 0.0), 0.03), (vec3(0.08, 0.44, 0.0), 0.02)], 4, rgb(0x6b4a3c)))
        .and(leaf(0.26, 0.17, 0.06, rgb(0x9fd65f)).turn(ry(0.9)).at(0.08, 0.43, 0.0))
        .and(leaf(0.24, 0.16, 0.06, rgb(0x86c457)).turn(ry(-2.0)).at(0.08, 0.42, 0.0));
    let fist = ball(vec3(0.27, 0.25, 0.27), 1, shade(stone, 0.92))
        .rough(0.035, 31)
        .and(lathe(&[(0.16, 0.20), (0.24, 0.18)], 7, vein).turn(rx(0.3)).at(0.0, 0.02, -0.02));
    let foot = ball(vec3(0.22, 0.17, 0.26), 1, shade(stone, 0.8)).rough(0.03, 41).at(0.0, 0.13, 0.03);
    let shoulder = ball(Vec3::splat(0.23), 1, shade(stone, 1.05)).rough(0.03, 51).top(moss, 0.6);
    [torso, head, fist, foot, shoulder]
}

fn fern() -> [Clay; 6] {
    let (skin, leafy, wood) = (rgb(0xd7e8a4), rgb(0x4faa62), rgb(0x7a5240));
    let torso = lathe(&[(-0.38, 0.38), (-0.30, 0.42), (0.05, 0.28), (0.30, 0.14)], 9, rgb(0x3f8f6a))
        .and((0..7).fold(Clay::default(), |c, n| {
            c.and(leaf(0.40, 0.24, 0.24, leafy).turn(ry(n as f32 / 7.0 * TAU)).at(0.0, 0.04, 0.0))
        }));
    let head = ball(vec3(0.34, 0.32, 0.32), 1, skin)
        .and(eyes(0.13, -0.02, 0.285, 0.058))
        .and(ball(vec3(0.05, 0.03, 0.03), 0, rgb(0xff9f9a)).at(0.21, -0.11, 0.25).both());
    // A hat of fronds with a bud on top.
    let mut hat = lathe(&[(0.10, 0.42), (0.20, 0.36), (0.38, 0.12), (0.46, 0.05)], 9, shade(leafy, 0.9));
    for n in 0..9 {
        let c = if n % 2 == 0 { rgb(0x67c06a) } else { leafy };
        hat = hat.and(leaf(0.66, 0.30, 0.22, c).turn(ry(n as f32 / 9.0 * TAU)).at(0.0, 0.20, 0.0));
    }
    hat = hat.and(ball(vec3(0.10, 0.14, 0.10), 1, glow(0xffa6d0, 0.9)).at(0.0, 0.52, 0.0));
    let foot = ball(vec3(0.11, 0.09, 0.15), 1, wood).at(0.0, 0.07, 0.03);
    let staff = tube(&[(vec3(0.0, -0.55, 0.0), 0.035), (vec3(0.03, 0.2, 0.0), 0.04), (vec3(-0.02, 0.62, 0.0), 0.03)], 5, wood)
        .and((0..4).fold(Clay::default(), |c, n| {
            c.and(leaf(0.24, 0.15, -0.10, rgb(0x8fd06a)).turn(ry(n as f32 * TAU / 4.0)).at(-0.02, 0.60, 0.0))
        }))
        .and(ball(vec3(0.12, 0.15, 0.12), 1, glow(0xb8ff7a, 2.0)).at(-0.02, 0.78, 0.0));
    let hand = ball(Vec3::splat(0.09), 1, skin);
    [torso, head, hat, foot, staff, hand]
}

fn gale() -> [Clay; 6] {
    let (blue, pale, gold) = (rgb(0x3f4fa8), rgb(0xe9e4f5), rgb(0xffc45a));
    let torso = ball(vec3(0.27, 0.40, 0.26), 1, blue)
        .and(ball(vec3(0.19, 0.30, 0.14), 1, pale).at(0.0, -0.03, 0.15))
        .and(lathe(&[(0.20, 0.24), (0.30, 0.27), (0.36, 0.20)], 8, glow(0x8fe8ff, 0.5)));
    let head = ball(vec3(0.33, 0.29, 0.30), 1, blue)
        // A pale mask like a barn owl's.
        .and(ball(vec3(0.27, 0.23, 0.10), 1, pale).at(0.0, -0.02, 0.23))
        .and(lathe(&[(0.0, 0.07), (0.20, 0.0)], 4, gold).turn(rx(PI / 2.0 + 0.4)).at(0.0, -0.05, 0.30))
        .and(eyes(0.125, 0.02, 0.315, 0.058))
        .and(leaf(0.52, 0.13, -0.10, blue).turn(rx(-0.7) * ry(PI)).turn(ry(-0.35)).at(0.12, 0.18, -0.02).both());
    let mut wing = Clay::default();
    for n in 0..4 {
        let k = n as f32;
        let c = if n == 0 { glow(0x8fe8ff, 1.2) } else { shade(blue, 1.2 - 0.15 * k) };
        wing = wing.and(leaf(0.95 - 0.13 * k, 0.24, 0.10, c).turn(ry(PI / 2.0 + 0.30 * k)));
    }
    // Tilted, so they show from the front as well as from above.
    let wing = wing.turn(rx(-0.75));
    let tail = (-1..=1).fold(Clay::default(), |c, n| {
        c.and(leaf(0.62 - 0.1 * (n as f32).abs(), 0.16, 0.16, if n == 0 { pale } else { blue }).turn(ry(PI + 0.35 * n as f32)))
    });
    let foot = ball(vec3(0.06, 0.05, 0.10), 0, gold);
    let left = wing.mirrored();
    [torso, head, wing, tail, foot, left]
}

/// An old tortoise with a garden on its back.
fn beast() -> [Clay; 6] {
    let (hide, belly, shell) = (rgb(0x6f8f86), rgb(0xc9b79a), rgb(0x6a4a5c));
    let mut body = lathe(&[(0.55, 1.10), (0.70, 1.62), (0.95, 1.72), (1.02, 1.60)], 12, belly);
    body = body.and(lathe(&[(0.98, 1.66), (1.35, 1.52), (1.75, 1.10), (1.95, 0.55), (2.0, 0.0)], 12, shell).rough(0.03, 3));
    // Plates on the shell, with light between them.
    for (ring, count, h, r, size) in [(0, 8, 1.28, 1.52, 0.40), (1, 5, 1.72, 1.02, 0.42)] {
        for n in 0..count {
            let a = (n as f32 + ring as f32 * 0.5) / count as f32 * TAU;
            let tilt = if ring == 0 { 1.05 } else { 0.62 };
            let plate = lathe(&[(-0.02, size * 1.12), (0.03, size * 1.12)], 6, glow(0xffb060, 0.8))
                .and(lathe(&[(0.0, size), (0.10, size * 0.92), (0.17, size * 0.5), (0.18, 0.0)], 6, shade(rgb(0x9a6a72), 0.95 + 0.1 * (n % 2) as f32)));
            body.add(&plate, bone(vec3(a.sin() * r, h, a.cos() * r), ry(a) * rx(tilt)));
        }
    }
    let grass = rgb(0x6aa860);
    body = body.and(ball(vec3(0.78, 0.26, 0.78), 1, grass).rough(0.05, 8).at(0.0, 1.90, 0.0));
    body = body.and(ball(vec3(0.20, 0.15, 0.2), 1, rgb(0x9a8a9c)).rough(0.03, 6).at(0.45, 2.1, 0.25));
    // The tree.
    let trunk = tube(
        &[(vec3(0.0, 1.95, -0.05), 0.24), (vec3(0.08, 2.5, -0.05), 0.15), (vec3(-0.05, 3.0, 0.0), 0.12), (vec3(0.05, 3.4, 0.0), 0.06)],
        7,
        rgb(0x5a3b44),
    )
    .and(tube(&[(vec3(0.0, 2.75, 0.0), 0.08), (vec3(0.5, 3.1, 0.1), 0.05)], 5, rgb(0x5a3b44)))
    .and(tube(&[(vec3(0.0, 2.85, 0.0), 0.08), (vec3(-0.5, 3.15, -0.1), 0.05)], 5, rgb(0x5a3b44)));
    body = body.and(trunk);
    let mut crown = Clay::default();
    for (n, (x, y, z, r)) in
        [(0.0, 0.35, 0.0, 0.62), (0.62, 0.02, 0.12, 0.46), (-0.60, 0.05, -0.12, 0.48), (0.1, 0.05, 0.52, 0.42), (-0.1, 0.02, -0.55, 0.44)]
            .into_iter()
            .enumerate()
    {
        let c = [0xffb3c4, 0xff9fb6, 0xffc4b4, 0xff8fae, 0xffb0bc][n];
        crown = crown.and(ball(vec3(r, r * 0.72, r), 1, glow(c, 0.42)).rough(0.05, n as u32 + 1).at(x, y, z));
    }
    // Paper lanterns that swing under the crown.
    let lamp = tube(&[(Vec3::ZERO, 0.012), (vec3(0.0, -0.3, 0.0), 0.012)], 3, rgb(0x3a2630))
        .and(ball(vec3(0.12, 0.14, 0.12), 1, glow(0xffc266, 3.0)).at(0.0, -0.42, 0.0));
    let head = ball(vec3(0.42, 0.36, 0.52), 1, hide)
        .rough(0.02, 2)
        .and(ball(vec3(0.34, 0.20, 0.30), 1, shade(hide, 1.15)).at(0.0, -0.12, 0.34))
        .and(eyes(0.30, 0.08, 0.32, 0.075))
        // Heavy eyelids and a mossy beard.
        .and(ball(vec3(0.12, 0.05, 0.12), 0, shade(hide, 0.8)).at(0.30, 0.17, 0.30).both())
        .and((-1..=1).fold(Clay::default(), |c, n| {
            c.and(leaf(0.46, 0.15, 0.0, rgb(0x7fb06a)).turn(rx(1.25)).turn(ry(0.3 * n as f32)).at(0.10 * n as f32, -0.22, 0.42))
        }))
        .and(tube(&[(vec3(0.0, -0.05, -0.2), 0.27), (vec3(0.0, -0.22, -0.75), 0.36)], 8, shade(hide, 0.95)));
    let leg = lathe(&[(-0.95, 0.40), (-0.80, 0.42), (-0.2, 0.33), (0.15, 0.30)], 8, hide)
        .rough(0.02, 5)
        .and(ball(vec3(0.09, 0.09, 0.08), 0, belly).at(0.0, -0.86, 0.38))
        .and(ball(vec3(0.09, 0.09, 0.08), 0, belly).at(0.20, -0.86, 0.32).both());
    let tail = tube(&[(Vec3::ZERO, 0.20), (vec3(0.0, -0.1, -0.4), 0.12), (vec3(0.0, 0.0, -0.75), 0.03)], 6, hide);
    let body = body.ground_shade(0.4, 1.6, 0.6);
    [body, crown, lamp, head, leg, tail]
}

fn creep() -> [Clay; 2] {
    let body = ball(vec3(0.29, 0.31, 0.27), 1, rgb(0xf3e6d8)).and(eyes(0.10, 0.0, 0.235, 0.048));
    // The hat takes the team's colour.
    let hat = lathe(&[(0.08, 0.36), (0.16, 0.33), (0.46, 0.04)], 8, glow(0xffffff, 0.12))
        .and(leaf(0.30, 0.18, -0.05, rgb(0xffffff)).turn(rx(-1.2)).at(0.0, 0.40, 0.0));
    [body, hat]
}

fn crystal() -> Clay {
    let mut out = lathe(&[(-0.95, 0.0), (-0.25, 0.52), (0.55, 0.46), (1.35, 0.0)], 6, glow(0xffffff, 0.9));
    for n in 0..3 {
        let a = n as f32 / 3.0 * TAU + 0.4;
        let small = lathe(&[(-0.35, 0.0), (0.0, 0.17), (0.55, 0.0)], 5, glow(0xffffff, 1.2));
        out.add(&small, bone(vec3(a.sin() * 0.72, -0.35, a.cos() * 0.72), ry(a) * rx(0.35)));
    }
    // Facets of different brightness.
    let mut d = Dice(9);
    for t in out.corners.chunks_mut(3) {
        let k = d.range(0.62, 1.1);
        t.iter_mut().for_each(|c| c.paint = shade(c.paint, k));
    }
    out
}

/// Petals that open, the leaves under them, and the heart.
fn healing_flower() -> [Clay; 3] {
    let petal = leaf(0.62, 0.42, -0.12, glow(0xff9fd0, 0.7));
    let leaves = (0..6).fold(Clay::default(), |c, n| {
        c.and(leaf(0.85, 0.42, 0.10, rgb(0x3f9a6a)).turn(ry(n as f32 / 6.0 * TAU)).at(0.0, 0.10, 0.0))
    });
    [petal, leaves, ball(vec3(0.17, 0.20, 0.17), 1, glow(0xfff0a0, 2.4)).at(0.0, 0.34, 0.0)]
}

impl Models {
    /// Team colours go on marks that are white in the model.
    pub fn creep(&self, s: &mut Stage, root: Affine3A, p: Pose, team: Paint, flash: Paint) {
        let hop = (p.steps * 5.0).sin().abs() * 0.12 * p.speed + (p.time * 3.0).sin() * 0.02;
        let lean = 0.15 * p.speed + (p.swing * PI).sin() * 0.7;
        let at = root * bone(vec3(0.0, 0.32 + hop, 0.0), rx(lean));
        s.draw(&self.creep[0], at, flash);
        s.draw(&self.creep[1], at * bone(Vec3::ZERO, rz((p.time * 4.0).sin() * 0.15)), [team[0], team[1], team[2], 0.88]);
    }

    pub fn hero(&self, s: &mut Stage, kind: Kind, root: Affine3A, p: Pose, flash: Paint) {
        match kind {
            Kind::Ember => self.pose_ember(s, root, p, flash),
            Kind::Cairn => self.pose_cairn(s, root, p, flash),
            Kind::Fern => self.pose_fern(s, root, p, flash),
            Kind::Gale => self.pose_gale(s, root, p, flash),
        }
    }

    fn feet(&self, s: &mut Stage, clay: &Clay, root: Affine3A, p: Pose, apart: f32, tint: Paint) {
        for side in [-1.0, 1.0] {
            let a = p.steps * 3.4 + if side > 0.0 { PI } else { 0.0 };
            let (reach, lift) = (a.sin() * 0.24 * p.speed, a.cos().max(0.0) * 0.17 * p.speed);
            s.draw(clay, root * bone(vec3(side * apart, lift, reach), rx(-a.cos().max(0.0) * 0.5 * p.speed)), tint);
        }
    }

    fn pose_ember(&self, s: &mut Stage, root: Affine3A, p: Pose, f: Paint) {
        let [torso, head, tail, foot, arm, flame] = &self.ember;
        let breath = (p.time * 2.6).sin();
        let bob = (p.steps * 6.8).sin().abs() * 0.07 * p.speed + breath * 0.012;
        self.feet(s, foot, root, p, 0.16, f);
        let throw = (p.swing * PI).sin();
        let body = root * bone(vec3(0.0, 0.50 + bob, 0.0), rx(0.22 * p.speed - 0.35 * p.cast + 0.2 * throw));
        s.draw(torso, body, f);
        s.draw(head, body * bone(vec3(0.0, 0.58, 0.05), rx(-0.18 * p.speed - 0.12 * throw) * rz(breath * 0.03)), f);
        let wag = (p.time * 3.0 + p.steps * 3.0).sin();
        s.draw(tail, body * bone(vec3(0.0, -0.18, -0.24), ry(wag * 0.25) * rx(0.25 * p.speed)), f);
        for side in [-1.0f32, 1.0] {
            let swing = (p.steps * 3.4).sin() * 0.7 * p.speed * side;
            let raise = if side > 0.0 { throw * 2.4 } else { 0.0 } + p.cast * 2.6;
            s.draw(arm, body * bone(vec3(side * 0.30, 0.14, 0.04), rz(side * 0.35) * rx(-0.25 - raise + swing)), f);
        }
        if p.cast > 0.05 || throw > 0.05 {
            let size = Affine3A::from_scale(Vec3::splat(p.cast.max(throw * 0.8)));
            s.draw(flame, body * bone(vec3(0.12, 0.62, 0.46), Quat::IDENTITY) * size, [0.0; 4]);
        }
    }

    fn pose_cairn(&self, s: &mut Stage, root: Affine3A, p: Pose, f: Paint) {
        let [torso, head, fist, foot, shoulder] = &self.cairn;
        let breath = (p.time * 1.7).sin();
        let bob = (p.steps * 6.0).sin().abs() * 0.05 * p.speed + breath * 0.02;
        self.feet(s, foot, root, p, 0.30, f);
        let hit = (p.swing * PI).sin();
        let lean = 0.15 * p.speed + if p.dash { 0.5 } else { 0.0 } + 0.25 * hit - 0.2 * p.cast;
        let body = root * bone(vec3(0.0, 0.78 + bob, 0.0), rx(lean) * rz((p.steps * 3.0).sin() * 0.06 * p.speed));
        s.draw(torso, body, f);
        s.draw(head, body * bone(vec3(0.0, 0.58 + breath * 0.02, 0.12), rx(-lean * 0.6)), f);
        for side in [-1.0f32, 1.0] {
            s.draw(shoulder, body * bone(vec3(side * 0.60, 0.26, 0.0), Quat::IDENTITY), f);
            // The fists float beside it.
            let stride = (p.steps * 3.0).sin() * side * 0.28 * p.speed;
            let punch = if side > 0.0 { hit } else { 0.0 };
            let at = vec3(
                side * (0.80 - 0.45 * punch),
                -0.22 + breath * 0.04 * side + p.cast * 0.9 + if p.dash { 0.2 } else { 0.0 },
                0.16 + stride + punch * 0.85 + if p.dash { 0.5 } else { 0.0 },
            );
            s.draw(fist, body * bone(at, rx(-punch * 1.2)), f);
        }
    }

    fn pose_fern(&self, s: &mut Stage, root: Affine3A, p: Pose, f: Paint) {
        let [torso, head, hat, foot, staff, hand] = &self.fern;
        let breath = (p.time * 2.2).sin();
        let bob = (p.steps * 6.4).sin().abs() * 0.08 * p.speed + breath * 0.015;
        self.feet(s, foot, root, p, 0.14, f);
        let throw = (p.swing * PI).sin();
        let body = root * bone(vec3(0.0, 0.50 + bob, 0.0), rx(0.12 * p.speed + 0.12 * throw) * rz((p.steps * 3.2).sin() * 0.07 * p.speed));
        s.draw(torso, body, f);
        let neck = body * bone(vec3(0.0, 0.50, 0.03), rx(-0.08 * p.speed));
        s.draw(head, neck, f);
        s.draw(hat, neck * bone(vec3(0.0, 0.12 + p.cast * 0.1, -0.03), ry(p.time * 0.15 + p.cast * 2.0) * rx(-0.12)), f);
        let raise = 0.25 * throw + 0.45 * p.cast;
        let grip = vec3(0.42, 0.06 + raise, 0.18 + 0.25 * throw);
        s.draw(staff, body * bone(grip, rx(0.7 * throw) * rz(-0.12)), f);
        s.draw(hand, body * bone(grip, Quat::IDENTITY), f);
        s.draw(hand, body * bone(vec3(-0.36, 0.02 + p.cast * 0.5, 0.12), Quat::IDENTITY), f);
    }

    fn pose_gale(&self, s: &mut Stage, root: Affine3A, p: Pose, f: Paint) {
        let [torso, head, wing, tail, foot, left] = &self.gale;
        // It hovers and hardly touches the ground.
        let hover = 0.20 + (p.time * 2.4).sin() * 0.05;
        let spin = p.storm * p.time * 17.0;
        let cut = (p.swing * PI).sin();
        let lean = 0.38 * p.speed + if p.dash { 0.9 } else { 0.0 } + 0.3 * cut;
        let body = root * bone(vec3(0.0, 0.55 + hover, 0.0), ry(spin + cut * 1.1) * rx(lean));
        s.draw(torso, body, f);
        s.draw(head, body * bone(vec3(0.0, 0.52, 0.06), rx(-lean * 0.8)), f);
        s.draw(tail, body * bone(vec3(0.0, -0.28, -0.12), rx(0.5 - lean * 0.4)), f);
        let rate = 4.0 + 7.0 * p.speed;
        let flap = if p.storm > 0.0 { 0.1 } else { (p.time * rate).sin() * 0.45 };
        let fold = if p.dash { 1.0 } else { 0.0 };
        s.draw(wing, body * bone(vec3(0.20, 0.16, -0.06), rz(flap + 0.15 + cut * 0.6) * ry(fold)), f);
        s.draw(left, body * bone(vec3(-0.20, 0.16, -0.06), rz(-flap - 0.15 - cut * 0.6) * ry(-fold)), f);
        for side in [-1.0, 1.0] {
            s.draw(foot, body * bone(vec3(side * 0.11, -0.42, 0.04), rx(0.5)), f);
        }
    }

    /// `aura` colours the crown for the team that is pushing.
    pub fn beast(&self, s: &mut Stage, root: Affine3A, p: Pose, aura: Paint) {
        let [body, crown, lamp, head, leg, tail] = &self.beast;
        let stride = p.steps * 1.5;
        let sway = stride.sin() * 0.035 * p.speed;
        let breath = (p.time * 1.1).sin() * 0.02;
        let trunk = root * bone(vec3(0.0, breath + (stride * 2.0).sin().abs() * 0.05 * p.speed, 0.0), rz(sway) * rx(sway * 0.5));
        s.draw(body, trunk, [0.0; 4]);
        s.draw(crown, trunk * bone(vec3(0.0, 3.45, 0.0), rz(-sway * 1.5 + (p.time * 0.9).sin() * 0.02)), aura);
        for (n, (x, y, z)) in [(0.72, 3.25, 0.30), (-0.70, 3.28, 0.20), (0.15, 3.25, 0.72), (-0.25, 3.22, -0.68)].into_iter().enumerate() {
            let swing = (p.time * 1.6 + n as f32 * 1.7).sin() * 0.16 + sway * 3.0;
            s.draw(lamp, trunk * bone(vec3(x, y, z), rz(swing) * rx(swing * 0.6)), [0.0; 4]);
        }
        let nod = (stride + 0.6).sin() * 0.05 * p.speed + (p.time * 0.8).sin() * 0.03;
        s.draw(head, trunk * bone(vec3(0.0, 1.22, 2.10), rx(nod) * ry((p.time * 0.4).sin() * 0.10)), [0.0; 4]);
        s.draw(tail, trunk * bone(vec3(0.0, 0.85, -1.55), ry((p.time * 1.3).sin() * 0.3)), [0.0; 4]);
        for (n, (x, z)) in [(1.05, 1.0), (-1.05, 1.0), (-1.05, -1.0), (1.05, -1.0)].into_iter().enumerate() {
            // Diagonal legs move together.
            let a = stride + if n % 2 == 0 { 0.0 } else { PI };
            let (reach, lift) = (a.sin() * 0.42 * p.speed, a.cos().max(0.0) * 0.26 * p.speed);
            s.draw(leg, root * bone(vec3(x, 0.95 + lift, z + reach), rx(-a.sin() * 0.25 * p.speed)), [0.0; 4]);
        }
    }
}
