//! Plastic recovery, adapted from upstream main (be5ab9a0) for the dump-truck bed.
use super::*;
use crate::scene::{BLOB, HOSE, NOZZLE, POOL};
use kit::bricks::BED;
use std::f32::consts::PI;

pub(super) const MELT: f32 = 1.7;
const RUN: f32 = 1.3;
const SPILLS: usize = 500;

pub(super) struct Melt {
    pub(super) slot: usize,
    pub(super) from: Vec3,
    pub(super) heart: Vec3,
    pub(super) shape: usize,
    pub(super) depth: f32,
    pub(super) size: f32,
    pub(super) age: f32,
}

#[derive(Default)]
pub(super) struct Pool {
    pub(super) at: [i32; 2],
    pub(super) size: f32,
    pub(super) wait: f32,
}

pub(super) struct Drawn {
    pub(super) slot: usize,
    pub(super) from: Vec3,
    pub(super) size: f32,
    pub(super) age: f32,
    pub(super) tip: Vec3,
}

fn blend(mix: [i32; 2], tints: [Vec3; 2]) -> Vec3 {
    let part = mix[1] as f32 / (mix[0] + mix[1]).max(1) as f32;
    tints[0].lerp(tints[1], part)
}

pub(super) fn toward(way: Vec3) -> Quat {
    let axis = Vec3::UP.cross(way);
    if axis.length() < 1e-4 {
        return Quat::axis_angle(vec3(1.0, 0.0, 0.0), if way.y > 0.0 { 0.0 } else { PI });
    }
    Quat::axis_angle(axis.normalize(), way.y.clamp(-1.0, 1.0).acos())
}

fn odd(n: u32) -> f32 {
    let mut h = n.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
    h = (h ^ h >> 15).wrapping_mul(0x85EB_CA6B);
    h = (h ^ h >> 13).wrapping_mul(0xC2B2_AE35);
    (h ^ h >> 16) as f32 / u32::MAX as f32
}

