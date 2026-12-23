use crate::battle::Battle;
use crate::command::Ghost;
use crate::scene::{FIRST_FIGURE, FLAG, Instance, MESHES, PARTS as PIECES, SHARD, TALL};
use kit::math::{Quat, Vec3, vec3};
use sim::{Event, ONE, Obstacle, Pile, SITE, TowerWeapon};

pub const MAX_PIECES: usize = 12288;
mod delivery;
mod melting;
use melting::{Drawn, Melt, Pool};
mod blast;
mod medic;
mod combat;
use crate::sound::Noise;
use sim::Kind;

const TURRET: usize = PIECES + 1;
const TRACK: usize = PIECES + 2;
const RING: Vec3 = vec3(0., 2.1, -0.2);

fn debris_mesh(shape: usize) -> usize {
    match shape {
        PIECES => SHARD,
        TURRET => crate::scene::TURRET,
        TRACK => crate::scene::TRACK,
        0..=5 => 2 + shape,
        _ => crate::scene::SPECIALIST_PARTS + shape - 6,
    }
}

mod construction;
// Space for simultaneous pickup hoses, their streams, and pools in mass battles.
pub const FIXTURES: usize = 4096 + 2 * sim::CAP * (delivery::PIECES + 24);
pub const MAX_SPARKS: usize = 4096;
const PARTS: usize = 3;
const GRAVITY: f32 = 620.0;
const STEP: f32 = 1.0 / 120.0;
const SPEED: f32 = 260.0;
const FLASH: f32 = 0.07;
const TINTS: [Vec3; 2] = [vec3(0.075, 0.17, 0.04), vec3(0.56, 0.36, 0.165)];
const MUZZLES: [Vec3; 2] = [vec3(-0.1, 4.02, 2.53), vec3(-0.16, 3.19, 2.3)];

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Spark {
    a: Vec3,
    width: f32,
    b: Vec3,
    strength: f32,
    color: Vec3,
    spare: f32,
}

struct Shape {
    center: Vec3,
    points: Vec<Vec3>,
    turn: f32,
}

struct Body {
    speed: Vec3,
    spin: Vec3,
    place: Vec3,
    slot: usize,
    shape: usize,
    still: f32,
    age: f32,
    size: f32,
}

struct Shot {
    army: usize,
    from: Vec3,
    to: Vec3,
    age: f32,
    hit: bool,
    spit: bool,
    weapon: Option<TowerWeapon>,
    gun: Option<sim::Kind>,
}

struct Flash {
    at: Vec3,
    way: Vec3,
    size: f32,
    age: f32,
}

pub struct Effects {
    map_size: sim::MapSize,
    shapes: Vec<Shape>,
    bodies: Vec<Body>,
    melts: Vec<Melt>,
    pools: Vec<Pool>,
    drawn: Vec<Drawn>,
    spills: Vec<Pile>,
    spilt: usize,
    pool_dt: f32,
    shots: Vec<Shot>,
    ordnance: blast::Ordnance,
    healing: Vec<(u16, u16, f32)>,
    flashes: Vec<Flash>,
    puffs: Vec<combat::Puff>,
    pub noises: Vec<(Noise, Vec3, f32)>,
    scenery: Vec<Obstacle>,
    obstacles: Vec<Obstacle>,
    pub fixtures: Vec<Instance>,
    assemblies: [construction::Assembly; sim::Make::ALL.len()],
    pub drops: Vec<construction::Drop>,
    trails: Vec<(u16, Vec<Vec3>)>,
    trails_key: Vec<(u16, [i32; 2])>,
    march: f32,
    pub chosen: [f32; 3],
    pub pieces: Vec<Instance>,
    pub sparks: Vec<Spark>,
    pub version: u64,
    next: usize,
    clock: f32,
    random: u32,
}

fn pile_stage(p: &Pile) -> u32 {
    // Keep the last brick until the pile is exhausted.
    (1 + (p.amount * 15 - 1) / p.full) as u32
}

fn shape(data: &[u8]) -> Shape {
    let mesh = kit::mesh::read(data);
    let lod = mesh.lods.last().unwrap();
    let all: Vec<Vec3> = lod.vertices.chunks_exact(kit::mesh::VERTEX_SIZE).map(|v| {
        let axis = |i: usize| i16::from_le_bytes([v[i * 2], v[i * 2 + 1]]) as f32 / 32767.0 * mesh.extent;
        vec3(axis(0), axis(1), axis(2))
    }).collect();
    let middle = all.iter().fold(Vec3::ZERO, |s, p| s + *p) * (1.0 / all.len() as f32);
    let mut points: Vec<Vec3> = Vec::new();
    for x in -1..=1 {
        for y in -1..=1 {
            for z in -1..=1 {
                if (x, y, z) != (0, 0, 0) {
                    let way = vec3(x as f32, y as f32, z as f32);
                    let far = all.iter().max_by(|a, b| a.dot(way).total_cmp(&b.dot(way))).unwrap();
                    let point = *far - middle;
                    if points.iter().all(|p| (*p - point).length() > 0.12) {
                        points.push(point);
                    }
                }
            }
        }
    }
    let turn = all.iter().map(|p| (*p - middle).dot(*p - middle)).sum::<f32>() / all.len() as f32 * 0.7;
    Shape { center: mesh.center + middle, points, turn }
}

