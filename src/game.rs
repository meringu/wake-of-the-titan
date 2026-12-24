//! Turns the state of a match into pictures, sounds and numbers for the page.

use crate::{creatures::*, shapes::*, sparks::*, world::place};
use bevy::{math::Affine3A, prelude::*};
use serde::{Deserialize, Serialize};
use sim::{map, math, net::Session, *};
use sim::{Event, Ref};
use std::collections::BTreeMap;

pub const OURS: Paint = rgb(0x4fd2ff);
pub const THEIRS: Paint = rgb(0xff6248);
const GOLD: Paint = rgb(0xffc060);

/// What the page asks for.
#[derive(Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Order {
    Menu { hero: Kind },
    /// Start a match, or with `back` come back to one after reloading the page.
    Play { seed: u64, picks: [Pick; 4], me: u8, people: [bool; 4], leader: u8, #[serde(default)] back: bool },
    /// `mx`, `my`, `ax` and `ay` are as seen on the screen: right and up, from -1 to 1.
    Input { mx: f32, my: f32, act: u8, ax: f32, ay: f32, pick: u8 },
    Hide,
    Show,
    Left { slot: u8 },
    Joined { slot: u8 },
    Look { quality: u8, ratio: f32 },
}

#[derive(Serialize, Default)]
pub struct HeroHud {
    kind: Option<Kind>,
    ours: bool,
    hp: f32,
    level: u8,
    respawn: u32,
    person: bool,
    kills: u16,
    deaths: u16,
    damage: i32,
    healing: i32,
}

#[derive(Serialize, Default)]
pub struct Hud {
    playing: bool,
    countdown: u32,
    /// Seconds left.
    left: u32,
    /// Where the beast is: -1 at our crystal, 1 at theirs.
    beast: f32,
    push: [i32; 2],
    rush: bool,
    overtime: bool,
    won: Option<bool>,
    waiting: bool,
    lost: bool,
    leader: bool,
    desyncs: u32,
    tick: u32,
    /// Where our hero stands, on the island's own axes.
    at: [i32; 2],
    me: usize,
    ult: f32,
    skill: f32,
    skill_seconds: f32,
    xp: f32,
    pending: u8,
    offer: [u8; 3],
    upgrades: [u8; 9],
    heroes: Vec<HeroHud>,
    sounds: Vec<(String, f32)>,
    /// Who went down, and by whom.
    downs: Vec<(u8, Option<u8>)>,
    upgraded: bool,
    ms: f32,
    quality: u8,
}

#[derive(Clone, Copy)]
struct Act {
    steps: f32,
    turn: f32,
    swing: f32,
    cast: f32,
    flash: f32,
    heal: f32,
    /// Health shown by the pale bar that follows the real one.
    trail: f32,
    speed: f32,
    grow: f32,
    at: Vec3,
}

impl Default for Act {
    fn default() -> Self {
        Act { steps: 0.0, turn: 0.0, swing: 0.0, cast: 0.0, flash: 0.0, heal: 0.0, trail: 1.0, speed: 0.0, grow: 1.0, at: Vec3::ZERO }
    }
}

struct Wave {
    at: Vec3,
    age: f32,
    life: f32,
    radius: f32,
    paint: Paint,
}

pub struct Game {
    pub session: Option<Session>,
    menu_hero: Kind,
    menu_turn: f32,
    menu_cast: f32,
    acts: [Act; 4],
    creeps: BTreeMap<u16, Act>,
    beast_steps: f32,
    beast_turn: f32,
    beast_speed: f32,
    aura: Paint,
    waves: Vec<Wave>,
    slashes: Vec<(usize, f32)>,
    sounds: Vec<(String, f32)>,
    downs: Vec<(u8, Option<u8>)>,
    upgraded: bool,
    time: f32,
    focus: Vec3,
    shake: f32,
    snap: bool,
    models: Models,
    pub stage: Stage,
    pub sparks: Sparks,
    dice: Dice,
    pub lamps: [(Vec3, f32, Paint); 12],
    pub quality: u8,
    pub ratio: f32,
    pub ms: f32,
    /// Camera position and what it looks at.
    pub eye: (Vec3, Vec3),
}

impl Default for Game {
    fn default() -> Self {
        Game {
            session: None,
            menu_hero: Kind::Ember,
            menu_turn: 0.0,
            menu_cast: 0.0,
            acts: [Act::default(); 4],
            creeps: BTreeMap::new(),
            beast_steps: 0.0,
            beast_turn: 0.0,
            beast_speed: 0.0,
            aura: [1.0, 0.7, 0.5, 0.0],
            waves: vec![],
            slashes: vec![],
            sounds: vec![],
            downs: vec![],
            upgraded: false,
            time: 0.0,
            focus: Vec3::ZERO,
            shake: 0.0,
            snap: true,
            models: Models::default(),
            stage: Stage::default(),
            sparks: Sparks::default(),
            dice: Dice(31337),
            lamps: [(Vec3::ZERO, 0.0, [0.0; 4]); 12],
            quality: 2,
            ratio: 1.0,
            ms: 0.0,
            eye: (vec3(0.0, 3.0, 24.0), Vec3::ZERO),
        }
    }
}

fn kind_glow(kind: Kind) -> Paint {
    match kind {
        Kind::Ember => rgb(0xff9440),
        Kind::Cairn => rgb(0x5ce6d8),
        Kind::Fern => rgb(0xa6f070),
        Kind::Gale => rgb(0x90dcff),
    }
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Ember => "ember",
        Kind::Cairn => "cairn",
        Kind::Fern => "fern",
        Kind::Gale => "gale",
    }
}

fn follow(now: f32, want: f32, rate: f32, dt: f32) -> f32 {
    now + (want - now) * (1.0 - (-rate * dt).exp())
}

