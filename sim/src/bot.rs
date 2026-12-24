//! Bots are part of the rules: every phone works out the same moves for them, so nothing about them is sent.

use crate::{
    heroes::*,
    map::*,
    math::*,
    sim::{Input, Ref, Sim, ULT_FULL, ZoneKind},
};

#[derive(Clone, Debug, Default, Hash)]
pub struct Memory {
    wait: u8,
    mv: (i8, i8),
    /// Which way it is circling.
    turn: i8,
    fleeing: bool,
    cast_wait: u8,
}

/// The bot's input for hero `i` this tick. It looks again every few ticks and keeps moving in between.
pub fn think(sim: &mut Sim, i: usize) -> Input {
    let skill = sim.heroes[i].skill.min(2);
    let mut input = Input::default();
    if sim.heroes[i].pending > 0 && sim.rng.below(30) == 0 {
        input.pick = pick_upgrade(sim, i);
    }
    if !sim.heroes[i].alive() {
        return input;
    }
    let mut mem = std::mem::take(&mut sim.heroes[i].bot);
    mem.cast_wait = mem.cast_wait.saturating_sub(1);
    if mem.wait > 0 {
        mem.wait -= 1;
    } else {
        mem.wait = [9, 5, 2][skill as usize] + sim.rng.below(3) as u8;
        if mem.turn == 0 || sim.rng.below(7) == 0 {
            mem.turn = if sim.rng.below(2) == 0 { 1 } else { -1 };
        }
        let step = decide(sim, i, &mut mem);
        let step = steer(sim.heroes[i].pos, step).with_len(100);
        mem.mv = (step.x as i8, step.y as i8);
        act(sim, i, &mut mem, &mut input);
    }
    input.mv = mem.mv;
    sim.heroes[i].bot = mem;
    input
}

/// The nearest living enemy hero.
fn rival(sim: &Sim, i: usize) -> Option<(usize, i32)> {
    let me = &sim.heroes[i];
    (0..4)
        .filter(|j| sim.heroes[*j].team != me.team && sim.heroes[*j].alive())
        .map(|j| (j, sim.heroes[j].pos.dist(me.pos)))
        .min_by_key(|(_, d)| *d)
}

/// The direction to walk in, or zero to stand and attack.
fn decide(sim: &mut Sim, i: usize, mem: &mut Memory) -> V {
    let me = &sim.heroes[i];
    let (pos, team, stats) = (me.pos, me.team, me.kind.stats());
    let health = me.hp * 100 / me.max_hp();
    let beast = sim.beast_pos();
    let home = core(team) + v(0, -2_600) * side(team);

    // Get out of anything on the ground that hurts.
    if let Some(z) = sim.zones.iter().find(|z| z.team != team && pos.within(z.pos, z.radius + 300)) {
        let sees_it = z.kind != ZoneKind::Meteor || me.skill > 0;
        if sees_it && (me.storm == 0) {
            return if pos == z.pos { v(1, 0) } else { pos - z.pos };
        }
    }

    // Go and heal when badly hurt, unless the match is about to be decided at the beast.
    let last_stand = sim.beast * -side(team) < -GOAL * 3 / 4;
    let limit = [18, 26, 32][me.skill.min(2) as usize];
    if health < limit && !last_stand {
        mem.fleeing = true;
    }
    if health > 80 || (last_stand && health > limit) {
        mem.fleeing = false;
    }
    if mem.fleeing {
        let flower = (0..2)
            .filter(|n| sim.flowers[*n] == 0)
            .map(|n| FLOWERS[n])
            .filter(|f| f.dist(pos) < home.dist(pos))
            .min_by_key(|f| f.dist(pos));
        let goal = flower.unwrap_or(home);
        return if goal.within(pos, 500) { V::ZERO } else { goal - pos };
    }

    let friends = (0..4).filter(|j| sim.heroes[*j].team == team && sim.heroes[*j].alive()).count();
    let foes = 4 - (0..4).filter(|j| sim.heroes[*j].team == team || !sim.heroes[*j].alive()).count();
    let foe = rival(sim, i);

    // Help itself to a flower on the way.
    if health < 65
        && let Some(f) = (0..2).filter(|n| sim.flowers[*n] == 0).map(|n| FLOWERS[n]).find(|f| f.within(pos, 5_500))
        && foe.is_none_or(|(_, d)| d > 3_500)
    {
        return f - pos;
    }

    let to_beast = beast - pos;
    if let Some((j, d)) = foe {
        let at = sim.heroes[j].pos;
        let melee = stats.bolt_speed == 0;
        let near_beast = at.within(beast, 8_500);
        if d < 9_000 && near_beast {
            // Alone against two: stay out of reach until help is back.
            if friends < foes && d < 6_500 && !last_stand && me.skill > 0 && health < 75 {
                return (pos - at).with_len(1000) + (home - pos).with_len(700);
            }
            if melee {
                return if d > 2_300 { at - pos } else { V::ZERO };
            }
            // Shoot from as far away as possible, and circle while the next shot isn't ready.
            if d > stats.range {
                return at - pos;
            }
            let danger = sim.heroes[j].kind.stats().bolt_speed == 0;
            if danger && d < 3_200 && me.attack_cd > 3 {
                return (pos - at).with_len(1000) + (pos - at).left().with_len(500) * mem.turn as i32;
            }
            if me.attack_cd > 5 && me.skill > 0 {
                let back = (stats.range - 900 - d) / 2;
                return (pos - at).left().with_len(1000) * mem.turn as i32 + (pos - at).with_len(1000).scale(back, 1000);
            }
            return V::ZERO;
        }
    }
    // Clear creeps that are in reach, close to the beast.
    if sim.nearest_enemy(team, pos, stats.range).is_some() && to_beast.len() < 5_000 {
        return V::ZERO;
    }
    let lane = if i.is_multiple_of(2) { -1 } else { 1 };
    let stand = beast + v(lane * 2_000, 2_300 * side(team));
    if stand.within(pos, 700) { V::ZERO } else { stand - pos }
}