fn way_out(o: &Obstacle, p: Vec3, margin: f32) -> Option<(Vec3, f32)> {
    let real = |v: i32| v as f32 / ONE as f32;
    match *o {
        Obstacle::Circle { x, z, radius } => {
            let to = vec3(p.x - real(x), 0.0, p.z - real(z));
            let gap = to.length() - real(radius) - margin;
            (gap < 0.0).then(|| (to.normalize(), -gap))
        }
        Obstacle::Rect { x, z, half_x, half_z, cos, sin } => {
            if half_z < ONE {
                return None;
            }
            let (dx, dz, c, s) = (p.x - real(x), p.z - real(z), real(cos), real(sin));
            let (u, v) = (dx * c - dz * s, dx * s + dz * c);
            let (gu, gv) = (real(half_x) + margin - u.abs(), real(half_z) + margin - v.abs());
            if gu <= 0.0 || gv <= 0.0 {
                return None;
            }
            Some(if gu < gv { (vec3(c, 0.0, -s) * u.signum(), gu) } else { (vec3(s, 0.0, c) * v.signum(), gv) })
        }
    }
}

impl Effects {
    pub fn new(obstacles: &[Obstacle]) -> Effects {
        Effects {
            map_size: sim::MapSize::Standard,
            shapes: (0..=TRACK).map(|n| shape(MESHES[FIRST_FIGURE + debris_mesh(n)])).collect(),
            bodies: Vec::new(),
            melts: Vec::new(),
            pools: Vec::new(),
            drawn: Vec::new(),
            spills: Vec::new(),
            spilt: 0,
            pool_dt: 0.0,
            shots: Vec::new(),
            ordnance: Default::default(),
            healing: Vec::new(),
            flashes: Vec::new(),
            puffs: Vec::new(),
            noises: Vec::new(),
            scenery: obstacles.to_vec(),
            obstacles: obstacles.to_vec(),
            fixtures: Vec::with_capacity(FIXTURES),
            assemblies: std::array::from_fn(construction::Assembly::load),
            drops: Vec::with_capacity(2),
            trails: Vec::new(),
            trails_key: Vec::new(),
            march: 0.0,
            chosen: [0.0; 3],
            pieces: Vec::new(),
            sparks: Vec::with_capacity(MAX_SPARKS),
            version: 1,
            next: 0,
            clock: 0.0,
            random: 0x9E37_79B9,
        }
    }

    pub fn clear(&mut self, obstacles: &[Obstacle]) {
        self.scenery = obstacles.to_vec();
        self.obstacles = obstacles.to_vec();
        self.fixtures.clear();
        self.drops.clear();
        self.trails.clear();
        self.trails_key.clear();
        self.bodies.clear();
        self.melts.clear();
        self.pools.clear();
        self.drawn.clear();
        self.spills.clear();
        self.spilt = 0;
        self.pool_dt = 0.0;
        self.shots.clear();
        self.ordnance = Default::default();
        self.healing.clear();
        self.sparks.clear();
        self.flashes.clear();
        self.puffs.clear();
        self.noises.clear();
        self.pieces.clear();
        self.next = 0;
        self.version += 1;
    }

