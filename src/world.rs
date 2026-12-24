//! The island and everything on it that never moves.

use crate::shapes::*;
use bevy::{math::Affine3A, prelude::*};
use sim::{V, map};
use std::f32::consts::{PI, TAU};

/// The island's own axes to the picture's: `y` along the island becomes -z.
pub fn place(v: V) -> Vec3 {
    let p = vec3(v.x as f32 / 1000.0, 0.0, -v.y as f32 / 1000.0);
    p.with_y(height(p.x, p.z))
}

pub fn half_width(z: f32) -> f32 {
    map::half_width((z * 1000.0) as i32) as f32 / 1000.0
}

pub fn path_x(z: f32) -> f32 {
    map::path_x((-z * 1000.0) as i32) as f32 / 1000.0
}

/// How far the land reaches across at `z`, a little further than anyone can walk. water.wesl has the same shape.
pub fn outline(z: f32, side: f32) -> f32 {
    let w = half_width(z) + 1.8 + 0.28 * (z * 1.1 + side.signum()).sin() + 0.16 * (z * 2.7).sin();
    let t = ((z.abs() - 23.5) / 5.4).clamp(0.0, 1.0);
    w * (1.0 - t * t).sqrt()
}

/// Gentle bumps, too small to matter to anyone walking.
pub fn height(x: f32, z: f32) -> f32 {
    0.09 * (x * 0.7 + z * 0.35).sin() + 0.07 * (z * 0.8 - x * 0.45).sin()
}

const GRASS: Paint = rgb(0x4f9468);
const GRASS_WARM: Paint = rgb(0x87a75a);
const GRASS_DEEP: Paint = rgb(0x2f6f62);
const EARTH: Paint = rgb(0xc08a62);
const SAND: Paint = rgb(0xe0b48a);
const CLIFF: Paint = rgb(0x7a5a72);
const STONE: Paint = rgb(0x9a8a9c);
const BARK: Paint = rgb(0x5a3b44);
const LAMP: Paint = glow(0xffb45a, 3.2);

/// Stone lanterns along the shore, whose light is painted onto the ground.
pub fn lanterns() -> Vec<Vec3> {
    let mut out = vec![];
    for (z, side) in [(3.6, -1.0), (8.2, 1.0), (13.4, -1.0), (18.2, 1.0), (20.8, -1.0)] {
        for turn in [1.0, -1.0] {
            let z: f32 = z * turn;
            let x = side * turn * (half_width(z) + 0.35);
            out.push(vec3(x, height(x, z), z));
        }
    }
    out
}

fn clear_of_rocks(p: Vec3, room: f32) -> bool {
    map::ROCKS.iter().all(|(c, r)| place(*c).xz().distance(p.xz()) > *r as f32 / 1000.0 + room)
        && (0..2).all(|t| place(map::core(t)).xz().distance(p.xz()) > 2.2 + room)
        && map::FLOWERS.iter().all(|f| place(*f).xz().distance(p.xz()) > 0.9 + room)
}

fn ground_paint(p: Vec3, dice: &mut Dice, lamps: &[Vec3]) -> Paint {
    let w = outline(p.z, p.x);
    let mut c = mix(GRASS, GRASS_WARM, 0.5 + 0.5 * (p.x * 0.5 + (p.z * 0.31).sin() * 2.0).sin());
    c = mix(c, GRASS_DEEP, (0.5 + 0.5 * (p.z * 0.42 - p.x * 0.33).sin()) * 0.55);
    let path = (p.x - path_x(p.z)).abs() + dice.range(-0.22, 0.22);
    if p.z.abs() < 23.0 {
        c = mix(EARTH, c, ((path - 1.35) / 0.9).clamp(0.0, 1.0));
    }
    // A worn circle around each crystal.
    for t in 0..2 {
        let d = place(map::core(t)).xz().distance(p.xz()) + dice.range(-0.25, 0.25);
        c = mix(EARTH, c, ((d - 3.0) / 1.0).clamp(0.0, 1.0));
    }
    let shore = (w - p.x.abs()).min(28.6 - p.z.abs()) + dice.range(-0.12, 0.12);
    c = mix(SAND, c, ((shore - 0.45) / 0.55).clamp(0.0, 1.0));
    // Contact shade at the foot of rocks.
    for (at, r) in map::ROCKS {
        let d = place(at).xz().distance(p.xz()) - r as f32 / 1000.0;
        c = shade(c, 0.45 + 0.55 * (d / 1.1).clamp(0.0, 1.0));
    }
    for l in lamps {
        let near = (1.0 - l.xz().distance(p.xz()) / 3.4).max(0.0);
        let warm = near * near;
        c = [c[0] * (1.0 + 2.6 * warm), c[1] * (1.0 + 1.3 * warm), c[2] * (1.0 + 0.3 * warm), 0.10 * warm];
    }
    shade(c, dice.range(0.93, 1.07))
}

