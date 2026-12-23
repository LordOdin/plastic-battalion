//! Fire, smoke, splash, damage and impact debris.
use super::*;
use crate::scene::{BLOB, PUFF};
use melting::MELT;

const MAX_PUFFS: usize = 700;
pub(super) const BUSY: usize = 1400;

pub(super) struct Puff {
    at: Vec3,
    speed: Vec3,
    size: f32,
    age: f32,
    life: f32,
    heat: f32,
    weight: f32,
    tint: Vec3,
}

impl Effects {
    // Completed sites can reuse the upper word of the assembly cursor for the
    // scorch height. Leave each brick intact, even at the worst damage stage.
    pub(super) fn damage_effects(&mut self, s: &sim::Site, dt: f32) -> u32 {
        let part = s.health as f32 / s.max_health() as f32;
        if part >= 0.75 { return 0; }
        let stage = if part >= 0.5 { 1 } else if part >= 0.25 { 2 } else { 3 };
        let high = TALL[s.make as usize];
        let half = s.make.plan().half.map(|v| v as f32 / ONE as f32);
        let width = if s.make == sim::Make::Tower { 15 } else { (((half[0] + half[1]) * 0.5) as u32).min(14) };
        let rate = [0.0, 0.0, 7.0, 16.0][stage as usize];
        if dt > 0.0 && rate > 0.0 && self.chance().abs() < rate * dt {
            let [x, z] = s.at.map(|v| v as f32 / ONE as f32);
            let side = [self.chance(), self.chance()].map(|v| if v < 0.0 { -0.5 } else { 0.5 });
            let at = vec3(x + side[0] * half[0], high * 0.9, z + side[1] * half[1]);
            let (drift, wide, life) = (self.scatter(1.6), 1.1 + 0.4 * self.chance(), 1.7 + 0.5 * self.chance());
            self.puff(at, vec3(3.0, 9.0, 1.0) + drift, wide, life, if stage == 3 { 1.0 } else { 0.0 }, vec3(0.05, 0.05, 0.05));
        }
        stage << 10 | width << 12 | (((high + 0.5) * 100.0) as u32) << 16
    }

    // Anchor the rising puffs to simulation time so they also pause with the tower.
    pub(super) fn refit_smoke(&mut self, at: Vec3, ticks: f32) {
        for i in 0..16 {
            let t = ticks - i as f32 * 1.5;
            if t < 0.0 { continue; }
            let age = (t / 24.0).fract();
            let a = i as f32 * 2.4 + age * 0.8;
            let drift = 1.6 + age * 1.4;
            let shade = 0.32 + 0.24 * age + (i % 3) as f32 * 0.07;
            self.fixtures.push(Instance {
                position: at + vec3(a.cos()*drift + 1.5*age, 7.5*age - 3.5, a.sin()*drift),
                scale: (1.1 + age) * (age*8.).min(1.) * (1. - age.powi(3)),
                rotation: Quat::axis_angle(Vec3::UP, a),
                tint: vec3(shade, shade*0.98, shade*0.92),
                kind: PUFF,
            });
        }
    }

    pub(super) fn draw_smoke(&mut self) {
        for p in &self.puffs {
            let part = p.age / p.life;
            let size = if p.weight > 0.0 {
                p.size * (1.0 - part * part)
            } else {
                p.size * (part * 9.0).min(1.0).sqrt() * (1.0 - part * part * part)
            };
            let hot = (1.0 - p.age / 0.3).max(0.0).sqrt() * p.heat;
            let tint = p.tint * (1.0 - hot) + vec3(4.5, 1.1, 0.06) * hot;
            self.fixtures.push(Instance {
                position: p.at,
                scale: size,
                rotation: Quat::axis_angle(vec3(p.life - 0.6, 0.8, 0.2).normalize(), p.life * 40.0 + p.age),
                tint,
                kind: if p.weight > 0.0 { BLOB } else { PUFF },
            });
        }
    }

    fn puff(&mut self, at: Vec3, speed: Vec3, size: f32, life: f32, heat: f32, tint: Vec3) {
        if self.puffs.len() < MAX_PUFFS {
            self.puffs.push(Puff {
                at,
                speed,
                size,
                age: 0.0,
                life,
                heat,
                weight: 0.0,
                tint,
            });
        }
    }

    pub(super) fn chips(&mut self, at: Vec3, push: Vec3, force: f32, count: usize, size: f32, army: usize) {
        for _ in 0..if self.bodies.len() < BUSY { count } else { count / 6 } {
            let way = self.scatter(1.0);
            let speed = (way + vec3(0.0, 1.1, 0.0)) * (force * (0.65 + 0.35 * self.chance())) + push;
            let turn = Quat::axis_angle(self.scatter(1.0).normalize(), self.chance() * 3.0);
            let (spin, size) = (self.scatter(26.0), size * (1.0 + 0.45 * self.chance()));
            self.throw(at + way * 0.6, turn, speed, spin, PIECES, size, army);
        }
    }