fn follow_turn(now: f32, want: f32, rate: f32, dt: f32) -> f32 {
    let mut d = (want - now) % std::f32::consts::TAU;
    if d > std::f32::consts::PI {
        d -= std::f32::consts::TAU;
    }
    if d < -std::f32::consts::PI {
        d += std::f32::consts::TAU;
    }
    now + d * (1.0 - (-rate * dt).exp())
}

/// The turn that makes a model look along a direction of the island's axes.
fn turn_to(face: V) -> f32 {
    (face.x as f32).atan2(-face.y as f32)
}

fn stand(at: Vec3, turn: f32, size: f32) -> Affine3A {
    Affine3A::from_scale_rotation_translation(Vec3::splat(size), Quat::from_rotation_y(turn), at)
}

fn between(a: V, b: V, t: f32) -> Vec3 {
    let (a, b) = (place(a), place(b));
    // Someone who was just put somewhere else shouldn't fly there.
    if a.distance_squared(b) > 9.0 { b } else { a.lerp(b, t) }
}

impl Game {
    pub fn order(&mut self, order: Order, now: u64) {
        match order {
            Order::Menu { hero } => {
                if self.menu_hero != hero || self.session.is_some() {
                    self.menu_cast = 1.0;
                    self.menu_turn = 2.2;
                }
                self.menu_hero = hero;
                self.session = None;
                self.reset();
            }
            Order::Play { seed, picks, me, people, leader, back } => {
                self.reset();
                self.session = Some(if back {
                    Session::back(seed, picks, me, people, now)
                } else {
                    Session::new(seed, picks, me, people, leader, now)
                });
            }
            Order::Input { mx, my, act, ax, ay, pick } => {
                let Some(s) = &mut self.session else { return };
                // The other team sees the island turned around.
                let k = if s.me < 2 { 100.0 } else { -100.0 };
                let part = |v: f32| (v.clamp(-1.0, 1.0) * k).round() as i8;
                s.input(Input { mv: (part(mx), part(my)), act, aim: (part(ax), part(ay)), pick });
            }
            Order::Hide => {
                if let Some(s) = &mut self.session {
                    s.hide(now);
                }
            }
            Order::Show => {
                if let Some(s) = &mut self.session {
                    s.show(now);
                }
            }
            Order::Left { slot } => {
                if let Some(s) = &mut self.session {
                    s.peer_left(slot, now);
                }
            }
            Order::Joined { slot } => {
                if let Some(s) = &mut self.session {
                    s.peer_joined(slot, now);
                }
            }
            Order::Look { quality, ratio } => {
                self.quality = quality.min(2);
                self.ratio = ratio;
            }
        }
    }

    fn reset(&mut self) {
        self.acts = [Act::default(); 4];
        self.creeps.clear();
        self.waves.clear();
        self.slashes.clear();
        self.sounds.clear();
        self.downs.clear();
        self.snap = true;
        self.shake = 0.0;
    }

    pub fn hud(&mut self) -> Hud {
        let sounds = std::mem::take(&mut self.sounds);
        let downs = std::mem::take(&mut self.downs);
        let upgraded = std::mem::take(&mut self.upgraded);
        let base = Hud { sounds, downs, upgraded, ms: self.ms, quality: self.quality, ..Default::default() };
        let Some(session) = &self.session else { return base };
        let s = session.sim();
        let me = session.me as usize;
        let h = &s.heroes[me];
        let ours = if h.team == 0 { 1.0 } else { -1.0 };
        let clock = s.clock();
        Hud {
            playing: true,
            countdown: (COUNTDOWN.saturating_sub(s.tick)).div_ceil(TICKS_PER_SECOND),
            left: MATCH_TICKS.saturating_sub(clock).div_ceil(TICKS_PER_SECOND),
            beast: s.beast as f32 / map::GOAL as f32 * ours,
            push: [s.push[h.team as usize], s.push[1 - h.team as usize]],
            rush: clock >= RUSH_TICKS,
            overtime: s.overtime,
            won: s.winner.map(|w| w == h.team),
            waiting: session.waiting(),
            lost: session.lost(),
            leader: session.is_leader(),
            desyncs: session.desyncs,
            tick: s.tick,
            at: [h.pos.x, h.pos.y],
            me,
            ult: h.ult as f32 / ULT_FULL as f32,
            skill: 1.0 - h.skill_cd as f32 / h.skill_every() as f32,
            skill_seconds: h.skill_cd as f32 / TICKS_PER_SECOND as f32,
            xp: if h.level >= MAX_LEVEL { 1.0 } else { h.xp as f32 / h.xp_needed() as f32 },
            pending: h.pending,
            offer: h.offer,
            upgrades: h.upgrades,
            heroes: (0..4)
                .map(|i| {
                    let o = &s.heroes[i];
                    HeroHud {
                        kind: Some(o.kind),
                        ours: o.team == h.team,
                        hp: o.hp as f32 / o.max_hp() as f32,
                        level: o.level,
                        respawn: (o.respawn as u32).div_ceil(TICKS_PER_SECOND),
                        person: session.is_person(i as u8),
                        kills: o.kills,
                        deaths: o.deaths,
                        damage: o.damage_done,
                        healing: o.healing_done,
                    }
                })
                .collect(),
            ..base
        }
    }

    fn sound(&mut self, name: impl Into<String>, at: Vec3, volume: f32) {
        let far = ((self.focus.distance(at) - 6.0) / 14.0).clamp(0.0, 1.0);
        let v = volume * (1.0 - far);
        if v > 0.03 && self.sounds.len() < 40 {
            self.sounds.push((name.into(), v));
        }
    }

    fn wave(&mut self, at: Vec3, life: f32, radius: f32, paint: Paint) {
        self.waves.push(Wave { at: at + Vec3::Y * 0.12, age: 0.0, life, radius, paint });
    }