pub fn ground() -> Clay {
    let mut dice = Dice(77);
    let lamps = lanterns();
    let (rows, cols) = (116, 34);
    let at = |i: usize, j: usize| {
        let z = -28.7 + 57.4 * i as f32 / rows as f32;
        let t = j as f32 / cols as f32 * 2.0 - 1.0;
        let w = outline(z, t);
        let mut d = Dice((i * 131 + j * 17 + 5) as u32 | 1);
        d.unit();
        let inside = if t.abs() < 0.999 && i > 0 && i < rows { 1.0 } else { 0.0 };
        let x = t * w + d.range(-0.14, 0.14) * inside;
        let z = z + d.range(-0.14, 0.14) * inside;
        let rim = ((t.abs() - 0.93) / 0.07).clamp(0.0, 1.0).max((z.abs() - 28.0).clamp(0.0, 1.0));
        vec3(x, height(x, z) - 0.42 * rim * rim, z)
    };
    let mut out = Clay::default();
    for i in 0..rows {
        for j in 0..cols {
            let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
            let faces = if (i + j) % 2 == 0 { [[a, b, c], [a, c, d]] } else { [[a, b, d], [b, c, d]] };
            for f in faces {
                let paint = ground_paint((f[0] + f[1] + f[2]) / 3.0, &mut dice, &lamps);
                out.tri(f[0], f[1], f[2], paint);
            }
        }
        // The cliff goes down into the water.
        for (j, turn) in [(0, false), (cols, true)] {
            let (a, b) = (at(i, j), at(i + 1, j));
            let out_by = |p: Vec3| vec3(p.x * 1.03, -1.6, p.z * 1.01);
            let paint = shade(CLIFF, dice.range(0.8, 1.1));
            if turn {
                out.quad(b, a, out_by(a), out_by(b), paint);
            } else {
                out.quad(a, b, out_by(b), out_by(a), paint);
            }
        }
    }
    out
}

fn tree(dice: &mut Dice, size: f32) -> Clay {
    let lean = dice.flat() * 0.25;
    let top = vec3(lean.x, 1.5, lean.z);
    let mut out = tube(&[(Vec3::ZERO, 0.20), (vec3(lean.x * 0.3, 0.7, lean.z * 0.3), 0.13), (top, 0.08)], 6, BARK);
    let colors = [0xd9728a, 0xc4587f, 0xe8937f, 0x9c4f86, 0xe9a878];
    let paint = rgb(colors[(dice.unit() * 4.99) as usize]);
    for n in 0..4 {
        let side = dice.flat() * if n == 0 { 0.0 } else { 0.5 };
        let r = if n == 0 { 0.85 } else { dice.range(0.45, 0.62) };
        let leaf = ball(vec3(r, r * 0.78, r), 1, shade(paint, dice.range(0.88, 1.1)));
        out = out.and(leaf.rough(0.07, n + 3).at(top.x + side.x, top.y + 0.25 - 0.25 * (n > 0) as u32 as f32, top.z + side.z));
    }
    out.ground_shade(0.0, 2.2, 0.5).sway(1.0, 0.5).put(Affine3A::from_scale(Vec3::splat(size)))
}