    pub(super) fn drops(&mut self, at: Vec3, force: f32, count: usize, tint: Vec3) {
        for _ in 0..count {
            if self.puffs.len() >= MAX_PUFFS {
                return;
            }
            let speed = (self.scatter(1.0) + vec3(0.0, 1.2, 0.0)) * force;
            let (size, life) = (0.3 + 0.14 * self.chance(), 0.9 + 0.3 * self.chance());
            self.puffs.push(Puff {
                at,
                speed,
                size,
                age: 0.0,
                life,
                heat: 0.0,
                weight: 0.75,
                tint,
            });
        }
    }

    pub(super) fn blast(&mut self, at: Vec3, army: usize, size: f32, grenade: bool) {
        let up = vec3(0.0, 1.0, 0.0);
        for i in 0..(30.0 * size) as usize {
            let way = (self.scatter(1.0) + up * 0.6).normalize();
            let (near, long) = if i < 6 {
                (0.0, 0.7)
            } else {
                (1.5 + 1.2 * self.chance(), 2.2 + 1.6 * self.chance())
            };
            let wide = if i < 6 { 2.6 } else { 0.3 };
            self.flashes.push(Flash {
                at: at + way * (near * size),
                way: way * (long / wide),
                size: size * wide,
                age: -0.03,
            });
        }
        for _ in 0..(13.0 * size) as usize {
            let way = self.scatter(1.0) + up * 0.55;
            let gray = 0.5 + 0.14 * self.chance();
            let (wide, life) = (size * (1.35 + 0.6 * self.chance()), 0.75 + 0.3 * self.chance());
            self.puff(
                at + way * (1.3 * size),
                way * (13.0 * size),
                wide,
                life,
                1.0,
                vec3(gray, gray * 0.95, gray * 0.86),
            );
        }
        let from = at + up;
        let fragments = if grenade { 20.0 } else { 16.0 };
        self.chips(from, Vec3::ZERO, 105.0 * size, (fragments * size) as usize, 0.62, army);
        self.drops(from, 70.0 * size, (12.0 * size) as usize, TINTS[army] * 1.7);
        let reach = 9.0 * size;
        let mut loose = Vec::new();
        self.melts.retain(|m| {
            let near = m.age < MELT * 0.25 && (m.heart - at).length() < reach;
            if near {
                loose.push((m.slot, m.from, m.heart, m.size, m.shape));
            }
            !near
        });
        for (slot, position, place, size, shape) in loose {
            self.pieces[slot].position = position;
            self.bodies.push(Body {
                speed: Vec3::ZERO,
                spin: Vec3::ZERO,
                place,
                slot,
                shape,
                still: 0.0,
                age: 0.0,
                size,
            });
        }
        for k in 0..self.bodies.len() {
            let away = self.bodies[k].place - at;
            let far = away.length();
            if far < reach && (self.bodies[k].age > 0.02 || self.bodies[k].speed.length() < 1.0) {
                let force = (1.0 - far / reach) * 120.0 * size;
                let (wild, spin) = (self.scatter(0.3), self.scatter(20.0));
                let body = &mut self.bodies[k];
                body.speed += (vec3(away.x, 0.0, away.z).normalize() + up * 1.1 + wild) * force;
                body.spin += spin;
                (body.still, body.age) = (0.0, 0.0);
            }
        }
        self.version += 1;
    }

    pub(super) fn muzzle(&mut self, start: Vec3, way: Vec3, tank: bool) {
        let side = Vec3::UP.cross(way).normalize();
        self.flashes.push(Flash {
            at: start,
            way: way * 1.6,
            size: if tank { 2.4 } else { 1.3 },
            age: 0.0,
        });
        for i in 0..if tank { 9 } else { 5 } {
            let side = side * if i % 2 == 0 { 0.7 } else { -0.7 };
            let out = if tank && i < 6 { side + way * 0.4 } else { way } + self.scatter(0.25);
            let (size, life) = (0.6 + 0.25 * self.chance(), 0.55 + 0.2 * self.chance());
            self.puff(start + way * 0.4, out * 17.0, size, life, 0.5, vec3(0.62, 0.6, 0.55));
        }
    }

    pub(super) fn backblast(&mut self, start: Vec3, back: Vec3) {
        self.flashes.push(Flash {
            at: start,
            way: back * -2.0,
            size: 1.8,
            age: 0.0,
        });
        for _ in 0..7 {
            let way = back + self.scatter(0.35);
            let (size, life) = (0.7 + 0.3 * self.chance(), 0.5 + 0.2 * self.chance());
            self.puff(start + back * 3.8, way * 26.0, size, life, 0.6, vec3(0.62, 0.6, 0.55));
        }
    }

