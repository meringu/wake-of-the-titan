use sim::{heroes::KINDS, math::Rng, net::Session, *};
use std::collections::VecDeque;

const SEED: u64 = 99;

fn picks() -> [Pick; 4] {
    [0, 1, 2, 3].map(|k| Pick { kind: KINDS[k], skill: 1 })
}

/// Phones on a pretend network: late, uneven, but in order between any two.
struct Table {
    now: u64,
    phones: Vec<Option<Session>>,
    asleep: Vec<bool>,
    wires: Vec<VecDeque<(u64, Vec<u8>)>>,
    rng: Rng,
    latency: (i32, i32),
}

impl Table {
    fn new(people: usize, latency: (i32, i32)) -> Self {
        let mut on = [false; 4];
        on[..people].fill(true);
        Table {
            now: 1_000,
            phones: (0..people).map(|i| Some(Session::new(SEED, picks(), i as u8, on, 0, 1_000))).collect(),
            asleep: vec![false; people],
            wires: vec![VecDeque::new(); 16],
            rng: Rng::new(5),
            latency,
        }
    }

    fn run(&mut self, ms: u64) {
        for _ in 0..ms / 16 {
            self.now += 16;
            for i in 0..self.phones.len() {
                if self.asleep[i] {
                    continue;
                }
                for from in 0..self.phones.len() {
                    while self.wires[from * 4 + i].front().is_some_and(|(at, _)| *at <= self.now) {
                        let (_, bytes) = self.wires[from * 4 + i].pop_front().unwrap();
                        if let Some(p) = &mut self.phones[i] {
                            p.receive(from as u8, &bytes, self.now);
                        }
                    }
                }
                let Some(p) = &mut self.phones[i] else { continue };
                if self.rng.below(12) == 0 {
                    let mv = (self.rng.range(-70, 70) as i8, self.rng.range(-70, 70) as i8);
                    let act = [0, 0, Input::AUTO, Input::ULT][self.rng.below(4) as usize];
                    p.input(Input { mv, act, aim: (0, 0), pick: self.rng.below(4) as u8 });
                }
                p.update(self.now);
                self.post(i);
            }
        }
    }

    fn post(&mut self, i: usize) {
        for (to, bytes) in self.phones[i].as_mut().unwrap().take_messages() {
            let wire = &mut self.wires[i * 4 + to as usize];
            let at = self.now + self.rng.range(self.latency.0, self.latency.1) as u64;
            let at = at.max(wire.back().map_or(0, |(t, _)| *t));
            wire.push_back((at, bytes));
        }
    }

    fn leave(&mut self, i: usize) {
        self.phones[i] = None;
        for j in 0..self.phones.len() {
            self.wires[i * 4 + j].clear();
            self.wires[j * 4 + i].clear();
            if let Some(p) = &mut self.phones[j] {
                p.peer_left(i as u8, self.now);
            }
        }
    }

    fn hide(&mut self, i: usize) {
        let now = self.now;
        self.phones[i].as_mut().unwrap().hide(now);
        self.post(i);
        self.asleep[i] = true;
    }

    fn show(&mut self, i: usize) {
        self.asleep[i] = false;
        let now = self.now;
        self.phones[i].as_mut().unwrap().show(now);
    }

    /// Everyone has played every tick the same way.
    fn check(&mut self, at_least: u32) {
        let all: Vec<&Session> = self.phones.iter().flatten().collect();
        let leaders = all.iter().filter(|p| p.is_leader()).count();
        assert_eq!(leaders, 1, "there must be one leader");
        let most = all.iter().map(|p| p.sim().tick).max().unwrap();
        assert!(most >= at_least, "stuck at tick {most}, expected {at_least}");
        for p in &all {
            assert!(!p.lost() && !p.waiting());
            assert_eq!(p.desyncs, 0);
            assert!(most - p.sim().tick < 12, "phone {} is {} ticks behind", p.me, most - p.sim().tick);
        }
        // Compare the states at the same tick.
        let mut hashes = std::collections::BTreeMap::new();
        for _ in 0..200 {
            for p in self.phones.iter().flatten() {
                let s = p.sim();
                assert_eq!(*hashes.entry(s.tick).or_insert(s.hash()), s.hash(), "different at tick {}", s.tick);
            }
            self.run(16);
        }
    }
}

#[test]
fn four_phones_stay_the_same() {
    let mut t = Table::new(4, (20, 140));
    t.run(60_000);
    t.check(1_150);
    assert!((0..4).all(|i| t.phones[1].as_ref().unwrap().is_person(i)));
}

