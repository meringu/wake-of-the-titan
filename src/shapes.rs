//! Low-detail models made in code: every triangle is flat and has one colour.

use bevy::{
    asset::RenderAssetUsages,
    math::Affine3A,
    prelude::*,
    render::render_resource::PrimitiveTopology,
};

/// Linear red, green and blue, and how much the surface glows.
pub type Paint = [f32; 4];

pub const fn rgb(hex: u32) -> Paint {
    // Close to the sRGB curve, and usable in constants.
    const fn part(v: u32) -> f32 {
        let c = (v & 255) as f32 / 255.0;
        c * (c * (c * 0.305_306 + 0.682_171_1) + 0.012_522_878)
    }
    [part(hex >> 16), part(hex >> 8), part(hex), 0.0]
}

pub const fn glow(hex: u32, strength: f32) -> Paint {
    let c = rgb(hex);
    [c[0], c[1], c[2], strength]
}

pub fn mix(a: Paint, b: Paint, t: f32) -> Paint {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t.clamp(0.0, 1.0))
}

pub fn shade(a: Paint, k: f32) -> Paint {
    [a[0] * k, a[1] * k, a[2] * k, a[3]]
}

/// Seeded noise for pictures only. The rules have their own.
#[derive(Clone)]
pub struct Dice(pub u32);

impl Dice {
    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.unit()
    }
    /// A direction on the ground.
    pub fn flat(&mut self) -> Vec3 {
        let a = self.range(0.0, std::f32::consts::TAU);
        vec3(a.cos(), 0.0, a.sin())
    }
}

#[derive(Clone, Copy)]
pub struct Corner {
    pub at: Vec3,
    pub normal: Vec3,
    pub paint: Paint,
    pub sway: f32,
}

#[derive(Clone, Default)]
pub struct Clay {
    pub corners: Vec<Corner>,
}

impl Clay {
    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, paint: Paint) {
        let normal = (b - a).cross(c - a).normalize_or_zero();
        if normal != Vec3::ZERO {
            self.corners.extend([a, b, c].map(|at| Corner { at, normal, paint, sway: 0.0 }));
        }
    }

    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, paint: Paint) {
        self.tri(a, b, c, paint);
        self.tri(a, c, d, paint);
    }

    /// Adds `other` moved by `place`.
    pub fn add(&mut self, other: &Clay, place: Affine3A) {
        self.corners.extend(other.corners.iter().map(|c| {
            let normal = place.matrix3.inverse().transpose() * c.normal;
            Corner { at: place.transform_point3(c.at), normal: normal.normalize_or_zero(), ..*c }
        }));
    }

    pub fn put(mut self, place: Affine3A) -> Self {
        let mut out = Clay::default();
        out.add(&self, place);
        std::mem::swap(&mut self, &mut out);
        self
    }

    pub fn at(self, x: f32, y: f32, z: f32) -> Self {
        self.put(Affine3A::from_translation(vec3(x, y, z)))
    }

    pub fn turn(self, q: Quat) -> Self {
        self.put(Affine3A::from_quat(q))
    }

    pub fn and(mut self, other: Clay) -> Self {
        self.corners.extend(other.corners);
        self
    }

    /// The same again on the other side of the body.
    pub fn both(self) -> Self {
        let other = self.mirrored();
        self.and(other)
    }

    pub fn mirrored(&self) -> Self {
        let mut out = self.clone();
        for t in out.corners.chunks_mut(3) {
            for c in t.iter_mut() {
                c.at.x = -c.at.x;
                c.normal.x = -c.normal.x;
            }
            t.swap(1, 2);
        }
        out
    }

    /// Lets the wind move points in proportion to their height above `from`.
    pub fn sway(mut self, from: f32, amount: f32) -> Self {
        for c in &mut self.corners {
            c.sway = ((c.at.y - from) * amount).max(0.0);
        }
        self
    }

    /// Darkens towards `low` and lightens towards `high`, as light from the sky would.
    pub fn ground_shade(mut self, low: f32, high: f32, dark: f32) -> Self {
        for c in &mut self.corners {
            let k = ((c.at.y - low) / (high - low)).clamp(0.0, 1.0);
            c.paint = shade(c.paint, dark + (1.0 - dark) * k);
        }
        self
    }

    /// Paints triangles that face up.
    pub fn top(mut self, paint: Paint, above: f32) -> Self {
        for t in self.corners.chunks_mut(3) {
            if t[0].normal.y > above {
                for c in t {
                    c.paint = paint;
                }
            }
        }
        self
    }

    /// Moves every point a little. Points in the same place move the same way.
    pub fn rough(mut self, amount: f32, seed: u32) -> Self {
        for t in self.corners.chunks_mut(3) {
            for c in t.iter_mut() {
                let key = (c.at * 97.0).round().as_ivec3();
                let mut h = (key.x.wrapping_mul(73_856_093) ^ key.y.wrapping_mul(19_349_663)) as u32;
                h ^= (key.z.wrapping_mul(83_492_791)) as u32 ^ seed.wrapping_mul(2_654_435_761);
                let mut d = Dice(h | 1);
                d.unit();
                d.unit();
                c.at += vec3(d.range(-1.0, 1.0), d.range(-1.0, 1.0), d.range(-1.0, 1.0)) * amount;
            }
            let n = (t[1].at - t[0].at).cross(t[2].at - t[0].at).normalize_or_zero();
            t.iter_mut().for_each(|c| c.normal = n);
        }
        self
    }

    pub fn mesh(&self) -> Mesh {
        mesh_of(&self.corners, 0)
    }
}

