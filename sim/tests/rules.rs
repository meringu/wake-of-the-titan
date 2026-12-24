use sim::{heroes::KINDS, map::*, math::v, *};

pub fn picks(k: [usize; 4], skill: u8) -> [Pick; 4] {
    k.map(|k| Pick { kind: KINDS[k], skill })
}

fn play(seed: u64, k: [usize; 4], skill: u8) -> Sim {
    let mut s = Sim::new(seed, picks(k, skill));
    let f = Frame { bots: 15, ..Default::default() };
    while s.winner.is_none() {
        s.step(&f);
        for h in &s.heroes {
            assert_eq!(keep_on_ground(h.pos, HERO_RADIUS / 2), h.pos, "a hero is inside a rock or off the island");
            assert!(h.hp <= h.max_hp() && h.hp >= 0);
        }
        assert!(s.tick < 12_000, "seed {seed} {k:?} never ends");
    }
    s
}

/// All 36 pairs of teams, several times: matches end, and no hero or side wins far too often.
#[test]
fn bots_play_balanced_matches() {
    let teams = [[0, 1], [0, 2], [0, 3], [1, 2], [1, 3], [2, 3]];
    let (mut wins, mut games) = ([0; 4], [0; 4]);
    let (mut side0, mut total, mut ticks, mut kills, mut goals, mut levels) = (0, 0, 0u64, 0u32, 0, 0u32);
    for seed in 0..12 {
        for a in teams {
            for b in teams {
                let s = play(seed * 100 + (a[0] * 7 + a[1] * 5 + b[0] * 3 + b[1]) as u64, [a[0], a[1], b[0], b[1]], 1);
                let w = s.winner.unwrap() as usize;
                total += 1;
                side0 += (w == 0) as u32;
                ticks += s.clock() as u64;
                kills += s.heroes.iter().map(|h| h.kills as u32).sum::<u32>();
                levels += s.heroes.iter().map(|h| h.level as u32).sum::<u32>();
                goals += (s.beast.abs() >= GOAL) as u32;
                if a != b {
                    for (t, team) in [a, b].into_iter().enumerate() {
                        for k in team {
                            games[k] += 1;
                            wins[k] += (t == w) as u32;
                        }
                    }
                }
            }
        }
    }
    let rate = |w: u32, g: u32| w * 100 / g;
    println!(
        "{total} games, side 0 wins {}%, {}s, {} kills, level {}, {}% reach the goal",
        rate(side0, total), ticks / total as u64 / 20, kills / total, levels / total / 4, rate(goals, total)
    );
    for k in 0..4 {
        println!("{:?} {}%", KINDS[k], rate(wins[k], games[k]));
    }
    assert!((44..=56).contains(&rate(side0, total)));
    for k in 0..4 {
        assert!((40..=60).contains(&rate(wins[k], games[k])), "{:?}", KINDS[k]);
    }
}

#[test]
fn better_bots_win() {
    let mut won = 0;
    for seed in 0..60 {
        let mut p = picks([0, 1, 0, 1], 0);
        p[2].skill = 2;
        p[3].skill = 2;
        let mut s = Sim::new(seed, p);
        while s.winner.is_none() {
            s.step(&Frame { bots: 15, ..Default::default() });
        }
        won += s.winner.unwrap() as u32;
    }
    println!("hard beats easy {won} of 60");
    assert!(won >= 45);
}

#[test]
fn same_inputs_same_match() {
    let (a, b) = (play(7, [0, 1, 2, 3], 2), play(7, [0, 1, 2, 3], 2));
    assert_eq!(a.hash(), b.hash());
    assert_ne!(a.hash(), play(8, [0, 1, 2, 3], 2).hash());
}

#[test]
fn the_map_is_fair() {
    for (c, r) in ROCKS {
        assert!(ROCKS.contains(&(-c, r)));
    }
    assert_eq!(FLOWERS[0], -FLOWERS[1]);
    for y in (-GOAL..=GOAL).step_by(100) {
        assert_eq!(path_x(y), -path_x(-y));
        for (c, r) in ROCKS {
            let gap = path(y).dist(c) - r - BEAST_RADIUS;
            assert!(gap > 2 * HERO_RADIUS, "no room between the beast at {y} and the rock at {c:?}: {gap}");
        }
    }
    for f in FLOWERS {
        assert_eq!(keep_on_ground(f, HERO_RADIUS), f);
    }
}

#[test]
fn a_person_can_move_cast_and_choose() {
    let mut s = Sim::new(1, picks([0, 1, 2, 3], 1));
    let mut f = Frame { bots: 0b1110, ..Default::default() };
    for _ in 0..=COUNTDOWN {
        s.step(&f);
    }
    let from = s.heroes[0].pos;
    f.inputs[0].mv = (0, 100);
    for _ in 0..20 {
        s.step(&f);
    }
    let moved = s.heroes[0].pos - from;
    assert!((3_900..=4_300).contains(&moved.y), "{moved:?}");
    f.inputs[0] = Input { act: Input::CAST, aim: (100, 0), ..Default::default() };
    s.step(&f);
    assert!(s.events.contains(&Event::Cast { hero: 0 }));
    assert!(s.shots.iter().any(|p| p.shot == Shot::Fireball && p.vel.x > 500));
    f.inputs[0] = Input::default();
    while s.heroes[0].pending == 0 {
        s.step(&f);
    }
    let offer = s.heroes[0].offer;
    assert!(offer[0] != offer[1] && offer[1] != offer[2] && offer[0] != offer[2]);
    let had = s.heroes[0].upgrades[offer[1] as usize];
    f.inputs[0].pick = 2;
    s.step(&f);
    assert_eq!(s.heroes[0].upgrades[offer[1] as usize], had + 1);
    let _ = v(0, 0);
}