fn pine(dice: &mut Dice, size: f32) -> Clay {
    let mut out = lathe(&[(0.0, 0.14), (0.7, 0.10)], 6, BARK);
    let paint = mix(rgb(0x2f6d6a), rgb(0x3f7f5c), dice.unit());
    for n in 0..3 {
        let (h, r) = (0.45 + n as f32 * 0.55, 0.85 - n as f32 * 0.22);
        out = out.and(lathe(&[(h, r), (h + 0.10, r * 0.86), (h + 0.95, 0.02)], 7, shade(paint, 0.85 + 0.14 * n as f32)));
    }
    out.rough(0.04, dice.0).ground_shade(0.0, 2.0, 0.55).sway(0.8, 0.35).put(Affine3A::from_scale(Vec3::splat(size)))
}

fn mushroom(dice: &mut Dice, size: f32) -> Clay {
    let cap = if dice.unit() < 0.5 { glow(0x6fe8d8, 1.3) } else { glow(0x9b8cff, 1.5) };
    let stem = lathe(&[(0.0, 0.05), (0.22, 0.04)], 5, rgb(0xe8d8d0));
    stem.and(lathe(&[(0.20, 0.15), (0.24, 0.16), (0.33, 0.09), (0.36, 0.0)], 7, cap))
        .turn(Quat::from_rotation_z(dice.range(-0.2, 0.2)))
        .put(Affine3A::from_scale(Vec3::splat(size)))
}

fn lantern() -> Clay {
    let s = rgb(0x8d8094);
    lathe(&[(-0.1, 0.30), (0.12, 0.27), (0.14, 0.12), (0.62, 0.10), (0.66, 0.24), (0.74, 0.24)], 6, s)
        .and(lathe(&[(0.74, 0.16), (1.02, 0.16)], 6, LAMP))
        .and(lathe(&[(1.00, 0.36), (1.06, 0.36), (1.24, 0.10), (1.34, 0.07), (1.42, 0.0)], 6, shade(s, 0.9)))
}

fn boulder(r: f32, dice: &mut Dice) -> Clay {
    let moss = rgb(0x5f9a62);
    let mut out = Clay::default();
    let main = ball(vec3(r * 0.92, r * 0.95, r * 0.92), 1, STONE).rough(0.10 * r, dice.0).top(moss, 0.80);
    out.add(&main, Affine3A::from_translation(vec3(0.0, r * 0.30, 0.0)));
    for _ in 0..4 {
        let (d, s) = (dice.flat() * r * 0.72, dice.range(0.26, 0.42) * r);
        let small = ball(Vec3::splat(s), 1, shade(STONE, dice.range(0.8, 1.05))).rough(0.1 * s, dice.0).top(moss, 0.85);
        out.add(&small, Affine3A::from_translation(d.with_y(s * 0.4)));
    }
    out.ground_shade(-0.2, r, 0.45)
}

/// Two broken pillars with a fallen block, on the same footprint as a boulder.
fn ruin(r: f32, dice: &mut Dice) -> Clay {
    let s = rgb(0xb3a0a8);
    let moss = rgb(0x5f9a62);
    let mut out = lathe(&[(-0.2, r * 0.98), (0.16, r * 0.95), (0.20, r * 0.86)], 9, shade(s, 0.8)).top(shade(moss, 0.9), 0.9);
    for (x, h) in [(-0.45, 2.1), (0.45, 1.2)] {
        let p = lathe(
            &[(0.15, 0.36 * r), (0.32, 0.36 * r), (0.36, 0.27 * r), (h, 0.24 * r), (h + 0.05, 0.33 * r), (h + 0.24, 0.33 * r)],
            8,
            s,
        );
        out.add(&p.rough(0.025, dice.0).top(moss, 0.93), Affine3A::from_translation(vec3(x * r * 1.1, 0.0, 0.0)));
    }
    let fallen = block(vec3(0.9, 0.34, 0.4) * r, shade(s, 0.92)).rough(0.03, 4).top(moss, 0.9);
    out.add(&fallen, Affine3A::from_rotation_translation(Quat::from_euler(EulerRot::YXZ, 0.5, 0.1, 0.2), vec3(0.1, 0.36, 0.6 * r)));
    out.ground_shade(-0.2, 1.6, 0.5)
}