    pub(super) fn rocket_smoke(&mut self, at: Vec3, back: Vec3) {
        let drift = back * 5.0 + self.scatter(3.0);
        let (size, life) = (0.42 + 0.12 * self.chance(), 0.5 + 0.15 * self.chance());
        self.puff(at, drift, size, life, 0.25, vec3(0.62, 0.6, 0.55));
    }

    pub(super) fn update_smoke(&mut self, dt: f32) {
        let noises = &mut self.noises;
        self.puffs.retain_mut(|p| {
            p.age += dt;
            if p.weight > 0.0 {
                p.speed.y -= GRAVITY * p.weight * dt;
            } else {
                p.speed = p.speed * (-dt * 4.0).exp() + vec3(0.0, 9.0 * dt, 0.0);
            }
            p.at += p.speed * dt;
            let down = p.weight > 0.0 && p.at.y < 0.0;
            if down && noises.len() < 160 {
                noises.push((Noise::Splat, p.at, 0.35));
            }
            p.age < p.life && !down
        });
    }
}

#[cfg(test)]
#[test]
fn projectiles_sound_and_debris_follow_combat_events() {
    use crate::scene::{BOMB, GRENADE, ROCKET};
    let mut battle = Battle::new(10, &[], 0, crate::GAME, 1, None);
    let mut fx = Effects::new(&[]);
    let specialist = |kind: Kind| 0x80 | (kind as u8 - Kind::Sniper as u8);
    battle.units[0].from = [0., 0.];
    battle.units[1].from = [0., 35.];
    let point = [0, 35 * ONE];
    for (figure, sound) in [
        (specialist(Kind::Sniper), Noise::Crack),
        (specialist(Kind::MachineGunner), Noise::Shot),
        (specialist(Kind::Rpg), Noise::Rocket),
        (12, Noise::Cannon),
    ] {
        battle.units[0].figure = figure;
        fx.take(Event::Shot { from: 0, to: 1, hit: true }, &battle);
        assert_eq!(fx.noises.last().unwrap().0, sound);
    }
    for (kind, sound) in [(Kind::Grenadier, Noise::Throw), (Kind::Mortar, Noise::Thump)] {
        battle.units[0].figure = specialist(kind);
        fx.take(Event::Launch { from: 0, point, ticks: 10 }, &battle);
        assert_eq!(fx.noises.last().unwrap().0, sound);
    }
    let smoke = fx.puffs.len();
    fx.update(0.03);
    fx.stand(&battle, None, None);
    assert!(fx.puffs.len() > smoke);
    for model in [ROCKET, GRENADE, BOMB, PUFF] {
        assert!(fx.fixtures.iter().any(|f| f.kind == model && f.scale > 0.));
    }
    fx.update(0.2);
    assert_eq!(fx.noises.iter().filter(|v| v.0 == Noise::Boom).count(), 2);
    fx.take(
        Event::Blast {
            at: point,
            from: 0,
            radius: sim::GRENADE_RADIUS,
        },
        &battle,
    );
    assert_eq!(fx.noises.last().unwrap().0, Noise::Boom);
    fx.take(
        Event::Fall {
            unit: 1,
            by: 0,
            kind: Kind::Tank,
            blast: Some(point),
        },
        &battle,
    );
    assert_eq!(fx.bodies.iter().filter(|b| b.shape == TURRET).count(), 1);
    assert_eq!(fx.bodies.iter().filter(|b| b.shape == TRACK).count(), 2);
    fx.clear(&[]);
    fx.stand(&battle, None, None);
    assert!(fx.fixtures.is_empty() && fx.noises.is_empty() && fx.pieces.is_empty());
}

#[test]
fn tank_turret_and_specialist_parts_use_their_own_meshes() {
    let mut battle = Battle::new(2, &[], 0, crate::GAME, 1, None);
    let mut fx = Effects::new(&[]);
    battle.based = true;
    battle.units[0].figure = 12;
    battle.units[0].gun = [[0, ONE as i16]; 2];
    fx.stand(&battle, None, None);
    let turret = fx.fixtures.iter().find(|f| f.kind & 255 == crate::scene::TURRET as u32).unwrap();
    assert!(turret.rotation.rotate(vec3(0., 0., 1.)).z > 0.99);
    battle.units[0].figure = sim::FALLEN;
    fx.stand(&battle, None, None);
    assert!(!fx.fixtures.iter().any(|f| f.kind & 255 == crate::scene::TURRET as u32));
    for (i, kind) in [Kind::Grenadier, Kind::Rpg, Kind::MachineGunner, Kind::Sniper, Kind::Mortar].into_iter().enumerate() {
        fx.clear(&[]);
        fx.take(Event::Fall { unit: 0, by: 1, kind, blast: None }, &battle);
        for j in 0..3 {
            assert_eq!(fx.pieces[j].kind as usize, crate::scene::SPECIALIST_PARTS + 3 * i + j);
        }
    }
}
