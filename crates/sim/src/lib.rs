mod base;
mod ranks;
pub use ranks::{Rank, Perk};
mod field;
mod artillery;
mod defenses;
mod infantry;
pub use infantry::{FIELD_MEDIC_HEAL, FIELD_MEDIC_RANGE, SERGEANT_RANGE, GRENADE_RADIUS};
pub use artillery::BLAST_RADIUS;

pub use base::{Arena, Difficulty, Swarm, Board, CAP, Kind, LOAD, MERGE, SCRAP, Make, Pile, QUEUE, SITE, Site, TowerWeapon, fits, walk, wall_plan, WallPlan};
use base::Base;
pub use base::blocks;
use field::{Field, Ground};

pub const ONE: i32 = 1024;
pub const TICKS_PER_SECOND: u32 = 20;
pub const HALF_X: i32 = 150;
pub const HALF_Z: i32 = 90;
/// Playable extents in centimeters. One navigation cell always spans 2 cm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MapSize {
    #[default]
    Standard,
    Double,
}

impl MapSize {
    pub fn scale(self) -> i32 {
        match self { Self::Standard => 1, Self::Double => 2 }
    }
    pub fn x(self) -> i32 { HALF_X * self.scale() }
    pub fn z(self) -> i32 { HALF_Z * self.scale() }
    pub fn cells(self) -> usize { (self.x() * self.z()) as usize }
    fn camps_x(self) -> i32 { 2 * self.x() / 10 + 1 }
    fn camps_z(self) -> i32 { 2 * self.z() / 10 + 1 }
    fn bins_x(self) -> i32 { 2 * self.x() / 3 + 1 }
    fn bins_z(self) -> i32 { 2 * self.z() / 3 + 1 }
}

pub const MAX_UNITS: usize = 16384;
pub const SPACING: i32 = 2662;

const SQUEEZE: i32 = 1000;
const SETTLE: u8 = 60;
const EDGE: i32 = 2 * ONE;
const SPEED: i32 = 400;
const DRIVE: i32 = 640;
const BERTH: i32 = 4300;
const SQUAD: usize = 48;
const FILE: usize = 8;
pub const SLOT: i32 = 2870;
pub const ARMOR_SLOT: i32 = 7 * ONE;
const NEAR: i64 = (12 * ONE) as i64;
const ALONE: u16 = u16::MAX;
const CAMP: i32 = 10 * ONE;
const HEALTH: i32 = 100;
pub const MEDIC_RANGE: i32 = 16 * ONE;
pub const MEDIC_HEAL: i32 = 25;
const RIFLE_RANGE_CM: i32 = 32;
const KICK: u8 = 7;

pub const BULLET: i32 = 13 * ONE;
pub const SPIT: i32 = 3 * ONE;
pub const SHELL_SPEED: i32 = 4 * ONE;
pub const FALLEN: u8 = 15;
const WAYPOINTS: usize = 24;
const ROOM: i32 = 9 * ONE;
const APART: i64 = (25 * ONE) as i64;
const TOUCH: i64 = 500;
const BIN: i32 = 3 * ONE;

#[derive(Clone, Copy)]
pub enum Obstacle {
    Circle { x: i32, z: i32, radius: i32 },
    Rect { x: i32, z: i32, half_x: i32, half_z: i32, cos: i32, sin: i32 },
}

impl Obstacle {
    pub fn covers(&self, px: i32, pz: i32, margin: i32) -> bool {
        match *self {
            Obstacle::Circle { x, z, radius } => {
                let (dx, dz, r) = ((px - x) as i64, (pz - z) as i64, (radius + margin) as i64);
                dx * dx + dz * dz < r * r
            }
            Obstacle::Rect { x, z, half_x, half_z, cos, sin } => {
                let (dx, dz) = ((px - x) as i64, (pz - z) as i64);
                let (cos, sin, one) = (cos as i64, sin as i64, ONE as i64);
                let u = (dx * cos - dz * sin) / one;
                let v = (dx * sin + dz * cos) / one;
                u.abs() < (half_x + margin) as i64 && v.abs() < (half_z + margin) as i64
            }
        }
    }
}

#[derive(Clone)]
pub enum Act {
    March { x: i32, z: i32 },
    Formation { slots: Vec<[i32; 2]> },
    Hunt { x: i32, z: i32 },
    Halt,
    Wall { start: [i32; 2], end: [i32; 2] },
    Build { make: u8, x: i32, z: i32 },
    Train { site: u16 },
    TrainVehicle { site: u16, kind: Kind },
    TrainInfantry { site: u16, kind: Kind },
    Cancel { site: u16 },
    Rally { site: u16, x: i32, z: i32 },
    Gather { pile: u16 },
    Work { site: u16 },
    Upgrade { site: u16, weapon: TowerWeapon },
}

#[derive(Clone)]
pub struct Order {
    pub army: u8,
    pub units: Vec<u16>,
    pub act: Act,
}

#[derive(Clone, Copy)]
pub enum Event {
    Heal { from: u16, to: u16 },
    Launch { from: u16, point: [i32; 2], ticks: u32 },
    Blast { at: [i32; 2], from: u16, radius: i32 },
    Shot { from: u16, to: u16, hit: bool },
    Fall { unit: u16, by: u16, kind: Kind, blast: Option<[i32; 2]> },
    Crash { site: u16, by: u16 },
    Swept { x: i32, z: i32, worth: i32, by: u16 },
}

#[derive(Clone, Copy)]
pub struct Rules {
    pub roam: [bool; 2],
    pub fight: bool,
}

struct Hit {
    due: u64,
    to: u16,
    from: u16,
    harm: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct UnitView {
    pub from: [f32; 2],
    pub to: [f32; 2],
    pub facing_from: [i16; 2],
    pub facing_to: [i16; 2],
    pub stride: [u16; 2],
    pub gait: [u8; 2],
    pub army: u8,
    pub figure: u8,
    pub ready: [u8; 2],
    pub act: [u8; 2],
    pub gun: [[i16; 2]; 2],
}

// Visual history only. Never used for targeting, damage or lockstep checksums.
#[derive(Clone, Copy, Default)]
struct Motion {
    wary: u8,
    ready: [u8; 2],
    act: [u8; 2],
    gun: [[i16; 2]; 2],
}

impl Motion {
    fn turn_gun(&mut self, hull: [i32; 2], aim: [i32; 2]) {
        let start = if self.gun[1] == [0, 0] { hull } else { self.gun[1].map(i32::from) };
        let to = if start[0] * aim[0] + start[1] * aim[1] < -900 * ONE {
            [-start[1], start[0]]
        } else { aim };
        let end = unit((start[0] * 2 + to[0]) as i64, (start[1] * 2 + to[1]) as i64);
        self.gun = [start, end].map(|p| p.map(|v| v as i16));
    }

