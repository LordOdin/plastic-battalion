//! One shared army defends a single HQ. Only the simulation advances the wave clock.
use super::*;

const MILESTONE: u32 = 10;

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Difficulty {
    #[default]
    Easy,
    Medium,
    Hard,
    Impossible,
}

impl Difficulty {
    pub const ALL: [Self; 4] = [Self::Easy, Self::Medium, Self::Hard, Self::Impossible];

    pub fn multiplier(self) -> usize { 1 << self as usize }
}

// A boss beetle can roll 540 HP x 5, before level scaling.
const MAX_LEVEL: u8 = 19;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Bug {
    pub species: u8,
    pub hp: i32,
    pub speed: i32,
    pub bite: i32,
    pub siege: i32,
    pub cost: u32,
    pub lane: i32,
    pub dash_phase: u8,
    probe: [i32; 2],
    pub squeeze: u8,
}

impl Bug {
    pub fn dashing(self, tick: u64) -> bool {
        self.species == 1 && (tick + self.dash_phase as u64) % 100 < 8
    }

    pub fn check_progress(&mut self, tick: u64, at: [i32; 2], moving: bool) {
        // A few large bugs can form a rigid triangle around a tree. Briefly
        // compress personal space when a walker stops making progress.
        self.squeeze = self.squeeze.saturating_sub(1);
        if tick.is_multiple_of(40) {
            let [x, z] = self.probe;
            if moving && (x-at[0]).abs().max((z-at[1]).abs()) < 3*ONE {
                self.squeeze = 28;
            }
            self.probe = at;
        }
    }

    pub fn tally(self, add: &mut impl FnMut(i32)) {
        for n in [self.species as i32, self.hp, self.speed, self.bite, self.siege, self.cost as i32, self.lane, self.dash_phase as i32, self.probe[0], self.probe[1], self.squeeze as i32] { add(n); }
    }
}
const SQUAD: usize = 12;

#[derive(Default, Clone, Copy)]
pub struct Arena {
    pub pads: [[i32; 2]; 4],
    pub nests: [[i32; 2]; 8],
}

#[derive(Clone, Copy, Default)]
struct Account {
    plastic: i32,
    builder: Option<u16>,
    project: Option<u16>,
    replacement: i32,
    rally: Option<[i32; 2]>,
}

#[derive(Clone)]
pub struct Swarm {
    pub player: u8,
    pub units: Vec<Rank>,
    reserves: [Account; 4],
    pub players: u8,
    pub difficulty: Difficulty,
    pub wave: u32,
    pub size: usize,
    pub wait: u32,
    pub arena: Arena,
}

impl Swarm {
    fn wave_size(&self) -> usize {
        // Round the original Easy wave first. Halving a scaled odd wave
        // directly would permanently lose part of the multiplier.
        let factor = self.difficulty.multiplier();
        let previous = self.size / factor;
        let growth = self.players as usize + 1;
        let nests = self.arena.nests.len();
        let easy = if self.wave < MILESTONE {
            (self.wave as usize * growth).div_ceil(2) * nests
        } else if self.wave.is_multiple_of(MILESTONE) {
            previous.div_ceil(2)
        } else {
            previous + growth * nests / 2
        };
        easy * factor
    }

    pub fn squad(&self, slot: u8) -> std::ops::Range<u16> {
        let first = self.players as u16 + slot as u16 * SQUAD as u16;
        first..first + SQUAD as u16
    }
}

impl Board {
    // The economy fields for team zero present the active player's private
    // account. Combat, pathfinding and the shared HQ stay on the allied team.
    pub fn focus_player(&mut self, player: u8) {
        let Some(s) = &mut self.swarm else { return };
        if s.player == player { return; }
        assert!(player < s.players);
        s.reserves[s.player as usize] = Account {
            plastic: self.plastic[0], builder: self.builder[0], project: self.project[0], replacement: self.replacement[0],
            rally: self.sites[0].rally,
        };
        let a = std::mem::take(&mut s.reserves[player as usize]);
        self.plastic[0] = a.plastic;
        self.builder[0] = a.builder;
        self.project[0] = a.project;
        self.replacement[0] = a.replacement;
        self.sites[0].rally = a.rally;
        s.player = player;
    }