    /// `aspect` is width divided by height.
    pub fn frame(&mut self, now: u64, dt: f32, aspect: f32) {
        self.time += dt;
        self.stage.corners.clear();
        self.sparks.step(dt);
        self.shake = (self.shake - dt * 2.2).max(0.0);
        self.lamps = [(Vec3::ZERO, 0.0, [0.0; 4]); 12];
        for w in &mut self.waves {
            w.age += dt;
        }
        self.waves.retain(|w| w.age < w.life);
        let Some(mut session) = self.session.take() else {
            self.menu(dt, aspect);
            self.crystals(0, None);
            self.drift();
            self.sparks.draw_motes();
            return;
        };
        let jumps = session.jumps;
        session.update(now);
        self.snap |= session.jumps != jumps;
        let events = session.take_events();
        self.camera(&session, dt, aspect);
        for e in events {
            self.event(e, session.sim(), session.me);
        }
        self.scene(&session, dt);
        self.crystals(session.sim().heroes[session.me as usize].team, session.sim().winner);
        self.drift();
        self.sparks.draw_motes();
        self.session = Some(session);
        self.snap = false;
    }

    fn look(&mut self, eye: Vec3, at: Vec3) {
        self.eye = (eye, at);
        let ahead = (at - eye).normalize();
        self.sparks.eye = eye;
        self.sparks.right = ahead.cross(Vec3::Y).normalize();
        self.sparks.up = self.sparks.right.cross(ahead);
    }

    fn menu(&mut self, dt: f32, aspect: f32) {
        self.menu_turn = follow(self.menu_turn, 0.0, 3.0, dt);
        self.menu_cast = (self.menu_cast - dt * 1.1).max(0.0);
        let t = self.time;
        let hero_at = place(math::v(-1_300, -12_600));
        // Tall screens have the hero above the buttons, wide ones have it to the left.
        let tall = aspect < 1.0;
        let back = if tall { 8.6 } else { 6.6 };
        let drift = (t * 0.25).sin() * 0.35;
        let (dx, dy) = if tall { (0.0, -0.62) } else { (1.5, 0.35) };
        let eye = hero_at + vec3(dx + drift, 1.75, back);
        self.look(eye, hero_at + vec3(dx + drift * 0.3, dy + 0.75, 0.0));
        let pose = Pose { time: t, cast: ease(self.menu_cast), ..default() };
        let root = stand(hero_at, self.menu_turn + 0.18 + (t * 0.5).sin() * 0.08, 1.15);
        self.models.hero(&mut self.stage, self.menu_hero, root, pose, [0.0; 4]);
        let tint = kind_glow(self.menu_hero);
        self.sparks.lying(hero_at + Vec3::Y * 0.10, 1.15, Vec3::NEG_Z, Shape::Dashes(0.05), light(tint, 0.9));
        self.sparks.facing(hero_at + vec3(0.0, 1.0, -0.8), 2.0, Shape::Glow, light(tint, 0.16));
        self.lamps[2] = (hero_at + vec3(0.6, 1.3, 1.0), 4.0, light(tint, 1.0));
        // The beast waits behind.
        let at = place(math::v(if tall { 1_000 } else { -4_300 }, -3_600));
        self.draw_beast(at, 0.35, Pose { time: t, ..default() }, [0.0; 4]);
        self.focus = hero_at;
    }

    fn draw_beast(&mut self, at: Vec3, turn: f32, pose: Pose, aura: Paint) {
        self.models.beast(&mut self.stage, stand(at, turn, 1.0), pose, aura);
        for (x, y, z) in [(0.72, 2.8, 0.3), (-0.7, 2.8, 0.2), (0.15, 2.8, 0.72)] {
            let p = at + Quat::from_rotation_y(turn) * vec3(x, y, z);
            self.sparks.facing(p, 0.62, Shape::Glow, light(GOLD, 0.30));
        }
        self.lamps[3] = (at + Vec3::Y * 2.4, 6.5, light(GOLD, 1.0));
        if self.dice.unit() < 0.10 {
            let p = at + vec3(self.dice.range(-0.9, 0.9), 3.4, self.dice.range(-0.9, 0.9));
            let v = vec3(self.dice.range(-0.2, 0.6), -0.4, self.dice.range(-0.3, 0.3));
            self.sparks.mote(p, v, 3.4, 0.075, cover(rgb(0xffb8cc), 0.9), 0.35, Shape::Petal);
        }
    }

    fn camera(&mut self, session: &Session, dt: f32, aspect: f32) {
        let s = session.sim();
        let (before, t) = session.before();
        let me = session.me as usize;
        let h = &s.heroes[me];
        let ahead = if h.team == 0 { -1.0 } else { 1.0 };
        let beast = between(before.beast_pos(), s.beast_pos(), t);
        let mut want = if s.winner.is_some() || !h.alive() {
            beast
        } else {
            between(before.heroes[me].pos, h.pos, t)
        };
        want.y = 0.0;
        // Leaning towards the beast shows more of the fight.
        let lean = (beast - want).with_y(0.0).clamp_length_max(6.0) * 0.16;
        want += lean + vec3(0.0, 0.0, 1.3 * ahead);
        want.x *= 0.72;
        if self.snap {
            self.focus = want;
        }
        let k = 1.0 - (-7.0 * dt).exp();
        self.focus += (want - self.focus) * k;
        // 11.5 units across on a phone, and 15 units of height on a wide screen.
        let zoom = (11.5 / aspect).max(15.0) / (2.0 * (FOV / 2.0).tan());
        let pitch = 0.98f32;
        let mut eye = self.focus + vec3(0.0, pitch.sin(), -pitch.cos() * ahead) * zoom;
        if self.shake > 0.0 {
            let k = self.shake * self.shake * 0.45;
            eye += vec3((self.time * 61.0).sin(), (self.time * 53.0).cos(), 0.0) * k;
        }
        let to = self.focus;
        self.look(eye, to);
    }