impl Effects {
    pub(super) fn suction(&mut self, battle: &Battle) {
        let clock = self.march;
        let board = &battle.board;
        for pickup in &board.pickups {
            let pool = &board.piles[pickup.pile];
            if !pool.scrap || pool.amount == 0 {
                continue;
            }
            let id = pickup.unit as usize;
            let (truck, yaw) = delivery::truck_pose(battle, id);
            let turn = Quat::axis_angle(Vec3::UP, yaw);
            let mount = truck + turn.rotate(BED) + Vec3::UP * 0.78;
            let [x, z] = pool.at.map(|v| v as f32 / ONE as f32);
            let target = vec3(x, 0.12, z);
            // When the truck straddles a pool, draw from the exposed side
            // rather than routing the hose back through the cab.
            let right = turn.rotate(vec3(1., 0., 0.));
            let forward = turn.rotate(vec3(0., 0., 1.));
            let side = right * if (target - truck).dot(right) < 0. { -1. } else { 1. };
            let offset = (target - truck).dot(side);
            let along = (target - truck).dot(forward);
            let exposed = if along < -3. { target } else { truck + side * offset.max(2.28) + forward * along.clamp(-2.5, 1.7) + Vec3::UP * 0.12 };
            let tip = exposed + Vec3::UP * 1.05;
            let way = (target - tip).normalize();
            let bend = ((tip - mount).length() * 0.5).clamp(2.5, 3.8);
            let (a, b, c, d) = (mount, mount + Vec3::UP * bend, tip - way * 1.35 + Vec3::UP * 1.2, tip - way * 0.4);
            let curve = |t: f32| {
                let s = 1. - t;
                a * (s * s * s) + b * (3. * s * s * t) + c * (3. * s * t * t) + d * (t * t * t)
            };
            let team = TINTS[(battle.units[id].army & 1) as usize];
            let count = (((tip - mount).length() + bend) / 0.53).ceil().clamp(6., 14.) as usize;
            for i in 0..count {
                let t = i as f32 / count as f32;
                let (p, q) = (curve(t), curve((i + 1) as f32 / count as f32));
                let wave = (2. * PI * (t * 1.6 + clock * 2.4)).sin().max(0.).powi(4);
                let scale = (1. + 0.35 * wave).max((q - p).length() / 0.76);
                self.fixtures.push(Instance { position: (p + q) * 0.5, scale, rotation: toward((q - p).normalize()), tint: team * 0.28, kind: HOSE });
            }
            self.fixtures.push(Instance { position: tip, scale: 1., rotation: toward(way), tint: team, kind: NOZZLE });
            let tint = blend(pool.mix, TINTS) * 1.6;
            let source = target.lerp(exposed, 0.68);
            self.fixtures.push(Instance { position: source, scale: (pool.amount as f32 * 0.25).sqrt().min(1.2), rotation: turn, tint, kind: POOL });
            for k in 0..8 {
                let run = clock * 1.9 + k as f32 / 8.;
                let part = run.fract();
                let seed = id as u32 * 977 + k * 131 + run.floor() as u32 * 17;
                let from = source + vec3(odd(seed) - 0.5, 0., odd(seed + 1) - 0.5) * 1.8;
                let pull = part * part * (3. - 2. * part);
                let swirl = vec3((run * 9.).sin(), 1.2, (run * 9.).cos()) * (part * (1. - part));
                let position = from.lerp(tip + way * 0.32, pull * part.sqrt()) + swirl;
                let scale = (0.2 + 0.13 * odd(seed + 2)) * (1. - 0.55 * pull) * (part * 8.).min(1.);
                self.fixtures.push(Instance { position, scale, rotation: Quat::axis_angle(Vec3::UP, 0.), tint, kind: BLOB });
            }
        }
        for load in &board.salvage {
            let (truck, yaw) = delivery::truck_pose(battle, load.unit as usize);
            let rotation = Quat::axis_angle(Vec3::UP, yaw);
            let level = (load.amount as f32 / sim::LOAD as f32).min(1.);
            let tint = blend(load.mix, TINTS) * 1.45;
            let mut position = truck + rotation.rotate(BED) + Vec3::UP * (0.4 + 0.68 * level);
            let mut scale = 0.92 + 0.22 * level;
            if let Some(d) = board.deliveries.iter().find(|d| d.unit == load.unit) {
                let site = board.sites[d.site];
                let [x, z] = site.at.map(|v| v as f32 / ONE as f32);
                let t = d.progress(battle.blend()).min(1.);
                position = position.lerp(vec3(x, 1., z), t) + Vec3::UP * (30. * t * (1. - t));
                scale *= 1. - t * t;
            }
            self.fixtures.push(Instance { position, scale, rotation, tint, kind: POOL });
        }
    }

    pub(super) fn melt(&mut self, dt: f32) {
        self.version += !(self.drawn.is_empty() && self.melts.is_empty()) as u64;
        self.melts.retain_mut(|m| {
            m.age += dt;
            let part = (m.age / MELT).clamp(0.0, 1.0);
            let piece = &mut self.pieces[m.slot];
            let sunk = part * part * (3.0 - 2.0 * part);
            piece.position = m.from - vec3(0.0, m.depth * sunk, 0.0);
            if part >= 1.0 {
                piece.scale = 0.0;
            }
            m.age < MELT + RUN
        });
        self.drawn.retain_mut(|d| {
            d.age += dt;
            let part = (d.age / 0.45).min(1.0);
            let piece = &mut self.pieces[d.slot];
            if part >= 1.0 {
                piece.scale = 0.0;
                return false;
            };
            piece.position = d.from.lerp(d.tip, part * part);
            piece.scale = d.size * (1.0 - 0.8 * part * part);
            piece.rotation = (Quat::axis_angle(vec3(0.3, 0.9, 0.2).normalize(), dt * 14.0) * piece.rotation).normalize();
            true
        });
    }