    pub fn stand(&mut self, battle: &Battle, picked: Option<u16>, ghost: Option<Ghost<'_>>) {
        self.fixtures.clear();
        self.drops.clear();
        self.chosen = [0.0; 3];
        self.map_size = battle.board.size;
        let dt = std::mem::take(&mut self.pool_dt);
        self.draw_smoke();
        self.ordnance.models(&mut self.fixtures);
        for s in self.shots.iter().filter(|s| matches!(s.gun, Some(Kind::Tank | Kind::Rpg))) {
            let rocket = s.gun == Some(Kind::Rpg);
            let way = (s.to - s.from).normalize();
            self.fixtures.push(Instance {
                position: s.from + way * (s.age * SPEED), rotation: melting::toward(way),
                scale: if rocket { 0.8 } else { 0.6 }, tint: TINTS[s.army ^ 1] * 1.3,
                kind: if rocket { crate::scene::ROCKET } else { crate::scene::BOMB },
            });
        }
        if !battle.based {
            self.puddles(battle, dt);
            return;
        }
        let real = |v: i32| v as f32 / ONE as f32;
        self.turrets(battle);
        self.show_treatment(battle, picked.is_none(), dt);
        self.obstacles.clear();
        self.obstacles.extend_from_slice(&self.scenery);
        let board = &battle.board;
        for (n, s) in board.sites.iter().enumerate().filter(|(_, s)| s.alive()) {
            let plan = s.make.plan();
            let make = s.make as usize;
            if s.upgrade.is_some() {
                let elapsed = (sim::Site::REFIT - s.upgrade_left) as f32 + battle.blend();
                self.refit_smoke(vec3(real(s.at[0]), crate::scene::TALL[make], real(s.at[1])), elapsed);
            }
            if !s.make.walkable() {
                self.obstacles.push(Obstacle::Rect { x: s.at[0], z: s.at[1], half_x: plan.half[0], half_z: plan.half[1], cos: ONE, sin: 0 });
            }
            let active = battle.building[s.army as usize] == Some(n as u16);
            let ticks = if active { (s.built - 1) as f32 + battle.blend() } else { s.built as f32 };
            let (next, drop) = self.assemblies[make].frame(self.fixtures.len(), ticks / plan.ticks as f32, active);
            // Queued wall sections show their base plate while the dozer approaches.
            let next = if s.make == sim::Make::Wall && next == 1 && !active { 2 } else { next };
            if let Some(drop) = drop { self.drops.push(drop); }
            if picked == Some(n as u16) {
                let radius = if matches!(s.make, sim::Make::Tower | sim::Make::Pillbox) && s.ready() {
                    let edge = if s.weapon == Some(TowerWeapon::Flamethrower) { real(plan.half[0]) } else { 0.0 };
                    s.tower_range() as f32 + edge
                } else {
                    real(plan.half[0]).hypot(real(plan.half[1])) + 0.9
                };
                self.chosen = [real(s.at[0]), real(s.at[1]), radius];
            }
            let mark = if picked == Some(n as u16) { 2 } else { 0 };
            let damage = if next == 0 && s.ready() {
                self.damage_effects(s, dt)
            } else { 0 };
            self.fixtures.push(Instance {
                position: vec3(real(s.at[0]), 0.0, real(s.at[1])),
                scale: 1.0,
                rotation: Quat::axis_angle(Vec3::UP, s.army as f32 * std::f32::consts::PI),
                tint: TINTS[(s.army & 1) as usize],
                kind: construction::figure(s.make) | mark << 8 | next << 16 | damage,
            });
        }
        for (n, p) in board.piles.iter().enumerate().filter(|(_, p)| !p.scrap && p.amount > 0) {
            self.obstacles.push(Obstacle::Circle { x: p.at[0], z: p.at[1], radius: Pile::RADIUS });
            let center = vec3(real(p.at[0]), 0.0, real(p.at[1]));
            delivery::pile(battle, n, center, pile_stage(p), &mut self.fixtures);
        }
        self.point(battle);
        for (n, trail) in &self.trails {
            let end = *trail.last().unwrap();
            self.fixtures.push(Instance {
                position: end,
                scale: 1.0,
                rotation: Quat::axis_angle(Vec3::UP, 0.35),
                tint: TINTS[(battle.side & 1) as usize],
                kind: FLAG | if picked == Some(*n) { 2 << 8 } else { 0 },
            });
            let bright = if picked == Some(*n) { 1.0 } else { 0.45 };
            for (i, pair) in trail.windows(2).enumerate() {
                let along = (i as f32 - self.march * 7.0).rem_euclid(3.0);
                let fade = (1.0 - (along - 1.0).abs()).max(0.0);
                if fade > 0.0 && self.sparks.len() < MAX_SPARKS {
                    let color = vec3(1.1, 2.1, 0.5);
                    self.sparks.push(Spark { a: pair[0], width: 0.3, b: pair[1], strength: fade * bright, color, spare: 0.0 });
                }
            }
        }
        let mut preview = |make: sim::Make, at: [f32; 2], good: bool| {
            self.fixtures.push(Instance {
                position: vec3(at[0], 0.0, at[1]),
                scale: 1.0,
                rotation: Quat::axis_angle(Vec3::UP, battle.side as f32 * std::f32::consts::PI),
                tint: if good { vec3(0.12, 0.7, 0.1) } else { vec3(0.9, 0.06, 0.03) },
                kind: construction::figure(make) | 3 << 8,
            });
        };
        match ghost {
            Some(Ghost::Building(make, at, good)) => preview(make, at, good),
            Some(Ghost::Wall(wall)) => {
                for &at in &wall.sections {
                    preview(sim::Make::Wall, at.map(real), wall.valid);
                }
            }
            None => {}
        }
        delivery::draw(battle, &mut self.fixtures);
        self.puddles(battle, dt);
        self.suction(battle);
        self.fixtures.truncate(FIXTURES);
    }

    fn turrets(&mut self, battle: &Battle) {
        let t = battle.blend();
        for (i, u) in battle.units.iter().enumerate() {
            if u.figure & 15 != 12 { continue; }
            let [x, z] = battle.place(i);
            let mix = |a: f32, b: f32| a + (b - a) * t;
            let hull = [0, 1].map(|k| mix(u.facing_from[k] as f32, u.facing_to[k] as f32));
            let gun = [0, 1].map(|k| mix(u.gun[0][k] as f32, u.gun[1][k] as f32));
            let kick = ((u.figure >> 4) as f32 - t).max(0.0) / 7.0;
            let hull = Quat::axis_angle(Vec3::UP, hull[0].atan2(hull[1]));
            let turn = if gun == [0.0; 2] { hull } else { Quat::axis_angle(Vec3::UP, gun[0].atan2(gun[1])) };
            let mark = if battle.chosen(i as u16) { 2 } else { 0 };
            self.fixtures.push(Instance {
                position: vec3(x, 0.0, z) + hull.rotate(RING) + turn.rotate(vec3(0.0, 0.0, -0.55 * kick * kick)),
                scale: 1.0,
                rotation: turn,
                tint: TINTS[(u.army & 1) as usize],
                kind: crate::scene::TURRET as u32 | mark << 8,
            });
        }
    }