    fn event(&mut self, e: Event, s: &Sim, me: u8) {
        let glow_of = |h: u8| kind_glow(s.heroes[h as usize].kind);
        let name_of = |h: u8| kind_name(s.heroes[h as usize].kind);
        match e {
            Event::Swing { hero } => {
                self.acts[hero as usize].swing = 0.001;
                if s.heroes[hero as usize].kind.stats().bolt_speed == 0 {
                    self.slashes.push((hero as usize, 0.0));
                    self.sound("swing", place(s.heroes[hero as usize].pos), 0.5);
                }
            }
            Event::Shoot { hero } => {
                let at = place(s.heroes[hero as usize].pos);
                self.sound(format!("shoot-{}", name_of(hero)), at, 0.45);
            }
            Event::Hit { at, target, amount, by } => {
                let p = place(at) + Vec3::Y * 0.8;
                let paint = by.map_or(rgb(0xffe0c0), glow_of);
                let n = if amount > 60 { 9 } else { 4 };
                self.sparks.burst(&mut self.dice, p, n, 3.2, 0.16, light(paint, 1.4));
                self.sparks.mote(p, Vec3::ZERO, 0.16, 0.75, light(paint, 0.9), 0.0, Shape::Glow);
                match target {
                    Ref::Hero(i) => {
                        self.acts[i as usize].flash = 1.0;
                        self.sound("hit", p, if amount > 60 { 0.8 } else { 0.45 });
                    }
                    Ref::Creep(id) => {
                        self.creeps.entry(id).or_default().flash = 1.0;
                        self.sound("tap", p, 0.3);
                    }
                }
            }
            Event::Heal { at, target, amount } => {
                self.acts[target as usize].heal = 1.0;
                if amount > 25 {
                    for _ in 0..6 {
                        let p = place(at) + self.dice.flat() * 0.6 + Vec3::Y * 0.3;
                        let v = Vec3::Y * self.dice.range(1.2, 2.6);
                        self.sparks.mote(p, v, 0.9, 0.12, light(rgb(0x9dff8a), 1.3), 0.0, Shape::Glow);
                    }
                    self.sound("heal", place(at), 0.4);
                }
            }
            Event::Cast { hero } => {
                self.acts[hero as usize].cast = 1.0;
                self.sound(format!("cast-{}", name_of(hero)), place(s.heroes[hero as usize].pos), 0.8);
            }
            Event::Ult { hero } => {
                let at = place(s.heroes[hero as usize].pos);
                self.acts[hero as usize].cast = 1.0;
                self.wave(at, 0.7, 5.0, light(glow_of(hero), 1.3));
                self.sparks.burst(&mut self.dice, at + Vec3::Y, 24, 6.0, 0.2, light(glow_of(hero), 1.6));
                self.sound(format!("ult-{}", name_of(hero)), at, 1.0);
            }
            Event::Boom { at, radius, by } => {
                let (p, r) = (place(at), radius as f32 / 1000.0);
                let paint = glow_of(by);
                self.wave(p, 0.45, r * 1.05, light(paint, 1.8));
                self.sparks.mote(p + Vec3::Y * 0.5, Vec3::ZERO, 0.3, r * 1.5, light(paint, 1.1), 0.0, Shape::Glow);
                self.sparks.burst(&mut self.dice, p + Vec3::Y * 0.3, 10 + (r * 7.0) as u32, 2.0 + r * 1.7, 0.2, light(paint, 1.6));
                if self.focus.distance(p) < 11.0 {
                    self.shake = self.shake.max((r / 4.0).min(0.9));
                }
                self.sound(if r > 2.5 { "boom" } else { "pop" }, p, 0.9);
            }
            Event::Stun { hero } => self.sound("stun", place(s.heroes[hero as usize].pos), 0.6),
            Event::HeroDown { hero, by, at } => {
                let p = place(at) + Vec3::Y * 0.7;
                self.sparks.burst(&mut self.dice, p, 34, 5.5, 0.24, light(glow_of(hero), 1.6));
                self.wave(p, 0.8, 3.0, light(rgb(0xffffff), 0.8));
                self.downs.push((hero, by));
                self.sound("down", p, 1.0);
            }
            Event::CreepDown { at, team } => {
                let p = place(at) + Vec3::Y * 0.4;
                let paint = if team == 0 { rgb(0xd8c8e8) } else { rgb(0xe8c8c0) };
                self.sparks.burst(&mut self.dice, p, 7, 2.4, 0.15, light(paint, 0.9));
                self.sound("puff", p, 0.35);
            }
            Event::Respawn { hero } => {
                let p = place(s.heroes[hero as usize].pos);
                self.acts[hero as usize].grow = 0.0;
                self.acts[hero as usize].trail = 1.0;
                self.wave(p, 0.7, 2.2, light(glow_of(hero), 1.2));
                self.sound("respawn", p, 0.5);
            }
            Event::LevelUp { hero } => {
                let p = place(s.heroes[hero as usize].pos);
                self.wave(p, 0.8, 1.8, light(GOLD, 1.4));
                for n in 0..12 {
                    let a = n as f32 / 12.0 * std::f32::consts::TAU;
                    let at = p + vec3(a.sin(), 0.2, a.cos()) * 0.8;
                    self.sparks.mote(at, Vec3::Y * 2.4, 0.9, 0.13, light(GOLD, 1.5), 0.0, Shape::Glow);
                }
                self.sound("level", p, 0.6);
            }
            Event::Upgraded { hero } => self.upgraded |= hero == me,
            Event::Flower { index, .. } => {
                let p = place(map::FLOWERS[index as usize]) + Vec3::Y * 0.4;
                for _ in 0..16 {
                    let v = self.dice.flat() * 1.8 + Vec3::Y * self.dice.range(1.0, 3.0);
                    self.sparks.mote(p, v, 1.3, 0.12, cover(rgb(0xff9fd0), 1.0), 3.0, Shape::Petal);
                }
                self.sound("flower", p, 0.8);
            }
            Event::Rush => self.sound("rush", self.focus, 1.0),
            Event::Overtime => self.sound("rush", self.focus, 1.0),
            Event::Over { winner } => {
                let p = place(map::core(1 - winner)) + Vec3::Y * 2.0;
                self.sparks.burst(&mut self.dice, p, 60, 9.0, 0.3, light(rgb(0xffffff), 1.3));
                self.shake = 0.8;
            }
        }
    }

