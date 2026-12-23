//! Survival-only veterancy. XP, rolls and weapon effects all run in lockstep.
use super::*;

#[repr(usize)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Perk {
    Sniper, Incendiary, Explosive, RapidFire, Shotgun, DualWield, Speed, Tank, Regen,
}

impl Perk {
    pub const ALL: [Self; 9] = [Self::Sniper, Self::Incendiary, Self::Explosive, Self::RapidFire,
        Self::Shotgun, Self::DualWield, Self::Speed, Self::Tank, Self::Regen];
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Rank {
    pub owner: u8,
    pub level: u8,
    pub xp: u32,
    pub perks: [u8; 9],
    pub boss: bool,
    pub ranged: bool,
}

impl Rank {
    pub fn bug_size(self) -> u8 { (self.level + self.boss as u8).min(2) }

    pub fn needed(self) -> u32 { 100 + self.level as u32 * 50 }
    pub fn stacks(self, perk: Perk) -> i32 { self.perks[perk as usize] as i32 }

    pub(crate) fn boosted(self, value: i32, percent: i64) -> i32 {
        let mut fixed = value as i64 * 1000;
        for _ in 0..self.level {
            fixed = (fixed * (100 + percent) / 100).min(1_000_000_000_000);
        }
        ((fixed + 500) / 1000) as i32
    }

    pub(crate) fn range(self, value: i32) -> i32 {
        let base = self.boosted(value, 10) as i64;
        (base * (100 + 30 * self.stacks(Perk::Sniper) as i64) / 100).min(720 * ONE as i64) as i32
    }

    pub(crate) fn speed(self, value: i32) -> i32 {
        (value * (100 + 20 * self.stacks(Perk::Speed)) / 100).min(ONE * 2)
    }
}

impl World {
    pub(crate) fn rank(&self, i: usize) -> Rank {
        self.base.board.swarm.as_ref().map_or(Rank::default(), |s| s.units[i])
    }

    pub(crate) fn max_hp(&self, i: usize) -> i32 {
        let base = self.kind[i].health();
        if self.base.board.swarm.is_none() { return base; }
        if self.army_of[i] == 1 { return self.base.bugs[i].hp << self.base.ant_levels[i]; }
        self.rank(i).boosted(base, 25)
    }

    // Roll once per promotion or spawn. Only a successful roll can give a
    // second perk, chosen uniformly from the other eligible effects.
    pub(crate) fn roll_perks(&mut self, rank: &mut Rank, chance: usize, choices: &[Perk]) {
        if self.chance(100) >= chance { return; }
        let first = self.chance(choices.len() as u64);
        rank.perks[choices[first] as usize] += 1;
        if choices.len() > 1 && self.chance(100) < 5 {
            let second = self.chance(choices.len() as u64 - 1);
            let other = choices[second + usize::from(second >= first)];
            rank.perks[other as usize] += 1;
        }
    }

    pub(crate) fn award(&mut self, i: usize, xp: u32) {
        if !self.alive[i] || self.army_of[i] != 0 { return; }
        let mut rank = self.rank(i);
        rank.xp = rank.xp.saturating_add(xp);
        let support = matches!(self.kind[i], Kind::Dozer | Kind::Truck | Kind::Medic);
        let choices = if support { &Perk::ALL[6..] } else { &Perk::ALL[..] };
        while rank.xp >= rank.needed() && rank.level < u8::MAX {
            rank.xp -= rank.needed();
            let old = rank.boosted(self.kind[i].health(), 25);
            rank.level += 1;
            self.roll_perks(&mut rank, 10, choices);
            let new = rank.boosted(self.kind[i].health(), 25);
            self.health[i] += new - old;
        }
        self.base.board.swarm.as_mut().unwrap().units[i] = rank;
    }

    fn award_defense(&mut self, n: usize, xp: u32) {
        let site = self.base.board.sites[n];
        if !site.ready() || !site.ranks_up() { return; }
        let mut rank = site.rank;
        rank.xp = rank.xp.saturating_add(xp);
        use Perk::*;
        let perks: &[Perk] = match site.make {
            Make::Tower | Make::Pillbox => &[Tank, Regen, Sniper, RapidFire, Incendiary, Explosive],
            Make::Spikes | Make::Glue => &[Sniper, Incendiary, Explosive],
            _ => &[Tank, Regen],
        };
        while rank.xp >= rank.needed() && rank.level < u8::MAX {
            rank.xp -= rank.needed();
            rank.level += 1;
            self.roll_perks(&mut rank, 10, perks);
        }
        let live = &mut self.base.board.sites[n];
        live.rank = rank;
        live.health += live.max_health() - site.max_health();
    }

