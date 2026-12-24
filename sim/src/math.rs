use serde::{Deserialize, Serialize};
use std::ops::{Add, AddAssign, Mul, Neg, Sub};

/// A point or direction in thousandths of a world unit: `x` across the island, `y` along it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct V {
    pub x: i32,
    pub y: i32,
}

pub const fn v(x: i32, y: i32) -> V {
    V { x, y }
}

impl V {
    pub const ZERO: V = v(0, 0);

    pub fn len2(self) -> i64 {
        self.x as i64 * self.x as i64 + self.y as i64 * self.y as i64
    }

    #[allow(clippy::len_without_is_empty)]
    pub fn len(self) -> i32 {
        self.len2().isqrt() as i32
    }

    pub fn dist(self, other: V) -> i32 {
        (self - other).len()
    }

    pub fn within(self, other: V, radius: i32) -> bool {
        (self - other).len2() <= radius as i64 * radius as i64
    }

    /// The same direction with length `len`, or zero when there is no direction.
    pub fn with_len(self, len: i32) -> V {
        let l = self.len() as i64;
        if l == 0 {
            return V::ZERO;
        }
        v((self.x as i64 * len as i64 / l) as i32, (self.y as i64 * len as i64 / l) as i32)
    }

    pub fn clamp_len(self, len: i32) -> V {
        if self.len() > len { self.with_len(len) } else { self }
    }

    /// `self` times `num / den`.
    pub fn scale(self, num: i32, den: i32) -> V {
        v((self.x as i64 * num as i64 / den as i64) as i32, (self.y as i64 * num as i64 / den as i64) as i32)
    }

    pub fn left(self) -> V {
        v(-self.y, self.x)
    }

    pub fn dot(self, o: V) -> i64 {
        self.x as i64 * o.x as i64 + self.y as i64 * o.y as i64
    }
}

impl Add for V {
    type Output = V;
    fn add(self, o: V) -> V {
        v(self.x + o.x, self.y + o.y)
    }
}
impl AddAssign for V {
    fn add_assign(&mut self, o: V) {
        *self = *self + o;
    }
}
impl Sub for V {
    type Output = V;
    fn sub(self, o: V) -> V {
        v(self.x - o.x, self.y - o.y)
    }
}
impl Neg for V {
    type Output = V;
    fn neg(self) -> V {
        v(-self.x, -self.y)
    }
}
impl Mul<i32> for V {
    type Output = V;
    fn mul(self, k: i32) -> V {
        v(self.x * k, self.y * k)
    }
}

/// xorshift64*, the only source of chance in a match.
#[derive(Clone, Debug, Hash)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn roll(&mut self) -> u32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as u32
    }

    /// 0 up to but not including `n`.
    pub fn below(&mut self, n: u32) -> u32 {
        self.roll() % n
    }

    pub fn range(&mut self, low: i32, high: i32) -> i32 {
        low + self.below((high - low + 1) as u32) as i32
    }
}

/// FNV-1a over fixed-width values, so 32-bit phones and 64-bit computers get the same number.
pub struct StableHasher(u64);

impl Default for StableHasher {
    fn default() -> Self {
        StableHasher(0xcbf2_9ce4_8422_2325)
    }
}

impl std::hash::Hasher for StableHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 = (self.0 ^ *b as u64).wrapping_mul(0x100_0000_01b3);
        }
    }
    fn write_usize(&mut self, i: usize) {
        self.write(&(i as u64).to_le_bytes());
    }
    fn write_isize(&mut self, i: isize) {
        self.write(&(i as i64).to_le_bytes());
    }
}