    fn scene(&mut self, session: &Session, dt: f32) {
        let s = session.sim();
        let (before, t) = session.before();
        let my_team = s.heroes[session.me as usize].team;
        let color = |team: u8| if team == my_team { OURS } else { THEIRS };
        let time = self.time;

        // The beast and the ground it can be pushed from.
        let at = between(before.beast_pos(), s.beast_pos(), t);
        let vel = s.beast_vel as f32 * TICKS_PER_SECOND as f32 / 1000.0;
        self.beast_speed = follow(self.beast_speed, (vel.abs() * 1.6).min(1.0), 4.0, dt);
        self.beast_steps += vel.abs() * dt * 1.6;
        let ahead = map::path(s.beast + if s.beast_vel < 0 { -700 } else { 700 }) - s.beast_pos();
        if s.beast_vel.abs() > 4 {
            self.beast_turn = follow_turn(self.beast_turn, turn_to(ahead), 2.0, dt);
        }
        let lead = s.push[0] - s.push[1];
        let holder = if lead > 0 { Some(0) } else if lead < 0 { Some(1) } else { None };
        let want = holder.map_or(rgb(0xffe2c0), color);
        for i in 0..3 {
            self.aura[i] = follow(self.aura[i], want[i], 3.0, dt);
        }
        let aura = self.aura;
        let crown = [aura[0], aura[1], aura[2], if holder.is_some() { 0.45 } else { 0.0 }];
        let pose = Pose { time, steps: self.beast_steps, speed: self.beast_speed, ..default() };
        self.draw_beast(at, self.beast_turn, pose, crown);
        let ring = map_len(PUSH_RADIUS);
        self.sparks.lying(at.with_y(0.16), ring, Vec3::NEG_Z, Shape::Dashes(0.022), light(aura, 0.75));
        self.lamps[4] = (at + Vec3::Y * 0.8, ring * 0.9, light(aura, if holder.is_some() { 0.35 } else { 0.08 }));
        // Arrows on the ground show which way it is going.
        if s.beast_vel.abs() > 6 {
            let dir = (place(s.beast_pos() + ahead) - place(s.beast_pos())).with_y(0.0).normalize_or_zero();
            for n in 0..3 {
                let k = (time * 0.9 + n as f32 / 3.0).fract();
                let p = at + dir * (2.6 + k * 2.4);
                let fade = (k * std::f32::consts::PI).sin();
                self.sparks.lying(p.with_y(0.18), 0.42, dir, Shape::Arrow, light(aura, 1.1 * fade));
            }
        }

        // The healing flowers.
        for (n, f) in map::FLOWERS.into_iter().enumerate() {
            let p = place(f);
            let ready = s.flowers[n] == 0;
            let open = if ready { 1.0 } else { ease(1.0 - s.flowers[n] as f32 / 60.0) * 0.4 };
            let [petal, leaves, heart] = &self.models.bloom;
            self.stage.draw(leaves, stand(p, 0.3, 1.0), [0.0; 4]);
            for i in 0..7 {
                let a = i as f32 / 7.0 * std::f32::consts::TAU + time * 0.1;
                let lift = -1.45 + 0.85 * open + (time * 1.5).sin() * 0.05;
                let turn = Quat::from_rotation_y(a) * Quat::from_rotation_x(lift);
                let size = 0.55 + 0.55 * open;
                let tint = if ready { [0.0; 4] } else { [0.28, 0.42, 0.30, 0.8] };
                let root = Affine3A::from_scale_rotation_translation(Vec3::splat(size), turn, p + Vec3::Y * 0.14);
                self.stage.draw(petal, root, tint);
            }
            if ready {
                self.stage.draw(heart, stand(p, time, 1.0), [0.0; 4]);
                self.sparks.facing(p + Vec3::Y * 0.6, 1.1, Shape::Glow, light(rgb(0xff9fd0), 0.35));
                self.lamps[5 + n] = (p + Vec3::Y * 0.7, 3.0, light(rgb(0xff9fd0), 0.8));
            }
        }

        self.creep_scene(s, before, t, dt, &color);
        self.hero_scene(session, dt, &color);
        self.shot_scene(s, before, t, &color);

        for w in std::mem::take(&mut self.waves) {
            let k = w.age / w.life;
            let r = w.radius * (1.0 - (1.0 - k).powi(3));
            let fade = (1.0 - k) * (1.0 - k);
            self.sparks.lying(w.at, r, Vec3::NEG_Z, Shape::Ring(0.10 + 0.25 * (1.0 - k)), w.paint.map(|c| c * fade));
            self.waves.push(w);
        }

        // Point the way when the beast is out of sight.
        let me = &s.heroes[session.me as usize];
        let here = self.acts[session.me as usize].at;
        let away = (at - here).with_y(0.0);
        if me.alive() && away.length() > 10.0 && s.winner.is_none() {
            let d = away.normalize();
            let k = 0.7 + 0.3 * (time * 5.0).sin();
            self.sparks.lying(here.with_y(0.2) + d * 1.9, 0.42, d, Shape::Arrow, light(GOLD, k * 1.2));
        }
    }