    fn drill(&mut self, kind: Kind, armed: bool, firing: bool, reload: u8) {
        // The action clip in poses.bin has 8 ticks of windup and 60 of follow-through.
        const WINDUP: u8 = 8;
        const END: u8 = 68;
        self.wary = if armed || firing { 80 } else { self.wary.saturating_sub(1) };
        let was = self.ready[1];
        self.ready = [was, if self.wary > 0 { was.saturating_add(75) } else { was.saturating_sub(16) }];
        let action = if firing {
            WINDUP
        } else if armed && reload < WINDUP && matches!(kind, Kind::Mortar | Kind::Grenadier | Kind::Rpg) {
            WINDUP - reload
        } else if self.act[1] >= WINDUP && self.act[1] + 1 < END {
            self.act[1] + 1
        } else { 0 };
        self.act = [self.act[1], action];
    }
}

// The GPU reads the last twelve bytes as three packed words.
const _: () = assert!(size_of::<UnitView>() == 44 && std::mem::offset_of!(UnitView, ready) == 32);

#[test]
fn attack_clip_tracks_launch_and_returns_to_idle() {
    let mut m = Motion::default();
    for left in (1..=8).rev() {
        m.drill(Kind::Grenadier, true, false, left);
    }
    m.drill(Kind::Grenadier, true, true, 50);
    assert_eq!(m.ready, [255; 2]);
    assert_eq!(m.act, [7, 8]);
    m.drill(Kind::Grenadier, false, false, 49);
    assert_eq!(m.act, [8, 9]);
    for _ in 0..100 { m.drill(Kind::Grenadier, false, false, 0); }
    assert_eq!((m.ready, m.act), ([0; 2], [0; 2]));
}

struct Squad {
    field: usize,
    goal: [i32; 2],
    facing: [i32; 2],
    first: usize,
    count: usize,
    members: usize,
    wait: u32,
    held: bool,
}

pub struct World {
    tick: u64,
    random: u64,
    obstacles: Vec<Obstacle>,
    ground: Ground,
    fields: Vec<Field>,
    users: Vec<u32>,
    squads: Vec<Squad>,
    position: Vec<[i32; 2]>,
    previous: Vec<[i32; 2]>,
    velocity: Vec<[i32; 2]>,
    facing: Vec<[i32; 2]>,
    facing_before: Vec<[i32; 2]>,
    stride: Vec<[i32; 2]>,
    gait: Vec<[i32; 2]>,
    squad_of: Vec<u16>,
    army_of: Vec<u8>,
    aim: Vec<[i32; 2]>,
    front: Vec<[i32; 2]>,
    route: Vec<u16>,
    blind: Vec<u8>,
    settle: Vec<u8>,
    rest: Vec<bool>,
    rest_next: Vec<bool>,
    rest_packed: Vec<bool>,
    fight: bool,
    alive: Vec<bool>,
    health: Vec<i32>,
    bold: Vec<bool>,
    target: Vec<u16>,
    reload: Vec<u8>,
    kick: Vec<u8>,
    motion: Vec<Motion>,
    glued: Vec<u8>,
    kind: Vec<Kind>,
    based: bool,
    base: Base,
    hits: Vec<Hit>,
    shells: Vec<artillery::Shell>,
    events: Vec<Event>,
    camp_start: [Vec<u32>; 2],
    camp_units: [Vec<u16>; 2],
    bins: Vec<u32>,
    sorted: Vec<u32>,
    packed: Vec<[i32; 2]>,
}

fn length(x: i64, z: i64) -> i64 {
    ((x * x + z * z) as u64).isqrt() as i64
}

fn unit(x: i64, z: i64) -> [i32; 2] {
    let l = length(x, z);
    if l == 0 { [0, 0] } else { [(x * ONE as i64 / l) as i32, (z * ONE as i64 / l) as i32] }
}

fn bin(size: MapSize, p: [i32; 2]) -> (i32, i32) {
    (((p[0] + size.x() * ONE) / BIN).clamp(0, size.bins_x() - 1), ((p[1] + size.z() * ONE) / BIN).clamp(0, size.bins_z() - 1))
}

impl World {
    pub fn new(count: usize, obstacles: &[Obstacle], seed: u64, rules: Rules) -> World {
        Self::new_sized(count, obstacles, seed, rules, MapSize::Standard)
    }

    pub fn new_sized(count: usize, obstacles: &[Obstacle], seed: u64, rules: Rules, size: MapSize) -> World {
        let count = count.min(MAX_UNITS);
        let mut world = World {
            tick: 0,
            random: seed | 1,
            obstacles: obstacles.to_vec(),
            ground: Ground::new(obstacles, size),
            fields: Vec::new(),
            users: vec![0; WAYPOINTS],
            squads: Vec::new(),
            position: Vec::with_capacity(count),
            previous: Vec::new(),
            velocity: vec![[0; 2]; count],
            facing: Vec::with_capacity(count),
            facing_before: Vec::new(),
            stride: Vec::with_capacity(count),
            gait: vec![[0; 2]; count],
            squad_of: Vec::with_capacity(count),
            army_of: Vec::with_capacity(count),
            aim: vec![[0; 2]; count],
            front: vec![[0; 2]; count],
            route: vec![0; count],
            blind: vec![0; count],
            settle: vec![0; count],
            rest: vec![true; count],
            rest_next: vec![true; count],
            rest_packed: vec![true; count],
            fight: rules.fight,
            alive: vec![true; count],
            health: vec![HEALTH; count],
            bold: vec![false; count],
            target: vec![ALONE; count],
            reload: (0..count).map(|i| (i * 13 % 30) as u8).collect(),
            kick: vec![0; count],
            motion: vec![Motion::default(); count],
            glued: vec![0; count],
            kind: vec![Kind::Soldier; count],
            based: false,
            base: Base::default(),
            hits: Vec::new(),
            shells: Vec::new(),
            events: Vec::new(),
            camp_start: std::array::from_fn(|_| vec![0; (size.camps_x() * size.camps_z() + 1) as usize]),
            camp_units: std::array::from_fn(|_| vec![0; count]),
            bins: vec![0; (size.bins_x() * size.bins_z() + 1) as usize],
            sorted: vec![0; count],
            packed: vec![[0; 2]; count],
        };
        world.base.board.size = size;
        for i in 0..WAYPOINTS {
            let (column, row) = (i as i32 % 8, i as i32 / 8);
            let goal = world.open_spot([(column * 2 - 7) * 17 * ONE * size.scale(), (row - 1) * 56 * ONE * size.scale()], ROOM);
            world.fields.push(Field::new(&world.ground, goal));
        }
        let mut waiting = [count - count / 2, count / 2];
        let squads = waiting[0].div_ceil(SQUAD) * 2;
        let ranks = (SQUAD / FILE) as i32;
        let (wide, deep) = (FILE as i32 * SLOT + SLOT, ranks * SLOT + SLOT / 2);
        let rows = ((2 * (size.z() - 6) * ONE) / wide).max(1);
        let columns = squads.div_ceil(2).div_ceil(rows as usize) as i32;
        let edge = (size.x() - 14) * ONE;
        let front = (edge - (columns - 1) * deep).min(24 * ONE);
        let mut placed = 0;
        for s in 0..squads {
            let army = (s % 2) as u8;
            let side = if army == 0 { -1 } else { 1 };
            let (row, column) = ((s / 2) as i32 % rows, (s / 2) as i32 / rows);
            let centre = [side * (front + column * deep), (row * 2 - rows + 1) * wide / 2];
            let here = waiting[army as usize].min(SQUAD);
            waiting[army as usize] -= here;
            if here == 0 {
                continue;
            }
            let squad = Squad {
                field: world.nearest(centre),
                goal: centre,
                facing: [-side * ONE, 0],
                first: placed,
                count: here,
                members: here,
                wait: 10 + (s as u32 * 7) % 60,
                held: !rules.roam[army as usize],
            };
            for i in 0..here {
                let slot = Self::slot(&squad, i);
                let spot = [centre[0] + slot[0], centre[1] + slot[1]];
                world.position.push(world.open_spot(spot, 0));
                world.facing.push(squad.facing);
                world.stride.push([(i * 397 % 2048) as i32; 2]);
                world.squad_of.push(world.squads.len() as u16);
                world.army_of.push(army);
                world.bold[placed + i] = rules.roam[army as usize];
            }
            placed += here;
            world.squads.push(squad);
            world.muster(world.squads.len() - 1);
            if !rules.roam[army as usize] {
                world.settle[placed - here..placed].fill(SETTLE);
            }
        }
        world.previous = world.position.clone();
        world.facing_before = world.facing.clone();
        world
    }