    pub fn player(&self) -> u8 { self.swarm.as_ref().map_or(0, |s| s.player) }

    pub fn controls(&self, i: usize) -> bool {
        self.swarm.as_ref().is_none_or(|s| s.units.get(i).is_some_and(|u| u.owner == s.player))
    }

    pub fn controls_site(&self, n: usize) -> bool {
        n == 0 || self.swarm.as_ref().is_none_or(|s| self.sites.get(n).is_some_and(|site| site.owner == s.player))
    }

    pub(super) fn credit(&mut self, player: u8, amount: i32) {
        if let Some(s) = &mut self.swarm && s.player != player {
            s.reserves[player as usize].plastic += amount;
        } else {
            self.plastic[0] += amount;
        }
    }
}

impl Swarm {
    pub(super) fn tally(&self, add: &mut impl FnMut(i32)) {
        add(self.difficulty as i32);
        for a in self.reserves {
            add(a.plastic);
            add(a.builder.unwrap_or(ALONE) as i32);
            add(a.project.unwrap_or(ALONE) as i32);
            add(a.replacement);
            if let Some([x,z]) = a.rally { add(x); add(z); }
        }
        for rank in &self.units {
            add(rank.owner as i32);
            add(rank.level as i32);
            add(rank.xp as i32);
            add(rank.boss as i32);
            add(rank.ranged as i32);
            for &value in &rank.perks { add(value as i32); }
        }
    }
}

impl World {
    pub fn survival(obstacles: &[Obstacle], piles: &[[i32; 2]], arena: Arena, players: u8, seed: u64, size: MapSize, difficulty: Difficulty) -> World {
        assert!((1..=4).contains(&players));
        let mut w = World::new_sized(0, obstacles, seed, Rules { roam: [false; 2], fight: true }, size);
        w.based = true;
        w.base.fixed = obstacles.to_vec();
        let board = &mut w.base.board;
        board.swarm = Some(Swarm { player: 0, units: vec![], reserves: [Account::default(); 4], players, difficulty, wave: 0, size: 0, wait: 30 * TICKS_PER_SECOND, arena });
        for slot in 0..players { board.credit(slot, 1000); }
        board.piles.extend(piles.iter().map(|&at| Pile { at, amount: HEAP, full: HEAP, scrap: false, mix: [0; 2] }));
        let make = Make::Quarters;
        board.sites.push(Site {
            owner: 0, buyers: [0; QUEUE], make, army: 0, at: [0; 2], health: make.plan().health, built: make.plan().ticks,
            queue: 0, orders: [Kind::Soldier; QUEUE], progress: 0,
            rally: None, weapon: None, upgrade: None, upgrade_left: 0, rank: Rank::default(), reload: 0, sent: 0,
        });
        w.rebuild();
        for slot in 0..players {
            w.base.board.focus_player(slot);
            w.spawn(0, Kind::Dozer, [[19,6],[-19,-6],[-6,19],[6,-19]][slot as usize].map(|v| v * ONE));
        }
        for (slot, [x, z]) in arena.pads.into_iter().take(players as usize).enumerate() {
            w.base.board.focus_player(slot as u8);
            for j in 0..SQUAD as i32 {
                w.spawn(0, Kind::Soldier, [x + (j % 4 * 2 - 3) * ONE, z + (j / 4 * 2 - 2) * ONE]);
            }
        }
        w.base.board.focus_player(0);
        w
    }

