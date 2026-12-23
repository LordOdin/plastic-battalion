use super::*;

impl World {
    pub(super) fn trigger_defenses(&mut self) {
        for (n, site) in self.base.board.sites.iter_mut().enumerate() {
            if !site.make.walkable() || !site.ready() {
                continue;
            }
            let from = n as u16 | SITE;
            let nearby = |i: usize, radius: i32| {
                let [x, z] = self.position[i];
                self.alive[i] && self.army_of[i] != site.army
                    && ((x - site.at[0]) as i64).pow(2) + ((z - site.at[1]) as i64).pow(2)
                        <= ((radius * ONE) as i64).pow(2)
            };
            let due = self.tick + 1;
            let pad = (site.rank.range(4 * ONE) + ONE / 2) / ONE;
            // Persistent pads pulse on a schedule. Each enemy is affected
            // independently, even if a whole formation crosses at once.
            let units = 0..self.position.len();
            match site.make {
                Make::Glue if (self.tick + n as u64).is_multiple_of(4) => {
                    for i in units.filter(|&i| nearby(i, pad)) {
                        self.glued[i] = TICKS_PER_SECOND as u8;
                        if self.base.board.swarm.is_some() {
                            self.hits.push(Hit { due, from, to: i as u16, harm: 2 });
                        }
                    }
                }
                Make::Spikes if (self.tick + n as u64).is_multiple_of(8) => {
                    for i in units.filter(|&i| nearby(i, pad)) {
                        let harm = if self.kind[i].infantry() { 45 } else { 18 };
                        self.hits.push(Hit { due, from, to: i as u16, harm });
                    }
                }
                Make::Mine | Make::HeavyMine => {
                    let heavy = site.make == Make::HeavyMine;
                    let eligible = |i: usize| !heavy || !self.kind[i].infantry();
                    if !units.clone().any(|i| eligible(i) && nearby(i, 3)) {
                        continue;
                    }
                    let (radius, harm) = if heavy { (4, 580) } else { (7, 145) };
                    for i in units.filter(|&i| eligible(i) && nearby(i, radius)) {
                        self.hits.push(Hit { due, from, to: i as u16, harm });
                    }
                    self.events.push(Event::Blast { at: site.at, from, radius: radius * ONE });
                    // Never part of the navigation grid. Keep the site ID for
                    // pending hits without leaving a harvestable scrap pile.
                    site.health = 0;
                }
                _ => {}
            }
        }
    }
}