/// A mesh with at least `room` corners, so one that changes every frame can keep its size.
pub fn mesh_of(corners: &[Corner], room: usize) -> Mesh {
    let extra = room.saturating_sub(corners.len());
    let pad = |v: &mut Vec<[f32; 3]>| v.extend(std::iter::repeat_n([0.0; 3], extra));
    let mut at: Vec<[f32; 3]> = corners.iter().map(|c| c.at.into()).collect();
    let mut normal: Vec<[f32; 3]> = corners.iter().map(|c| c.normal.into()).collect();
    pad(&mut at);
    pad(&mut normal);
    let mut paint: Vec<[f32; 4]> = corners.iter().map(|c| c.paint).collect();
    paint.extend(std::iter::repeat_n([0.0; 4], extra));
    let mut uv: Vec<[f32; 2]> = corners.iter().map(|c| [c.sway, 0.0]).collect();
    uv.extend(std::iter::repeat_n([0.0; 2], extra));
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normal)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, paint)
}

// ---- basic shapes ----

/// A ball of 20 (`detail` 0), 80 or 320 triangles.
pub fn ball(size: Vec3, detail: u32, paint: Paint) -> Clay {
    let t = (1.0 + 5f32.sqrt()) / 2.0;
    let p = [
        [-1.0, t, 0.0], [1.0, t, 0.0], [-1.0, -t, 0.0], [1.0, -t, 0.0],
        [0.0, -1.0, t], [0.0, 1.0, t], [0.0, -1.0, -t], [0.0, 1.0, -t],
        [t, 0.0, -1.0], [t, 0.0, 1.0], [-t, 0.0, -1.0], [-t, 0.0, 1.0],
    ]
    .map(|v| Vec3::from(v).normalize());
    const F: [[usize; 3]; 20] = [
        [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6],
        [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10],
        [8, 6, 7], [9, 8, 1],
    ];
    let mut tris: Vec<[Vec3; 3]> = F.iter().map(|f| f.map(|i| p[i])).collect();
    for _ in 0..detail {
        tris = tris
            .into_iter()
            .flat_map(|[a, b, c]| {
                let (ab, bc, ca) = ((a + b).normalize(), (b + c).normalize(), (c + a).normalize());
                [[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]
            })
            .collect();
    }
    let mut out = Clay::default();
    for [a, b, c] in tris {
        out.tri(a * size, b * size, c * size, paint);
    }
    out
}

/// A stack of rings joined up: `(height, radius)` from the bottom. Covers cones, posts, pots and caps.
pub fn lathe(rings: &[(f32, f32)], sides: usize, paint: Paint) -> Clay {
    let mut out = Clay::default();
    let point = |(h, r): (f32, f32), i: usize| {
        let a = i as f32 / sides as f32 * std::f32::consts::TAU;
        vec3(a.sin() * r, h, a.cos() * r)
    };
    for i in 0..sides {
        for w in rings.windows(2) {
            out.quad(point(w[0], i), point(w[0], i + 1), point(w[1], i + 1), point(w[1], i), paint);
        }
        let (first, last) = (rings[0], rings[rings.len() - 1]);
        out.tri(vec3(0.0, first.0, 0.0), point(first, i + 1), point(first, i), paint);
        out.tri(vec3(0.0, last.0, 0.0), point(last, i), point(last, i + 1), paint);
    }
    out
}

pub fn block(size: Vec3, paint: Paint) -> Clay {
    let h = size / 2.0;
    let p = |x: f32, y: f32, z: f32| vec3(x, y, z) * h;
    let mut out = Clay::default();
    for q in [
        Quat::IDENTITY,
        Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        Quat::from_rotation_y(std::f32::consts::PI),
        Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
        Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
        Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
    ] {
        let c = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| {
            let v = q * vec3(x, y, 1.0);
            p(v.x.round(), v.y.round(), v.z.round())
        });
        out.quad(c[0], c[1], c[2], c[3], paint);
    }
    out
}

