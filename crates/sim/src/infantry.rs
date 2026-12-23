use super::*;

pub const FIELD_MEDIC_RANGE: i32 = 12 * ONE;
pub const FIELD_MEDIC_HEAL: i32 = 16;
pub const SERGEANT_RANGE: i32 = 18 * ONE;
pub const GRENADE_RADIUS: i32 = 6 * ONE;

impl Kind {
    // Keep this order in sync with the specialist meshes in scene.rs.
    pub const SPECIALISTS: [Self; 8] =
        [Self::Sniper, Self::MachineGunner, Self::Flamethrower, Self::Grenadier, Self::Rpg, Self::FieldMedic, Self::Sergeant, Self::Mortar];

    pub fn specialist(self) -> bool {
        Self::SPECIALISTS.contains(&self)
    }
    pub fn infantry(self) -> bool {
        self == Self::Soldier || self.specialist()
    }

    pub fn infantry_range(self) -> i32 {
        match self {
            Self::Sniper => 62,
            Self::MachineGunner => 34,
            Self::Flamethrower => 14,
            Self::Grenadier => 39,
            Self::Mortar => 60,
            Self::Rpg => 44,
            Self::FieldMedic => 21,
            Self::Sergeant => 32,
            Self::Soldier => RIFLE_RANGE_CM,
            _ => 0,
        }
    }
}

impl UnitView {
    pub fn specialist(&self) -> Option<Kind> {
        if self.figure & 0x80 == 0 {
            return None;
        }
        Kind::SPECIALISTS.get((self.figure & 15) as usize).copied()
    }
}

impl World {
    pub(super) fn inspire(&mut self) {
        if !self.based {
            return;
        }
        let flags = &mut self.base.board.inspired;
        flags.resize(self.position.len(), false);
        flags.fill(false);
        for &id in &self.base.specialists {
            let leader = id as usize;
            if self.kind[leader] != Kind::Sergeant || !self.alive[leader] {
                continue;
            }
            let [x, z] = self.position[leader];
            for (i, &[px, pz]) in self.position.iter().enumerate() {
                if i == leader || !self.alive[i] || flags[i] || self.army_of[leader] != self.army_of[i] {
                    continue;
                }
                let near = ((px - x) as i64).pow(2) + ((pz - z) as i64).pow(2) <= (SERGEANT_RANGE as i64).pow(2);
                flags[i] = near && (self.kind[i].infantry() || matches!(self.kind[i], Kind::Tank | Kind::HalfTrack | Kind::Artillery));
            }
        }
    }

    pub(super) fn fire_specialist(&mut self, i: usize, target: u16, point: [i32; 2], away: i64) {
        let from = i as u16;
        let structure = target & SITE != 0;
        let heavy = structure || !self.kind[target as usize].infantry();
        let kind = self.kind[i];
        self.kick[i] = if matches!(kind, Kind::MachineGunner | Kind::Flamethrower) { 2 } else { KICK };
        let (reload, damage, accuracy) = match kind {
            Kind::Sniper => (57, if heavy { 38 } else { 120 }, 97),
            Kind::MachineGunner => (5, 14, 65),
            Kind::FieldMedic => (31, 16, 60),
            Kind::Sergeant => (23, 29, 73),
            Kind::Rpg => (52, if heavy { 235 } else { 62 }, 87),
            Kind::Mortar => {
                self.reload[i] = 68;
                self.launch(from, point, away, 135);
                return;
            }
            Kind::Grenadier => {
                self.reload[i] = 50;
                self.launch(from, point, away, 90);
                return;
            }
            Kind::Flamethrower => {
                self.reload[i] = 4;
                let origin = self.position[i];
                let offset = |p: [i32; 2]| ((p[0] - origin[0]) as i64, (p[1] - origin[1]) as i64);
                let (fx, fz) = offset(point);
                let reach = away.max(self.rank(i).range(kind.infantry_range() * ONE) as i64);
                for (j, &pos) in self.position.iter().enumerate() {
                    if !self.alive[j] || self.army_of[i] == self.army_of[j] {
                        continue;
                    }
                    let (x, z) = offset(pos);
                    let dot = fx * x + fz * z;
                    if (dot > 0 || j == target as usize)
                        && x * x + z * z <= reach * reach
                        && 2 * (fx * z - fz * x).abs() <= dot
                        && self.ground.sees(origin, pos)
                    {
                        self.hits.push(Hit { due: self.tick + 1, to: j as u16, from, harm: if self.kind[j].infantry() { 21 } else { 8 } });
                    }
                }
                if structure {
                    self.hits.push(Hit { due: self.tick + 1, to: target, from, harm: 14 });
                }
                self.events.push(Event::Shot { from, to: target, hit: true });
                return;
            }
            _ => unreachable!(),
        };
        self.reload[i] = reload;
        let hit = structure || self.chance(100) < accuracy;
        if hit {
            self.hits.push(Hit { due: self.tick + 1 + (away / BULLET as i64) as u64, to: target, from, harm: damage });
        }
        self.events.push(Event::Shot { from, to: target, hit });
    }
}