    pub(crate) fn rank_hit(&mut self, i: usize, from: u16, harm: i32) -> i32 {
        let harm = if self.army_of[i] == 0 {
            harm
        } else if from & SITE != 0 {
            self.base.board.sites[(from & !SITE) as usize].rank.boosted(harm, 25)
        } else if self.army_of[from as usize] == 0 {
            self.rank(from as usize).boosted(harm, 25)
        } else { harm };
        let armor = self.rank(i).stacks(Perk::Tank);
        ((harm as i64 * 100 / (100 + 30 * armor as i64)) as i32).max(1)
    }

    pub(crate) fn award_kill(&mut self, i: usize, by: u16) {
        // The lethal impact retains its source, including splash and delayed burns.
        let value = self.base.bugs[i].cost << self.base.ant_levels[i];
        if by & SITE != 0 {
            self.award_defense((by & !SITE) as usize, value);
        } else {
            self.award(by as usize, value);
        }
    }

    pub(crate) fn regenerate(&mut self) {
        if !self.tick.is_multiple_of(TICKS_PER_SECOND as u64) { return; }
        for site in &mut self.base.board.sites {
            let regen = site.rank.stacks(Perk::Regen);
            if site.ready() && regen > 0 {
                let max = site.max_health() as i64;
                site.health = (site.health as i64 + max * regen as i64 * 3 / 100).min(max) as i32;
            }
        }
        for i in 0..self.len() {
            if !self.alive[i] { continue; }
            let regen = self.rank(i).stacks(Perk::Regen);
            if regen > 0 {
                let max = self.max_hp(i);
                let heal = (max as i64 * regen as i64 * 3 / 100).min(max as i64) as i32;
                self.health[i] = self.health[i].saturating_add(heal).min(max);
            }
        }
    }

    // Each weapon keeps its primary shot. Spread adds individual pellet rays,
    // selecting the first visible ant along each ray, including adjacent ants.
    pub(crate) fn pellets(&mut self, i: usize, aim: [i32;2], range: i64, count: i32) {
        let [x,z] = self.position[i];
        let [fx,fz] = unit((aim[0]-x) as i64, (aim[1]-z) as i64);
        for _ in 0..count {
            let drift = self.chance(501) as i32 - 250;
            let (a,b) = ((fx - fz * drift / ONE) as i64, (fz + fx * drift / ONE) as i64);
            let mut best = None;
            for &j in &self.base.ant_slots {
                if !self.alive[j] { continue; }
                let p = self.position[j];
                let (u,v) = ((p[0]-x) as i64, (p[1]-z) as i64);
                let along = (a*u + b*v) / ONE as i64;
                let radius = (2 * ONE as i64) << self.rank(j).bug_size();
                if along > 0 && along <= range && (a*v-b*u).abs() / ONE as i64 <= radius
                    && self.ground.sees([x,z],p) && best.is_none_or(|(d,_)| along < d) {
                    best = Some((along,j as u16));
                }
            }
            if let Some((d,to)) = best {
                self.hits.push(Hit { from: i as u16, to, due: self.tick+1+(d / BULLET as i64) as u64, harm: 12 });
                self.events.push(Event::Shot { from: i as u16, to, hit: true });
            }
        }
    }

    // Process only primary impacts. Burn and splash never trigger secondary chains.
    pub(crate) fn special_ammo(&mut self, first: usize) {
        if self.base.board.swarm.is_none() { return; }
        for k in first..self.hits.len() {
            let Hit { from, to, due, harm } = self.hits[k];
            if to & SITE != 0 { continue; }
            let rank = if from & SITE != 0 {
                self.base.board.sites[(from & !SITE) as usize].rank
            } else {
                if self.army_of[from as usize] != 0 { continue; }
                self.rank(from as usize)
            };
            let burn = rank.stacks(Perk::Incendiary);
            if burn > 0 {
                for t in 1..=3 {
                    self.hits.push(Hit { from, to, due: due + t * 10, harm: 5 * burn });
                }
            }
            let splash = rank.stacks(Perk::Explosive);
            if splash > 0 {
                let at = self.position[to as usize];
                let radius = 5 * ONE;
                self.events.push(Event::Blast { from, at, radius });
                for &j in &self.base.ant_slots {
                    if !self.alive[j] || j == to as usize { continue; }
                    let [x,z] = self.position[j];
                    if length((x-at[0]) as i64,(z-at[1]) as i64) < radius as i64 {
                        self.hits.push(Hit { from, to: j as u16, due, harm: (harm * splash / 2).max(1) });
                    }
                }
            }
        }
    }
}
