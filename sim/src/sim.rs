use crate::{
    bot,
    heroes::*,
    map::{self, *},
    math::*,
};
use serde::{Deserialize, Serialize};
use std::hash::{Hash, Hasher};

pub const TICKS_PER_SECOND: u32 = 20;
pub const TICK_MS: u32 = 1000 / TICKS_PER_SECOND;
/// When time runs out, the side the beast is on loses.
pub const MATCH_TICKS: u32 = 4 * 60 * TICKS_PER_SECOND;
/// From here on the beast walks faster.
pub const RUSH_TICKS: u32 = 150 * TICKS_PER_SECOND;
pub const COUNTDOWN: u32 = 3 * TICKS_PER_SECOND;
pub const MAX_LEVEL: u8 = 8;
pub const ULT_FULL: i32 = 1000;
pub const PUSH_RADIUS: i32 = 5_500;
const FLOWER_TICKS: u16 = 18 * TICKS_PER_SECOND as u16;
const WAVE_TICKS: u32 = 14 * TICKS_PER_SECOND;
const CAST_BUFFER: u8 = 8;

/// What one player's thumb did. `mv` and `aim` are directions of length up to 100 in the island's own axes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Input {
    pub mv: (i8, i8),
    pub act: u8,
    pub aim: (i8, i8),
    /// 1 to 3 picks one of the upgrades on offer.
    pub pick: u8,
}

impl Input {
    pub const CAST: u8 = 1;
    /// Cast at the nearest enemy, without an aim.
    pub const AUTO: u8 = 2;
    pub const ULT: u8 = 4;

    /// Adds a newer input to one that hasn't been used yet, keeping both their taps.
    pub fn merge(&mut self, newer: Input) {
        self.mv = newer.mv;
        if newer.act & (Self::CAST | Self::AUTO) != 0 {
            self.act &= !(Self::CAST | Self::AUTO);
            self.aim = newer.aim;
        }
        self.act |= newer.act;
        if newer.pick != 0 {
            self.pick = newer.pick;
        }
    }

    /// What is left once a tick has used the taps.
    pub fn held(self) -> Input {
        Input { mv: self.mv, ..Default::default() }
    }
}

/// Everything that decides one tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Frame {
    pub inputs: [Input; 4],
    /// One bit for each slot that a bot plays during this tick.
    pub bots: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ref {
    Hero(u8),
    Creep(u16),
}

#[derive(Clone, Debug, Hash)]
pub struct Dash {
    pub dir: V,
    pub ticks: u8,
    pub speed: i32,
    pub hit: Vec<Ref>,
}

#[derive(Clone, Debug, Hash)]
pub struct Hero {
    pub kind: Kind,
    pub team: u8,
    /// How well a bot plays this hero when no person does: 0 to 2.
    pub skill: u8,
    pub pos: V,
    pub face: V,
    pub moving: bool,
    pub hp: i32,
    pub level: u8,
    pub xp: i32,
    pub respawn: u16,
    pub attack_cd: i32,
    pub windup: i32,
    pub target: Option<Ref>,
    pub skill_cd: i32,
    pub ult: i32,
    pub stun: u16,
    pub slow: u16,
    pub shield: i32,
    pub shield_ticks: u16,
    pub storm: u16,
    pub dash: Option<Dash>,
    pub upgrades: [u8; 9],
    /// Levels gained whose upgrade is still to be chosen.
    pub pending: u8,
    pub offer: [u8; 3],
    pub since_hurt: u16,
    pub kills: u16,
    pub deaths: u16,
    pub damage_done: i32,
    pub healing_done: i32,
    pub last_hit_by: Option<u8>,
    cast: Option<(Input, u8)>,
    pub bot: bot::Memory,
}

impl Hero {
    fn new(kind: Kind, team: u8, skill: u8, lane: i32) -> Self {
        Hero {
            kind,
            team,
            skill,
            pos: spawn(team, lane),
            face: v(0, -1000 * side(team)),
            moving: false,
            hp: kind.stats().hp,
            level: 1,
            xp: 0,
            respawn: 0,
            attack_cd: 0,
            windup: 0,
            target: None,
            skill_cd: 0,
            ult: 0,
            stun: 0,
            slow: 0,
            shield: 0,
            shield_ticks: 0,
            storm: 0,
            dash: None,
            upgrades: [0; 9],
            pending: 0,
            offer: [0; 3],
            since_hurt: 1000,
            kills: 0,
            deaths: 0,
            damage_done: 0,
            healing_done: 0,
            last_hit_by: None,
            cast: None,
            bot: Default::default(),
        }
    }

    pub fn alive(&self) -> bool {
        self.respawn == 0
    }

    pub fn has(&self, u: Upgrade) -> i32 {
        self.upgrades[u as usize] as i32
    }

    fn levelled(&self, base: i32) -> i32 {
        base * (100 + 6 * (self.level as i32 - 1)) / 100
    }