#[test]
fn the_leader_leaves_and_then_the_next() {
    let mut t = Table::new(4, (20, 90));
    t.run(10_000);
    t.leave(0);
    t.run(10_000);
    t.check(370);
    assert!(!t.phones[1].as_ref().unwrap().is_person(0));
    t.leave(1);
    t.run(10_000);
    t.check(560);
    t.leave(3);
    t.run(10_000);
    t.check(750);
}

#[test]
fn the_leader_locks_the_phone_and_comes_back() {
    for away in [200, 3_000, 40_000] {
        let mut t = Table::new(3, (20, 90));
        t.run(10_000);
        t.hide(0);
        t.run(away);
        t.show(0);
        t.run(6_000);
        t.check(((16_000 + away) / 50 - 60) as u32);
        assert!(t.phones[1].as_ref().unwrap().is_person(0), "back after {away} ms");
    }
}

#[test]
fn a_follower_locks_the_phone_and_comes_back() {
    let mut t = Table::new(2, (20, 90));
    t.run(10_000);
    t.hide(1);
    t.run(20_000);
    assert!(!t.phones[0].as_ref().unwrap().is_person(1));
    t.show(1);
    t.run(4_000);
    t.check(600);
    assert!(t.phones[0].as_ref().unwrap().is_person(1));
}

#[test]
fn phones_freeze_without_warning() {
    for who in 0..3 {
        let mut t = Table::new(3, (20, 90));
        t.run(8_000);
        t.asleep[who] = true;
        t.run(12_000);
        t.asleep[who] = false;
        t.run(8_000);
        t.check(400);
    }
}

#[test]
fn a_reloaded_page_gets_the_match_back() {
    for who in 0..3 {
        let mut t = Table::new(3, (20, 90));
        t.run(30_000);
        t.leave(who);
        t.run(15_000);
        let mut linked = [true, true, true, false];
        linked[who] = true;
        t.phones[who] = Some(Session::back(SEED, picks(), who as u8, linked, t.now));
        for j in 0..3 {
            if j != who {
                t.phones[j].as_mut().unwrap().peer_joined(who as u8, t.now);
            }
        }
        t.run(4_000);
        t.check(850);
        assert!(t.phones[(who + 1) % 3].as_ref().unwrap().is_person(who as u8));
    }
}

#[test]
fn alone_a_pause_pauses_the_match() {
    let mut t = Table::new(1, (20, 90));
    t.run(5_000);
    t.hide(0);
    t.run(60_000);
    t.show(0);
    let tick = t.phones[0].as_ref().unwrap().sim().tick;
    t.run(1_000);
    let now = t.phones[0].as_ref().unwrap().sim().tick;
    assert!((15..=23).contains(&(now - tick)), "{tick} {now}");
}

#[test]
fn rubbish_from_the_network_is_ignored() {
    let mut t = Table::new(2, (20, 90));
    let mut rng = Rng::new(3);
    for _ in 0..2_000 {
        let bytes: Vec<u8> = (0..rng.below(40)).map(|_| rng.roll() as u8).collect();
        // The first byte is the kind of message. Leave out the ones that would really change the leader.
        if bytes.first().is_none_or(|b| [2, 6].contains(b)) {
            continue;
        }
        let now = t.now;
        t.phones[0].as_mut().unwrap().receive(1, &bytes, now);
    }
    t.run(5_000);
    t.check(50);
}

/// Two phones lose each other, both play on, and then find each other again.
#[test]
fn a_broken_connection_heals() {
    for people in [2, 3] {
        for gap in [500, 9_000] {
            let mut t = Table::new(people, (20, 90));
            t.run(10_000);
            for i in 0..people {
                for j in 0..people {
                    t.wires[i * 4 + j].clear();
                    if i != j {
                        let now = t.now;
                        t.phones[i].as_mut().unwrap().peer_left(j as u8, now);
                    }
                }
            }
            for _ in 0..gap / 16 {
                t.run(16);
            }
            for i in 0..people {
                for j in 0..people {
                    if i != j {
                        let now = t.now;
                        t.phones[i].as_mut().unwrap().peer_joined(j as u8, now);
                    }
                }
            }
            t.run(12_000);
            t.check(250);
            for i in 0..people {
                assert!(t.phones[0].as_ref().unwrap().is_person(i as u8), "{people} phones, {gap} ms: {i} is a bot");
            }
        }
    }
}