pub fn scenery() -> Clay {
    let mut dice = Dice(4242);
    let mut out = Clay::default();
    let mut put = |c: &Clay, at: Vec3, turn: f32| {
        out.add(c, Affine3A::from_rotation_translation(Quat::from_rotation_y(turn), at));
    };

    // Paving, worn away in places.
    let mut z = -20.6f32;
    while z < 20.7 {
        for k in -2i32..=2 {
            let x = path_x(z) + k as f32 * 0.55 + dice.range(-0.08, 0.08);
            let keep = if k.abs() == 2 { 0.45 } else { 0.86 };
            if dice.unit() > keep {
                continue;
            }
            let r = dice.range(0.20, 0.29);
            let c = shade(mix(rgb(0xcbb0a2), rgb(0xa88f98), dice.unit()), dice.range(0.85, 1.05));
            let slab = lathe(&[(-0.05, r * 1.05), (0.045, r), (0.06, r * 0.88)], 6, c);
            let zz = z + dice.range(-0.10, 0.10);
            put(&slab, vec3(x, height(x, zz) + dice.range(-0.015, 0.02), zz), dice.range(0.0, TAU));
        }
        z += 0.56;
    }

    for (n, (c, r)) in map::ROCKS.into_iter().enumerate() {
        let (at, r) = (place(c), r as f32 / 1000.0);
        let model = if n % 5 == 1 || n % 5 == 3 { ruin(r, &mut dice) } else { boulder(r, &mut dice) };
        put(&model, at, dice.range(0.0, TAU));
        for _ in 0..4 {
            let side = dice.flat() * (r + dice.range(0.0, 0.25));
            let size = dice.range(0.8, 1.6);
            put(&mushroom(&mut dice, size), (at + side).with_y(height(at.x + side.x, at.z + side.z)), 0.0);
        }
    }

    for at in lanterns() {
        put(&lantern(), at, dice.range(0.0, TAU));
    }

    // Trees and bushes in the strip between the walking area and the shore.
    let mut z = -27.6f32;
    while z < 27.7 {
        for side in [-1.0f32, 1.0] {
            let inner = if z.abs() > 26.6 { 0.0 } else { half_width(z) + 0.45 };
            let outer = outline(z, side) - 0.55;
            if outer <= inner || dice.unit() < 0.30 {
                continue;
            }
            let x = side * dice.range(inner, outer);
            let p = vec3(x, height(x, z) - 0.05, z);
            if lanterns().iter().any(|l| l.distance(p) < 1.1) || !clear_of_rocks(p, 0.3) {
                continue;
            }
            let turn = dice.range(0.0, TAU);
            match (dice.unit() * 10.0) as u32 {
                0..=3 => {
                    let size = dice.range(0.75, 1.1);
                    put(&tree(&mut dice, size), p, turn);
                }
                4..=6 => {
                    let size = dice.range(0.75, 1.15);
                    put(&pine(&mut dice, size), p, turn);
                }
                _ => {
                    let r = dice.range(0.3, 0.5);
                    let bush = ball(vec3(r, r * 0.8, r), 1, mix(GRASS_DEEP, rgb(0x6d8f5a), dice.unit())).rough(0.05, dice.0);
                    put(&bush.ground_shade(-r, r, 0.4).sway(0.0, 0.2), p, turn);
                }
            }
        }
        z += 0.85;
    }

    // Grass and small flowers.
    for _ in 0..1500 {
        let z = dice.range(-27.0, 27.0);
        let x = dice.range(-1.0, 1.0) * (outline(z, 1.0) - 0.9);
        let p = vec3(x, height(x, z), z);
        let on_path = (x - path_x(z)).abs() < 1.7 && z.abs() < 22.0;
        if on_path || !clear_of_rocks(p, 0.1) || (0..2).any(|t| place(map::core(t)).distance(p) < 3.4) {
            continue;
        }
        let mut tuft = Clay::default();
        let paint = mix(rgb(0x5fae72), rgb(0xa9c26a), dice.unit());
        for _ in 0..3 {
            let (d, h) = (dice.flat(), dice.range(0.16, 0.36));
            let across = vec3(-d.z, 0.0, d.x) * 0.035;
            let (root, tip) = (d * 0.05, d * 0.13 + Vec3::Y * h);
            tuft.tri(root - across, root + across, tip, paint);
            tuft.tri(root + across, root - across, tip, paint);
        }
        // Lit like the ground under it, not like a wall.
        tuft.corners.iter_mut().for_each(|c| c.normal = vec3(c.normal.x * 0.3, 1.0, c.normal.z * 0.3).normalize());
        if dice.unit() < 0.16 {
            let petal = if dice.unit() < 0.5 { glow(0xffe3c9, 0.35) } else { glow(0xff9fc0, 0.35) };
            tuft = tuft.and(ball(Vec3::splat(0.055), 0, petal).at(0.0, 0.34, 0.0));
        }
        put(&tuft.sway(0.0, 1.2), p, 0.0);
    }

    // Rocks in the surf, and small islands further out.
    for _ in 0..46 {
        let z = dice.range(-28.0, 28.0);
        let side = if dice.unit() < 0.5 { -1.0 } else { 1.0 };
        let x = side * (outline(z, side) + dice.range(0.0, 1.6));
        let r = dice.range(0.18, 0.55);
        put(&ball(Vec3::splat(r), 1, shade(CLIFF, dice.range(0.75, 1.15))).rough(0.12 * r, dice.0), vec3(x, -0.55, z), 0.0);
    }
    for (x, z, r) in [
        (-17.0, -24.0, 2.6f32), (19.0, -30.0, 3.2), (-24.0, -52.0, 5.0), (14.0, -62.0, 4.0), (36.0, -74.0, 8.0),
        (-46.0, -88.0, 10.0), (17.5, 12.0, 2.0), (-18.0, 9.0, 2.2), (18.0, 32.0, 2.8), (-16.0, 37.0, 3.0),
        (24.0, 58.0, 5.0), (-28.0, 66.0, 6.0),
    ] {
        let land = lathe(&[(-1.4, r * 0.7), (-0.5, r), (-0.05, r * 0.98), (0.25, r * 0.7), (0.32, 0.0)], 10, CLIFF);
        put(&land.rough(0.10 * r.sqrt(), 9).top(GRASS, 0.55), vec3(x, 0.0, z), 0.0);
        for _ in 0..(r * 1.6) as u32 {
            let d = dice.flat() * dice.range(0.0, r * 0.6);
            let size = dice.range(0.8, 1.2) * (1.0 + r * 0.05);
            let t = if dice.unit() < 0.6 { tree(&mut dice, size) } else { pine(&mut dice, size) };
            put(&t, vec3(x + d.x, 0.2, z + d.z), dice.range(0.0, PI));
        }
    }
    out
}

/// The base under each team's crystal.
pub fn plinth() -> Clay {
    let s = rgb(0xb9a6b0);
    let mut out = lathe(&[(-0.2, 1.62), (0.14, 1.58), (0.18, 1.40)], 10, shade(s, 0.85))
        .and(lathe(&[(0.15, 1.12), (0.42, 1.08), (0.46, 0.92), (0.50, 0.3)], 10, s));
    for n in 0..5 {
        let a = n as f32 / 5.0 * TAU;
        let claw = tube(&[(vec3(0.0, 0.0, 1.35), 0.17), (vec3(0.0, 0.75, 1.42), 0.12), (vec3(0.0, 1.35, 1.12), 0.03)], 5, s);
        out.add(&claw, Affine3A::from_rotation_y(a));
    }
    out.ground_shade(-0.2, 1.2, 0.55)
}
