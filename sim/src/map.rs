//! The island. Everything on it is the same when turned half a circle, so neither side has an advantage.

use crate::math::{V, v};

/// The beast wins the match for a team when it gets this far towards the other base.
pub const GOAL: i32 = 20_000;
pub const CORE: V = v(0, 23_500);
pub const CORE_RADIUS: i32 = 1_500;
pub const BEAST_RADIUS: i32 = 1_700;
pub const HERO_RADIUS: i32 = 450;
pub const END: i32 = 26_500;

/// Rocks and ruins nobody can walk through: centre and radius. The second half mirrors the first.
pub const ROCKS: [(V, i32); 10] = [
    (v(-5_600, -7_400), 1_200),
    (v(5_200, -10_800), 1_100),
    (v(6_100, -2_600), 1_000),
    (v(-5_600, -15_200), 700),
    (v(4_800, -17_600), 800),
    (v(5_600, 7_400), 1_200),
    (v(-5_200, 10_800), 1_100),
    (v(-6_100, 2_600), 1_000),
    (v(5_600, 15_200), 700),
    (v(-4_800, 17_600), 800),
];

/// Flowers that heal whoever walks over them.
pub const FLOWERS: [V; 2] = [v(-7_600, -2_600), v(7_600, 2_600)];

/// The side of the island a team starts from: -1 for team 0 and 1 for team 1.
pub fn side(team: u8) -> i32 {
    if team == 0 { -1 } else { 1 }
}

pub fn core(team: u8) -> V {
    CORE * side(team)
}

pub fn spawn(team: u8, lane: i32) -> V {
    v(lane * 1_800, 20_600) * side(team)
}

/// Half the width of the ground people can walk on.
pub fn half_width(y: i32) -> i32 {
    let y = (y.abs().min(END)) as i64;
    let end = END as i64;
    (5_600 + 3_600 * (end * end - y * y) / (end * end)) as i32
}

/// The beast's path: how far across the island it is at `y`. It bends once each way.
pub fn path_x(y: i32) -> i32 {
    let (y, g) = (y as i64, 22_000i64);
    // y * (g² - y²) peaks near 0.385 g³
    (y * (g * g - y * y) / (g * g) * 260 / 1000) as i32
}

pub fn path(y: i32) -> V {
    v(path_x(y), y)
}

/// Moves a circle out of the rocks, the crystals and the water.
pub fn keep_on_ground(mut p: V, radius: i32) -> V {
    for (centre, r) in ROCKS {
        p = push_out(p, centre, r + radius);
    }
    for team in 0..2 {
        p = push_out(p, core(team), CORE_RADIUS + radius);
    }
    p.y = p.y.clamp(-END + radius, END - radius);
    let w = half_width(p.y) - radius;
    p.x = p.x.clamp(-w, w);
    p
}

pub fn push_out(p: V, centre: V, distance: i32) -> V {
    let away = p - centre;
    if away.len2() >= distance as i64 * distance as i64 {
        return p;
    }
    let away = if away == V::ZERO { v(1, 0) } else { away };
    centre + away.with_len(distance)
}