    fn point(&mut self, battle: &Battle) {
        let board = &battle.board;
        let own = |s: &sim::Site| s.alive() && s.army == battle.side;
        let mut key: Vec<(u16, [i32; 2])> = Vec::new();
        for (n, s) in board.sites.iter().enumerate().filter(|(_, s)| own(s)) {
            if let Some(rally) = s.rally {
                key.push((n as u16, rally));
            }
        }
        if !key.is_empty() {
            let whole = board.piles.iter().filter(|p| !p.scrap && p.amount > 0).count();
            key.push((board.sites.iter().filter(|s| s.alive()).count() as u16, [board.sites.len() as i32, whole as i32]));
        }
        if key == self.trails_key {
            return;
        }
        self.trails.clear();
        let real = |p: &[i32; 2]| vec3(p[0] as f32 / ONE as f32, 0.12, p[1] as f32 / ONE as f32);
        for (n, _) in key.iter().take(key.len().saturating_sub(1)) {
            let trail = sim::walk(&self.scenery, board, &board.sites[*n as usize]);
            self.trails.push((*n, trail.iter().map(real).collect()));
        }
        self.trails_key = key;
    }

    fn chance(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    fn scatter(&mut self, size: f32) -> Vec3 {
        vec3(self.chance(), self.chance(), self.chance()) * size
    }

    pub fn take(&mut self, event: Event, battle: &Battle) {
        let spot = |u: u16| {
            if u & SITE != 0 {
                let site = &battle.board.sites[(u & !SITE) as usize];
                let [x, z] = site.at.map(|v| v as f32 / ONE as f32);
                return (vec3(x, 0.0, z), 0.0, 1.0);
            }
            let v = &battle.units[u as usize];
            let [x, z] = v.from;
            let facing = if v.figure & 15 == 12 && v.gun[1] != [0, 0] { v.gun[1] } else { v.facing_to };
            let (sin, cos) = (facing[0] as f32, facing[1] as f32);
            let l = sin.hypot(cos).max(1.0);
            (vec3(x, 0.0, z), sin / l, cos / l)
        };
        match event {
            Event::Heal { from, to } => self.healing.push((from, to, 0.)),
            Event::Launch { from, point, ticks } => {
                let (at, sin, cos) = spot(from);
                let unit = &battle.units[from as usize];
                let gun = unit.specialist().unwrap_or(Kind::Artillery);
                let hand = match gun {
                    Kind::Grenadier => vec3(-0.5, 4.72, 0.72),
                    Kind::Mortar => vec3(0., 2.55, 1.68),
                    _ => vec3(0., 5.5, 3.97),
                };
                let start = at + vec3(hand.x * cos + hand.z * sin, hand.y, hand.z * cos - hand.x * sin);
                self.ordnance.fire(start, point, ticks, (unit.army & 1) as usize, gun);
                if gun == Kind::Grenadier {
                    self.noises.push((Noise::Throw, at, 1.));
                } else {
                    self.noises.push((Noise::Thump, at, 1.));
                    let pitch = if gun == Kind::Mortar { 0.3 } else { 0.6 };
                    self.muzzle(start, vec3(sin * pitch, 1., cos * pitch), false);
                }
            }
            Event::Blast { at, from, radius } => {
                let grenade = from & SITE == 0 && radius == sim::GRENADE_RADIUS;
                let (army, size) = if from & SITE != 0 {
                    let site = &battle.board.sites[(from & !SITE) as usize];
                    (site.army, if site.make == sim::Make::HeavyMine { 1.3 } else { 0.85 })
                } else {
                    (battle.units[from as usize].army, if grenade { 1. } else { 1.2 })
                };
                self.ordnance.impact(at, radius);
                let pos = vec3(at[0] as f32 / ONE as f32, 0.3, at[1] as f32 / ONE as f32);
                self.blast(pos, (army & 1) as usize, size, grenade);
                self.noises.push((Noise::Boom, pos, 1.));
            }
            Event::Shot { from, to, hit } => {
                let (at, sin, cos) = spot(from);
                let aim = spot(to).0;
                let tower = from & SITE != 0;
                let spit = !tower && battle.board.swarm.is_some() && battle.units[from as usize].army & 1 != 0;
                let gun = if tower { None } else { battle.units[from as usize].specialist().or_else(|| battle.armor(from as usize)) };
                let weapon = match gun {
                    Some(Kind::Sniper) => Some(TowerWeapon::Sniper),
                    Some(Kind::MachineGunner) => Some(TowerWeapon::MachineGun),
                    Some(Kind::Flamethrower) => Some(TowerWeapon::Flamethrower),
                    _ if tower => {
                        let site = &battle.board.sites[(from & !SITE) as usize];
                        if site.make == sim::Make::Pillbox { Some(TowerWeapon::MachineGun) } else { site.weapon }
                    }
                    _ => None,
                };
                let (noise, gain, bright) = match (gun, weapon) {
                    _ if spit => (Noise::Splat, 0.55, 0.6),
                    (Some(Kind::Rpg), _) => (Noise::Rocket, 1., 1.8),
                    (Some(Kind::Tank), _) => (Noise::Cannon, 1., 2.4),
                    (Some(Kind::HalfTrack), _) | (_, Some(TowerWeapon::MachineGun)) => (Noise::Shot, 0.42, 1.25),
                    (_, Some(TowerWeapon::Sniper)) => (Noise::Crack, 1., 1.5),
                    (_, Some(TowerWeapon::Flamethrower)) => (Noise::Splat, 0.6, 1.25),
                    _ => (Noise::Shot, if tower { 1. } else { 0.7 }, 1.),
                };
                self.noises.push((noise, at, gain));
                let army = if to & SITE != 0 { battle.board.sites[(to & !SITE) as usize].army } else { battle.units[to as usize].army } as usize & 1;
                let muzzle = match gun {
                    Some(Kind::Rpg) => vec3(-0.48, 4.1, 2.1),
                    Some(Kind::Sniper) => vec3(-0.05, 2.9, 3.11),
                    Some(Kind::MachineGunner) => vec3(-0.12, 3.07, 2.5),
                    Some(Kind::Flamethrower) => MUZZLES[1],
                    Some(Kind::FieldMedic) => vec3(0.42, 3.47, 1.92),
                    Some(Kind::Sergeant) => vec3(0.43, 4.11, 2.3),
                    Some(sim::Kind::HalfTrack) => vec3(0., 3.42, 1.96),
                    Some(sim::Kind::Tank) => vec3(0., 2.72, 5.0),
                    _ => MUZZLES[(from as usize * 7 % 5 < 2) as usize],
                };
                let from = if spit {
                    let size = 1 << battle.board.swarm.as_ref().unwrap().units[from as usize].bug_size();
                    at + vec3(sin, 1.05, cos) * size as f32
                } else if tower {
                    let way = (aim - at).normalize();
                    if battle.board.sites[(from & !SITE) as usize].make == sim::Make::Pillbox {
                        at + way * 3.55 + vec3(0., 2.95, 0.)
                    } else {
                        at + way * 2.6 + vec3(0., 10.2, 0.)
                    }
                } else {
                    at + vec3(muzzle.x * cos + muzzle.z * sin, muzzle.y, muzzle.z * cos - muzzle.x * sin)
                };
                let mut to = if to & SITE != 0 {
                    let site = &battle.board.sites[(to & !SITE) as usize];
                    let half = site.make.plan().half.map(|v| v as f32 / ONE as f32);
                    let spread = self.scatter(1.0);
                    let near = vec3((from.x - aim.x).clamp(-half[0], half[0]), 0.0, (from.z - aim.z).clamp(-half[1], half[1]));
                    aim + near * 0.8 + vec3(spread.x * 1.5, 2.4 + spread.y * 1.6, spread.z * 1.5)
                } else {
                    let height = match battle.units[to as usize].specialist() {
                        Some(Kind::Mortar | Kind::Sniper) => 2.25,
                        _ => 3.,
                    };
                    aim + vec3(0., height, 0.) + self.scatter(0.4)
                };
                let way = (to - from).normalize();
                if !hit {
                    to = to + way * (14.0 + self.chance() * 8.0) + self.scatter(2.2);
                    to.y = to.y.max(0.1);
                }
                self.shots.push(Shot { army, from, to, age: 0.0, hit, spit, weapon, gun });
                if spit { return; }
                if gun == Some(Kind::Tank) {
                    self.muzzle(from, way, true);
                } else if gun == Some(Kind::Rpg) {
                    self.backblast(from, -way);
                } else {
                    self.flashes.push(Flash { at: from, way, size: bright, age: 0.0 });
                }
            }
            Event::Fall { unit, by, kind, blast } => {
                let burst = blast.map(|b| vec3(b[0] as f32 / ONE as f32, 0.0, b[1] as f32 / ONE as f32));
                self.noises.push((Noise::Break, spot(unit).0, 1.0));
                if battle.board.swarm.is_some() && battle.units[unit as usize].army & 1 == 1 {
                    self.drops(spot(unit).0 + Vec3::UP, 18.0, 8, vec3(0.4, 0.055, 0.02));
                    return;
                }
                if !kind.infantry() {
                    let tank = kind == Kind::Tank;
                    let (at, sin, cos) = spot(unit);
                    let army = (battle.units[unit as usize].army & 1) as usize;
                    self.blast(at + vec3(0.0, 1.5, 0.0), army, if tank { 1.5 } else { 1.0 }, false);
                    if tank {
                        let turn = Quat::axis_angle(Vec3::UP, sin.atan2(cos));
                        let (up, spin) = (self.scatter(24.0) + vec3(0.0, 150.0, 0.0), self.scatter(9.0));
                        self.throw(at + turn.rotate(RING), turn, up, spin, TURRET, 1.0, army);
                        for side in [-1.0, 1.0] {
                            let out = turn.rotate(vec3(side, 0.0, 0.0));
                            let (way, spin) = (out * 48.0 + self.scatter(16.0) + vec3(0.0, 62.0, 0.0), self.scatter(10.0));
                            self.throw(at + out * 1.72 + vec3(0.0, 0.85, 0.0), turn, way, spin, TRACK, 1.0, army);
                        }
                    }
                    self.drops(at + vec3(0.0, 2.5, 0.0), 55.0, 26, TINTS[army] * 1.9);
                    self.noises.push((Noise::Boom, at, 0.8));
                    for _ in 0..if tank { 26 } else { 16 } {
                        let (way, spin) = (self.scatter(38.0) + vec3(0.0, 60.0, 0.0), self.scatter(16.0));
                        let from = at + self.scatter(1.0) + vec3(0.0, 1.8, 0.0);
                        self.throw(from, Quat::axis_angle(Vec3::UP, sin.atan2(cos)), way, spin, PIECES, 0.7, army);
                    }
                    self.version += 1;
                    return;
                }
                let (at, sin, cos) = spot(unit);
                let away = at - burst.unwrap_or_else(|| spot(by).0);
                let push = away.normalize();
                let army = (battle.units[unit as usize].army & 127) as usize;
                let first = PARTS * match kind {
                    Kind::Soldier => (unit as usize * 7 % 5 < 2) as usize,
                    Kind::Flamethrower | Kind::FieldMedic => 1,
                    Kind::Grenadier => 2,
                    Kind::Rpg => 3,
                    Kind::MachineGunner => 4,
                    Kind::Sniper => 5,
                    Kind::Mortar => 6,
                    _ => 0,
                };
                let (hard, high) = if burst.is_some() { (1.9 - (away.length() * 0.12).min(0.8), 2.1) } else { (1.0, 1.0) };
                let turn = Quat::axis_angle(Vec3::UP, sin.atan2(cos));
                for part in 0..PARTS {
                    let shape = first + part;
                    let (forward, lift, tumble) = [(34.0, 26.0, 11.0), (46.0, 52.0, 11.0), (62.0, 92.0, 18.0)][part];
                    let speed = push * (forward * hard * (1.0 + self.chance() * 0.4)) + vec3(0.0, lift * high * (1.0 + self.chance() * 0.4), 0.0) + self.scatter(forward * 0.4);
                    let spin = Vec3::UP.cross(push) * (tumble * hard) + self.scatter(tumble * 0.6);
                    self.throw(at, turn, speed, spin, shape, 1.0, army.min(1));
                }
                let middle = at + vec3(0.0, 2.6, 0.0);
                self.chips(middle, push * (30.0 * hard), 42.0 * hard, if burst.is_some() { 6 } else { 3 }, 0.42, army.min(1));
                self.drops(middle, 34.0 * hard, if burst.is_some() { 5 } else { 2 }, TINTS[army.min(1)] * 1.7);
                if !battle.based {
                    self.spill([at.x, at.z], army.min(1));
                }
                self.version += 1;
            }
            Event::Crash { site, by } => {
                let s = battle.board.sites[site as usize];
                let half = s.make.plan().half.map(|v| v as f32 / ONE as f32);
                let at = spot(site | SITE).0;
                let push = (at - spot(by).0).normalize();
                let count = (half[0] * half[1] * 3.4) as usize;
                self.noises.push((Noise::Crash, at, 1.0));
                for _ in 0..3 {
                    let c = self.scatter(0.6);
                    self.blast(at + vec3(c.x * half[0], 2.0, c.z * half[1]), (s.army & 1) as usize, 1.3, false);
                }
                for _ in 0..count {
                    let c = self.scatter(1.0);
                    let from = at + vec3(c.x * half[0] * 0.9, (c.y * 0.5 + 0.5) * TALL[s.make as usize] * 0.8 + 0.4, c.z * half[1] * 0.9);
                    let turn = Quat::axis_angle(self.scatter(1.0).normalize(), self.chance() * 3.0);
                    let out = vec3(c.x, 0.0, c.z) * 46.0 + push * 22.0 + vec3(0.0, 50.0 + c.y * 45.0, 0.0) + self.scatter(20.0);
                    let spin = self.scatter(16.0);
                    let size = 0.75 + 0.45 * self.chance();
                    self.throw(from, turn, out, spin, PIECES, size, (s.army & 1) as usize);
                }
                self.version += 1;
            }
            Event::Swept { x, z, worth, by } => {
                let at = vec3(x as f32 / ONE as f32, 0.0, z as f32 / ONE as f32);
                let mut near: Vec<(f32, usize)> = (0..self.pieces.len())
                    .filter(|&i| self.pieces[i].scale > 0.0 && self.drawn.iter().all(|d| d.slot != i))
                    .map(|i| ((self.pieces[i].position - at).length(), i))
                    .filter(|n| n.0 < 14.0)
                    .collect();
                near.sort_by(|a, b| a.0.total_cmp(&b.0));
                for &(_, i) in near.iter().take(worth as usize * PARTS / 8 + 1) {
                    let (truck, yaw) = delivery::truck_pose(battle, by as usize);
                    let tip = truck + Quat::axis_angle(Vec3::UP, yaw).rotate(kit::bricks::BED) + Vec3::UP * 0.8;
                    self.drawn.push(Drawn { slot: i, from: self.pieces[i].position, size: self.pieces[i].scale, age: 0.0, tip });
                    self.bodies.retain(|b| b.slot != i);
                    self.melts.retain(|m| m.slot != i);
                }
                self.version += 1;
            }
        }
    }

    fn throw(&mut self, at: Vec3, turn: Quat, speed: Vec3, spin: Vec3, shape: usize, size: f32, army: usize) {
        let figure = debris_mesh(shape);
        let place = at + turn.rotate(self.shapes[shape].center * size);
        let piece = Instance { position: at, scale: size, rotation: turn, tint: TINTS[army], kind: figure as u32 };
        let slot = self.next % MAX_PIECES;
        self.next += 1;
        if slot < self.pieces.len() {
            self.bodies.retain(|b| b.slot != slot);
            self.melts.retain(|m| m.slot != slot);
            self.drawn.retain(|d| d.slot != slot);
            self.pieces[slot] = piece;
        } else {
            self.pieces.push(piece);
        }
        self.bodies.push(Body { speed, spin, place, slot, shape, still: 0.0, age: 0.0, size });
    }

    fn step(&mut self) {
        let mut k = 0;
        while k < self.bodies.len() {
            let body = &mut self.bodies[k];
            let shape = &self.shapes[body.shape];
            let piece = &mut self.pieces[body.slot];
            body.speed.y -= GRAVITY * STEP;
            body.place += body.speed * STEP;
            let angle = body.spin.length() * STEP;
            let size = body.size;
            let inertia = shape.turn * size * size;
            if angle > 1e-5 {
                piece.rotation = (Quat::axis_angle(body.spin.normalize(), angle) * piece.rotation).normalize();
            }
            let over_table = body.place.x.abs() < self.map_size.x() as f32 && body.place.z.abs() < self.map_size.z() as f32;
            let mut deepest = 0.0f32;
            if over_table && body.place.y > -1.0 {
                for point in &shape.points {
                    let arm = piece.rotation.rotate(*point * size);
                    let low = body.place.y + arm.y;
                    if low >= 0.0 {
                        continue;
                    }
                    deepest = deepest.max(-low);
                    let v = body.speed + body.spin.cross(arm);
                    if v.y >= 0.0 {
                        continue;
                    }
                    let lever = arm.cross(Vec3::UP);
                    let bounce = if v.y < -24.0 { 1.38 } else { 1.0 };
                    if v.y < -55.0 && self.noises.len() < 160 {
                        self.noises.push((Noise::Clatter, body.place, (-v.y / 260.0).min(1.0) * (0.35 + size * 0.5).min(1.0)));
                    }
                    let up = -v.y * bounce / (1.0 + lever.dot(lever) / inertia);
                    let slide = vec3(v.x, 0.0, v.z);
                    let rate = slide.length();
                    let grip = if rate > 1e-4 { slide * (-(up * 0.55).min(rate * 0.4) / rate) } else { Vec3::ZERO };
                    let impulse = vec3(grip.x, up, grip.z);
                    body.speed += impulse;
                    body.spin += arm.cross(impulse) * (1.0 / inertia);
                }
                body.place.y += deepest * 0.5;
                for o in &self.obstacles {
                    if let Some((out, depth)) = way_out(o, body.place, 0.5) {
                        body.place += out * depth;
                        let into = body.speed.dot(out);
                        if into < 0.0 {
                            body.speed += out * (-1.3 * into);
                        }
                    }
                }
            }
            body.spin = body.spin * 0.996;
            let calm = deepest > 0.0 && body.speed.dot(body.speed) < 60.0 && body.spin.dot(body.spin) < 6.0;
            body.still = if calm { body.still + STEP } else { (body.still - STEP * 0.5).max(0.0) };
            body.age += STEP;
            let slow = body.speed.dot(body.speed) < 150.0 && body.place.y < 4.0;
            let rested = over_table && (body.still > 0.3 || body.age > 6.0 || (body.age > 2.2 && slow));
            piece.position = body.place - piece.rotation.rotate(shape.center * size);
            if body.place.y < -80.0 {
                piece.scale = 0.0;
            }
            if rested {
                let top = shape.points.iter().map(|p| piece.rotation.rotate(*p * size).y).fold(0.0, f32::max);
                let wait = (body.slot * 37 % 100) as f32 * 0.012;
                self.melts.push(Melt { shape: body.shape, slot: body.slot, from: piece.position, heart: body.place, depth: body.place.y + top + 0.15, size, age: -0.5 - wait });
            }
            if rested || body.place.y < -80.0 {
                self.bodies.swap_remove(k);
            } else {
                k += 1;
            }
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.march = (self.march + dt) % 3000.0;
        self.pool_dt += dt;
        self.melt(dt);
        self.clock = (self.clock + dt).min(0.05);
        while self.clock >= STEP {
            self.clock -= STEP;
            if !self.bodies.is_empty() {
                self.step();
                self.version += 1;
            }
        }
        self.sparks.clear();
        self.ordnance.draw(dt, &mut self.sparks);
        self.update_smoke(dt);
        let mut landed = Vec::new();
        let mut struck = Vec::new();
        let mut smoke = Vec::new();
        self.shots.retain_mut(|s| {
            s.age += dt;
            let way = s.to - s.from;
            if s.weapon == Some(TowerWeapon::Flamethrower) {
                // Widen the jet as it leaves the tower. Each pulse lasts until the next shot.
                let t = s.age / 0.2;
                let side = way.cross(Vec3::UP).normalize();
                for i in -3..=3 {
                    if self.sparks.len() == MAX_SPARKS { break; }
                    let k = i as f32;
                    let flicker = (k * 7.5 + t * 12.).sin();
                    let reach = (t * 5.).min(1.) * (0.94 + 0.06 * flicker);
                    let tip = way * reach + side * ((k + flicker * 0.3) * way.length() * 0.12 * reach);
                    let color = if i == 0 { vec3(12., 5., 0.4) } else { vec3(6., 0.85, 0.05) };
                    self.sparks.push(Spark {
                        a: s.from + tip * (0.1 + 0.12 * k.abs()), b: s.from + tip,
                        width: 1.0 + reach * 0.7, strength: (1. - t).max(0.), color, spare: 0.,
                    });
                }
                return t < 1.;
            }
            let length = way.length();
            let speed = if s.spit { (sim::SPIT / ONE) as f32 * sim::TICKS_PER_SECOND as f32 } else { SPEED };
            let gone = s.age * speed;
            if gone >= length {
                if s.hit || matches!(s.gun, Some(Kind::Tank | Kind::Rpg)) {
                    struck.push((s.to, way.normalize(), s.army, s.gun));
                }
                if s.hit {
                    landed.push(Flash { at: s.to, way: -way.normalize(), size: if s.gun == Some(sim::Kind::Tank) { 1.5 } else { 0.45 }, age: 0.0 });
                }
                return false;
            }
            let way = way * (1.0 / length);
            if s.gun == Some(Kind::Rpg) {
                let at = s.from + way * gone;
                landed.push(Flash { at: at - way * 0.6, way: -way * 1.6, size: 0.8, age: FLASH * 0.3 });
                let mut age = (s.age / 0.012).floor() * 0.012;
                while age > (s.age - dt).max(0.) {
                    smoke.push((s.from + way * (age * SPEED - 1.2), -way));
                    age -= 0.012;
                }
                return true;
            }
            if self.sparks.len() < MAX_SPARKS {
                let (trail, width, color) = match s.weapon {
                    _ if s.spit => (2.4, 0.55, vec3(2.1, 9.0, 0.35)),
                    _ if s.gun == Some(sim::Kind::Tank) => (6., 0.32, vec3(15., 5., 0.85)),
                    Some(TowerWeapon::MachineGun) => (3.5, 0.13, vec3(12., 3.8, 0.6)),
                    Some(TowerWeapon::Sniper) => (18., 0.11, vec3(3.5, 8., 12.)),
                    _ => (5., 0.09, vec3(9., 5.6, 1.6)),
                };
                let tail = (gone - trail).max(0.0);
                self.sparks.push(Spark { a: s.from + way * tail, width, b: s.from + way * gone, strength: 0.95, color, spare: 0.0 });
            }
            true
        });
        self.flashes.append(&mut landed);
        for (at, back) in smoke {
            self.rocket_smoke(at, back);
        }
        for (at, way, army, gun) in struck {
            if matches!(gun, Some(Kind::Tank | Kind::Rpg)) {
                self.blast(at, army, if gun == Some(Kind::Rpg) { 0.85 } else { 0.75 }, false);
                self.noises.push((Noise::Boom, at, 1.));
            } else {
                self.noises.push((Noise::Chip, at, 0.6));
                if self.bodies.len() < combat::BUSY / 2 {
                    self.chips(at, way * 24., 30., 2, 0.26, army);
                    self.version += 1;
                }
            }
        }
        self.flashes.retain_mut(|f| {
            f.age += dt;
            let left = 1.0 - f.age.max(0.) / FLASH;
            if left > 0.0 && self.sparks.len() < MAX_SPARKS {
                let color = vec3(16.0, 8.5, 2.4);
                self.sparks.push(Spark { a: f.at, width: 0.42 * f.size * left, b: f.at + f.way * (1.1 * f.size), strength: left, color, spare: 0.0 });
            }
            left > 0.0
        });
    }
}