    fn creep_scene(&mut self, s: &Sim, before: &Sim, t: f32, dt: f32, color: &dyn Fn(u8) -> Paint) {
        self.creeps.retain(|id, _| s.creeps.iter().any(|c| c.id == *id));
        for c in &s.creeps {
            let old = before.creeps.iter().find(|o| o.id == c.id).unwrap_or(c);
            let at = between(old.pos, c.pos, t);
            let a = self.creeps.entry(c.id).or_insert(Act { turn: turn_to(c.face), grow: 0.0, ..default() });
            let v = old.pos.dist(c.pos) as f32 / 1000.0 * TICKS_PER_SECOND as f32;
            a.speed = follow(a.speed, (v / 2.5).min(1.0), 8.0, dt);
            a.steps += v * dt;
            a.turn = follow_turn(a.turn, turn_to(c.face), 10.0, dt);
            a.flash = (a.flash - dt * 6.0).max(0.0);
            a.grow = (a.grow + dt * 3.0).min(1.0);
            let hitting = ((c.attack_cd - 14) as f32 / 8.0).clamp(0.0, 1.0);
            let pose = Pose { time: self.time + c.id as f32, steps: a.steps, speed: a.speed, swing: hitting, ..default() };
            let flash = [1.0, 0.95, 0.9, a.flash * 0.8];
            let paint = color(c.team);
            let root = stand(at, a.turn, 1.05 * ease(a.grow));
            self.models.creep(&mut self.stage, root, pose, [paint[0], paint[1], paint[2], 1.0], flash);
            let full = CREEP_HP.max(c.hp);
            if c.hp < full {
                let p = at + Vec3::Y * 1.15;
                self.sparks.bar(p, 0.74, 0.13, (0.0, 1.0), cover(rgb(0x1a1020), 0.7));
                self.sparks.bar(p, 0.70, 0.09, (0.0, c.hp as f32 / full as f32), cover(paint, 1.0));
            }
        }
    }

    fn hero_scene(&mut self, session: &Session, dt: f32, color: &dyn Fn(u8) -> Paint) {
        let s = session.sim();
        let (before, t) = session.before();
        let time = self.time;
        for i in 0..4 {
            let (h, old) = (&s.heroes[i], &before.heroes[i]);
            let a = &mut self.acts[i];
            if !h.alive() {
                a.trail = 0.0;
                continue;
            }
            let at = between(old.pos, h.pos, t);
            if self.snap {
                a.turn = turn_to(h.face);
                a.trail = h.hp as f32 / h.max_hp() as f32;
            }
            let v = old.pos.dist(h.pos).min(900) as f32 / 1000.0 * TICKS_PER_SECOND as f32;
            a.at = at;
            a.speed = follow(a.speed, (v / 3.6).min(1.0), 12.0, dt);
            a.steps += v * dt;
            a.turn = follow_turn(a.turn, turn_to(h.face), 16.0, dt);
            a.flash = (a.flash - dt * 6.0).max(0.0);
            a.heal = (a.heal - dt * 2.0).max(0.0);
            a.cast = (a.cast - dt * 2.6).max(0.0);
            a.grow = (a.grow + dt * 2.5).min(1.0);
            if a.swing > 0.0 {
                a.swing += dt * 2.8;
                if a.swing >= 1.0 {
                    a.swing = 0.0;
                }
            }
            let hp = h.hp as f32 / h.max_hp() as f32;
            a.trail = if a.trail < hp { hp } else { (a.trail - dt * 0.55).max(hp) };
            let a = *a;
            let pose = Pose {
                time: time + i as f32 * 1.7,
                steps: a.steps,
                speed: a.speed,
                swing: a.swing,
                cast: ease(a.cast),
                storm: (h.storm > 0) as u32 as f32,
                dash: h.dash.is_some(),
            };
            let flash = if a.flash > 0.0 {
                [1.0, 0.93, 0.88, a.flash * 0.75]
            } else {
                [0.6, 1.0, 0.5, a.heal * 0.25]
            };
            let wobble = if h.stun > 0 { (time * 22.0).sin() * 0.12 } else { 0.0 };
            let size = 1.28 * (0.3 + 0.7 * ease(a.grow));
            self.models.hero(&mut self.stage, h.kind, stand(at, a.turn + wobble, size), pose, flash);

            // Whose side they are on.
            let paint = color(h.team);
            let mine = i == session.me as usize;
            let foot = at + Vec3::Y * 0.11;
            self.sparks.lying(foot, 0.86, Vec3::NEG_Z, Shape::Ring(if mine { 0.17 } else { 0.12 }), cover(paint, if mine { 1.0 } else { 0.8 }));
            self.sparks.lying(foot, 0.95, Vec3::NEG_Z, Shape::Glow, light(paint, 0.35));
            if mine {
                let ahead = place(h.pos + h.face) - place(h.pos);
                let ahead = ahead.with_y(0.0).normalize_or(Vec3::NEG_Z);
                self.sparks.lying(foot + ahead * 1.12, 0.22, ahead, Shape::Arrow, cover(paint, 1.0));
            }
            let g = kind_glow(h.kind);
            self.lamps[7 + i] = (at + Vec3::Y * 1.0, 2.6 + a.cast * 2.0, light(g, 0.35 + a.cast * 1.2));

            if h.shield > 0 {
                let k = 0.5 + 0.2 * (time * 6.0).sin();
                self.sparks.facing(at + Vec3::Y * 0.95, 1.35, Shape::Disc, light(rgb(0x5ce6d8), k));
            }
            if h.storm > 0 {
                for n in 0..3 {
                    let turn = time * 15.0 + n as f32 * 2.1;
                    let d = vec3(turn.sin(), 0.0, turn.cos());
                    let p = at + Vec3::Y * (0.4 + 0.35 * n as f32);
                    self.sparks.lying(p, 2.7 - 0.3 * n as f32, d, Shape::Slash(0.15), light(rgb(0xa8ecff), 1.4));
                }
            }
            if h.dash.is_some() {
                self.sparks.mote(at + Vec3::Y * 0.7, Vec3::ZERO, 0.35, 0.9, light(g, 0.6), 0.0, Shape::Glow);
                if h.kind == Kind::Cairn {
                    let p = at + self.dice.flat() * 0.4 + Vec3::Y * 0.1;
                    self.sparks.mote(p, Vec3::Y * 2.0, 0.6, 0.3, cover(rgb(0xb89a88), 0.5), 4.0, Shape::Disc);
                }
            }
            if h.stun > 0 {
                for n in 0..3 {
                    let k = time * 5.0 + n as f32 * 2.09;
                    let p = at + vec3(k.sin() * 0.45, 2.05, k.cos() * 0.45);
                    self.sparks.facing(p, 0.17, Shape::Glow, light(rgb(0xffe27a), 2.2));
                }
            }
            if h.slow > 0 && self.dice.unit() < 0.3 {
                let p = at + self.dice.flat() * 0.6 + Vec3::Y * 0.2;
                self.sparks.mote(p, Vec3::Y * 0.6, 0.7, 0.10, light(rgb(0x9df07a), 0.9), 0.0, Shape::Petal);
            }

            // The health bar: a mark for every 200 health.
            let p = at + Vec3::Y * (if h.kind == Kind::Cairn { 2.55 } else { 2.35 });
            let (w, tall) = (1.7, 0.26);
            self.sparks.bar(p, w + 0.10, tall + 0.10, (0.0, 1.0), cover(rgb(0x160d1c), 0.82));
            self.sparks.bar(p, w, tall, (0.0, a.trail), cover(rgb(0xffe9d8), 0.9));
            let fill = if mine { rgb(0x6fe88a) } else { paint };
            self.sparks.bar(p, w, tall, (0.0, hp.max(0.03)), cover(fill, 1.0));
            if h.shield > 0 {
                let k = (h.shield as f32 / h.max_hp() as f32).min(1.0);
                self.sparks.bar(p + self.sparks.up * 0.09, w, 0.08, (0.0, k), cover(rgb(0xdffcff), 1.0));
            }
            let marks = h.max_hp() / 200;
            for m in 1..=marks {
                let k = (m * 200) as f32 / h.max_hp() as f32;
                if k < 0.98 {
                    self.sparks.bar(p, w, tall * 0.8, (k - 0.008, k + 0.008), cover(rgb(0x160d1c), 0.55));
                }
            }
        }
        for (hero, age) in &mut self.slashes {
            *age += dt * 3.6;
            let a = &self.acts[*hero];
            let d = vec3(a.turn.sin(), 0.0, a.turn.cos());
            let paint = kind_glow(s.heroes[*hero].kind);
            let reach = if s.heroes[*hero].kind == Kind::Cairn { 1.9 } else { 2.0 };
            if *age > 0.25 {
                self.sparks.lying(a.at + Vec3::Y * 0.75, reach, d, Shape::Slash((*age - 0.25) / 0.75), light(paint, 1.8));
            }
        }
        self.slashes.retain(|(h, age)| *age < 1.0 && s.heroes[*h].alive());
    }