/// Bends a direction around the rocks and the beast.
fn steer(pos: V, step: V) -> V {
    if step == V::ZERO {
        return step;
    }
    let dir = step.with_len(1000);
    for (centre, r) in ROCKS {
        let to = centre - pos;
        let d = to.len();
        if d < r + 1_700 && d <= step.len() + r && dir.dot(to) > 0 {
            let side = if dir.dot(to.left()) >= 0 { 1 } else { -1 };
            return to.left().with_len(1000) * side + dir.scale(1, 3);
        }
    }
    dir
}

fn act(sim: &mut Sim, i: usize, mem: &mut Memory, input: &mut Input) {
    let me = &sim.heroes[i];
    let (pos, team, skill, stats) = (me.pos, me.team, me.skill.min(2), me.kind.stats());
    if me.stun > 0 || me.dash.is_some() {
        return;
    }
    let foe = rival(sim, i);
    let health = me.hp * 100 / me.max_hp();

    if me.ult >= ULT_FULL {
        let use_it = match me.kind {
            Kind::Ember => foe.is_some_and(|(j, d)| d < 8_000 && sim.heroes[j].hp > 120),
            Kind::Cairn => foe.is_some_and(|(_, d)| d < 3_400),
            Kind::Gale => foe.is_some_and(|(_, d)| d < 2_400),
            Kind::Fern => {
                let hurt = sim.heroes.iter().any(|h| {
                    h.team == team && h.alive() && h.pos.within(pos, 3_600) && h.hp * 100 < h.max_hp() * 60
                });
                hurt && foe.is_some_and(|(_, d)| d < 9_000)
            }
        };
        if use_it && sim.rng.below([5, 2, 1][skill as usize]) == 0 {
            input.act |= Input::ULT;
        }
    }

    let me = &sim.heroes[i];
    if me.skill_cd > 0 || mem.cast_wait > 0 {
        return;
    }
    let dashes = stats.bolt_speed == 0;
    if dashes && mem.fleeing {
        // Dash home, not into the fight.
        if foe.is_some_and(|(_, d)| d < 4_000) {
            set_aim(input, core(team) - pos);
        }
        return;
    }
    let friend = (0..4)
        .filter(|j| *j != i && me.kind == Kind::Fern)
        .map(|j| &sim.heroes[j])
        .find(|h| h.team == team && h.alive() && h.pos.within(pos, 7_500) && h.hp * 100 < h.max_hp() * 70)
        .map(|h| h.pos);
    let mut aim = friend;
    if aim.is_none()
        && let Some((j, d)) = foe
        && d < stats.skill_range - 300
        && !(dashes && health < 35)
    {
        // Aim ahead of someone who is walking.
        let h = &sim.heroes[j];
        let mut at = h.pos;
        if h.moving && skill > 0 && !dashes {
            at += h.face.with_len(h.speed()).scale(d, 560);
        }
        aim = Some(at);
    }
    if aim.is_none() {
        // Worth it on a group of creeps too.
        let group = sim.enemies(team).into_iter().filter(|(r, p)| matches!(r, Ref::Creep(_)) && p.within(pos, 5_000));
        let group: Vec<V> = group.map(|(_, p)| p).collect();
        if group.len() >= 3 && !dashes {
            aim = Some(group[0]);
        }
    }
    if let Some(at) = aim {
        let miss = [2_200, 900, 250][skill as usize];
        let at = at + v(sim.rng.range(-miss, miss), sim.rng.range(-miss, miss));
        set_aim(input, at - pos);
        mem.cast_wait = [70, 25, 0][skill as usize];
    }
}

fn set_aim(input: &mut Input, dir: V) {
    let dir = dir.with_len(100);
    input.aim = (dir.x as i8, dir.y as i8);
    input.act |= Input::CAST;
}

fn pick_upgrade(sim: &mut Sim, i: usize) -> u8 {
    let h = &sim.heroes[i];
    let likes = |u: u8| match (UPGRADES[u as usize], h.kind) {
        (Upgrade::Force, Kind::Ember | Kind::Fern) | (Upgrade::Focus, Kind::Ember | Kind::Fern) => 4,
        (Upgrade::Health | Upgrade::Haul, Kind::Cairn) | (Upgrade::Drain | Upgrade::Power, Kind::Gale) => 4,
        (Upgrade::Haste, _) => 3,
        _ => 2,
    };
    let best = (0..3).max_by_key(|n| likes(h.offer[*n])).unwrap_or(0);
    if sim.rng.below(4) == 0 { sim.rng.below(3) as u8 + 1 } else { best as u8 + 1 }
}