    pub(super) fn puddles(&mut self, battle: &Battle, dt: f32) {
        let piles = if battle.based { &battle.board.piles } else { &self.spills };
        let real = |p: [i32; 2]| vec3(p[0] as f32 / ONE as f32, 0.0, p[1] as f32 / ONE as f32);
        self.pools.resize_with(piles.len(), || Pool { wait: 1.8, ..Default::default() });
        for (n, (pool, pile)) in self.pools.iter_mut().zip(piles).enumerate().filter(|(_, (_, p))| p.scrap) {
            if pool.at != pile.at || pile.amount == 0 {
                *pool = Pool { at: pile.at, size: 0.0, wait: 1.8 };
            }
            pool.wait -= dt;
            if pool.wait >= 0.0 || pile.amount == 0 {
                continue;
            }
            let goal = (0.6 * (pile.amount as f32).sqrt()).min(7.5);
            pool.size += (goal - pool.size) * (1.0 - (-dt * 1.6).exp());
            self.fixtures.push(Instance {
                position: real(pile.at),
                scale: pool.size,
                rotation: Quat::axis_angle(Vec3::UP, n as f32 * 2.4),
                tint: blend(pile.mix, TINTS) * 1.25,
                kind: POOL,
            });
        }
        for m in self.melts.iter().filter(|m| m.age > 0.0) {
            let near = piles
                .iter()
                .filter(|p| p.scrap && p.amount > 0)
                .map(|p| real(p.at))
                .min_by(|a, b| (*a - m.heart).length().total_cmp(&(*b - m.heart).length()));
            let goal = near.filter(|p| (*p - m.heart).length() < 45.0).unwrap_or(m.heart);
            let run = ((m.age - MELT) / RUN).clamp(0.0, 1.0);
            let run = run * run * (3.0 - 2.0 * run);
            let grown = (m.age / MELT).min(1.0).sqrt();
            let at = m.heart.lerp(goal, run);
            self.fixtures.push(Instance {
                position: vec3(at.x, 0.0, at.z),
                scale: m.size * 1.35 * grown * (1.0 - 0.75 * run),
                rotation: Quat::axis_angle(Vec3::UP, m.slot as f32),
                tint: self.pieces[m.slot].tint * 1.25,
                kind: POOL,
            });
        }
        self.fixtures.truncate(FIXTURES);
    }

    pub(super) fn spill(&mut self, at: [f32; 2], army: usize) {
        let at = at.map(|v| (v * ONE as f32) as i32);
        let near = |p: &&mut Pile| (p.at[0] - at[0]).abs().max((p.at[1] - at[1]).abs()) < sim::MERGE;
        let worth = sim::SCRAP;
        let mix = [worth * (1 - army as i32), worth * army as i32];
        if let Some(p) = self.spills.iter_mut().find(near) {
            p.amount = (p.amount + worth).min(70);
            p.mix = [p.mix[0] + mix[0], p.mix[1] + mix[1]];
            return;
        }
        let new = Pile { at, amount: worth, full: worth, scrap: true, mix };
        if self.spills.len() < SPILLS {
            self.spills.push(new);
        } else {
            self.spills[self.spilt % SPILLS] = new;
            self.spilt += 1;
        }
    }
}

#[test]
fn fallen_soldier_settles_then_melts_into_a_team_coloured_pool() {
    let battle = Battle::new(10, &[], 0, crate::GAME, 1, None);
    let mut fx = Effects::new(&[]);
    fx.take(Event::Fall { unit: 0, by: 9, kind: sim::Kind::Soldier, blast: None }, &battle);
    assert_eq!(fx.pieces.len(), PARTS + 3);
    let mut saw_melt = false;
    for _ in 0..750 {
        fx.update(1. / 60.);
        fx.stand(&battle, None, None);
        saw_melt |= fx.melts.iter().any(|m| m.age > 0.);
    }
    assert!(saw_melt && fx.melts.is_empty());
    assert!(fx.pieces.iter().all(|p| p.scale == 0.));
    assert_eq!(fx.fixtures.len(), 1);
    assert_eq!(fx.fixtures[0].kind, POOL);
    assert!(fx.fixtures[0].scale > 1.);
    fx.clear(&[]);
    assert!(fx.spills.is_empty() && fx.pools.is_empty());
}