    fn shot_scene(&mut self, s: &Sim, before: &Sim, t: f32, color: &dyn Fn(u8) -> Paint) {
        let time = self.time;
        for p in &s.shots {
            let old = before.shots.iter().find(|o| o.id == p.id).unwrap_or(p);
            let at = between(old.pos, p.pos, t) + Vec3::Y * 0.85;
            let kind = s.heroes[p.owner as usize].kind;
            let paint = kind_glow(kind);
            match p.shot {
                Shot::Bolt(_) => {
                    self.sparks.facing(at, 0.55, Shape::Glow, light(paint, 1.5));
                    self.sparks.facing(at, 0.20, Shape::Glow, light([1.0, 1.0, 0.9, 0.0], 3.0));
                    self.sparks.mote(at, Vec3::ZERO, 0.22, 0.28, light(paint, 0.7), 0.0, Shape::Glow);
                }
                Shot::Fireball => {
                    self.stage.draw(&self.models.meteor, stand(at, time * 9.0, 0.42), [1.0, 0.55, 0.15, 0.9]);
                    self.sparks.facing(at, 1.5, Shape::Glow, light(paint, 1.3));
                    let v = self.dice.flat() * 0.5 + Vec3::Y * 0.8;
                    self.sparks.mote(at, v, 0.45, 0.42, light(paint, 0.9), 0.0, Shape::Glow);
                    self.lamps[11] = (at, 4.5, light(paint, 2.0));
                    // A ring in the team's colour, to tell whose it is.
                    self.sparks.lying(at.with_y(0.14), 0.85, Vec3::NEG_Z, Shape::Ring(0.10), light(color(p.team), 1.0));
                }
                Shot::Seed => {
                    for n in 0..5 {
                        let a = time * 11.0 + n as f32 * 1.256;
                        let d = vec3(a.sin(), 0.0, a.cos());
                        self.stage.draw(&self.models.sprout, stand(at + d * 0.42, a, 0.9), [0.0; 4]);
                    }
                    self.sparks.facing(at, 1.1, Shape::Glow, light(paint, 0.9));
                    let v = self.dice.flat() + Vec3::Y;
                    self.sparks.mote(at, v, 0.6, 0.10, light(paint, 1.0), 1.0, Shape::Petal);
                    self.sparks.lying(at.with_y(0.14), 1.0, Vec3::NEG_Z, Shape::Ring(0.08), light(color(p.team), 1.0));
                }
            }
        }
        for z in &s.zones {
            let p = place(z.pos).with_y(0.15);
            let r = z.radius as f32 / 1000.0;
            let side = color(z.team);
            match z.kind {
                ZoneKind::Meteor => {
                    let k = 1.0 - (z.ticks as f32 - t) / 18.0;
                    self.sparks.lying(p, r, Vec3::NEG_Z, Shape::Ring(0.05), light(side, 1.6));
                    self.sparks.lying(p, r * k, Vec3::NEG_Z, Shape::Disc, light(rgb(0xff7a30), 0.6));
                    let at = p + vec3(-2.5, 11.0, -2.5) * (1.0 - k);
                    self.stage.draw(&self.models.meteor, stand(at, time * 6.0, 1.5), [0.0; 4]);
                    self.sparks.facing(at, 3.0, Shape::Glow, light(rgb(0xff8a3a), 1.2));
                    self.sparks.mote(at, Vec3::ZERO, 0.5, 1.0, light(rgb(0xff8a3a), 0.8), 0.0, Shape::Glow);
                    self.lamps[11] = (at.with_y(1.5), 6.0, light(rgb(0xff8a3a), 2.0 * k));
                }
                ZoneKind::Burn => {
                    let fade = (z.ticks as f32 / 15.0).min(1.0);
                    self.sparks.lying(p, r, Vec3::NEG_Z, Shape::Ring(0.04), light(side, 0.9 * fade));
                    self.sparks.lying(p, r * 1.1, Vec3::NEG_Z, Shape::Glow, light(rgb(0xff5a20), 1.0 * fade));
                    for _ in 0..2 {
                        let at = p + self.dice.flat() * r * self.dice.range(0.0, 0.95);
                        let v = Vec3::Y * self.dice.range(0.8, 2.2);
                        self.sparks.mote(at, v, 0.6, 0.30, light(rgb(0xff8a3a), 1.0 * fade), 0.0, Shape::Glow);
                    }
                    self.lamps[11] = (p + Vec3::Y, 5.0, light(rgb(0xff7a30), 1.5 * fade));
                }
                ZoneKind::Bloom => {
                    let k = ease((100.0 - z.ticks as f32 + t) / 8.0) * (z.ticks as f32 / 10.0).min(1.0);
                    self.sparks.lying(p, r * k, Vec3::NEG_Z, Shape::Ring(0.04), light(side, 1.4));
                    self.sparks.lying(p, r * k, Vec3::NEG_Z, Shape::Glow, light(rgb(0x8af06a), 0.55));
                    for n in 0..16 {
                        let a = n as f32 * 2.399;
                        let d = vec3(a.sin(), 0.0, a.cos()) * r * (n as f32 / 16.0).sqrt() * 0.94;
                        let size = k * (0.8 + 0.3 * (time * 3.0 + n as f32).sin());
                        self.stage.draw(&self.models.sprout, stand(p + d, a, size), [0.0; 4]);
                    }
                    if self.dice.unit() < 0.5 {
                        let at = p + self.dice.flat() * r * self.dice.unit();
                        self.sparks.mote(at, Vec3::Y * 1.6, 1.1, 0.12, light(rgb(0xb8ff8a), 1.2), 0.0, Shape::Glow);
                    }
                    self.lamps[11] = (p + Vec3::Y, r * 1.2, light(rgb(0x8af06a), 0.8 * k));
                }
            }
        }
    }