    pub(super) fn advance_swarm(&mut self) {
        let board = &mut self.base.board;
        if !board.sites[0].alive() {
            board.over = Some(1);
            return;
        }
        if board.count[1] != 0 { return; }
        let swarm = board.swarm.as_mut().unwrap();
        if swarm.wait == 0 {
            swarm.wait = 20 * TICKS_PER_SECOND;
            let bonus = 100 * swarm.wave as i32;
            for slot in 0..swarm.players { board.credit(slot, bonus); }
            return;
        }
        swarm.wait -= 1;
        if swarm.wait != 0 { return; }
        swarm.wave += 1;
        let wave = swarm.wave;
        let nests = swarm.arena.nests;
        let previous = swarm.size;
        let next = swarm.wave_size();
        let levels = self.next_brood(previous, next);
        let mut cursor = 0;
        for (index, nest) in nests.into_iter().enumerate() {
            // Rotate the remainder between nests instead of rounding the entire wave up.
            let extra = (index + wave as usize) % nests.len() < next % nests.len();
            let group = (next / nests.len() + extra as usize) as i32;
            let aim = self.base.board.sites[0].edge(nest, 0);
            let route = self.chart(self.base.board.sites[0].edge(nest, 4 * ONE));
            let facing = unit(-nest[0] as i64, -nest[1] as i64);
            let width = (group as u32 - 1).isqrt() as i32 + 1;
            for j in 0..group {
                // Keep big hordes at the nest instead of spawning on adjacent trails.
                let offset = |n: i32| (2 * n + 1 - width) * (2 * ONE).min(14 * ONE / (width - 1).max(1));
                let mut jitter = || self.chance(ONE as u64 * 2 + 1) as i32 - ONE;
                let at = [nest[0] + offset(j % width) + jitter(), nest[1] + offset(j / width) + jitter()];
                if let Some(i) = self.spawn_ant(cursor, at, facing, levels[cursor]) {
                    self.dispatch(i, route, aim, facing, true);
                    cursor += 1;
                }
            }
        }
        self.base.board.swarm.as_mut().unwrap().size = cursor;
        self.assign_ranged(cursor);
    }

    fn assign_ranged(&mut self, count: usize) {
        // Draw a count first, then sample without replacement from actual
        // spawns so the wave never exceeds 10%, even at the unit limit.
        let mut left = self.chance((count / 10 + 1) as u64);
        for slot in 0..count {
            if left == 0 { break; }
            if self.chance((count - slot) as u64) < left {
                let i = self.base.ant_slots[slot];
                self.base.board.swarm.as_mut().unwrap().units[i].ranged = true;
                left -= 1;
            }
        }
    }

    fn shuffle_brood(&mut self, levels: &mut [u8]) {
        for end in (1..levels.len()).rev() {
            levels.swap(end, self.chance(end as u64 + 1));
        }
    }

    fn next_brood(&mut self, previous: usize, next: usize) -> Vec<u8> {
        let mut levels: Vec<_> = self.base.ant_slots[..previous].iter()
            .map(|&i| self.base.ant_levels[i]).collect();
        // Retain a random half on reset waves. Reinforcements start fresh so
        // cloning veterans never adds promotions outside the 10% draw.
        if next < previous { self.shuffle_brood(&mut levels); }
        levels.resize(next, 0);
        self.shuffle_brood(&mut levels);
        for level in &mut levels[..(next + 5) / 10] {
            *level = (*level + 1).min(MAX_LEVEL);
        }
        self.shuffle_brood(&mut levels);
        levels
    }

    fn roll_bug(&mut self, slot: usize) -> Bug {
        // Roll once per spawn. Fixed-point stats keep all peers in lockstep.
        let (species, hp, speed, bite, siege, cost) = match self.chance(10) {
            0..=1 => (1, 64, 605, 15, 85, 15),    // cricket
            2..=3 => (2, 500, 410, 23, 155, 65),  // armored beetle
            _ => (0, HEALTH, 500, 18, 120, Kind::Soldier.cost() as u32),
        };
        let mut vary = |base| (base * (92 + self.chance(17) as i32) + 50) / 100;
        Bug {
            species, hp: vary(hp), speed: vary(speed), bite: vary(bite), siege: vary(siege), cost,
            // Distribute adjacent spawns across the full width of the trail.
            lane: (slot as i32 * 73 % 181) - 90 + self.chance(19) as i32 - 9,
            dash_phase: if species == 1 { self.chance(100) as u8 } else { 0 },
            ..Default::default()
        }
    }

    fn roll_traits(&mut self, bug: &mut Bug, level: u8) -> Rank {
        let mut rank = Rank { owner: u8::MAX, level, boss: self.chance(100) == 0, ..Default::default() };
        if rank.boss {
            bug.hp *= 5;
            bug.bite *= 2;
            bug.siege *= 2;
            bug.cost *= 5;
        }
        if bug.species == 0 {
            self.roll_perks(&mut rank, 5, &[Perk::Speed, Perk::Regen, Perk::Tank, Perk::RapidFire]);
        }
        rank
    }