/// A tube through points with a radius at each.
pub fn tube(points: &[(Vec3, f32)], sides: usize, paint: Paint) -> Clay {
    let mut out = Clay::default();
    let ring = |n: usize| -> Vec<Vec3> {
        let (at, r) = points[n];
        let ahead = points[(n + 1).min(points.len() - 1)].0 - points[n.saturating_sub(1)].0;
        let q = Quat::from_rotation_arc(Vec3::Y, ahead.normalize_or(Vec3::Y));
        (0..sides)
            .map(|i| {
                let a = i as f32 / sides as f32 * std::f32::consts::TAU;
                at + q * vec3(a.sin() * r, 0.0, a.cos() * r)
            })
            .collect()
    };
    for n in 0..points.len() - 1 {
        let (a, b) = (ring(n), ring(n + 1));
        for i in 0..sides {
            let j = (i + 1) % sides;
            out.quad(a[i], a[j], b[j], b[i], paint);
        }
    }
    let (first, last) = (ring(0), ring(points.len() - 1));
    for i in 1..sides - 1 {
        out.tri(first[0], first[i + 1], first[i], paint);
        out.tri(last[0], last[i], last[i + 1], paint);
    }
    out
}

/// A leaf or feather lying along +z: two halves with a crease, seen from both sides.
pub fn leaf(length: f32, width: f32, droop: f32, paint: Paint) -> Clay {
    let mut out = Clay::default();
    let steps = 4;
    let p = |i: usize, side: f32| {
        let t = i as f32 / steps as f32;
        let w = (t * std::f32::consts::PI).sin().powf(0.8) * width * 0.5;
        vec3(side * w, -droop * t * t - side.abs() * w * 0.35, t * length)
    };
    for i in 0..steps {
        for side in [-1.0, 1.0] {
            let c = shade(paint, if side > 0.0 { 1.0 } else { 0.86 });
            let (a, b, d, e) = (p(i, 0.0), p(i + 1, 0.0), p(i + 1, side), p(i, side));
            out.quad(a, b, d, e, c);
            out.quad(e, d, b, a, c);
        }
    }
    out
}

pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