    pub fn with_bases(obstacles: &[Obstacle], piles: &[[i32; 2]], home: [i32; 2], seed: u64, ai: [bool; 2]) -> World {
        Self::with_layout(obstacles, piles, [home, home.map(|v| -v)], &[], seed, ai, MapSize::Standard)
    }

    pub fn with_layout(obstacles: &[Obstacle], piles: &[[i32; 2]], homes: [[i32; 2]; 2], danger: &[u8], seed: u64, ai: [bool; 2], size: MapSize) -> World {
        let mut world = World::new_sized(0, obstacles, seed, Rules { roam: [false; 2], fight: true }, size);
        world.based = true;
        if danger.len() == size.cells() && danger.iter().any(|&v| v != 0) {
            world.ground.danger = danger.to_vec();
        }
        world.found(piles, homes, ai);
        if !world.ground.danger.is_empty() {
            for field in &mut world.fields {
                *field = Field::new(&world.ground, field.goal);
            }
        }
        world
    }

    pub fn len(&self) -> usize {
        self.position.len()
    }

    pub fn is_empty(&self) -> bool {
        self.position.is_empty()
    }

    pub fn positions(&self) -> &[[i32; 2]] {
        &self.position
    }

    pub fn alive(&self, i: usize) -> bool {
        self.alive[i]
    }