    fn spawn_ant(&mut self, slot: usize, at: [i32; 2], facing: [i32; 2], level: u8) -> Option<usize> {
        // A new wave only starts after all ants have died and the rest timer
        // has expired. Keep player ids stable and bound storage by the peak wave.
        let i = if let Some(&i) = self.base.ant_slots.get(slot) {
            debug_assert!(!self.alive[i]);
            self.position[i] = self.open_spot(at, 0);
            self.previous[i] = self.position[i];
            self.velocity[i] = [0; 2];
            self.gait[i] = [0; 2];
            self.stride[i] = [(i as i32 * 397) % 2048; 2];
            self.rest[i] = true;
            self.rest_next[i] = true;
            self.kick[i] = 0;
            self.motion[i] = Default::default();
            self.glued[i] = 0;
            self.reload[i] = (i * 13 % 30) as u8;
            self.target[i] = ALONE;
            self.alive[i] = true;
            self.route[i] = 0;
            self.users[0] += 1;
            self.base.board.count[1] += 1;
            i
        } else {
            let i = self.spawn(1, Kind::Soldier, at)?;
            self.base.ant_slots.push(i);
            self.base.ant_levels.resize(i + 1, 0);
            i
        };
        self.facing[i] = facing;
        self.facing_before[i] = facing;
        self.base.ant_levels[i] = level;
        let mut bug = self.roll_bug(slot);
        bug.probe = self.position[i];
        let rank = self.roll_traits(&mut bug, level);
        self.base.board.swarm.as_mut().unwrap().units[i] = rank;
        self.base.bugs[i] = bug;
        self.health[i] = self.max_hp(i);
        Some(i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arena(seed: u64) -> World {
        let layout = Arena {
            pads: [[0, 30 * ONE]; 4],
            nests: [[-100,-60], [-100,0], [-100,60], [0,70], [100,60], [100,0], [100,-60], [0,-70]]
                .map(|p| p.map(|v| v * ONE)),
        };
        World::survival(&[], &[], layout, 1, seed, MapSize::Standard, Difficulty::Easy)
    }

    #[test]
    fn difficulty_multiplies_easy_after_every_reset_for_all_party_sizes() {
        let mut w = arena(130);
        let s = w.base.board.swarm.as_mut().unwrap();
        for players in 1..=4 {
            s.players = players;
            let mut easy = 0usize;
            for wave in 1..=100 {
                s.wave = wave;
                let previous = easy;
                easy = if wave < 10 {
                    (wave as usize * (players as usize + 1)).div_ceil(2) * 8
                } else if wave % 10 == 0 {
                    previous.div_ceil(2)
                } else {
                    previous + (players as usize + 1) * 4
                };
                for (difficulty, factor) in Difficulty::ALL.into_iter().zip([1,2,4,8]) {
                    s.difficulty = difficulty;
                    s.size = previous * factor;
                    assert_eq!(s.wave_size(), easy * factor, "{players} players, wave {wave}, {difficulty:?}");
                }
            }
        }
    }

    #[test]
    fn impossible_four_player_peak_spawns_and_halves() {
        let layout = arena(77).board().swarm.as_ref().unwrap().arena;
        let mut w = World::survival(&[], &[], layout, 4, 77, MapSize::Standard, Difficulty::Impossible);
        let swarm = w.base.board.swarm.as_mut().unwrap();
        swarm.wave = 8;
        swarm.wait = 1;
        w.step(&[]);
        assert_eq!(w.board().count, [52, 1472]);
        for &i in &w.base.ant_slots {
            assert!(layout.nests.iter().any(|[x,z]| {
                let [a,b] = w.position[i];
                (a-x).abs().max((b-z).abs()) <= 18*ONE
            }));
            w.hits.push(Hit { due: w.tick + 1, to: i as u16, from: 1, harm: 100_000 });
        }
        w.step(&[]);
        assert_eq!(w.board().count, [52, 0]);
        w.base.board.swarm.as_mut().unwrap().wait = 1;
        w.step(&[]);
        assert_eq!(w.board().count, [52, 736]);
        assert_eq!(w.len(), 52 + 1472);
    }

    #[test]
    fn difficulty_changes_the_swarm_only() {
        let layout = arena(77).board().swarm.as_ref().unwrap().arena;
        for (level, count) in Difficulty::ALL.into_iter().zip([8,16,32,64]) {
            let mut w = World::survival(&[], &[], layout, 1, 77, MapSize::Standard, level);
            let prep = w.board().swarm.as_ref().unwrap().wait;
            assert_eq!(prep, 30 * TICKS_PER_SECOND);
            w.base.board.swarm.as_mut().unwrap().wait = 1;
            w.step(&[]);
            assert_eq!(w.board().count, [13, count]);
            assert_eq!(w.board().plastic[0], 1000);
            assert_eq!(w.board().swarm.as_ref().unwrap().size, count);
            for &i in &w.base.ant_slots {
                w.hits.push(Hit { due:w.tick+1, to:i as u16, from:1, harm:100_000 });
            }
            w.step(&[]);
            assert_eq!(w.board().count, [13,0]);
            assert_eq!(w.board().plastic[0], 1100);
            assert_eq!(w.board().swarm.as_ref().unwrap().wait, 20 * TICKS_PER_SECOND);
        }
    }

    #[test]
    fn perk_and_boss_probabilities_are_conditional_and_double_rolls_are_distinct() {
        let mut w = arena(345);
        let (mut bosses,mut ants,mut ant_doubles,mut levels,mut doubles) = (0,0,0,0,0);
        for _ in 0..100_000 {
            let mut ant = Bug { hp:100, bite:18, siege:120, cost:20, ..Default::default() };
            let rank = w.roll_traits(&mut ant, 0);
            if rank.boss {
                bosses += 1;
                assert_eq!((ant.hp,ant.bite,ant.siege,ant.cost), (500,36,240,100));
            }
            let count = |r:Rank| {
                assert!(r.perks.iter().all(|&n| n <= 1));
                let n = r.perks.iter().sum::<u8>();
                assert!(n <= 2);
                n
            };
            let n = count(rank);
            ants += i32::from(n>0);
            ant_doubles += i32::from(n==2);
            w.base.board.swarm.as_mut().unwrap().units[1] = Rank::default();
            w.health[1] = HEALTH;
            w.award(1,100);
            let n = count(w.rank(1));
            levels += i32::from(n>0);
            doubles += i32::from(n==2);
        }
        println!("100000 trials: bosses {bosses}, ants with perks {ants} ({ant_doubles} doubles), unit perks {levels} ({doubles} doubles)");
        assert!((850..1150).contains(&bosses));
        assert!((4600..5400).contains(&ants) && (180..320).contains(&ant_doubles));
        assert!((9500..10500).contains(&levels) && (400..600).contains(&doubles));
    }

    #[test]
    fn ranged_wave_limit_and_spit_travel() {
        let mut w = arena(57);
        let i = w.spawn_ant(0,[0, 34*ONE],[0,-ONE],0).unwrap();
        w.target[i] = SITE;
        w.reload[i] = 0;
        w.shoot();
        assert!(!w.hits.iter().any(|h|h.from == i as u16));
        w.base.board.swarm.as_mut().unwrap().units[i].ranged = true;
        w.target[i] = SITE;
        w.shoot();
        let hit = w.hits.iter().find(|h| h.from == i as u16).unwrap();
        assert_eq!(hit.to,SITE);
        assert_eq!(hit.due,w.tick + 1 + 20*ONE as u64/SPIT as u64);
        assert!(w.events.iter().any(|e| matches!(e,Event::Shot { from, to:SITE, hit:true } if *from == i as u16)));
        for slot in 1..39 { w.spawn_ant(slot,[-100*ONE,0],[ONE,0],0).unwrap(); }
        let mut totals = std::collections::BTreeSet::new();
        for _ in 0..100 {
            for r in &mut w.base.board.swarm.as_mut().unwrap().units { r.ranged = false; }
            w.assign_ranged(39);
            totals.insert(w.base.ant_slots.iter().filter(|&&j|w.rank(j).ranged).count());
        }
        assert_eq!(totals.into_iter().collect::<Vec<_>>(), vec![0,1,2,3]);
    }

    #[test]
    fn crickets_burst_and_return_to_running_speed() {
        let mut w = arena(123);
        let i = w.spawn_ant(0,[-115*ONE,0],[ONE,0],0).unwrap();
        w.base.bugs[i] = Bug {species:1,speed:605,hp:64,dash_phase:0,..Default::default()};
        let route = w.chart([-18*ONE,0]);
        w.dispatch(i,route,[-14*ONE,0],[ONE,0],true);
        for _ in 0..7 { w.step(&[]); }
        let burst = w.position[i][0] - w.previous[i][0];
        for _ in 0..15 { w.step(&[]); }
        let running = w.position[i][0] - w.previous[i][0];
        assert!(running > 0 && burst > 2*running);
    }

    #[test]
    fn bug_stats_vary_and_are_reproducible() {
        let mut a = arena(345);
        let mut b = arena(345);
        let mut seen = [std::collections::BTreeSet::new(), std::collections::BTreeSet::new(), std::collections::BTreeSet::new()];
        for i in 0..100 {
            let bug = a.roll_bug(i);
            assert_eq!(bug, b.roll_bug(i));
            let k = bug.species as usize;
            let base = [100,64,500][k];
            assert!((bug.hp - base).abs() <= base * 8/100 + 1);
            assert_eq!(bug.cost, [20,15,65][k]);
            seen[k].insert((bug.hp,bug.bite,bug.speed));
        }
        assert!(seen.iter().all(|rolls| rolls.len() > 5));
    }

    #[test]
    fn horde_uses_the_width_of_the_trail() {
        let mut w = arena(112);
        // Make a 24 cm corridor heading directly toward the HQ.
        w.base.fixed = [-1,1].map(|sign| Obstacle::Rect {
            x:-80*ONE, z:sign*22*ONE, half_x: 60*ONE, half_z:10*ONE, cos:ONE, sin:0,
        }).to_vec();
        w.rebuild();
        let route = w.chart([-18*ONE,0]);
        for j in 0..16 {
            let i = w.spawn_ant(j, [-115*ONE,0], [ONE,0],0).unwrap();
            w.dispatch(i,route,[-14*ONE,0],[ONE,0],true);
        }
        for _ in 0..100 { w.step(&[]); }
        let mut wide = 0;
        for &i in &w.base.ant_slots {
            let [x,z] = w.position[i];
            assert!(x > -95*ONE && z.abs()<12*ONE);
            let across = w.base.ant_slots.iter().filter(|&&j| {
                let [u,v] = w.position[j];
                (x-u).abs()<4*ONE && (z-v).abs()>3*ONE
            }).count();
            wide += (across>0) as i32;
        }
        assert!(wide >= 10, "only {wide} bugs moving side by side");
    }

    #[test]
    fn swarm_grows_halves_and_reuses_dead_ants_for_three_cycles() {
        let mut w = arena(123);
        let mut previous = 0usize;
        let mut peak = 0;
        for wave in 1..=31 {
            w.base.board.swarm.as_mut().unwrap().wait = 1;
            w.step(&[]);
            let count = w.board().count[1];
            assert_eq!(count, if wave % 10 == 0 { previous.div_ceil(2) } else { previous + 8 });
            peak = peak.max(count);
            assert_eq!(w.len(), 1 + SQUAD + peak);
            assert_eq!(w.board().over, None);
            assert_eq!(w.board().swarm.as_ref().unwrap().wave, wave);
            assert!(w.base.ant_slots[..count].iter().filter(|&&i| w.rank(i).ranged).count() <= count/10);
            let levels: Vec<_> = w.base.ant_slots[..count].iter().map(|&i| w.base.ant_levels[i]).collect();
            if wave == 1 { assert_eq!(levels.iter().filter(|&&n| n == 1).count(), 1); }
            if wave == 10 || wave == 20 { assert!(levels.iter().any(|&level| level >= 2)); }
            assert!(levels.iter().filter(|&&n| n > 0).count() >= (count + 5) / 10);
            for &i in &w.base.ant_slots[..count] {
                assert_eq!(w.health[i], w.base.bugs[i].hp << w.base.ant_levels[i]);
                w.hits.push(Hit { due: w.tick + 1, to: i as u16, from: 1, harm: w.health[i] * 2 });
            }
            w.step(&[]);
            assert_eq!(w.board().count[1], 0);
            assert_eq!(w.board().swarm.as_ref().unwrap().wait, 20 * TICKS_PER_SECOND);
            previous = count;
        }
    }

    #[test]
    fn promotions_are_random_without_replacement_and_match_on_peers() {
        let draw = |seed| {
            let mut w = arena(seed);
            w.base.ant_slots = (0..108).collect();
            w.base.ant_levels = vec![1; 108];
            w.next_brood(108, 54)
        };
        let levels = draw(11);
        assert_eq!(levels, draw(11));
        assert_ne!(levels, draw(39));
        assert_eq!(levels.iter().filter(|&&n| n == 2).count(), 5);
        assert_eq!(levels.iter().filter(|&&n| n == 1).count(), 49);
        let mut w = arena(1234);
        w.base.ant_slots = (0..50).collect();
        w.base.ant_levels = vec![1; 50];
        assert_eq!(w.next_brood(50, 60).iter().map(|&n| n as usize).sum::<usize>(), 56);
    }

    #[test]
    fn ant_levels_scale_health_rendering_and_both_kinds_of_bite() {
        for level in [0, 1, 2, 3, MAX_LEVEL] {
            let mut w = arena(47);
            let i = w.spawn_ant(0, [0, 16 * ONE], [0, -ONE], level).unwrap();
            let mut view = vec![];
            w.view(&mut view);
            let code = view[i].figure;
            let bug = w.base.bugs[i];
            assert_eq!(code & 15, 2 + bug.species);
            assert_eq!(code >> 4, level.min(2));
            w.health[i] /= 2;
            let mut hp = vec![];
            w.health_percent(&mut hp);
            assert_eq!(hp[i], 50);
            for (target, damage) in [(SITE, bug.siege), (1, bug.bite)] {
                if target == 1 { w.position[1] = [0, 14 * ONE]; }
                w.target[i] = target;
                w.reload[i] = 0;
                w.shoot();
                let hit = w.hits.iter().find(|h| h.from == i as u16 && h.to == target).unwrap();
                assert_eq!(hit.harm, damage << level);
            }
        }
    }

    #[test]
    fn only_killer_gets_xp_and_wave_clear_pays_plastic() {
        let mut w = arena(13);
        let nest = w.spawn_ant(0, [-100 * ONE,0], [ONE,0], 2).unwrap();
        w.base.bugs[nest].cost = 20;
        w.base.board.swarm.as_mut().unwrap().wave = 7;
        w.base.board.swarm.as_mut().unwrap().wait = 0;
        for (from,harm) in [(2,30),(2,30),(1,20000)] {
            w.hits.push(Hit { from, to: nest as u16, harm, due: w.tick });
            w.hurt();
        }
        assert_eq!((w.rank(1).xp,w.rank(2).xp,w.rank(3).xp), (80,0,0));
        w.advance_swarm();
        assert_eq!(w.base.board.plastic[0], 1700);
        assert_eq!((w.rank(1).xp,w.rank(2).xp,w.rank(3).xp), (80,0,0));
        w.award(1,20);
        assert_eq!(w.rank(1).level, 1);
        assert!(w.rank(1).perks.iter().sum::<u8>() <= 2);
        assert_eq!(w.max_hp(1), 125);
        assert_eq!((w.rank(1).xp,w.rank(2).xp,w.rank(3).xp), (0,0,0));
        w.advance_swarm();
        assert_eq!(w.base.board.plastic[0], 1700);
    }

    #[test]
    fn players_cannot_spend_or_command_each_others_assets() {
        let layout = arena(45).board().swarm.as_ref().unwrap().arena;
        let mut w = World::survival(&[], &[], layout, 2, 45, MapSize::Standard, Difficulty::Easy);
        let order = |army, unit, act| Order { army, units: vec![unit], act };
        let build = Act::Build { make: Make::Tower as u8, x: 24 * ONE, z: 24 * ONE };
        w.step(&[order(0,1,build.clone()),order(1,0,build.clone())]);
        assert_eq!(w.board().sites.len(),1);
        w.step(&[order(1,1,build),order(0,0,Act::Train { site:0 }),order(1,1,Act::Train { site:0 })]);
        w.step(&[order(0,0,Act::Cancel { site:0 }),order(0,0,Act::Cancel { site:0 }),
            order(0,0,Act::Work { site:1 }), order(1,1,Act::Rally { site:0,x:40000,z:12000 })]);
        assert_eq!(w.board().sites[0].queue,1);
        assert_eq!(w.board().sites[0].buyers[0],1);
        assert_eq!(w.board().sites[0].rally,None);
        assert_eq!(w.board().project[0],None);
        assert_eq!(w.board().plastic[0],1000);
        w.base.board.focus_player(1);
        assert_eq!(w.board().sites[0].rally, Some([40000,12000]));
        assert_eq!(w.board().project[0],Some(1));
        assert_eq!(w.board().plastic[0],800);
        w.base.board.focus_player(0);
        w.hits.push(Hit { from: 0, to: 1, due:w.tick, harm: Kind::Dozer.health() });
        w.hurt();
        assert_eq!(w.board().builder[0],Some(0));
        for _ in 0..Kind::Dozer.ticks()+1 { w.step(&[]); }
        w.base.board.focus_player(1);
        let replacement = w.board().builder[0].unwrap();
        assert_ne!(replacement, 1);
        assert_eq!(w.rank(replacement as usize).owner, 1);
        assert_eq!(w.board().project[0],Some(1));
    }

    #[test]
    fn defenses_only_rank_on_their_own_kills_and_mines_never_rank() {
        for make in [Make::Tower, Make::Pillbox, Make::Glue, Make::Spikes, Make::Wall, Make::Barricade, Make::Mine, Make::HeavyMine] {
            let mut w = arena(28);
            let plan = make.plan();
            w.base.board.sites.push(Site { make, health: plan.health, built: plan.ticks, ..w.board().sites[0] });
            let i = w.spawn_ant(0, [-100*ONE,0], [ONE,0], 0).unwrap();
            w.base.bugs[i].cost = 110;
            for (from,harm) in [(1,1),(SITE|1,5000)] {
                w.hits.push(Hit { from, to: i as u16, harm, due: w.tick });
                w.hurt();
            }
            let site = w.board().sites[1];
            assert_eq!(w.rank(1).xp,0);
            if matches!(make, Make::Mine | Make::HeavyMine) {
                assert_eq!((site.rank.level,site.rank.xp),(0,0));
            } else {
                assert_eq!((site.rank.level,site.rank.xp),(1,10));
                assert_eq!(site.health, (plan.health*5+2)/4);
                assert!(site.rank.perks.iter().sum::<u8>() <= 2);
                assert_eq!(w.rank_hit(i,SITE|1,100),125);
            }
        }
    }

    #[test]
    fn ranked_weapons_and_support_perks_have_real_effects() {
        let mut w = arena(7);
        let i = 1;
        w.position[i] = [0, 30*ONE];
        w.facing[i] = [0,ONE];
        w.reload[i] = 0;
        let victim = w.spawn_ant(0, [0,36*ONE], [0,-ONE], 1).unwrap();
        let nearby = w.spawn_ant(1, [3*ONE,36*ONE], [0,-ONE], 0).unwrap();
        w.target[i] = victim as u16;
        let s = w.base.board.swarm.as_mut().unwrap();
        s.units[i].level = 2;
        assert_eq!(s.units[i].range(1000),1210);
        assert_eq!(s.units[i].boosted(100,25),156);
        s.units[i].perks.fill(1);
        assert_eq!(w.rank(i).range(1000),1573);
        assert_eq!(w.rank(i).speed(400),480);
        w.health[i] = 100;
        w.regenerate();
        assert_eq!(w.health[i],104);
        assert_eq!(w.rank_hit(i,victim as u16,130),100);
        w.shoot();
        assert!(w.reload[i]<=32);
        let shots = w.events.iter().filter(|e| matches!(e,Event::Shot{from:1,..})).count();
        assert!(shots>=10, "dual fire and four extra pellets per shot");
        assert!(w.hits.iter().any(|h| h.to == nearby as u16 && h.from==1));
        assert!(w.hits.iter().any(|h| h.due>=30 && h.from==1));
        assert_eq!(w.rank_hit(victim,1,100),156);
    }
}
