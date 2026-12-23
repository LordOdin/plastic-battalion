use super::*;

pub const BLAST_RADIUS: i32 = 10 * ONE;

pub(super) struct Shell {
    at: [i32; 2],
    due: u64,
    from: u16,
    damage: i32,
}

impl World {
    pub(super) fn launch(&mut self, from: u16, point: [i32; 2], away: i64, damage: i32) {
        let ticks = 1 + (away / SHELL_SPEED as i64) as u32;
        self.shells.push(Shell {
            at: point,
            from,
            due: self.tick + ticks as u64,
            damage,
        });
        self.events.push(Event::Launch { from, point, ticks });
    }

    // A shell is committed to its landing point, even if the target moves or dies.
    pub(super) fn land_shells(&mut self) {
        let mut n = 0;
        while n < self.shells.len() {
            if self.shells[n].due > self.tick {
                n += 1;
                continue;
            }
            let Shell {
                at,
                from,
                due,
                damage,
            } = self.shells.swap_remove(n);
            let army = self.army_of[from as usize];
            let radius = match self.kind[from as usize] {
                Kind::Grenadier => GRENADE_RADIUS,
                Kind::Mortar => 8 * ONE,
                _ => BLAST_RADIUS,
            };
            self.events.push(Event::Blast { at, from, radius });
            let mut splash = |to, p: [i32; 2]| {
                let d = length((p[0] - at[0]) as i64, (p[1] - at[1]) as i64) as i32;
                if d < radius {
                    let harm = damage - damage * d / radius;
                    self.hits.push(Hit {
                        due,
                        from,
                        to,
                        harm,
                    });
                }
            };
            for (i, &p) in self.position.iter().enumerate() {
                if self.alive[i] && self.army_of[i] != army {
                    splash(i as u16, p);
                }
            }
            for (i, site) in self.base.board.sites.iter().enumerate() {
                if site.alive() && site.army != army {
                    splash(i as u16 | SITE, site.edge(at, 0));
                }
            }
        }
    }

    pub(super) fn tally_shells(&self, add: &mut impl FnMut(i32)) {
        for shell in &self.shells {
            for value in [
                shell.at[0],
                shell.at[1],
                shell.due as i32,
                shell.from as i32,
                shell.damage,
            ] {
                add(value);
            }
        }
    }
}
