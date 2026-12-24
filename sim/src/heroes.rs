use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    Ember,
    Cairn,
    Fern,
    Gale,
}

pub const KINDS: [Kind; 4] = [Kind::Ember, Kind::Cairn, Kind::Fern, Kind::Gale];

/// Distances are thousandths of a unit, times are ticks (20 a second), speeds are per tick.
pub struct Stats {
    pub hp: i32,
    pub speed: i32,
    pub range: i32,
    pub damage: i32,
    pub attack_every: i32,
    /// Ticks between starting an attack and it landing or leaving the hand.
    pub windup: i32,
    /// 0 for heroes who hit by hand.
    pub bolt_speed: i32,
    pub skill_every: i32,
    pub skill_range: i32,
}

impl Kind {
    pub fn stats(self) -> Stats {
        match self {
            Kind::Ember => Stats {
                hp: 620,
                speed: 205,
                range: 6_200,
                damage: 54,
                attack_every: 19,
                windup: 5,
                bolt_speed: 620,
                skill_every: 100,
                skill_range: 8_000,
            },
            Kind::Cairn => Stats {
                hp: 1_050,
                speed: 200,
                range: 2_000,
                damage: 70,
                attack_every: 21,
                windup: 6,
                bolt_speed: 0,
                skill_every: 140,
                skill_range: 5_600,
            },
            Kind::Fern => Stats {
                hp: 720,
                speed: 205,
                range: 5_400,
                damage: 42,
                attack_every: 18,
                windup: 5,
                bolt_speed: 560,
                skill_every: 110,
                skill_range: 8_500,
            },
            Kind::Gale => Stats {
                hp: 840,
                speed: 230,
                range: 1_900,
                damage: 61,
                attack_every: 14,
                windup: 3,
                bolt_speed: 0,
                skill_every: 110,
                skill_range: 5_000,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Upgrade {
    Power,
    Health,
    Haste,
    Swift,
    Focus,
    Force,
    Drain,
    Haul,
    Fury,
}

pub const UPGRADES: [Upgrade; 9] = [
    Upgrade::Power,
    Upgrade::Health,
    Upgrade::Haste,
    Upgrade::Swift,
    Upgrade::Focus,
    Upgrade::Force,
    Upgrade::Drain,
    Upgrade::Haul,
    Upgrade::Fury,
];

/// How often one upgrade can be taken.
pub const MAX_STACK: u8 = 3;