    pub fn max_hp(&self) -> i32 {
        self.levelled(self.kind.stats().hp) * (100 + 15 * self.has(Upgrade::Health)) / 100
    }

    pub fn attack_damage(&self) -> i32 {
        self.levelled(self.kind.stats().damage) * (100 + 15 * self.has(Upgrade::Power)) / 100
    }

    /// The strength of skills and ultimates.
    pub fn force(&self, base: i32) -> i32 {
        self.levelled(base) * (100 + 18 * self.has(Upgrade::Force)) / 100
    }

    pub fn attack_every(&self) -> i32 {
        self.kind.stats().attack_every * 100 / (100 + 15 * self.has(Upgrade::Haste))
    }

    pub fn skill_every(&self) -> i32 {
        self.kind.stats().skill_every * (100 - 14 * self.has(Upgrade::Focus)) / 100
    }

    pub fn speed(&self) -> i32 {
        let mut s = self.kind.stats().speed * (100 + 7 * self.has(Upgrade::Swift)) / 100;
        if self.storm > 0 {
            s = s * 130 / 100;
        }
        if self.slow > 0 {
            s = s * 60 / 100;
        }
        s
    }

    pub fn push(&self) -> i32 {
        10 + 4 * self.has(Upgrade::Haul)
    }

    pub fn xp_needed(&self) -> i32 {
        80 + 35 * self.level as i32
    }
}

#[derive(Clone, Debug, Hash)]
pub struct Creep {
    pub id: u16,
    pub team: u8,
    pub pos: V,
    pub face: V,
    pub hp: i32,
    pub attack_cd: i32,
    pub slow: u16,
    pub stun: u16,
    /// Where around the beast it likes to stand.
    offset: V,
}

pub const CREEP_HP: i32 = 170;
const CREEP_SPEED: i32 = 150;
const CREEP_RANGE: i32 = 1_500;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shot {
    /// An attack that follows its target.
    Bolt(Ref),
    Fireball,
    Seed,
}