    fn crystals(&mut self, my_team: u8, winner: Option<u8>) {
        for team in 0..2u8 {
            let p = place(map::core(team));
            let paint = if team == my_team { OURS } else { THEIRS };
            let bob = (self.time * 1.2 + team as f32).sin() * 0.09;
            let broken = winner.is_some_and(|w| w != team);
            self.lamps[team as usize] = (p + Vec3::Y * 1.6, 6.5, light(paint, if broken { 0.15 } else { 1.0 }));
            if broken {
                for n in 0..9 {
                    let a = n as f32 * 0.7 + 0.3;
                    let d = vec3(a.sin(), 0.0, a.cos()) * (0.5 + 0.13 * n as f32);
                    let turn = Quat::from_euler(EulerRot::YXZ, a, 1.3, 0.4);
                    let root = Affine3A::from_scale_rotation_translation(Vec3::splat(1.6), turn, p + d + Vec3::Y * 0.55);
                    self.stage.draw(&self.models.shard, root, [paint[0] * 0.4, paint[1] * 0.4, paint[2] * 0.4, 0.5]);
                }
                continue;
            }
            let tint = [paint[0], paint[1], paint[2], 0.80];
            self.stage.draw(&self.models.crystal, stand(p + Vec3::Y * (1.75 + bob), self.time * 0.35, 1.0), tint);
            self.sparks.facing(p + Vec3::Y * 1.9, 2.4, Shape::Glow, light(paint, 0.40));
        }
    }

    /// Fireflies.
    fn drift(&mut self) {
        for n in 0..26 {
            let k = n as f32;
            let (sx, sz) = ((k * 12.9898).sin() * 43758.547 % 1.0, (k * 78.233).sin() * 12543.123 % 1.0);
            let wander = self.time * 0.25;
            let at = vec3(
                self.focus.x.clamp(-3.0, 3.0) + sx * 9.0 + (wander + k).sin() * 1.2,
                0.9 + 0.7 * (wander * 1.7 + k * 2.0).sin(),
                self.focus.z + sz * 13.0 + (wander * 0.8 + k * 1.3).cos() * 1.2,
            );
            let blink = (self.time * 1.4 + k * 2.7).sin().max(0.0);
            self.sparks.facing(at, 0.13, Shape::Glow, light(rgb(0xffe08a), 1.5 * blink));
        }
    }
}

fn map_len(v: i32) -> f32 {
    v as f32 / 1000.0
}

pub const FOV: f32 = 0.66;