    /// Health in unit index order, kept separate from the packed GPU unit buffer.
    /// Round up so even a unit on its last hit point shows a nonempty meter.
    pub fn health_percent(&self, out: &mut Vec<u8>) {
        out.clear();
        out.extend(self.health.iter().enumerate().map(|(i, &hp)| {
            let max = self.max_hp(i) as i64;
            (((hp as i64).clamp(0, max) * 100 + max - 1) / max) as u8
        }));
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    pub fn gap(&self, i: usize) -> i64 {
        length((self.aim[i][0] - self.position[i][0]) as i64, (self.aim[i][1] - self.position[i][1]) as i64)
    }

    fn slot(squad: &Squad, i: usize) -> [i32; 2] {
        let file = (i % FILE) as i32 * 2 - FILE as i32 + 1;
        let ranks = squad.count.div_ceil(FILE) as i32;
        let rank = (i / FILE) as i32 * 2 - ranks + 1;
        let (across, back) = (file as i64 * SLOT as i64 / 2, rank as i64 * SLOT as i64 / 2);
        let (fx, fz) = (squad.facing[0] as i64, squad.facing[1] as i64);
        let one = ONE as i64;
        [((-fz * across - fx * back) / one) as i32, ((fx * across - fz * back) / one) as i32]
    }

    fn chance(&mut self, n: u64) -> usize {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 7;
        self.random ^= self.random << 17;
        (self.random % n) as usize
    }

    fn free(&self, p: [i32; 2], margin: i32) -> bool {
        let size = self.ground.size;
        p[0].unsigned_abs() <= (size.x() * ONE - EDGE) as u32
            && p[1].unsigned_abs() <= (size.z() * ONE - EDGE) as u32
            && !self.obstacles.iter().any(|o| o.covers(p[0], p[1], margin))
    }

    fn open_spot(&self, p: [i32; 2], margin: i32) -> [i32; 2] {
        let size = self.ground.size;
        let p = [
            p[0].clamp(-size.x() * ONE + EDGE + margin, size.x() * ONE - EDGE - margin),
            p[1].clamp(-size.z() * ONE + EDGE + margin, size.z() * ONE - EDGE - margin),
        ];
        for ring in 0..60 {
            let r = ring * ONE;
            for (x, z) in [(0, -1), (1, 0), (0, 1), (-1, 0), (1, 1), (-1, 1), (1, -1), (-1, -1)] {
                let q = [p[0] + x * r, p[1] + z * r];
                if self.free(q, 2 * ONE + margin) {
                    return q;
                }
            }
        }
        p
    }

    fn nearest(&self, p: [i32; 2]) -> usize {
        let gap = |f: &Field| length((f.goal[0] - p[0]) as i64, (f.goal[1] - p[1]) as i64);
        (0..WAYPOINTS).min_by_key(|&i| gap(&self.fields[i])).unwrap_or(0)
    }

    fn muster(&mut self, s: usize) {
        let squad = &self.squads[s];
        for i in squad.first..squad.first + squad.count {
            if self.squad_of[i] == s as u16 {
                let slot = Self::slot(squad, i - squad.first);
                self.aim[i] = [squad.goal[0] + slot[0], squad.goal[1] + slot[1]];
                self.front[i] = squad.facing;
                self.route[i] = squad.field as u16;
                self.blind[i] = 0;
            }
        }
    }

    fn release(&mut self, i: usize) {
        let squad = self.squad_of[i];
        if squad == ALONE {
            self.users[self.route[i] as usize] -= 1;
        } else {
            self.squads[squad as usize].members -= 1;
            self.squad_of[i] = ALONE;
        }
    }

    fn command(&mut self, order: &Order) {
        let mut units = order.units.clone();
        units.sort_unstable();
        units.dedup();
        let army = if self.base.board.swarm.is_some() { 0 } else { order.army };
        units.retain(|&u| self.army_of.get(u as usize) == Some(&army) && self.alive[u as usize] && self.base.board.controls(u as usize));
        if let Act::Formation { ref slots } = order.act && slots.len() != order.units.len() {
            return;
        }
        self.decree(army, order.act.clone(), &units);
        if units.is_empty() {
            return;
        }
        match order.act {
            Act::March { x, z } => self.march(units, [x, z], false),
            Act::Formation { ref slots } => {
                let mut targets = slots[..units.len()].to_vec();
                for p in &mut targets {
                    // Validate remote coordinates and account for newly placed buildings.
                    if !self.free(*p, ONE) {
                        *p = self.open_spot(*p, 0);
                    }
                }
                self.form(&mut units, &mut targets, 0);
            }
            Act::Hunt { x, z } => self.march(units, [x, z], true),
            Act::Halt => {
                for u in units {
                    let i = u as usize;
                    self.release(i);
                    self.route[i] = 0;
                    self.users[0] += 1;
                    self.settle[i] = SETTLE;
                    self.bold[i] = false;
                    self.front[i] = self.facing[i];
                    self.blind[i] = 0;
                }
            }
            _ => {}
        }
    }

    fn places(&self, goal: [i32; 2], facing: [i32; 2], count: usize, spacing: i32) -> Vec<(i32, i32, [i32; 2])> {
        let size = self.ground.size;
        let spot = |row: i32, file: i32| {
            let (ahead, across) = (row as i64 * spacing as i64, file as i64 * spacing as i64 / 2);
            let (fx, fz, one) = (facing[0] as i64, facing[1] as i64, ONE as i64);
            [goal[0] + ((fx * ahead - fz * across) / one) as i32, goal[1] + ((fz * ahead + fx * across) / one) as i32]
        };
        let mut wide = (count as u64 * 2).isqrt().max(1) as i32;
        let reach = 2 * size.x() * ONE / spacing;
        let mut found = Vec::with_capacity(count);
        for strict in [true, true, true, false] {
            found.clear();
            let front = count as i32 / wide / 2;
            for row in (-reach..=front).rev().chain(front + 1..=reach) {
                for k in 0..wide {
                    let place = wide / 2 + if k % 2 == 0 { k / 2 } else { -(k + 1) / 2 };
                    let file = place * 2 - wide + 1;
                    let p = spot(row, file);
                    if self.free(p, ONE) && (!strict || self.ground.sees(goal, p)) {
                        found.push((row, file, p));
                        if found.len() == count {
                            return found;
                        }
                    }
                }
            }
            wide *= 2;
        }
        found.resize(count, (-reach, 0, goal));
        found
    }

    fn chart(&mut self, goal: [i32; 2]) -> usize {
        let spare = (WAYPOINTS..self.fields.len()).find(|&f| self.users[f] == 0);
        let field = Field::new(&self.ground, goal);
        match spare {
            Some(f) => {
                self.fields[f] = field;
                f
            }
            None => {
                self.fields.push(field);
                self.users.push(0);
                self.fields.len() - 1
            }
        }
    }

    fn heading(&self, units: &[u16], goal: [i32; 2]) -> [i32; 2] {
        let mut sum = [0i64; 2];
        for &u in units {
            let p = self.position[u as usize];
            sum = [sum[0] + p[0] as i64, sum[1] + p[1] as i64];
        }
        let n = units.len() as i64;
        let (dx, dz) = (goal[0] as i64 - sum[0] / n, goal[1] as i64 - sum[1] / n);
        let mut facing = unit(dx, dz);
        if length(dx, dz) < 4 * ONE as i64 {
            facing = self.front[units[0] as usize];
        }
        facing
    }

    // Split both sets along the longest axis to keep nearby units together.
    // Broad formations share at most eight navigation fields, even for large armies.
    fn form(&mut self, units: &mut [u16], slots: &mut [[i32; 2]], depth: usize) {
        let mut low = slots[0];
        let mut high = slots[0];
        for p in slots.iter() {
            for k in 0..2 {
                low[k] = low[k].min(p[k]);
                high[k] = high[k].max(p[k]);
            }
        }
        let axis = usize::from(high[1] - low[1] > high[0] - low[0]);
        slots.sort_unstable_by_key(|p| (p[axis], p[1 - axis]));
        units.sort_unstable_by_key(|&u| {
            let p = self.position[u as usize];
            (p[axis], p[1 - axis], u)
        });
        if depth < 3 && high[axis] - low[axis] > 24 * ONE {
            let mid = units.len() / 2;
            self.form(&mut units[..mid], &mut slots[..mid], depth + 1);
            self.form(&mut units[mid..], &mut slots[mid..], depth + 1);
            return;
        }
        let goal = slots[slots.len() / 2];
        let route = self.chart(goal);
        let facing = self.heading(units, goal);
        for (&u, &p) in units.iter().zip(slots.iter()) {
            self.dispatch(u as usize, route, p, facing, false);
        }
    }

    fn march(&mut self, mut units: Vec<u16>, to: [i32; 2], bold: bool) {
        let goal = self.open_spot(to, 0);
        let facing = self.heading(&units, goal);
        let armored = units.iter().all(|&u| Kind::ARMOR.contains(&self.kind[u as usize]));
        let mut places = self.places(goal, facing, units.len(), if armored { ARMOR_SLOT } else { SLOT });
        places.sort_unstable_by_key(|p| (-p.0, p.1));
        let route = self.chart(goal);
        let (fx, fz) = (facing[0] as i64, facing[1] as i64);
        let position = &self.position;
        let ahead = |u: u16| position[u as usize][0] as i64 * fx + position[u as usize][1] as i64 * fz;
        let across = |u: u16| position[u as usize][1] as i64 * fx - position[u as usize][0] as i64 * fz;
        units.sort_unstable_by_key(|&u| (-ahead(u), u));
        let mut from = 0;
        for row in places.chunk_by(|a, b| a.0 == b.0) {
            units[from..from + row.len()].sort_unstable_by_key(|&u| (across(u), u));
            from += row.len();
        }
        for (&u, place) in units.iter().zip(&places) {
            self.dispatch(u as usize, route, place.2, facing, bold);
        }
    }

    fn dispatch(&mut self, i: usize, route: usize, aim: [i32; 2], facing: [i32; 2], bold: bool) {
        self.release(i);
        self.users[route] += 1;
        self.route[i] = route as u16;
        self.aim[i] = aim;
        self.settle[i] = 0;
        self.bold[i] = bold;
        self.front[i] = facing;
        self.blind[i] = 0;
    }

    fn hurt(&mut self) {
        let mut k = 0;
        while k < self.hits.len() {
            if self.hits[k].due > self.tick {
                k += 1;
                continue;
            }
            let hit = self.hits.swap_remove(k);
            if hit.to & SITE != 0 {
                self.batter((hit.to & !SITE) as usize, hit.harm, hit.from);
                continue;
            }
            let i = hit.to as usize;
            if !self.alive[i] {
                continue;
            }
            let harm = if self.base.board.swarm.is_some() { self.rank_hit(i, hit.from, hit.harm) } else { hit.harm };
            self.health[i] -= harm;
            self.kick[i] = KICK;
            if self.health[i] <= 0 {
                self.alive[i] = false;
                if self.base.board.swarm.is_some() && self.army_of[i] == 1 { self.award_kill(i, hit.from); }
                self.release(i);
                self.squad_of[i] = ALONE;
                self.gait[i] = [0; 2];
                // Shells land just before hurt. Keep their origin for the debris impulse.
                let blast = if hit.from & SITE != 0 {
                    let site = &self.base.board.sites[(hit.from & !SITE) as usize];
                    matches!(site.make, Make::Mine | Make::HeavyMine).then_some(site.at)
                } else if matches!(self.kind[hit.from as usize], Kind::Artillery | Kind::Grenadier | Kind::Mortar) {
                    self.events.iter().find_map(|e| match *e {
                        Event::Blast { at, from, .. } if from == hit.from => Some(at),
                        _ => None,
                    })
                } else { None };
                self.events.push(Event::Fall { unit: hit.to, by: hit.from, kind: self.kind[i], blast });
                self.lost(i);
            }
        }
    }

    fn encamp(&mut self) {
        let size = self.ground.size;
        let camp = |p: [i32; 2]| (((p[0] + size.x() * ONE) / CAMP).clamp(0, size.camps_x() - 1) + ((p[1] + size.z() * ONE) / CAMP).clamp(0, size.camps_z() - 1) * size.camps_x()) as usize;
        for army in 0..2 {
            let start = &mut self.camp_start[army];
            start.fill(0);
            let mine = |i: &usize| self.alive[*i] && self.army_of[*i] as usize == army;
            for i in (0..self.position.len()).filter(mine) {
                start[camp(self.position[i])] += 1;
            }
            let mut sum = 0;
            for s in start.iter_mut() {
                sum += *s;
                *s = sum;
            }
            for i in (0..self.position.len()).rev().filter(mine) {
                let s = &mut start[camp(self.position[i])];
                *s -= 1;
                self.camp_units[army][*s as usize] = i as u16;
            }
        }
    }

    fn spot(&self, i: usize, range: i64, indirect: bool) -> u16 {
        let size = self.ground.size;
        let here = self.position[i];
        let foe = 1 - self.army_of[i] as usize;
        let (cx, cz) = ((here[0] + size.x() * ONE) / CAMP, (here[1] + size.z() * ONE) / CAMP);
        let mut best = ALONE;
        let mut least = i64::MAX;
        let reach = ((range + CAMP as i64 - 1) / CAMP as i64) as i32;
        for z in (cz - reach).max(0)..=(cz + reach).min(size.camps_z() - 1) {
            let from = self.camp_start[foe][((cx - reach).max(0) + z * size.camps_x()) as usize] as usize;
            let to = self.camp_start[foe][((cx + reach).min(size.camps_x() - 1) + z * size.camps_x() + 1) as usize] as usize;
            for &u in &self.camp_units[foe][from..to] {
                let p = self.position[u as usize];
                let (dx, dz) = ((p[0] - here[0]) as i64, (p[1] - here[1]) as i64);
                let square = dx * dx + dz * dz;
                let priority = if self.kind[i] == Kind::Rpg && self.kind[u as usize].infantry() { range * range } else { 0 };
                let score = priority + square + (((i as i64 * 31) ^ (u as i64 * 17)) & 63) * (1 << 20);
                if square < range * range && score < least && (indirect || self.ground.sees(here, p)) {
                    least = score;
                    best = u;
                }
            }
        }
        best
    }

    fn fire_vehicle(&mut self, i: usize, target: u16, point: [i32; 2], away: i64) {
        let (reload, damage, accuracy) = match self.kind[i] {
            Kind::HalfTrack => (5, 22, 75),
            Kind::Tank => (38, 175, 88),
            Kind::Artillery => (76, 210, 100),
            _ => unreachable!(),
        };
        self.reload[i] = reload;
        self.kick[i] = if self.kind[i] == Kind::HalfTrack { 2 } else { 4 };
        let hit = target & SITE != 0 || self.chance(100) < accuracy;
        let from = i as u16;
        if self.kind[i] == Kind::Artillery {
            self.launch(from, point, away, damage);
        } else {
            self.events.push(Event::Shot { from, to: target, hit });
            if hit {
                self.hits.push(Hit { due: self.tick + 1 + (away / BULLET as i64) as u64, to: target, from, harm: damage });
            }
        }
    }

    fn shoot(&mut self) {
        self.encamp();
        self.inspire();
        let walls = self.base.board.sites.iter().any(|s| matches!(s.make, Make::Wall | Make::Barricade) && s.alive());
        for i in 0..self.position.len() {
            self.kick[i] = self.kick[i].saturating_sub(1);
            let bonus = self.tick.is_multiple_of(4) && self.base.board.inspired.get(i) == Some(&true);
            self.reload[i] = self.reload[i].saturating_sub(1 + bonus as u8);
            if !self.alive[i] { continue; }
            let kind = self.kind[i];
            let ant = self.army_of[i] == 1 && self.base.board.swarm.is_some();
            let rank = self.rank(i);
            let range = match kind {
                _ if ant && rank.ranged => (24 * ONE) as i64,
                // Keep bites near the mandibles, within the local trail width.
                _ if ant => ((1 + (2 << rank.bug_size())) * ONE) as i64,
                k if k.infantry() => (k.infantry_range() * ONE) as i64,
                Kind::HalfTrack => 36 * ONE as i64,
                Kind::Tank => 48 * ONE as i64,
                Kind::Artillery => 80 * ONE as i64,
                _ => continue,
            };
            let range = if ant { range } else { rank.range(range as i32) as i64 };
            let indirect = matches!(kind, Kind::Artillery | Kind::Grenadier | Kind::Mortar);
            let turn = self.tick + i as u64;
            let mut target = self.target[i];
            if target != ALONE {
                let a = self.position[i];
                let far = |b: [i32; 2]| length((a[0] - b[0]) as i64, (a[1] - b[1]) as i64) > range + if ant { 0 } else { 2 * ONE as i64 };
                if self.aimed(&self.position, a, target).is_none_or(far) {
                    target = ALONE;
                }
            }
            if (target == ALONE && turn.is_multiple_of(5)) || turn.is_multiple_of(40) {
                target = self.spot(i, range, indirect);
                if target == ALONE && self.based {
                    target = self.besiege(self.position[i], self.army_of[i], range, indirect);
                }
            }
            self.target[i] = target;
            if target == ALONE || self.reload[i] > 0 {
                continue;
            }
            let a = self.position[i];
            let Some(b) = self.aimed(&self.position, a, target) else { continue };
            // A wall can cut off an existing target between acquisition checks.
            if (walls || rank.ranged) && !indirect {
                let sight = if target & SITE == 0 { b } else {
                    self.base.board.sites[(target & !SITE) as usize].edge(a, 4 * ONE)
                };
                if !self.ground.sees(a, sight) {
                    self.target[i] = ALONE;
                    continue;
                }
            }
            let (dx, dz) = ((b[0] - a[0]) as i64, (b[1] - a[1]) as i64);
            let look = unit(dx, dz);
            if look[0] * self.facing[i][0] + look[1] * self.facing[i][1] < 950 * ONE {
                continue;
            }
            let away = length(dx, dz);
            if ant {
                let bug = self.base.bugs[i];
                let reload = if rank.ranged { 24 } else { 15 };
                self.reload[i] = (reload * 100 / (100 + 35 * rank.stacks(Perk::RapidFire))) as u8;
                let mut due = self.tick + 1;
                if rank.ranged {
                    due += (away / SPIT as i64) as u64;
                    self.events.push(Event::Shot { from: i as u16, to: target, hit: true });
                }
                self.hits.push(Hit { due, to: target, from: i as u16,
                    harm: (if target & SITE != 0 { bug.siege } else { bug.bite }) << rank.level });
                continue;
            }
            let first = self.hits.len();
            for _ in 0..=rank.stacks(Perk::DualWield) {
                if kind.specialist() {
                    self.fire_specialist(i, target, b, away);
                } else if !kind.infantry() {
                    self.fire_vehicle(i, target, b, away);
                } else {
                    self.fire_rifle(i, target, away);
                }
                self.pellets(i, b, range, 4 * rank.stacks(Perk::Shotgun));
            }
            let rapid = rank.stacks(Perk::RapidFire);
            self.reload[i] = (self.reload[i] as i32 * 100 / (100 + 35 * rapid)).max(1) as u8;
            self.special_ammo(first);
        }
    }

    fn fire_rifle(&mut self, i: usize, target: u16, away: i64) {
        let walking = length(self.velocity[i][0] as i64, self.velocity[i][1] as i64) > 150;
        let odds = (72 - away / ONE as i64) / if walking { 2 } else { 1 };
        let odds = if self.base.board.swarm.is_some() { (odds + 18 * self.rank(i).stacks(Perk::Sniper) as i64).clamp(25, 99) } else { odds };
        let hit = (self.chance(100) as i64) < odds || target & SITE != 0;
        self.reload[i] = 26 + self.chance(18) as u8;
        self.kick[i] = KICK;
        if hit {
            let harm = 25 + self.chance(26) as i32;
            self.hits.push(Hit { due: self.tick + 1 + (away / BULLET as i64) as u64, to: target, from: i as u16, harm });
        }
        self.events.push(Event::Shot { from: i as u16, to: target, hit });
    }

    fn quarry(&mut self, s: usize) -> Option<(usize, [i32; 2])> {
        if !self.fight || self.chance(3) == 0 {
            return None;
        }
        let foe = 1 - self.army_of[self.squads[s].first];
        let from = self.chance(self.position.len() as u64);
        let n = self.position.len();
        let prey = (0..n).map(|k| (from + k) % n).find(|&u| self.alive[u] && self.army_of[u] == foe)?;
        let goal = self.open_spot(self.position[prey], 2 * ONE);
        Some((self.nearest(goal), goal))
    }

    fn wander(&mut self) {
        for s in 0..self.squads.len() {
            let squad = &self.squads[s];
            if squad.held || squad.members == 0 {
                continue;
            }
            if squad.wait > 0 {
                self.squads[s].wait -= 1;
                continue;
            }
            let centre = squad.first + squad.count / 2;
            let Some(guide) = (centre..squad.first + squad.count).chain(squad.first..centre).find(|&i| self.squad_of[i] == s as u16) else { continue };
            let lead = self.position[guide];
            let gap = length((squad.goal[0] - lead[0]) as i64, (squad.goal[1] - lead[1]) as i64);
            if gap > 14 * ONE as i64 && !self.tick.is_multiple_of(900) {
                continue;
            }
            let mut found = self.quarry(s);
            for _ in 0..8 {
                if found.is_some() {
                    break;
                }
                let pick = self.chance(WAYPOINTS as u64);
                let shift = [self.chance(41) as i32 - 20, self.chance(31) as i32 - 15];
                let base = self.fields[pick].goal;
                let goal = self.open_spot([base[0] + shift[0] * ONE, base[1] + shift[1] * ONE], ROOM);
                let taken = |(o, q): (usize, &Squad)| o != s && length((q.goal[0] - goal[0]) as i64, (q.goal[1] - goal[1]) as i64) < APART;
                if !self.squads.iter().enumerate().any(taken) {
                    found = Some((pick, goal));
                    break;
                }
            }
            let (pick, goal) = match found {
                Some(new) => new,
                None => {
                    let other = self.chance(self.squads.len() as u64);
                    if self.squads[other].held || other == s {
                        self.squads[s].wait = 5;
                        continue;
                    }
                    let theirs = (self.squads[other].field, self.squads[other].goal);
                    let (field, goal) = (self.squads[s].field, self.squads[s].goal);
                    self.squads[other].field = field;
                    self.squads[other].goal = goal;
                    self.muster(other);
                    theirs
                }
            };
            let facing = unit((goal[0] - lead[0]) as i64, (goal[1] - lead[1]) as i64);
            let pause = 20 + self.chance(50) as u32;
            let squad = &mut self.squads[s];
            squad.field = pick;
            squad.goal = goal;
            if facing != [0, 0] {
                squad.facing = facing;
            }
            squad.wait = pause;
            self.muster(s);
        }
    }

    fn sort(&mut self) {
        let size = self.ground.size;
        self.bins.fill(0);
        for (p, alive) in self.position.iter().zip(&self.alive) {
            if *alive {
                let (x, z) = bin(size, *p);
                self.bins[(x + z * size.bins_x()) as usize] += 1;
            }
        }
        let mut sum = 0;
        for b in &mut self.bins {
            sum += *b;
            *b = sum;
        }
        for i in (0..self.position.len()).rev().filter(|&i| self.alive[i]) {
            let (x, z) = bin(size, self.position[i]);
            let b = &mut self.bins[(x + z * size.bins_x()) as usize];
            *b -= 1;
            self.sorted[*b as usize] = i as u32;
            self.packed[*b as usize] = self.position[i];
            self.rest_packed[*b as usize] = self.rest[i];
        }
    }

    pub fn step(&mut self, orders: &[Order]) {
        let size = self.ground.size;
        self.tick += 1;
        for order in orders {
            if let Some(s) = &self.base.board.swarm {
                if order.army >= s.players { continue; }
                self.base.board.focus_player(order.army);
            }
            self.command(order);
        }
        self.base.board.focus_player(0);
        self.events.clear();
        let impacts = self.hits.len();
        self.land_shells();
        self.special_ammo(impacts);
        self.hurt();
        if self.base.board.swarm.is_some() { self.regenerate(); }
        self.wander();
        if self.fight {
            self.shoot();
        }
        if self.based {
            self.manage();
        }
        self.sort();
        std::mem::swap(&mut self.previous, &mut self.position);
        let mut resting = std::mem::take(&mut self.rest_next);
        let one = ONE as i64;
        for i in 0..self.previous.len() {
            let here = self.previous[i];
            if !self.alive[i] {
                self.position[i] = here;
                continue;
            }
            if self.settle[i] > 0 {
                self.settle[i] -= 1;
                self.aim[i] = here;
            }
            let aim = self.aim[i];
            let (ax, az) = ((aim[0] - here[0]) as i64, (aim[1] - here[1]) as i64);
            let far = length(ax, az);
            let field = &self.fields[self.route[i] as usize];
            // Swarms follow the whole trail. Periodic straight-line shortcuts
            // toward the HQ would steer them into the inside of every bend.
            let ant = self.army_of[i] == 1 && self.base.board.swarm.is_some();
            if ant {
                self.base.bugs[i].check_progress(self.tick + i as u64, here, self.target[i] == ALONE && far > 12 * one && self.glued[i] == 0);
                self.blind[i] = 1;
            } else if self.blind[i] > 0 {
                self.blind[i] -= 1;
            } else if (self.tick + i as u64).is_multiple_of(4) && !self.ground.direct_route(here, aim) {
                self.blind[i] = 8;
            }
            let clear = self.blind[i] == 0;
            let mut wish = [0; 2];
            let way = length((field.goal[0] - here[0]) as i64, (field.goal[1] - here[1]) as i64);
            if !clear && way > 12 * one {
                wish = field.direction(here);
                if ant && way > 22 * one && self.base.bugs[i].squeeze == 0 {
                    wish = self.ground.swarm_direction(here, wish, self.base.bugs[i].lane);
                }
            }
            if wish == [0, 0] && far > one / 3 {
                wish = unit(ax, az);
            }
            let foe = self.target[i];
            let truck = !self.kind[i].infantry();
            let top = match self.kind[i] {
                _ if ant => {
                    let bug = self.base.bugs[i];
                    let dash = bug.dashing(self.tick) && foe == ALONE && self.glued[i] == 0;
                    self.rank(i).speed(bug.speed) * if dash { 3 } else { 1 }
                }
                Kind::Mortar => SPEED * 3 / 4,
                k if k.infantry() => SPEED,
                Kind::Tank => 375,
                Kind::Artillery => 295,
                _ => DRIVE,
            };
            let top = if !ant && self.base.board.swarm.is_some() { self.rank(i).speed(top) } else { top };
            let top = if self.glued[i] > 0 {
                self.glued[i] -= 1;
                top / 4
            } else { top };
            let stand = self.bold[i] && foe != ALONE;
            if stand {
                wish = [0, 0];
            }
            let pace = if far > NEAR { top as i64 } else { (far / 4).min(top as i64) };
            let pace = if ant { pace } else { pace * (960 + (i as i64 * 37) % 128) / one };

            let (bx, bz) = bin(size, here);
            let mut push = [0i64; 2];
            let mut walls = [[0i32; 2]; 8];
            let mut wall_count = 0;
            // Reserve more room between large bodies, bounded by the trail width.
            let radius = |u: usize| 1600 << self.rank(u).bug_size();
            let reach = if ant { 5 } else { 1 };
            let mut pack = 0i64;
            let mut neighbors = 0i64;
            for z in (bz - reach).max(0)..=(bz + reach).min(size.bins_z() - 1) {
                let from = self.bins[((bx - reach).max(0) + z * size.bins_x()) as usize] as usize;
                let to = self.bins[((bx + reach).min(size.bins_x() - 1) + z * size.bins_x() + 1) as usize] as usize;
                for k in from..to {
                    let (dx, dz) = (here[0] - self.packed[k][0], here[1] - self.packed[k][1]);
                    let other = self.sorted[k] as usize;
                    let spacing = if ant && self.army_of[other] == 1 {
                        // Keep packs together along the route without pulling
                        // them sideways off their chosen paths or into walls.
                        if other != i && !stand && way > 25 * one && dx.abs() < 14*ONE && dz.abs() < 14*ONE {
                            let forward = (dx as i64 * wish[0] as i64 + dz as i64 * wish[1] as i64) / one;
                            let relative = (self.base.bugs[other].speed - top) as i64;
                            pack += relative/2 - forward/65;
                            neighbors += 1;
                        }
                        if self.base.bugs[i].squeeze > 0 { SPACING } else { radius(i) + radius(other) }
                    } else if self.rest_packed[k] == self.rest[i] { SPACING } else { SQUEEZE };
                    if dx.abs() >= spacing || dz.abs() >= spacing {
                        continue;
                    }
                    let square = dx * dx + dz * dz;
                    if square >= spacing * spacing || self.sorted[k] as usize == i {
                        continue;
                    }
                    if square == 0 {
                        push[0] += if (i as u32) < self.sorted[k] { 300 } else { -300 };
                        continue;
                    }
                    let d = (square as u32).isqrt() as i64;
                    let gap = spacing as i64 - d;
                    let depth = gap + gap * gap * 3 / spacing as i64;
                    if gap > TOUCH && wall_count < walls.len() {
                        walls[wall_count] = [(dx as i64 * one / d) as i32, (dz as i64 * one / d) as i32];
                        wall_count += 1;
                    }
                    push[0] += dx as i64 * depth / d;
                    push[1] += dz as i64 * depth / d;
                }
            }
            let vehicles = self.base.trucks.iter().map(|t| t.unit()).chain(self.base.board.builder.iter().flatten().copied()).chain(self.base.armor.iter().copied());
            for vehicle in vehicles {
                let u = vehicle as usize;
                let there = self.previous[u];
                let (dx, dz) = ((here[0] - there[0]) as i64, (here[1] - there[1]) as i64);
                let berth = if truck { BERTH as i64 * 3 / 2 } else { BERTH as i64 };
                if u == i || dx.abs() >= berth || dz.abs() >= berth {
                    continue;
                }
                let d = length(dx, dz).max(1);
                if d < berth {
                    let depth = (berth - d) / if truck { 4 } else { 1 };
                    push[0] += (dx - dz / 4) * depth / d;
                    push[1] += (dz + dx / 4) * depth / d;
                }
            }
            if truck {
                push = push.map(|p| p / 2);
                wall_count = 0;
            }
            let pace = if neighbors > 0 {
                pace + (pack / neighbors).clamp(-pace/3, pace/3)
            } else { pace };
            let want = [wish[0] as i64 * pace / one, wish[1] as i64 * pace / one];
            let old = self.velocity[i];
            let against = (push[0] * wish[0] as i64 + push[1] * wish[1] as i64) / one;
            let give = (one + against * 2).clamp(one / 8, one);
            let keep = [(old[0] as i64 * 2 + want[0] * give / one) / 3, (old[1] as i64 * 2 + want[1] * give / one) / 3];
            let aside = if against < 0 { [-push[1] / 3, push[0] / 3] } else { [0, 0] };
            let mut v = [keep[0] + (push[0] + aside[0]) / 2, keep[1] + (push[1] + aside[1]) / 2];
            for _ in 0..2 {
                for n in &walls[..wall_count] {
                    let (nx, nz) = (n[0] as i64, n[1] as i64);
                    let into = (v[0] * nx + v[1] * nz) / one;
                    if into < 0 {
                        v = [v[0] - nx * into / one, v[1] - nz * into / one];
                    }
                }
            }
            let speed = length(v[0], v[1]);
            let most = if ant { (top as i64 * 3 / 2).min(2*one - 1) } else { top as i64 * 3 / 2 };
            if speed > most {
                v = [v[0] * most / speed, v[1] * most / speed];
            }
            let mut there = [here[0] + v[0] as i32, here[1] + v[1] as i32];
            if !self.ground.open(here) {
                let mut out = field.direction(here);
                if out == [0, 0] {
                    let p = self.open_spot(here, 0);
                    out = unit((p[0] - here[0]) as i64, (p[1] - here[1]) as i64);
                }
                there = [here[0] + out[0] * SPEED / (2 * ONE), here[1] + out[1] * SPEED / (2 * ONE)];
            } else if !self.ground.open(there) {
                self.blind[i] = 40;
                if self.ground.open([there[0], here[1]]) {
                    there[1] = here[1];
                } else if self.ground.open([here[0], there[1]]) {
                    there[0] = here[0];
                } else {
                    there = here;
                }
            }
            let moved = [there[0] - here[0], there[1] - here[1]];
            self.position[i] = there;
            resting[i] = stand || far < 3 * one / 2;
            self.velocity[i] = keep.map(|k| k as i32);

            let travelled = length(moved[0] as i64, moved[1] as i64) as i32;
            let look = if travelled > 90 && far > one && !stand { unit(moved[0] as i64, moved[1] as i64) } else if let Some(p) = self.aimed(&self.previous, here, foe) {
                unit((p[0] - here[0]) as i64, (p[1] - here[1]) as i64)
            } else {
                self.front[i]
            };
            let was = self.facing[i];
            self.facing_before[i] = was;
            let agree = (was[0] * look[0] + was[1] * look[1]) / ONE;
            let bend = if agree < -900 { [-was[1], was[0]] } else { look };
            let turned = unit((was[0] * 3 + bend[0]) as i64, (was[1] * 3 + bend[1]) as i64);
            self.facing[i] = if turned == [0, 0] { was } else { turned };

            if self.kind[i] == Kind::Tank {
                let aim = self.aimed(&self.previous, here, foe).map(|p|
                    unit((p[0] - here[0]) as i64, (p[1] - here[1]) as i64)
                ).filter(|v| *v != [0, 0]).unwrap_or(self.facing[i]);
                self.motion[i].turn_gun(was, aim);
            } else if !ant && self.kind[i].infantry() {
                self.motion[i].drill(self.kind[i], foe != ALONE, self.kick[i] == KICK, self.reload[i]);
            }

            let s = self.stride[i][1];
            self.stride[i] = [s & 2047, (s & 2047) + travelled.min(500)];
            let g = self.gait[i][1];
            let lively = (travelled * 255 / 300).min(255);
            self.gait[i] = [g, g + (lively - g) / 4 + (lively - g).signum()];
            self.gait[i][1] = self.gait[i][1].clamp(0, 255);
        }
        self.rest_next = std::mem::replace(&mut self.rest, resting);
    }

    pub fn view(&self, out: &mut Vec<UnitView>) {
        out.clear();
        let place = |p: [i32; 2]| p.map(|v| v as f32 / ONE as f32);
        out.extend((0..self.position.len()).map(|i| UnitView {
            from: place(self.previous[i]),
            to: place(self.position[i]),
            facing_from: self.facing_before[i].map(|v| (v * 31) as i16),
            facing_to: self.facing[i].map(|v| (v * 31) as i16),
            stride: self.stride[i].map(|v| v as u16),
            gait: self.gait[i].map(|v| v as u8),
            army: self.army_of[i],
            ready: self.motion[i].ready,
            act: self.motion[i].act,
            gun: self.motion[i].gun,
            figure: match self.kind[i] {
                _ if !self.alive[i] => FALLEN,
                // Species use codes 2..4. Keep bodies within the trail width
                // after the second doubling, while combat ranks keep growing.
                _ if self.army_of[i] == 1 && self.base.board.swarm.is_some() => {
                    (2 + self.base.bugs[i].species) | (self.rank(i).bug_size() << 4)
                }
                Kind::Soldier => (i * 7 % 5 < 2) as u8 | self.kick[i] << 4,
                Kind::Dozer => 10,
                Kind::HalfTrack => 11 | self.kick[i] << 4,
                Kind::Tank => 12 | self.kick[i] << 4,
                Kind::Artillery => 13 | self.kick[i] << 4,
                Kind::Medic => 14,
                Kind::Truck => 8 + (self.load_of(i) > 0) as u8,
                // High bit marks specialist meshes. Bits 4..6 still carry recoil.
                kind => 0x80 | (kind as u8 - Kind::Sniper as u8) | self.kick[i] << 4,
            },
        }));
    }

    pub fn checksum(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64 ^ self.tick ^ self.random;
        let mut add = |v: i32| h = (h ^ v as u32 as u64).wrapping_mul(0x0100_0000_01b3);
        for list in [&self.position, &self.velocity, &self.facing, &self.aim] {
            for p in list {
                add(p[0]);
                add(p[1]);
            }
        }
        for v in &self.health {
            add(*v);
        }
        for (i, &ticks) in self.glued.iter().enumerate() {
            if ticks != 0 { add(i as i32); add(ticks as i32); }
        }
        self.tally_shells(&mut add);
        if self.based {
            self.tally(&mut add);
        }
        h
    }
}