#[derive(Clone, Debug, Hash)]
pub struct Projectile {
    pub id: u32,
    pub shot: Shot,
    pub owner: u8,
    pub team: u8,
    pub pos: V,
    pub vel: V,
    pub damage: i32,
    pub life: u16,
    hit: Vec<Ref>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ZoneKind {
    /// Falls when its delay is over.
    Meteor,
    Burn,
    Bloom,
}

#[derive(Clone, Debug, Hash)]
pub struct Zone {
    pub kind: ZoneKind,
    pub owner: u8,
    pub team: u8,
    pub pos: V,
    pub radius: i32,
    pub ticks: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Swing { hero: u8 },
    Shoot { hero: u8 },
    Hit { at: V, target: Ref, amount: i32, by: Option<u8> },
    Heal { at: V, target: u8, amount: i32 },
    Cast { hero: u8 },
    Ult { hero: u8 },
    Boom { at: V, radius: i32, by: u8 },
    Stun { hero: u8 },
    HeroDown { hero: u8, by: Option<u8>, at: V },
    CreepDown { at: V, team: u8 },
    Respawn { hero: u8 },
    LevelUp { hero: u8 },
    Upgraded { hero: u8 },
    Flower { index: u8, hero: u8 },
    Rush,
    Overtime,
    Over { winner: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pick {
    pub kind: Kind,
    pub skill: u8,
}

#[derive(Clone, Debug)]
pub struct Sim {
    pub tick: u32,
    pub rng: Rng,
    pub heroes: Vec<Hero>,
    pub creeps: Vec<Creep>,
    pub shots: Vec<Projectile>,
    pub zones: Vec<Zone>,
    /// How far along the path the beast is. Above zero is team 1's half.
    pub beast: i32,
    pub beast_vel: i32,
    /// Push strength of each team around the beast.
    pub push: [i32; 2],
    pub flowers: [u16; 2],
    pub winner: Option<u8>,
    pub overtime: bool,
    next_id: u32,
    /// What happened in the last tick, for pictures and sound. Not part of the rules.
    pub events: Vec<Event>,
}

impl Sim {
    /// Slots 0 and 1 are team 0, slots 2 and 3 are team 1.
    pub fn new(seed: u64, picks: [Pick; 4]) -> Self {
        let heroes = picks
            .iter()
            .enumerate()
            .map(|(i, p)| Hero::new(p.kind, (i / 2) as u8, p.skill, if i % 2 == 0 { -1 } else { 1 }))
            .collect();
        Sim {
            tick: 0,
            rng: Rng::new(seed),
            heroes,
            creeps: vec![],
            shots: vec![],
            zones: vec![],
            beast: 0,
            beast_vel: 0,
            push: [0; 2],
            flowers: [0; 2],
            winner: None,
            overtime: false,
            next_id: 1,
            events: vec![],
        }
    }

    pub fn hash(&self) -> u64 {
        let mut h = StableHasher::default();
        (self.tick, &self.rng, &self.heroes, &self.creeps, &self.shots, &self.zones).hash(&mut h);
        (self.beast, self.beast_vel, self.flowers, self.winner, self.next_id).hash(&mut h);
        h.finish()
    }

    pub fn beast_pos(&self) -> V {
        path(self.beast)
    }

    /// Ticks played since the countdown ended.
    pub fn clock(&self) -> u32 {
        self.tick.saturating_sub(COUNTDOWN)
    }

    pub fn step(&mut self, frame: &Frame) {
        self.events.clear();
        self.tick += 1;
        if self.winner.is_some() {
            return;
        }
        let started = self.tick > COUNTDOWN;
        // Whoever goes first in a tick has a tiny edge, so the order turns around every tick.
        let order = if self.tick.is_multiple_of(2) { [0, 2, 1, 3] } else { [3, 1, 2, 0] };
        for i in order {
            let input = if frame.bots & (1 << i) != 0 { bot::think(self, i) } else { frame.inputs[i] };
            if started {
                self.step_hero(i, input);
            } else {
                self.choose(i, input.pick);
            }
        }
        if !started {
            return;
        }
        self.step_creeps();
        self.step_shots();
        self.step_zones();
        self.step_flowers();
        self.step_beast();
    }

    pub fn pos_of(&self, r: Ref) -> Option<V> {
        match r {
            Ref::Hero(i) => Some(&self.heroes[i as usize]).filter(|h| h.alive()).map(|h| h.pos),
            Ref::Creep(id) => self.creeps.iter().find(|c| c.id == id).map(|c| c.pos),
        }
    }

    /// Everyone on the other team, with where they are.
    pub fn enemies(&self, team: u8) -> Vec<(Ref, V)> {
        let heroes = self.heroes.iter().enumerate().filter(|(_, h)| h.team != team && h.alive());
        let creeps = self.creeps.iter().filter(|c| c.team != team);
        heroes.map(|(i, h)| (Ref::Hero(i as u8), h.pos)).chain(creeps.map(|c| (Ref::Creep(c.id), c.pos))).collect()
    }

    fn enemies_within(&self, team: u8, at: V, radius: i32) -> Vec<Ref> {
        self.enemies(team).into_iter().filter(|(_, p)| p.within(at, radius)).map(|(r, _)| r).collect()
    }

    /// The enemy to attack from `at`: the nearest, with heroes counted as closer than they are.
    pub fn nearest_enemy(&self, team: u8, at: V, radius: i32) -> Option<Ref> {
        self.enemies(team)
            .into_iter()
            .map(|(r, p)| (r, p.dist(at)))
            .filter(|(_, d)| *d <= radius)
            .min_by_key(|(r, d)| if matches!(r, Ref::Hero(_)) { d - 1_500 } else { *d })
            .map(|(r, _)| r)
    }

    // ---- damage and healing ----

    fn hurt(&mut self, by: Option<u8>, target: Ref, amount: i32) {
        let Some(at) = self.pos_of(target) else { return };
        let mut dealt = amount;
        match target {
            Ref::Hero(i) => {
                let h = &mut self.heroes[i as usize];
                let blocked = dealt.min(h.shield);
                h.shield -= blocked;
                dealt -= blocked;
                h.hp -= dealt;
                h.since_hurt = 0;
                if by.is_some() {
                    h.last_hit_by = by;
                }
                h.ult = (h.ult + amount / 8).min(ULT_FULL);
            }
            Ref::Creep(id) => {
                if let Some(c) = self.creeps.iter_mut().find(|c| c.id == id) {
                    c.hp -= dealt;
                }
            }
        }
        self.events.push(Event::Hit { at, target, amount, by });
        if let Some(b) = by {
            let h = &mut self.heroes[b as usize];
            let gain = amount * (100 + 25 * h.has(Upgrade::Fury)) / 100;
            match target {
                Ref::Hero(_) => {
                    h.damage_done += amount;
                    h.ult = (h.ult + gain / 4).min(ULT_FULL);
                }
                Ref::Creep(_) => h.ult = (h.ult + gain / 12).min(ULT_FULL),
            }
        }
        match target {
            Ref::Hero(i) if self.heroes[i as usize].hp <= 0 => self.hero_down(i, at),
            Ref::Creep(id) => {
                if let Some(n) = self.creeps.iter().position(|c| c.id == id && c.hp <= 0) {
                    let team = self.creeps.remove(n).team;
                    self.events.push(Event::CreepDown { at, team });
                    self.share_xp(1 - team, at, 16);
                }
            }
            _ => {}
        }
    }

    fn hero_down(&mut self, i: u8, at: V) {
        let clock = self.clock();
        let h = &mut self.heroes[i as usize];
        let by = h.last_hit_by.take();
        h.hp = 0;
        h.deaths += 1;
        h.respawn = (5 * TICKS_PER_SECOND + h.level as u32 * 8 + clock / 80) as u16;
        h.dash = None;
        h.storm = 0;
        h.stun = 0;
        h.slow = 0;
        h.shield = 0;
        h.windup = 0;
        h.target = None;
        h.cast = None;
        h.moving = false;
        let (team, level) = (h.team, h.level as i32);
        if let Some(b) = by {
            let killer = &mut self.heroes[b as usize];
            killer.kills += 1;
            if killer.kind == Kind::Gale {
                killer.skill_cd = 0;
            }
        }
        self.events.push(Event::HeroDown { hero: i, by, at });
        self.share_xp(1 - team, at, 50 + 10 * level);
    }

    fn share_xp(&mut self, team: u8, at: V, amount: i32) {
        for i in 0..4 {
            let h = &self.heroes[i];
            if h.team == team && h.alive() && h.pos.within(at, 10_000) {
                self.gain_xp(i, amount);
            }
        }
    }

    fn gain_xp(&mut self, i: usize, amount: i32) {
        let h = &mut self.heroes[i];
        if h.level >= MAX_LEVEL {
            return;
        }
        h.xp += amount;
        if h.xp >= h.xp_needed() {
            h.xp -= h.xp_needed();
            let before = h.max_hp();
            h.level += 1;
            h.hp += h.max_hp() - before;
            h.pending += 1;
            let first = h.pending == 1;
            self.events.push(Event::LevelUp { hero: i as u8 });
            if first {
                self.make_offer(i);
            }
            self.gain_xp(i, 0);
        }
    }

    /// Puts three different upgrades on offer.
    fn make_offer(&mut self, i: usize) {
        let mut left: Vec<u8> = (0..9).filter(|u| self.heroes[i].upgrades[*u as usize] < MAX_STACK).collect();
        for slot in 0..3 {
            let n = self.rng.below(left.len() as u32) as usize;
            self.heroes[i].offer[slot] = left.remove(n);
        }
    }

    fn choose(&mut self, i: usize, pick: u8) {
        let h = &mut self.heroes[i];
        if pick == 0 || pick > 3 || h.pending == 0 {
            return;
        }
        let before = h.max_hp();
        h.upgrades[h.offer[pick as usize - 1] as usize] += 1;
        if h.alive() {
            h.hp += h.max_hp() - before;
        }
        h.pending -= 1;
        self.events.push(Event::Upgraded { hero: i as u8 });
        if self.heroes[i].pending > 0 {
            self.make_offer(i);
        }
    }

    pub fn heal(&mut self, by: Option<u8>, i: usize, amount: i32) {
        let h = &mut self.heroes[i];
        if !h.alive() {
            return;
        }
        let healed = amount.min(h.max_hp() - h.hp);
        if healed <= 0 {
            return;
        }
        h.hp += healed;
        self.events.push(Event::Heal { at: h.pos, target: i as u8, amount: healed });
        if let Some(b) = by {
            let b = &mut self.heroes[b as usize];
            b.healing_done += healed;
            b.ult = (b.ult + healed / 6).min(ULT_FULL);
        }
    }

    fn stun(&mut self, target: Ref, ticks: u16) {
        match target {
            Ref::Hero(i) => {
                let h = &mut self.heroes[i as usize];
                if h.alive() && h.storm == 0 {
                    h.stun = h.stun.max(ticks);
                    h.windup = 0;
                    h.dash = None;
                    self.events.push(Event::Stun { hero: i });
                }
            }
            Ref::Creep(id) => {
                if let Some(c) = self.creeps.iter_mut().find(|c| c.id == id) {
                    c.stun = c.stun.max(ticks);
                }
            }
        }
    }

    fn slow(&mut self, target: Ref, ticks: u16) {
        match target {
            Ref::Hero(i) => {
                let h = &mut self.heroes[i as usize];
                h.slow = h.slow.max(ticks);
            }
            Ref::Creep(id) => {
                if let Some(c) = self.creeps.iter_mut().find(|c| c.id == id) {
                    c.slow = c.slow.max(ticks);
                }
            }
        }
    }

    fn shove(&mut self, target: Ref, by: V) {
        match target {
            Ref::Hero(i) => {
                let h = &mut self.heroes[i as usize];
                if h.alive() && h.storm == 0 {
                    h.pos = keep_on_ground(h.pos + by, HERO_RADIUS);
                }
            }
            Ref::Creep(id) => {
                if let Some(c) = self.creeps.iter_mut().find(|c| c.id == id) {
                    c.pos = keep_on_ground(c.pos + by, 300);
                }
            }
        }
    }

    // ---- heroes ----

    fn step_hero(&mut self, i: usize, input: Input) {
        self.choose(i, input.pick);
        let clock = self.clock();
        let h = &mut self.heroes[i];
        h.skill_cd = (h.skill_cd - 1).max(0);
        if h.respawn > 0 {
            h.respawn -= 1;
            if h.respawn == 0 {
                h.pos = spawn(h.team, if i.is_multiple_of(2) { -1 } else { 1 });
                h.face = v(0, -1000 * side(h.team));
                h.hp = h.max_hp();
                h.since_hurt = 1000;
                h.attack_cd = 0;
                self.events.push(Event::Respawn { hero: i as u8 });
            }
            return;
        }
        h.attack_cd = (h.attack_cd - 1).max(0);
        h.slow = h.slow.saturating_sub(1);
        h.since_hurt = h.since_hurt.saturating_add(1);
        h.shield_ticks = h.shield_ticks.saturating_sub(1);
        if h.shield_ticks == 0 {
            h.shield = 0;
        }
        if clock.is_multiple_of(5) {
            let gain = 2 + (clock / 5).is_multiple_of(2) as i32 * h.has(Upgrade::Fury);
            h.ult = (h.ult + gain).min(ULT_FULL);
        }
        let (team, pos) = (h.team, h.pos);
        if clock.is_multiple_of(20) {
            self.gain_xp(i, 5);
            // The crystal heals its own team.
            if pos.within(core(team), 5_500) {
                let amount = self.heroes[i].max_hp() / 7;
                self.heal(None, i, amount);
            }
        }

        // A tap just before a skill is ready still counts.
        let h = &mut self.heroes[i];
        if input.act & (Input::CAST | Input::AUTO) != 0 {
            h.cast = Some((input, CAST_BUFFER));
        }
        if h.stun > 0 {
            h.stun -= 1;
            h.moving = false;
            return;
        }
        if h.dash.is_some() {
            self.step_dash(i);
            return;
        }
        if h.storm > 0 {
            h.storm -= 1;
            if h.storm.is_multiple_of(5) {
                let damage = h.force(48);
                for t in self.enemies_within(team, pos, 2_700) {
                    self.hurt(Some(i as u8), t, damage);
                }
            }
        }
        if input.act & Input::ULT != 0 && self.heroes[i].ult >= ULT_FULL && self.ultimate(i) {
            self.heroes[i].ult = 0;
            self.events.push(Event::Ult { hero: i as u8 });
        }
        if let Some((c, left)) = self.heroes[i].cast {
            if self.heroes[i].skill_cd == 0 {
                self.heroes[i].cast = None;
                self.cast(i, c);
            } else {
                self.heroes[i].cast = (left > 0).then(|| (c, left - 1));
            }
        }
        self.move_and_attack(i, input.mv);
    }

    fn move_and_attack(&mut self, i: usize, mv: (i8, i8)) {
        let h = &self.heroes[i];
        if h.dash.is_some() {
            return;
        }
        let (team, stats) = (h.team, h.kind.stats());
        let mv = v(mv.0 as i32, mv.1 as i32).clamp_len(100);
        let walking = mv.len2() > 15 * 15;
        let mut step = V::ZERO;
        if walking {
            // Moving gives up an attack that hasn't landed yet.
            let speed = h.speed();
            let h = &mut self.heroes[i];
            h.windup = 0;
            h.target = None;
            step = mv.scale(speed, 100);
        } else {
            let melee = stats.bolt_speed == 0;
            let sight = if melee { 4_200 } else { stats.range };
            let keep = h.target.filter(|t| {
                self.pos_of(*t).is_some_and(|p| p.within(h.pos, sight + 400))
                    && (h.windup > 0 || matches!(t, Ref::Hero(_)))
            });
            let target = keep.or_else(|| self.nearest_enemy(team, h.pos, sight));
            let at = target.and_then(|t| self.pos_of(t));
            let h = &mut self.heroes[i];
            h.target = target;
            match at {
                None => h.windup = 0,
                Some(at) => {
                    let away = at - h.pos;
                    if away != V::ZERO {
                        h.face = away.with_len(1000);
                    }
                    if h.windup > 0 {
                        h.windup -= 1;
                        if h.windup == 0 {
                            h.attack_cd = h.attack_every() - stats.windup;
                            self.land_attack(i, target.unwrap(), at);
                        }
                    } else if away.len() > stats.range {
                        // Heroes who hit by hand step up to someone close by.
                        step = away.with_len(h.speed().min(away.len() - stats.range + 100));
                    } else if h.attack_cd == 0 {
                        h.windup = stats.windup;
                        self.events.push(Event::Swing { hero: i as u8 });
                    }
                }
            }
        }
        let h = &mut self.heroes[i];
        h.moving = step != V::ZERO;
        if h.moving {
            h.face = step.with_len(1000);
        }
        self.walk(i, step);
    }

    fn walk(&mut self, i: usize, step: V) {
        let beast = self.beast_pos();
        let mut p = self.heroes[i].pos + step;
        for j in 0..4 {
            if j != i && self.heroes[j].alive() && self.heroes[i].dash.is_none() {
                let q = self.heroes[j].pos;
                if p.within(q, HERO_RADIUS * 2) {
                    let out = map::push_out(p, q, HERO_RADIUS * 2);
                    p = p + (out - p).scale(1, 2);
                }
            }
        }
        p = map::push_out(p, beast, BEAST_RADIUS + HERO_RADIUS);
        self.heroes[i].pos = keep_on_ground(p, HERO_RADIUS);
    }

    fn land_attack(&mut self, i: usize, target: Ref, at: V) {
        let h = &self.heroes[i];
        let (damage, stats) = (h.attack_damage(), h.kind.stats());
        if stats.bolt_speed == 0 {
            if h.pos.within(at, stats.range + 700) {
                self.hit_with_attack(i as u8, target, damage);
            }
            return;
        }
        let (pos, team) = (h.pos, h.team);
        let vel = (at - pos).with_len(stats.bolt_speed);
        self.shoot(Shot::Bolt(target), i as u8, team, pos, vel, damage, 60);
        self.events.push(Event::Shoot { hero: i as u8 });
    }

    fn hit_with_attack(&mut self, by: u8, target: Ref, damage: i32) {
        self.hurt(Some(by), target, damage);
        let drain = self.heroes[by as usize].has(Upgrade::Drain);
        if drain > 0 {
            self.heal(None, by as usize, damage * 12 * drain / 100);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn shoot(&mut self, shot: Shot, owner: u8, team: u8, pos: V, vel: V, damage: i32, life: u16) {
        let id = self.next_id;
        self.next_id += 1;
        self.shots.push(Projectile { id, shot, owner, team, pos, vel, damage, life, hit: vec![] });
    }

    fn cast(&mut self, i: usize, input: Input) {
        let h = &self.heroes[i];
        let (team, pos, stats) = (h.team, h.pos, h.kind.stats());
        let mut dir = v(input.aim.0 as i32, input.aim.1 as i32);
        if input.act & Input::AUTO != 0 || dir == V::ZERO {
            // Fern's seed also looks for a hurt friend.
            let friend = (h.kind == Kind::Fern)
                .then(|| {
                    self.heroes.iter().enumerate().find(|(j, f)| {
                        *j != i
                            && f.team == team
                            && f.alive()
                            && f.hp * 10 < f.max_hp() * 7
                            && f.pos.within(pos, stats.skill_range)
                    })
                })
                .flatten()
                .map(|(_, f)| f.pos);
            let at = friend.or_else(|| {
                self.nearest_enemy(team, pos, stats.skill_range + 1_000).and_then(|t| self.pos_of(t))
            });
            dir = at.map_or(h.face, |p| p - pos);
        }
        let dir = if dir == V::ZERO { v(0, -1000 * side(team)) } else { dir.with_len(1000) };
        let me = i as u8;
        match h.kind {
            Kind::Ember => {
                let damage = h.force(125);
                self.shoot(Shot::Fireball, me, team, pos, dir.with_len(560), damage, 15);
            }
            Kind::Fern => {
                let damage = h.force(85);
                self.shoot(Shot::Seed, me, team, pos, dir.with_len(500), damage, 17);
            }
            Kind::Cairn => {
                self.heroes[i].dash = Some(Dash { dir, ticks: 9, speed: 620, hit: vec![] });
            }
            Kind::Gale => {
                self.heroes[i].dash = Some(Dash { dir, ticks: 6, speed: 830, hit: vec![] });
            }
        }
        let h = &mut self.heroes[i];
        h.face = dir;
        h.windup = 0;
        h.skill_cd = h.skill_every();
        self.events.push(Event::Cast { hero: me });
    }

    fn step_dash(&mut self, i: usize) {
        let h = &mut self.heroes[i];
        let Some(mut dash) = h.dash.take() else { return };
        let (team, kind, before) = (h.team, h.kind, h.pos);
        h.dash = Some(dash.clone());
        h.moving = true;
        h.face = dash.dir;
        let step = dash.dir.with_len(dash.speed);
        self.walk(i, step);
        let pos = self.heroes[i].pos;
        let damage = self.heroes[i].force(if kind == Kind::Cairn { 85 } else { 100 });
        for t in self.enemies_within(team, before + (pos - before).scale(1, 2), 1_350) {
            if dash.hit.contains(&t) {
                continue;
            }
            dash.hit.push(t);
            if kind == Kind::Cairn {
                self.shove(t, dash.dir.with_len(1_900));
                self.stun(t, 13);
            }
            self.hurt(Some(i as u8), t, damage);
        }
        dash.ticks -= 1;
        // Running into a rock ends the dash.
        let stuck = pos.dist(before) < dash.speed / 5;
        self.heroes[i].dash = (dash.ticks > 0 && !stuck).then_some(dash);
    }

    /// Returns false when there is nothing to aim at, which keeps the ultimate for later.
    fn ultimate(&mut self, i: usize) -> bool {
        let h = &self.heroes[i];
        let (team, pos, me) = (h.team, h.pos, i as u8);
        match h.kind {
            Kind::Ember => {
                let Some(at) = self.nearest_enemy(team, pos, 9_500).and_then(|t| self.pos_of(t)) else {
                    return false;
                };
                self.zones.push(Zone { kind: ZoneKind::Meteor, owner: me, team, pos: at, radius: 3_000, ticks: 18 });
            }
            Kind::Cairn => {
                let (damage, shield) = (h.force(170), h.force(320));
                let radius = 4_200;
                self.events.push(Event::Boom { at: pos, radius, by: me });
                for t in self.enemies_within(team, pos, radius) {
                    self.stun(t, 26);
                    self.hurt(Some(me), t, damage);
                }
                let h = &mut self.heroes[i];
                h.shield = shield;
                h.shield_ticks = 100;
            }
            Kind::Fern => {
                self.zones.push(Zone { kind: ZoneKind::Bloom, owner: me, team, pos, radius: 4_200, ticks: 100 });
            }
            Kind::Gale => self.heroes[i].storm = 60,
        }
        true
    }

    // ---- everything else ----

    fn step_creeps(&mut self) {
        let clock = self.clock();
        if clock % WAVE_TICKS == 20 {
            for n in 0..3 {
                for team in 0..2u8 {
                    let id = self.next_id as u16;
                    self.next_id += 1;
                    let offset = v((n - 1) * 1_500, 2_300) * side(team);
                    self.creeps.push(Creep {
                        id,
                        team,
                        pos: core(team) + v((n - 1) * 1_100, -2_400) * side(team),
                        face: v(0, -1000 * side(team)),
                        hp: CREEP_HP + (clock / 60) as i32,
                        attack_cd: 0,
                        slow: 0,
                        stun: 0,
                        offset,
                    });
                }
            }
        }
        let beast = self.beast_pos();
        for n in 0..self.creeps.len() {
            // Creeps are only removed after the loop, so `n` stays right.
            let c = &self.creeps[n];
            let (team, pos, id) = (c.team, c.pos, c.id);
            if c.hp <= 0 {
                continue;
            }
            let target = self.nearest_enemy(team, pos, 3_600).and_then(|t| self.pos_of(t).map(|p| (t, p)));
            let goal = beast + c.offset;
            let mut others = V::ZERO;
            for o in &self.creeps {
                if o.id != id && o.pos.within(pos, 700) {
                    let away = pos - o.pos;
                    let away = if away == V::ZERO { v(if o.id > id { 1 } else { -1 }, 0) } else { away };
                    others += away.with_len(60);
                }
            }
            let c = &mut self.creeps[n];
            c.slow = c.slow.saturating_sub(1);
            c.attack_cd = (c.attack_cd - 1).max(0);
            if c.stun > 0 {
                c.stun -= 1;
                continue;
            }
            let speed = if c.slow > 0 { CREEP_SPEED * 60 / 100 } else { CREEP_SPEED };
            let mut step = V::ZERO;
            let mut hit = None;
            match target {
                Some((t, p)) => {
                    let away = p - pos;
                    if away != V::ZERO {
                        c.face = away.with_len(1000);
                    }
                    if away.len() > CREEP_RANGE {
                        step = away.with_len(speed);
                    } else if c.attack_cd == 0 {
                        c.attack_cd = 22;
                        hit = Some(t);
                    }
                }
                None => {
                    let away = goal - pos;
                    if away.len() > 300 {
                        step = away.with_len(speed);
                        c.face = away.with_len(1000);
                    }
                }
            }
            let p = map::push_out(pos + step + others.clamp_len(120), beast, BEAST_RADIUS + 300);
            c.pos = keep_on_ground(p, 300);
            if let Some(t) = hit {
                match t {
                    Ref::Hero(_) => self.hurt(None, t, 13),
                    Ref::Creep(id) => {
                        if let Some(c) = self.creeps.iter_mut().find(|c| c.id == id) {
                            c.hp -= 13;
                        }
                    }
                }
            }
        }
        for n in (0..self.creeps.len()).rev() {
            if self.creeps[n].hp <= 0 {
                let c = self.creeps.remove(n);
                self.events.push(Event::CreepDown { at: c.pos, team: c.team });
                self.share_xp(1 - c.team, c.pos, 8);
            }
        }
    }

    fn step_shots(&mut self) {
        let shots = std::mem::take(&mut self.shots);
        let mut keep = Vec::with_capacity(shots.len());
        for mut s in shots {
            s.life = s.life.saturating_sub(1);
            let mut done = s.life == 0;
            match s.shot {
                Shot::Bolt(t) => match self.pos_of(t) {
                    None => done = true,
                    Some(at) => {
                        let speed = s.vel.len().max(1);
                        s.vel = (at - s.pos).with_len(speed);
                        if s.pos.within(at, speed + 300) {
                            s.pos = at;
                            self.hit_with_attack(s.owner, t, s.damage);
                            done = true;
                        } else {
                            s.pos += s.vel;
                        }
                    }
                },
                Shot::Fireball => {
                    s.pos += s.vel;
                    let wall = keep_on_ground(s.pos, 0) != s.pos;
                    if done || wall || !self.enemies_within(s.team, s.pos, 850).is_empty() {
                        done = true;
                        let radius = 2_200;
                        self.events.push(Event::Boom { at: s.pos, radius, by: s.owner });
                        for t in self.enemies_within(s.team, s.pos, radius) {
                            self.hurt(Some(s.owner), t, s.damage);
                        }
                    }
                }
                Shot::Seed => {
                    s.pos += s.vel;
                    for t in self.enemies_within(s.team, s.pos, 1_000) {
                        if !s.hit.contains(&t) {
                            s.hit.push(t);
                            self.slow(t, 30);
                            self.hurt(Some(s.owner), t, s.damage);
                        }
                    }
                    for i in 0..4u8 {
                        let h = &self.heroes[i as usize];
                        let near = h.pos.within(s.pos, 1_100);
                        if h.team == s.team && i != s.owner && near && !s.hit.contains(&Ref::Hero(i)) {
                            s.hit.push(Ref::Hero(i));
                            self.heal(Some(s.owner), i as usize, s.damage * 13 / 10);
                            // The one who threw it gets some of it back.
                            self.heal(Some(s.owner), s.owner as usize, s.damage / 2);
                        }
                    }
                }
            }
            if !done {
                keep.push(s);
            }
        }
        // Whatever was fired meanwhile goes last.
        keep.append(&mut self.shots);
        self.shots = keep;
    }

    fn step_zones(&mut self) {
        let zones = std::mem::take(&mut self.zones);
        let mut keep = Vec::with_capacity(zones.len());
        for mut z in zones {
            z.ticks -= 1;
            let owner = &self.heroes[z.owner as usize];
            match z.kind {
                ZoneKind::Meteor if z.ticks == 0 => {
                    let damage = owner.force(270);
                    self.events.push(Event::Boom { at: z.pos, radius: z.radius, by: z.owner });
                    for t in self.enemies_within(z.team, z.pos, z.radius) {
                        self.hurt(Some(z.owner), t, damage);
                    }
                    z.kind = ZoneKind::Burn;
                    z.ticks = 60;
                }
                ZoneKind::Meteor => {}
                ZoneKind::Burn if z.ticks % 10 == 0 => {
                    let damage = owner.force(22);
                    for t in self.enemies_within(z.team, z.pos, z.radius) {
                        self.hurt(Some(z.owner), t, damage);
                    }
                }
                ZoneKind::Bloom if z.ticks % 10 == 0 => {
                    let amount = owner.force(40);
                    for i in 0..4 {
                        if self.heroes[i].team == z.team && self.heroes[i].pos.within(z.pos, z.radius) {
                            self.heal(Some(z.owner), i, amount);
                        }
                    }
                    for t in self.enemies_within(z.team, z.pos, z.radius) {
                        self.slow(t, 14);
                        self.hurt(Some(z.owner), t, amount / 2);
                    }
                }
                _ => {}
            }
            if z.ticks > 0 {
                keep.push(z);
            }
        }
        keep.append(&mut self.zones);
        self.zones = keep;
    }

    fn step_flowers(&mut self) {
        for (n, at) in FLOWERS.into_iter().enumerate() {
            if self.flowers[n] > 0 {
                self.flowers[n] -= 1;
                continue;
            }
            let taker = (0..4)
                .filter(|i| {
                    let h = &self.heroes[*i];
                    h.alive() && h.hp < h.max_hp() && h.pos.within(at, 1_000)
                })
                .min_by_key(|i| self.heroes[*i].pos.dist(at));
            if let Some(i) = taker {
                self.flowers[n] = FLOWER_TICKS;
                let amount = self.heroes[i].max_hp() * 35 / 100;
                self.heal(None, i, amount);
                self.events.push(Event::Flower { index: n as u8, hero: i as u8 });
            }
        }
    }

    fn step_beast(&mut self) {
        let at = self.beast_pos();
        self.push = [0; 2];
        for h in &self.heroes {
            if h.alive() && h.pos.within(at, PUSH_RADIUS) {
                self.push[h.team as usize] += h.push();
            }
        }
        for c in &self.creeps {
            if c.pos.within(at, PUSH_RADIUS) {
                self.push[c.team as usize] += 2;
            }
        }
        let clock = self.clock();
        // Team 0 pushes towards team 1's base, which is up.
        let lead = (self.push[0] - self.push[1]).clamp(-24, 24);
        let rush = if clock >= RUSH_TICKS { 3 } else { 2 };
        let want = lead * rush;
        self.beast_vel += (want - self.beast_vel).clamp(-3, 3);
        self.beast = (self.beast + self.beast_vel).clamp(-GOAL, GOAL);

        if clock == RUSH_TICKS {
            self.events.push(Event::Rush);
        }
        let ahead = if self.beast > 0 { 0 } else { 1 };
        let over = self.beast.abs() >= GOAL || (clock >= MATCH_TICKS && self.beast.abs() > 600);
        if over {
            self.winner = Some(ahead);
            self.events.push(Event::Over { winner: ahead });
        } else if clock >= MATCH_TICKS && !self.overtime {
            self.overtime = true;
            self.events.push(Event::Overtime);
        }
    }
}
