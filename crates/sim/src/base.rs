use crate::*;
#[path = "survival.rs"]
mod survival;
pub use survival::{Arena, Difficulty, Swarm};
use survival::Bug;

pub const SITE: u16 = 0x8000;
pub const CAP: usize = 500;
pub const QUEUE: usize = 10;
pub const LOAD: i32 = 24;
pub const REACH: i32 = 48 * ONE;
const START: i32 = 400;
const HEAP: i32 = 4000;
pub const SCRAP: i32 = 8;
pub const MERGE: i32 = 9 * ONE;
const GULP: i32 = 2;
const LOADING: u16 = 36;
const UNLOADING: u16 = 16;

#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum Make {
    Quarters,
    Barracks,
    Depot,
    Tower,
    VehicleDepot,
    Wall,
    Pillbox,
    Barricade,
    Spikes,
    Glue,
    Mine,
    HeavyMine,
}

pub struct Plan {
    pub name: &'static str,
    pub cost: i32,
    pub half: [i32; 2],
    pub health: i32,
    pub ticks: i32,
}

impl Make {
    pub const ALL: [Make; 12] = [Make::Quarters, Make::Barracks, Make::Depot, Make::Tower, Make::VehicleDepot, Make::Wall,
        Make::Pillbox, Make::Barricade, Make::Spikes, Make::Glue, Make::Mine, Make::HeavyMine];

    pub fn walkable(self) -> bool {
        matches!(self, Self::Spikes | Self::Glue | Self::Mine | Self::HeavyMine)
    }

    pub fn outpost(self) -> bool {
        !self.walkable() && !matches!(self, Self::Wall | Self::Barricade)
    }

    pub fn from(n: u8) -> Option<Make> {
        Self::ALL.get(n as usize).copied()
    }

    pub fn plan(self) -> Plan {
        let plan = |name, cost, x, z, health, ticks| Plan { name, cost, half: [x * ONE / 2, z * ONE / 2], health, ticks };
        match self {
            Make::Quarters => plan("Headquarters", 800, 28, 28, 12000, 900),
            Make::Barracks => plan("Barracks", 200, 12, 9, 6000, 300),
            Make::Depot => plan("Depot", 150, 9, 9, 4000, 240),
            Make::VehicleDepot => plan("Vehicle Depot", 300, 14, 13, 6500, 400),
            Make::Wall => Plan {
                name: "Wall", cost: 12, half: [WALL_STEP / 2; 2], health: 900, ticks: 40,
            },
            Make::Pillbox => plan("Pillbox", 160, 8, 8, 4800, 240),
            Make::Barricade => plan("Barricade", 35, 8, 3, 2400, 70),
            Make::Spikes => plan("Spikes", 35, 5, 5, 500, 50),
            Make::Glue => plan("Glue trap", 25, 5, 5, 350, 40),
            Make::Mine => plan("Mine", 30, 3, 3, 100, 35),
            Make::HeavyMine => plan("AT mine", 55, 4, 4, 150, 55),
            Make::Tower => plan("Tower", 120, 5, 5, 3500, 200),
        }
    }

    pub fn trains(self) -> Option<Kind> {
        match self {
            Make::Quarters => Some(Kind::Truck),
            Make::Barracks => Some(Kind::Soldier),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum Kind {
    Soldier,
    Truck,
    Dozer,
    HalfTrack,
    Tank,
    Artillery,
    Medic,
    Sniper,
    MachineGunner,
    Flamethrower,
    Grenadier,
    Rpg,
    FieldMedic,
    Sergeant,
    Mortar,
}

impl Kind {
    pub const ARMOR: [Self; 4] = [Self::HalfTrack, Self::Tank, Self::Artillery, Self::Medic];

    pub fn name(self) -> &'static str {
        match self {
            Self::HalfTrack => "Half-track",
            Self::Tank => "Tank",
            Self::Artillery => "Artillery",
            Self::Medic => "Medic",
            Self::Sniper => "Sniper",
            Self::MachineGunner => "Machine Gunner",
            Self::Flamethrower => "Flamethrower",
            Self::Grenadier => "Grenadier",
            Self::Rpg => "RPG",
            Self::FieldMedic => "Field Medic",
            Self::Sergeant => "Sergeant",
            Self::Mortar => "Mortar",
            Self::Truck => "Truck",
            Self::Dozer => "Bulldozer",
            Self::Soldier => "Soldier",
        }
    }

    pub fn cost(self) -> i32 {
        match self {
            Kind::Soldier => 20,
            Kind::Sniper => 55,
            Kind::MachineGunner => 45,
            Kind::Flamethrower => 45,
            Kind::Grenadier => 50,
            Kind::Rpg => 65,
            Kind::FieldMedic => 40,
            Kind::Sergeant => 60,
            Kind::Mortar => 90,
            Kind::Truck => 80,
            Kind::Dozer => 0,
            Kind::HalfTrack => 90,
            Kind::Tank => 180,
            Kind::Artillery => 220,
            Kind::Medic => 120,
        }
    }

    pub fn ticks(self) -> i32 {
        match self {
            Kind::Soldier => 50,
            Kind::Sniper => 100,
            Kind::MachineGunner => 80,
            Kind::Flamethrower => 80,
            Kind::Grenadier => 100,
            Kind::Rpg => 120,
            Kind::FieldMedic => 80,
            Kind::Sergeant => 120,
            Kind::Mortar => 160,
            Kind::Truck => 140,
            Kind::Dozer => 15 * TICKS_PER_SECOND as i32,
            Kind::HalfTrack => 160,
            Kind::Tank => 280,
            Kind::Artillery => 360,
            Kind::Medic => 10 * TICKS_PER_SECOND as i32,
        }
    }

    pub fn health(self) -> i32 {
        match self {
            k if k.infantry() => HEALTH,
            Kind::Truck => 400,
            Kind::Dozer => 600,
            Kind::HalfTrack => 440,
            Kind::Tank => 1050,
            Kind::Artillery => 360,
            Kind::Medic => 320,
            _ => unreachable!(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum TowerWeapon {
    Flamethrower,
    MachineGun,
    Sniper,
}

impl TowerWeapon {
    pub const ALL: [Self; 3] = [Self::Flamethrower, Self::MachineGun, Self::Sniper];

    pub fn cost(self) -> i32 {
        match self {
            Self::Flamethrower => 90,
            Self::MachineGun => 120,
            Self::Sniper => 150,
        }
    }

    pub fn range(self) -> i32 {
        match self {
            Self::Flamethrower => RIFLE_RANGE_CM,
            Self::MachineGun => 42,
            Self::Sniper => 72,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub make: Make,
    pub army: u8,
    pub owner: u8,
    buyers: [u8; QUEUE],
    pub at: [i32; 2],
    pub health: i32,
    pub built: i32,
    pub queue: u8,
    orders: [Kind; QUEUE],
    pub progress: i32,
    pub rally: Option<[i32; 2]>,
    pub weapon: Option<TowerWeapon>,
    pub upgrade: Option<TowerWeapon>,
    pub upgrade_left: u32,
    pub rank: Rank,
    pub(crate) reload: u8,
    pub(crate) sent: u32,
}

impl Site {
    pub const REFIT: u32 = 4 * TICKS_PER_SECOND;

    pub fn ranks_up(&self) -> bool {
        matches!(self.make, Make::Tower | Make::Pillbox | Make::Spikes | Make::Glue | Make::Wall | Make::Barricade)
    }

    pub fn max_health(&self) -> i32 {
        self.rank.boosted(self.make.plan().health, 25)
    }

    pub fn production(&self) -> &[Kind] {
        &self.orders[..self.queue as usize]
    }

    pub fn alive(&self) -> bool {
        self.health > 0
    }

    pub fn door(&self) -> [i32; 2] {
        let side = if self.army == 0 { 1 } else { -1 };
        [self.at[0] + side * (self.make.plan().half[0] + 3 * ONE), self.at[1]]
    }

    pub fn ready(&self) -> bool {
        self.alive() && self.built >= self.make.plan().ticks
    }

    pub fn can_upgrade(&self, weapon: TowerWeapon, plastic: i32) -> bool {
        self.make == Make::Tower && self.ready() && self.upgrade.is_none() && self.weapon != Some(weapon) && plastic >= weapon.cost()
    }

    pub fn tower_range_for(&self, weapon: TowerWeapon) -> i32 {
        (self.rank.range(weapon.range() * ONE) + ONE / 2) / ONE
    }

    pub fn tower_range(&self) -> i32 {
        if let Some(weapon) = self.weapon { return self.tower_range_for(weapon); }
        let range = if self.make == Make::Pillbox { 34 } else { 40 };
        (self.rank.range(range * ONE) + ONE / 2) / ONE
    }

    pub fn edge(&self, from: [i32; 2], out: i32) -> [i32; 2] {
        let half = self.make.plan().half;
        let (dx, dz) = (from[0] - self.at[0], from[1] - self.at[1]);
        let (cx, cz) = (dx.clamp(-half[0], half[0]), dz.clamp(-half[1], half[1]));
        let away = unit((dx - cx) as i64, (dz - cz) as i64);
        [self.at[0] + cx + away[0] * (out / ONE), self.at[1] + cz + away[1] * (out / ONE)]
    }

    fn obstacle(&self) -> Obstacle {
        // Ground adds 1.5 cm clearance and samples on a 2 cm grid. Leave a
        // traversable cell when one 3.5 cm section is destroyed, even off-center.
        let half = if self.make == Make::Wall { [ONE; 2] } else { self.make.plan().half };
        Obstacle::Rect { x: self.at[0], z: self.at[1], half_x: half[0], half_z: half[1], cos: ONE, sin: 0 }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Pile {
    pub at: [i32; 2],
    pub amount: i32,
    pub full: i32,
    pub scrap: bool,
    pub mix: [i32; 2],
}

impl Pile {
    pub const RADIUS: i32 = 5 * ONE;

    fn reach(&self) -> i32 {
        if self.scrap { ONE } else { Self::RADIUS + 3 * ONE }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Job {
    Look,
    Going,
    Loading(u16),
    Returning,
    Unloading(Delivery),
    Parked,
}

pub(crate) struct Truck {
    unit: u16,
    job: Job,
    pile: Option<usize>,
    load: i32,
    mix: [i32; 2],
    assigned: Option<usize>,
    since: u32,
}

/// A truck carrying melted plastic, including partial loads between pools.
#[derive(Clone, Copy)]
pub struct Salvage {
    pub unit: u16,
    pub mix: [i32; 2],
    pub amount: i32,
}

/// Render snapshot while the truck is collecting bricks or melted plastic.
#[derive(Clone, Copy)]
pub struct Pickup {
    pub unit: u16,
    pub pile: usize,
    left: u16,
}

impl Pickup {
    pub fn progress(&self, blend: f32) -> f32 {
        (f32::from(LOADING - self.left) + blend) / f32::from(LOADING + 1)
    }
}

/// Render snapshot of an in-progress transfer, before the load is credited.
#[derive(Clone, Copy, PartialEq)]
pub struct Delivery {
    pub unit: u16,
    pub site: usize,
    pub approach: [i32; 2],
    left: u16,
}

impl Delivery {
    pub fn progress(&self, blend: f32) -> f32 {
        (f32::from(UNLOADING - self.left) + blend) / f32::from(UNLOADING + 1)
    }
}

#[derive(Clone, Default)]
pub struct Board {
    pub swarm: Option<Swarm>,
    pub inspired: Vec<bool>,
    pub pickups: Vec<Pickup>,
    pub salvage: Vec<Salvage>,
    pub deliveries: Vec<Delivery>,
    pub size: MapSize,
    pub plastic: [i32; 2],
    pub sites: Vec<Site>,
    pub piles: Vec<Pile>,
    pub count: [usize; 2],
    pub over: Option<u8>,
    pub builder: [Option<u16>; 2],
    pub project: [Option<u16>; 2],
    pub replacement: [i32; 2],
}

impl Board {
    // Site indices are permanent, so losing a completed HQ never resets the opening.
    pub fn opening(&self, army: u8) -> bool {
        self.sites.iter().find(|s| s.army == army).is_none_or(|s| s.built < Make::Quarters.plan().ticks)
    }

    pub fn first_hq(&self, army: u8) -> bool {
        self.builder[army as usize].is_some() && !self.sites.iter().any(|s| s.army == army)
    }

    pub fn build_cost(&self, army: u8, make: Make) -> Option<i32> {
        self.builder[army as usize]?;
        if self.opening(army) {
            return (make == Make::Quarters && self.first_hq(army)).then_some(0);
        }
        Some(make.plan().cost)
    }
}

#[derive(Default)]
pub(crate) struct Base {
    pub board: Board,
    // Ant slots are reused between waves. Levels are indexed by unit id.
    pub ant_slots: Vec<usize>,
    pub bugs: Vec<Bug>,
    pub ant_levels: Vec<u8>,
    pub trucks: Vec<Truck>,
    pub armor: Vec<u16>,
    pub specialists: Vec<u16>,
    fixed: Vec<Obstacle>,
    ai: [bool; 2],
    wave: [u32; 2],
    stale: Vec<usize>,
}

pub fn blocks(fixed: &[Obstacle], board: &Board) -> Vec<Obstacle> {
    let mut all = fixed.to_vec();
    all.extend(board.sites.iter().filter(|s| s.alive() && !s.make.walkable()).map(Site::obstacle));
    let whole = board.piles.iter().filter(|p| !p.scrap && p.amount > 0);
    all.extend(whole.map(|p| Obstacle::Circle { x: p.at[0], z: p.at[1], radius: Pile::RADIUS }));
    all
}

pub fn walk(fixed: &[Obstacle], board: &Board, site: &Site) -> Vec<[i32; 2]> {
    let Some(to) = site.rally else { return Vec::new() };
    let ground = Ground::new(&blocks(fixed, board), board.size);
    let near = |p: [i32; 2]| {
        let ring = |r: i32| [(0, 0), (0, -r), (r, 0), (0, r), (-r, 0), (r, r), (-r, r), (r, -r), (-r, -r)].map(|(x, z)| [p[0] + x * ONE, p[1] + z * ONE]);
        (0..40).flat_map(ring).find(|q| ground.open(*q)).unwrap_or(p)
    };
    let goal = near(to);
    let mut here = near(site.door());
    let field = Field::new(&ground, goal);
    let mut trail = vec![here];
    for _ in 0..600 * board.size.scale() {
        let (dx, dz) = ((goal[0] - here[0]) as i64, (goal[1] - here[1]) as i64);
        if length(dx, dz) <= ONE as i64 {
            break;
        }
        let way = if ground.direct_route(here, goal) { unit(dx, dz) } else { field.direction(here) };
        let next = [here[0] + way[0], here[1] + way[1]];
        if way == [0, 0] || !ground.open(next) {
            break;
        }
        here = next;
        trail.push(here);
    }
    trail.push(goal);
    trail
}

// Four studs, snapped to the nearest half centimeter on the simulation grid.
const WALL_STEP: i32 = 7 * ONE / 2;
const SITE_LIMIT: usize = 200;

pub struct WallPlan {
    pub sections: Vec<[i32; 2]>,
    pub valid: bool,
}

pub fn wall_plan(
    fixed: &[Obstacle], board: &Board, foes: impl Iterator<Item = [i32; 2]> + Clone,
    army: u8, start: [i32; 2], end: [i32; 2],
) -> WallPlan {
    let mut plan = WallPlan { sections: Vec::new(), valid: false };
    if army > 1 || [start, end].iter().any(|p|
        p[0].saturating_abs() > board.size.x() * ONE || p[1].saturating_abs() > board.size.z() * ONE
    ) { return plan; }
    let snap = |v: i32| (v + v.signum() * WALL_STEP / 2) / WALL_STEP;
    let mut cell = start.map(snap);
    let last = end.map(snap);
    let steps = [last[0] - cell[0], last[1] - cell[1]];
    let [dx, dz] = steps.map(i32::abs);
    let mut moved = [0, 0];
    loop {
        let at = cell.map(|v| v * WALL_STEP);
        if !board.sites.iter().any(|s| s.army == army && s.alive() && s.make == Make::Wall && s.at == at) {
            plan.sections.push(at);
        }
        if cell == last { break; }
        // Cross one grid edge at a time so diagonal walls have no corner gaps.
        // At exact corners reverse the step order on the return stroke.
        let crossing = (2 * moved[0] + 1) * dz - (2 * moved[1] + 1) * dx;
        let axis = usize::from(crossing > 0 || (crossing == 0 && steps[0] < 0));
        cell[axis] += steps[axis].signum();
        moved[axis] += 1;
    }
    let Some(cost) = board.build_cost(army, Make::Wall) else { return plan };
    plan.valid = !plan.sections.is_empty()
        && board.sites.len() + plan.sections.len() <= SITE_LIMIT
        && board.plastic[army as usize] >= cost * plan.sections.len() as i32
        && plan.sections.iter().all(|&at| fits(fixed, board, foes.clone(), army, Make::Wall, at));
    plan
}

pub fn fits(fixed: &[Obstacle], board: &Board, units: impl Iterator<Item = [i32; 2]>, army: u8, make: Make, at: [i32; 2]) -> bool {
    let half = make.plan().half;
    let room = if make.walkable() || make == Make::Barricade { ONE } else { 4 * ONE };
    if at[0].abs() + half[0] + room > board.size.x() * ONE || at[1].abs() + half[1] + room > board.size.z() * ONE {
        return false;
    }
    let near = |s: &Site| s.make.outpost() && s.army == army && s.ready() && (s.at[0] - at[0]).abs() < REACH && (s.at[1] - at[1]).abs() < REACH;
    if !(make == Make::Quarters && board.first_hq(army)) && !board.sites.iter().any(near) {
        return false;
    }
    let steps = 6;
    for i in 0..=steps {
        for k in 0..=steps {
            let p = [at[0] - half[0] + half[0] * 2 * i / steps, at[1] - half[1] + half[1] * 2 * k / steps];
            if fixed.iter().any(|o| o.covers(p[0], p[1], room)) {
                return false;
            }
            if board.piles.iter().any(|q| !q.scrap && length((q.at[0] - p[0]) as i64, (q.at[1] - p[1]) as i64) < (Pile::RADIUS + room * 2) as i64) {
                return false;
            }
        }
    }
    let apart = |s: &Site| {
        if s.make == Make::Wall && make == Make::Wall && s.army == army {
            return (s.at[0] - at[0]).abs() >= WALL_STEP || (s.at[1] - at[1]).abs() >= WALL_STEP;
        }
        let other = s.make.plan().half;
        // Friendly structures can share a tight perimeter. Retain the larger
        // buffer around terrain, resources, map edges and opposing bases.
        if s.army == army {
            return (s.at[0] - at[0]).abs() >= half[0] + other[0] + ONE
                || (s.at[1] - at[1]).abs() >= half[1] + other[1] + ONE;
        }
        (s.at[0] - at[0]).abs() > half[0] + other[0] + room || (s.at[1] - at[1]).abs() > half[1] + other[1] + room
    };
    if !board.sites.iter().filter(|s| s.alive()).all(apart) {
        return false;
    }
    let inside = |p: [i32; 2]| (p[0] - at[0]).abs() < half[0] + 2 * ONE && (p[1] - at[1]).abs() < half[1] + 2 * ONE;
    !units.into_iter().any(inside)
}

impl Truck {
    pub fn unit(&self) -> u16 {
        self.unit
    }
}

impl World {
    pub fn board(&self) -> &Board {
        &self.base.board
    }

    pub fn kind(&self, i: usize) -> Kind {
        self.kind[i]
    }

    pub(crate) fn found(&mut self, piles: &[[i32; 2]], homes: [[i32; 2]; 2], ai: [bool; 2]) {
        self.base.fixed = self.obstacles.clone();
        self.base.ai = ai;
        self.base.board.plastic = [START; 2];
        for p in piles {
            self.base.board.piles.push(Pile { at: *p, amount: HEAP, full: HEAP, scrap: false, mix: [0; 2] });
        }
        self.rebuild();
        for (side, at) in homes.into_iter().enumerate() {
            self.spawn(side as u8, Kind::Dozer, at).unwrap();
        }
    }

    fn rebuild(&mut self) {
        self.obstacles = blocks(&self.base.fixed, &self.base.board);
        let danger = std::mem::take(&mut self.ground.danger);
        self.ground = Ground::new(&self.obstacles, self.base.board.size);
        self.ground.danger = danger;
        self.base.stale = (WAYPOINTS..self.fields.len()).rev().filter(|&f| self.users[f] > 0).collect();
        self.blind.fill(0);
    }

    fn spawn(&mut self, army: u8, kind: Kind, at: [i32; 2]) -> Option<usize> {
        let i = self.position.len();
        if i >= MAX_UNITS {
            return None;
        }
        let at = self.open_spot(at, 0);
        let facing = [if army == 0 { ONE } else { -ONE }, 0];
        self.position.push(at);
        self.previous.push(at);
        self.velocity.push([0; 2]);
        self.facing.push(facing);
        self.facing_before.push(facing);
        self.stride.push([(i as i32 * 397) % 2048; 2]);
        self.gait.push([0; 2]);
        self.squad_of.push(ALONE);
        self.army_of.push(army);
        self.aim.push(at);
        self.front.push(facing);
        self.route.push(0);
        self.users[0] += 1;
        self.blind.push(0);
        self.settle.push(0);
        self.rest.push(true);
        self.rest_next.push(true);
        self.rest_packed.push(true);
        self.alive.push(true);
        self.health.push(kind.health());
        self.bold.push(false);
        self.target.push(ALONE);
        self.reload.push((i * 13 % 30) as u8);
        self.kick.push(0);
        self.motion.push(Default::default());
        self.glued.push(0);
        self.sorted.push(0);
        self.packed.push([0; 2]);
        for list in &mut self.camp_units {
            list.push(0);
        }
        self.kind.push(kind);
        if let Some(s) = &mut self.base.board.swarm {
            s.units.push(Rank { owner: s.player, ..Default::default() });
            self.base.bugs.push(Bug::default());
        }
        if kind.specialist() { self.base.specialists.push(i as u16); }
        if Kind::ARMOR.contains(&kind) { self.base.armor.push(i as u16); }
        self.base.board.count[army as usize] += 1;
        if kind == Kind::Dozer {
            self.base.board.builder[army as usize] = Some(i as u16);
        }
        if kind == Kind::Truck {
            self.base.trucks.push(Truck { unit: i as u16, job: Job::Look, pile: None, load: 0, mix: [0; 2], assigned: None, since: 0 });
        }
        Some(i)
    }

    pub(crate) fn load_of(&self, i: usize) -> i32 {
        self.base.trucks.iter().find(|t| t.unit as usize == i).map_or(0, |t| t.load)
    }

    fn site(&self, n: u16, army: u8) -> Option<usize> {
        let n = n as usize;
        if !self.base.board.controls_site(n) { return None; }
        self.base.board.sites.get(n).filter(|s| s.army == army && s.alive()).map(|_| n)
    }

    pub(crate) fn decree(&mut self, army: u8, act: Act, units: &[u16]) {
        if !self.based || army > 1 {
            return;
        }
        let purse = army as usize;
        let owner = self.base.board.player();
        let commands_builder = self.base.board.builder[purse].is_some_and(|u| units.contains(&u));
        match act {
            Act::Work { site } => {
                if commands_builder && let Some(n) = self.site(site, army) && !self.base.board.sites[n].ready() {
                    self.assign_project(purse, Some(site));
                }
            }
            Act::Build { .. } | Act::Wall { .. } => {
                if !commands_builder { return; }
                let living = (0..self.position.len()).filter(|&i| self.alive[i] && self.army_of[i] != army).map(|i| self.position[i]);
                let (make, positions) = match act {
                    Act::Wall { start, end } => {
                        let plan = wall_plan(&self.base.fixed, &self.base.board, living, army, start, end);
                        if !plan.valid { return; }
                        (Make::Wall, plan.sections)
                    }
                    Act::Build { make, x, z } => {
                        let Some(make) = Make::from(make) else { return };
                        if make == Make::Wall || x.saturating_abs() >= self.ground.size.x() * ONE
                            || z.saturating_abs() >= self.ground.size.z() * ONE
                            || self.base.board.sites.len() >= SITE_LIMIT
                            || !fits(&self.base.fixed, &self.base.board, living, army, make, [x, z]) { return; }
                        (make, vec![[x, z]])
                    }
                    _ => unreachable!(),
                };
                let Some(cost) = self.base.board.build_cost(army, make) else { return };
                let total = cost * positions.len() as i32;
                if self.base.board.plastic[purse] < total { return; }
                self.base.board.plastic[purse] -= total;
                let first = self.base.board.sites.len();
                for &at in &positions {
                    self.base.board.sites.push(Site {
                        owner, buyers: [0; QUEUE], make, army, at, health: make.plan().health / 10, built: 0,
                        queue: 0, orders: [Kind::Soldier; QUEUE], progress: 0,
                        rally: None, weapon: None, upgrade: None, upgrade_left: 0, rank: Rank::default(), reload: 0, sent: 0,
                    });
                }
                if !make.walkable() {
                    self.rebuild();
                    let half = make.plan().half;
                    for i in 0..self.position.len() {
                        let [x, z] = self.aim[i];
                        if self.alive[i] && positions.iter().any(|p| (p[0] - x).abs() < half[0] + 2 * ONE && (p[1] - z).abs() < half[1] + 2 * ONE) {
                            self.aim[i] = self.open_spot(self.aim[i], 0);
                            self.settle[i] = 0;
                        }
                    }
                }
                if self.base.board.project[purse].is_none() {
                    self.assign_project(purse, Some(first as u16));
                }
            }
            Act::Upgrade { site, weapon } => {
                let Some(n) = self.site(site, army) else { return };
                let board = &mut self.base.board;
                if board.sites[n].can_upgrade(weapon, board.plastic[purse]) {
                    board.plastic[purse] -= weapon.cost();
                    board.sites[n].upgrade = Some(weapon);
                    board.sites[n].upgrade_left = Site::REFIT;
                }
            }
            Act::Train { site } | Act::TrainVehicle { site, .. } | Act::TrainInfantry { site, .. } => {
                let Some(n) = self.site(site, army) else { return };
                let site = &mut self.base.board.sites[n];
                let kind = match act {
                    Act::TrainInfantry { kind, .. } if site.make == Make::Barracks && kind.infantry() => kind,
                    Act::TrainVehicle { kind, .. } if site.make == Make::VehicleDepot && Kind::ARMOR.contains(&kind) => kind,
                    Act::Train { .. } => match site.make.trains() { Some(k) => k, None => return },
                    _ => return,
                };
                if site.ready() && (site.queue as usize) < QUEUE && self.base.board.plastic[purse] >= kind.cost() {
                    site.orders[site.queue as usize] = kind;
                    site.buyers[site.queue as usize] = owner;
                    site.queue += 1;
                    self.base.board.plastic[purse] -= kind.cost();
                }
            }
            Act::Cancel { site } => {
                let Some(n) = self.site(site, army) else { return };
                let site = &mut self.base.board.sites[n];
                let len = site.queue as usize;
                if let Some(at) = site.buyers[..len].iter().rposition(|&buyer| buyer == owner) {
                    self.base.board.plastic[purse] += site.orders[at].cost();
                    site.orders.copy_within(at+1..len, at);
                    site.buyers.copy_within(at+1..len, at);
                    site.queue -= 1;
                    if at == 0 { site.progress = 0; }
                }
            }
            Act::Rally { site, x, z } => {
                let Some(n) = self.site(site, army) else { return };
                let x = x.clamp(-self.ground.size.x() * ONE, self.ground.size.x() * ONE);
                let z = z.clamp(-self.ground.size.z() * ONE, self.ground.size.z() * ONE);
                self.base.board.sites[n].rally = Some([x, z]);
            }
            Act::Gather { pile } => {
                for t in &mut self.base.trucks {
                    if units.contains(&t.unit) && self.army_of[t.unit as usize] == army {
                        t.pile = Some(pile as usize).filter(|&p| p < self.base.board.piles.len());
                        t.assigned = t.pile;
                        t.job = if t.load > 0 { Job::Returning } else { Job::Look };
                        t.since = 1000;
                    }
                }
            }
            Act::March { .. } | Act::Formation { .. } | Act::Hunt { .. } | Act::Halt => {
                if commands_builder {
                    self.base.board.project[purse] = None;
                }
                for t in &mut self.base.trucks {
                    if units.contains(&t.unit) {
                        t.job = Job::Parked;
                    }
                }
            }
        }
    }

    pub(crate) fn lost(&mut self, i: usize) {
        if !self.based {
            return;
        }
        let at = self.position[i];
        let side = self.army_of[i] as usize;
        self.base.board.count[side] -= 1;
        let worth = match self.kind[i] {
            k if k.specialist() => {
                self.base.specialists.retain(|&u| u as usize != i);
                SCRAP
            }
            Kind::Soldier => SCRAP,
            Kind::Truck => 30 + self.load_of(i),
            Kind::HalfTrack | Kind::Tank | Kind::Artillery | Kind::Medic => {
                self.base.armor.retain(|&u| u as usize != i);
                self.kind[i].cost() / 3
            }
            Kind::Dozer => {
                if let Some(s) = &self.base.board.swarm {
                    let slot = s.units[i].owner;
                    self.base.board.focus_player(slot);
                }
                self.base.board.builder[side] = None;
                self.base.board.project[side] = None;
                if self.base.board.opening(side as u8) {
                    self.base.board.over = Some(1 - side as u8);
                } else {
                    self.base.board.replacement[side] = Kind::Dozer.ticks();
                }
                self.base.board.focus_player(0);
                0
            }
            _ => unreachable!(),
        };
        if side == 1 && self.base.board.swarm.is_some() { return; }
        self.base.trucks.retain(|t| t.unit as usize != i);
        self.litter(at, worth, self.army_of[i]);
    }

    fn litter(&mut self, at: [i32; 2], worth: i32, army: u8) {
        if worth <= 0 {
            return;
        }
        let own = [worth * (1 - army as i32), worth * army as i32];
        let piles = &mut self.base.board.piles;
        let near = |p: &&mut Pile| p.scrap && p.amount > 0 && length((p.at[0] - at[0]) as i64, (p.at[1] - at[1]) as i64) < MERGE as i64;
        if let Some(p) = piles.iter_mut().find(near) {
            p.amount += worth;
            p.full = p.full.max(p.amount);
            p.mix = [p.mix[0] + own[0], p.mix[1] + own[1]];
            return;
        }
        let new = Pile { at, amount: worth, full: worth, scrap: true, mix: own };
        match piles.iter_mut().find(|p| p.scrap && p.amount == 0) {
            Some(p) => *p = new,
            None => piles.push(new),
        }
    }

    pub(crate) fn batter(&mut self, n: usize, harm: i32, by: u16) {
        let site = &mut self.base.board.sites[n];
        if !site.alive() {
            return;
        }
        if site.ready() && matches!(site.make, Make::Wall | Make::Barricade)
            && by & SITE == 0 && self.base.board.swarm.as_ref().is_some_and(|s| !s.units[by as usize].ranged)
            && self.army_of[by as usize] == 1 {
            // A bug biting a completed barrier takes contact damage.
            self.hits.push(Hit { due: self.tick + 1, from: SITE | n as u16, to: by, harm: 10 });
        }
        site.health -= ((harm as i64 * 100 / (100 + 30 * site.rank.stacks(Perk::Tank) as i64)) as i32).max(1);
        if site.health <= 0 {
            site.health = 0;
            site.queue = 0;
            let (at, worth, army) = (site.at, site.make.plan().cost / 3, site.army);
            self.events.push(Event::Crash { site: n as u16, by });
            self.litter(at, worth, army);
            self.rebuild();
        }
    }

    pub(crate) fn aimed(&self, list: &[[i32; 2]], from: [i32; 2], target: u16) -> Option<[i32; 2]> {
        if target == ALONE {
            return None;
        }
        if target & SITE != 0 {
            let site = self.base.board.sites.get((target & !SITE) as usize)?;
            return site.alive().then(|| site.edge(from, 0));
        }
        let t = target as usize;
        self.alive[t].then(|| list[t])
    }

    pub(crate) fn besiege(&self, here: [i32; 2], army: u8, range: i64, indirect: bool) -> u16 {
        let mut best = ALONE;
        let mut least = range;
        for (n, s) in self.base.board.sites.iter().enumerate() {
            if s.army != army && s.alive() && !s.make.walkable() {
                let p = s.edge(here, 0);
                let away = length((p[0] - here[0]) as i64, (p[1] - here[1]) as i64);
                if away < least && (indirect || self.ground.sees(here, s.edge(here, 4 * ONE))) {
                    least = away;
                    best = n as u16 | SITE;
                }
            }
        }
        best
    }

    fn refresh(&mut self) {
        for _ in 0..2 {
            let Some(f) = self.base.stale.pop() else { return };
            if self.users[f] > 0 {
                self.fields[f] = Field::new(&self.ground, self.fields[f].goal);
            }
        }
    }

    fn go(&mut self, u: u16, by: [i32; 2], to: [i32; 2]) {
        let i = u as usize;
        let goal = self.open_spot(by, 0);
        let aim = self.open_spot(to, 0);
        let known = (WAYPOINTS..self.fields.len()).find(|&f| self.users[f] > 0 && self.fields[f].goal == goal);
        let route = known.unwrap_or_else(|| self.chart(goal));
        self.release(i);
        self.users[route] += 1;
        self.route[i] = route as u16;
        self.aim[i] = aim;
        self.settle[i] = 0;
        self.bold[i] = false;
        self.blind[i] = 0;
        let here = self.position[i];
        self.front[i] = unit((aim[0] - here[0]) as i64, (aim[1] - here[1]) as i64);
    }

    fn haul(&mut self) {
        self.base.board.pickups.clear();
        self.base.board.deliveries.clear();
        for k in 0..self.base.trucks.len() {
            let t = &self.base.trucks[k];
            let (u, i) = (t.unit, t.unit as usize);
            let here = self.position[i];
            let army = self.army_of[i];
            let since = t.since + 1;
            self.base.trucks[k].since = since;
            let close = |a: [i32; 2], reach: i32| length((a[0] - here[0]) as i64, (a[1] - here[1]) as i64) < reach as i64;
            match self.base.trucks[k].job {
                Job::Parked => {}
                Job::Look => {
                    if since < 20 {
                        continue;
                    }
                    self.base.trucks[k].since = 0;
                    let wanted = self.base.trucks[k].pile.filter(|&p| self.base.board.piles[p].amount > 0);
                    if wanted.is_none() && self.base.trucks[k].load > 0 {
                        (self.base.trucks[k].job, self.base.trucks[k].since) = (Job::Returning, 1000);
                        continue;
                    }
                    let home = self.home(here, army).map_or(here, |n| self.base.board.sites[n].at);
                    let score = |p: &Pile| {
                        let far = |a: [i32; 2]| length((p.at[0] - a[0]) as i64, (p.at[1] - a[1]) as i64);
                        let small = if p.scrap { (LOAD - p.amount).max(0) as i64 * 3 * ONE as i64 } else { 0 };
                        far(home) * 2 + far(here) + small
                    };
                    let piles = &self.base.board.piles;
                    let least = |p: &Pile| p.amount >= if p.scrap { SCRAP } else { 1 };
                    let pick = wanted.or_else(|| (0..piles.len()).filter(|&p| least(&piles[p])).min_by_key(|&p| (score(&piles[p]), p)));
                    let Some(p) = pick else { continue };
                    let pile = piles[p];
                    let way = unit((here[0] - pile.at[0]) as i64, (here[1] - pile.at[1]) as i64);
                    let turn = (u as i32 * 37 % 9 - 4) * 160;
                    let way = unit((way[0] - way[1] * turn / ONE) as i64, (way[1] + way[0] * turn / ONE) as i64);
                    let out = pile.reach() / ONE;
                    self.go(u, pile.at, [pile.at[0] + way[0] * out, pile.at[1] + way[1] * out]);
                    self.base.trucks[k].pile = Some(p);
                    self.base.trucks[k].job = Job::Going;
                }
                Job::Going => {
                    let pile = self.base.trucks[k].pile.map(|p| self.base.board.piles[p]);
                    match pile.filter(|p| p.amount > 0) {
                        None => {
                            self.base.trucks[k].job = Job::Look;
                            self.base.trucks[k].since = 20;
                        }
                        Some(p) if close(p.at, p.reach() + 3 * ONE) => self.base.trucks[k].job = Job::Loading(LOADING),
                        Some(_) if since > 1200 => self.base.trucks[k].job = Job::Look,
                        _ => {}
                    }
                }
                Job::Loading(n) if self.base.trucks[k].pile.is_some_and(|p| self.base.board.piles[p].scrap) => {
                    let truck = &mut self.base.trucks[k];
                    let p = truck.pile.unwrap();
                    let pile = &mut self.base.board.piles[p];
                    // Depleted slots can be reused by a different casualty during suction.
                    if !close(pile.at, pile.reach() + 5 * ONE) {
                        truck.job = Job::Look;
                        truck.since = 20;
                        continue;
                    }
                    let space = LOAD - truck.load;
                    // As on main, finish a tiny remainder rather than stranding it.
                    let room = if pile.amount < space + SCRAP { pile.amount } else { space.max(0) };
                    let took = if n == 0 { room } else if n % 3 == 0 { room.min(GULP) } else { 0 };
                    if took > 0 {
                        let tan = (pile.mix[1] * took + pile.amount / 2) / pile.amount;
                        for (side, part) in [took - tan, tan].into_iter().enumerate() {
                            pile.mix[side] -= part;
                            truck.mix[side] += part;
                        }
                        truck.load += took;
                        pile.amount -= took;
                        self.events.push(Event::Swept { x: pile.at[0], z: pile.at[1], worth: took, by: u });
                    }
                    if n > 0 && pile.amount > 0 && room > took {
                        truck.job = Job::Loading(n - 1);
                    } else {
                        if pile.amount == 0 && truck.assigned == Some(p) { truck.assigned = None; }
                        let away = |p: &Pile| length((p.at[0] - here[0]) as i64, (p.at[1] - here[1]) as i64);
                        let more = self.base.board.piles.iter().enumerate()
                            .filter(|(_, p)| p.scrap && p.amount > 0 && away(p) < 30 * ONE as i64)
                            .min_by_key(|(i, p)| (away(p), *i)).map(|(i, _)| i);
                        if (1..LOAD - 4).contains(&truck.load) && more.is_some() {
                            (truck.pile, truck.job, truck.since) = (more, Job::Look, 20);
                        } else {
                            truck.job = if truck.load == 0 { Job::Look } else { Job::Returning };
                            truck.since = 1000;
                        }
                    }
                }
                Job::Loading(0) => {
                    let Some(p) = self.base.trucks[k].pile else { continue };
                    let room = LOAD - self.base.trucks[k].load;
                    let pile = &mut self.base.board.piles[p];
                    let took = room.min(pile.amount);
                    pile.amount -= took;
                    self.base.trucks[k].load += took;
                    if pile.amount == 0 && took > 0 {
                        self.rebuild();
                    }
                    if self.base.trucks[k].load == 0 {
                        self.base.trucks[k].job = Job::Look;
                        continue;
                    }
                    self.base.trucks[k].job = Job::Returning;
                    self.base.trucks[k].since = 1000;
                }
                Job::Loading(n) => self.base.trucks[k].job = Job::Loading(n - 1),
                Job::Returning => {
                    let Some(n) = self.home(here, army) else { continue };
                    let site = self.base.board.sites[n];
                    if close(site.edge(here, 0), 6 * ONE) {
                        self.base.trucks[k].job = Job::Unloading(Delivery { unit: u, site: n, approach: here, left: UNLOADING });
                    } else if since > 600 {
                        self.base.trucks[k].since = 0;
                        let slide = (u as i32 * 53 % 7 - 3) * ONE;
                        let edge = site.edge(here, 4 * ONE);
                        let flat = (edge[0] - site.at[0]).abs() > site.make.plan().half[0];
                        self.go(u, site.at, if flat { [edge[0], edge[1] + slide] } else { [edge[0] + slide, edge[1]] });
                    }
                }
                Job::Unloading(Delivery { left: 0, .. }) => {
                    if let Some(s) = &self.base.board.swarm {
                        let slot = s.units[i].owner;
                        self.base.board.credit(slot, self.base.trucks[k].load);
                    } else {
                        self.base.board.plastic[army as usize] += self.base.trucks[k].load;
                    }
                    let truck = &mut self.base.trucks[k];
                    truck.load = 0;
                    truck.mix = [0; 2];
                    // Auto haulers reassess nearby pools. Explicit routes stay pinned.
                    truck.pile = truck.assigned;
                    self.base.trucks[k].job = Job::Look;
                    self.base.trucks[k].since = 20;
                }
                Job::Unloading(mut delivery) => {
                    delivery.left -= 1;
                    self.base.trucks[k].job = Job::Unloading(delivery);
                }
            }
        }
        self.base.board.salvage.clear();
        for truck in &self.base.trucks {
            let u = truck.unit;
            if truck.mix != [0; 2] {
                self.base.board.salvage.push(Salvage { unit: u, mix: truck.mix, amount: truck.load });
            }
            match truck.job {
                Job::Loading(left) => {
                    if let Some(pile) = truck.pile {
                        self.base.board.pickups.push(Pickup { unit: u, pile, left });
                    }
                }
                Job::Unloading(delivery) => self.base.board.deliveries.push(delivery),
                _ => {}
            }
        }
    }

    fn home(&self, from: [i32; 2], army: u8) -> Option<usize> {
        let takes = |s: &Site| s.army == army && s.ready() && matches!(s.make, Make::Quarters | Make::Depot);
        let sites = &self.base.board.sites;
        (0..sites.len()).filter(|&n| takes(&sites[n])).min_by_key(|&n| {
            let e = sites[n].edge(from, 0);
            (length((e[0] - from[0]) as i64, (e[1] - from[1]) as i64), n)
        })
    }

    fn assign_project(&mut self, side: usize, project: Option<u16>) {
        self.base.board.project[side] = project;
        if let (Some(u), Some(n)) = (self.base.board.builder[side], project) {
            let site = self.base.board.sites[n as usize];
            let here = self.position[u as usize];
            let edge = if site.make == Make::Wall {
                // Adjacent foundations can obstruct the closest face, especially on a bend.
                let offsets = [-5, -3, 0, 3, 5];
                offsets.into_iter().flat_map(|x| offsets.map(|z| [site.at[0] + x * ONE, site.at[1] + z * ONE]))
                    .filter(|&p| self.ground.open(p) && self.free(p, 2 * ONE))
                    .min_by_key(|&p| (!self.ground.sees(here, p), length((p[0] - here[0]) as i64, (p[1] - here[1]) as i64)))
                    .unwrap_or_else(|| site.edge(here, 3 * ONE))
            } else if site.edge(here, 0) == here {
                site.door()
            } else {
                site.edge(here, 3 * ONE)
            };
            self.go(u, edge, edge);
        }
    }

    // One crew per army. Additional foundations are built in placement order.
    fn builders(&mut self) {
        for side in 0..2 {
            let army = side as u8;
            let board = &mut self.base.board;
            if board.builder[side].is_none() {
                if board.replacement[side] == 0 { continue; }
                let Some(hq) = board.sites.iter().find(|s| s.army == army && s.make == Make::Quarters && s.ready()) else { continue };
                if board.replacement[side] > 1 {
                    board.replacement[side] -= 1;
                    continue;
                }
                if board.count[side] >= CAP { continue; }
                let door = hq.door();
                if self.spawn(army, Kind::Dozer, door).is_none() { continue; }
                self.base.board.replacement[side] = 0;
            } else {
                let Some(n) = board.project[side] else { continue };
                let site = board.sites[n as usize];
                if site.alive() && !site.ready() {
                    if self.tick.is_multiple_of(80) && !self.at_project(side, n as usize) {
                        self.assign_project(side, Some(n));
                    }
                    continue;
                }
            }
            let next = self.base.board.sites.iter().position(|s| s.army == army && s.owner == self.base.board.player() && s.alive() && !s.ready());
            self.assign_project(side, next.map(|n| n as u16));
        }
    }

    fn at_project(&self, side: usize, n: usize) -> bool {
        let Some(u) = self.base.board.builder[side] else { return false };
        if self.base.board.project[side] != Some(n as u16) { return false; }
        let here = self.position[u as usize];
        let site = self.base.board.sites[n];
        let edge = site.edge(here, 0);
        let reach = if site.make == Make::Wall { 6 } else { 5 };
        length((edge[0] - here[0]) as i64, (edge[1] - here[1]) as i64) <= reach * ONE as i64
    }

    fn produce(&mut self) {
        for n in 0..self.base.board.sites.len() {
            let owner = self.base.board.sites[n].owner;
            self.base.board.focus_player(owner);
            let site = self.base.board.sites[n];
            if !site.alive() {
                continue;
            }
            let plan = site.make.plan();
            if site.make == Make::Quarters && site.built >= plan.ticks && self.tick.is_multiple_of(10) {
                if let Some(s) = &self.base.board.swarm && n == 0 {
                    for slot in 0..s.players { self.base.board.credit(slot, 1); }
                } else {
                    self.base.board.plastic[site.army as usize] += 1;
                }
            }
            if site.built < plan.ticks {
                let side = site.army as usize;
                if !self.at_project(side, n) { continue; }
                let site = &mut self.base.board.sites[n];
                site.built += 1;
                let grown = |t: i32| plan.health * 9 / 10 * t / plan.ticks;
                site.health += grown(site.built) - grown(site.built - 1);
                continue;
            }
            let site = &mut self.base.board.sites[n];
            let Some(&kind) = site.production().first() else { continue };
            site.progress += 1;
            if site.progress < kind.ticks() || self.position.len() >= MAX_UNITS || self.base.board.count[site.army as usize] >= CAP {
                site.progress = site.progress.min(kind.ticks());
                continue;
            }
            site.progress = 0;
            let buyer = site.buyers[0];
            site.buyers.copy_within(1..site.queue as usize, 0);
            site.orders.copy_within(1..site.queue as usize, 0);
            site.queue -= 1;
            site.sent += 1;
            self.base.board.focus_player(buyer);
            let site = self.base.board.sites[n];
            let side = if site.army == 0 { 1 } else { -1 };
            let door = site.door();
            let Some(u) = self.spawn(site.army, kind, door) else { continue };
            if kind.infantry() {
                let place = (site.sent as i32 - 1) % 48;
                let rally = site.rally.unwrap_or([door[0] + side * 7 * ONE, door[1]]);
                let spot = [rally[0] - side * (place / 8) * SLOT, rally[1] + (place % 8 * 2 - 7) * SLOT / 2];
                self.go(u as u16, rally, spot);
                self.front[u] = [side * ONE, 0];
            } else if Kind::ARMOR.contains(&kind) {
                let slot = (site.sent as i32 - 1) % 15;
                let rally = site.rally.unwrap_or([door[0] + side * 10 * ONE, door[1]]);
                let offset = [0, 1, -1, 2, -2][slot as usize % 5];
                // Park past an explicit rally flag so it stays visible.
                let lead = if site.rally.is_some() { 5 * ONE } else { 0 };
                let spot = [rally[0] + side * (lead + (slot / 5) * ARMOR_SLOT), rally[1] + offset * ARMOR_SLOT];
                self.go(u as u16, rally, spot);
                self.front[u] = [side * ONE, 0];
            } else if let Some(rally) = site.rally {
                let near = |p: &Pile| p.amount > 0 && length((p.at[0] - rally[0]) as i64, (p.at[1] - rally[1]) as i64) < 9 * ONE as i64;
                let pile = self.base.board.piles.iter().position(near);
                let truck = self.base.trucks.last_mut().unwrap();
                truck.pile = pile;
                truck.assigned = pile;
            }
        }
    }

    fn guard(&mut self) {
        use TowerWeapon::*;
        for n in 0..self.base.board.sites.len() {
            let site = self.base.board.sites[n];
            if !matches!(site.make, Make::Tower | Make::Pillbox) || !site.ready() {
                continue;
            }
            if let Some(weapon) = site.upgrade {
                let live = &mut self.base.board.sites[n];
                live.upgrade_left -= 1;
                if live.upgrade_left == 0 {
                    live.weapon = Some(weapon);
                    live.upgrade = None;
                    live.reload = 0;
                }
                continue;
            }
            let reload_time = |ticks: i32| (ticks * 100 / (100 + 35 * site.rank.stacks(Perk::RapidFire))).max(1) as u8;
            self.base.board.sites[n].reload = site.reload.saturating_sub(1);
            if site.reload > 0 {
                continue;
            }
            let range = (site.tower_range() * ONE) as i64;
            // Riflemen measure range to the nearest wall in besiege(). Use that
            // same gap for both flame acquisition and damage, including corners.
            let distance = |p: [i32; 2]| {
                let origin = if site.weapon == Some(Flamethrower) { site.edge(p, 0) } else { site.at };
                length((p[0] - origin[0]) as i64, (p[1] - origin[1]) as i64)
            };
            let mut best = ALONE;
            let mut least = range;
            for (i, p) in self.position.iter().enumerate() {
                if self.alive[i] && self.army_of[i] != site.army {
                    let away = distance(*p);
                    if away < least && self.ground.sees(*p, site.edge(*p, 4 * ONE)) {
                        least = away;
                        best = i as u16;
                    }
                }
            }
            if best == ALONE {
                self.base.board.sites[n].reload = 5;
                continue;
            }
            let from = n as u16 | SITE;
            // Reload counts the intervening ticks, excluding the shot itself.
            let (reload, accuracy, damage, spread) = match site.weapon {
                None if site.make == Make::Pillbox => (4, 82, 20, 10),
                None => (12, 75, 35, 26),
                Some(MachineGun) => (3, 78, 18, 10),
                Some(Sniper) => (44, 100, 125, 26),
                Some(Flamethrower) => {
                    self.base.board.sites[n].reload = reload_time(3);
                    let offset = |p: [i32; 2]| ((p[0] - site.at[0]) as i64, (p[1] - site.at[1]) as i64);
                    let (fx, fz) = offset(self.position[best as usize]);
                    for (i, &p) in self.position.iter().enumerate() {
                        if !self.alive[i] || self.army_of[i] == site.army {
                            continue;
                        }
                        let (x, z) = offset(p);
                        // A forward cone with half-width equal to half the distance.
                        if distance(p) < range && 2 * (fx * z - fz * x).abs() <= fx * x + fz * z
                            && self.ground.sees(p, site.edge(p, 4 * ONE))
                        {
                            self.hits.push(Hit { due: self.tick + 1, to: i as u16, from, harm: 24 });
                        }
                    }
                    self.events.push(Event::Shot { from, to: best, hit: true });
                    continue;
                }
            };
            self.base.board.sites[n].reload = reload_time(reload);
            let hit = self.chance(100) < accuracy;
            if hit {
                let harm = damage + self.chance(spread) as i32;
                self.hits.push(Hit { due: self.tick + 1 + (least / BULLET as i64) as u64, to: best, from, harm });
            }
            self.events.push(Event::Shot { from, to: best, hit });
        }
    }

    fn establish(&mut self, army: u8) {
        if !self.base.board.first_hq(army) { return; }
        let dozer = self.base.board.builder[army as usize].unwrap();
        let [x, z] = self.position[dozer as usize];
        // Try nearby ground first, then search outward on constrained maps.
        let sign = if army == 0 { 1 } else { -1 };
        let size = self.base.board.size;
        let route = Field::new(&self.ground, [x, z]);
        for r in 0..=size.x() / 2 {
            for t in -r..=r {
                for (dx, dz) in [(r, t), (-r, t), (t, r), (t, -r)] {
                    let at = [x + sign * dx * 4 * ONE, z + sign * dz * 4 * ONE];
                    if !fits(&self.base.fixed, &self.base.board, std::iter::empty(), army, Make::Quarters, at) { continue; }
                    if at != [x, z] && route.direction(at) == [0, 0] { continue; }
                    self.decree(army, Act::Build { make: Make::Quarters as u8, x: at[0], z: at[1] }, &[dozer]);
                    if !self.base.board.first_hq(army) { return; }
                }
            }
        }
    }

    fn think(&mut self, army: u8) {
        if self.base.board.opening(army) {
            self.establish(army);
            return;
        }
        let sites = self.base.board.sites.clone();
        let mine = |make: Make| sites.iter().filter(|s| s.army == army && s.alive() && s.make == make).count();
        let purse = |w: &World| w.base.board.plastic[army as usize];
        let trucks = self.base.trucks.iter().filter(|t| self.army_of[t.unit as usize] == army).count();
        let coming: usize = sites.iter().filter(|s| s.army == army && s.make == Make::Quarters).map(|s| s.queue as usize).sum();
        let barracks = mine(Make::Barracks);
        let minutes = self.tick / 1200;
        for (n, s) in sites.iter().enumerate().filter(|(_, s)| s.army == army && s.ready()) {
            let site = n as u16;
            match s.make {
                Make::Quarters if trucks + coming < 4 + (minutes as usize).min(5) && s.queue < 2 => self.decree(army, Act::Train { site }, &[]),
                Make::Barracks if s.queue < 2 && (trucks + coming >= 3 || purse(self) >= 120) => {
                    // Alternate specialists with regular infantry, using the same budget and queue as the player.
                    let slot = s.sent as usize + s.queue as usize;
                    let role = Kind::SPECIALISTS[(slot / 2) % Kind::SPECIALISTS.len()];
                    let kind = if slot % 2 == 1 && purse(self) >= role.cost() { role } else { Kind::Soldier };
                    self.decree(army, Act::TrainInfantry { site, kind }, &[]);
                }
                _ => {}
            }
        }
        let next = if barracks == 0 {
            Some(Make::Barracks)
        } else if mine(Make::Depot) == 0 && minutes >= 1 {
            Some(Make::Depot)
        } else if mine(Make::Tower) < (minutes as usize / 2).min(4) {
            Some(Make::Tower)
        } else if barracks < 1 + (minutes as usize / 2).min(3) {
            Some(Make::Barracks)
        } else {
            None
        };
        if let Some(make) = next
            && let Some(builder) = self.base.board.builder[army as usize]
            && purse(self) >= make.plan().cost
            && let Some(home) = sites.iter().find(|s| s.army == army && s.ready())
        {
            for _ in 0..12 {
                let x = home.at[0] + (self.chance(81) as i32 - 40) * ONE;
                let z = home.at[1] + (self.chance(81) as i32 - 40) * ONE;
                let before = self.base.board.sites.len();
                self.decree(army, Act::Build { make: make as u8, x, z }, &[builder]);
                if self.base.board.sites.len() > before {
                    break;
                }
            }
        }
        let mut soldiers: Vec<u16> = (0..self.position.len())
            .filter(|&i| self.alive[i] && self.army_of[i] == army && self.kind[i].infantry())
            .map(|i| i as u16)
            .collect();
        let Some(home) = sites.iter().find(|s| s.army == army && s.alive()).map(|s| s.at) else { return };
        let threat = (0..self.position.len())
            .filter(|&i| self.alive[i] && self.army_of[i] != army)
            .map(|i| (length((self.position[i][0] - home[0]) as i64, (self.position[i][1] - home[1]) as i64), i))
            .min();
        if let Some((away, i)) = threat
            && away < 60 * ONE as i64
            && !soldiers.is_empty()
        {
            if self.tick.is_multiple_of(100) {
                let to = self.position[i];
                self.march(soldiers, to, true);
            }
            return;
        }
        let wanted = 24 + self.base.wave[army as usize] as usize * 16;
        if minutes >= 3 && self.tick.is_multiple_of(400) && soldiers.len() >= wanted.min(140) {
            let prey = sites.iter().filter(|s| s.army != army && s.alive() && !s.make.walkable()).min_by_key(|s| length((s.at[0] - home[0]) as i64, (s.at[1] - home[1]) as i64));
            let target = prey.map(|s| s.edge(home, 12 * ONE))
                .or_else(|| self.base.board.builder[1 - army as usize].map(|u| self.position[u as usize]));
            if let Some(to) = target {
                self.base.wave[army as usize] += 1;
                let gap = |u: u16| length((self.position[u as usize][0] - to[0]) as i64, (self.position[u as usize][1] - to[1]) as i64);
                soldiers.sort_by_key(|&u| (gap(u), u));
                soldiers.truncate(wanted);
                self.march(soldiers, to, true);
            }
        }
    }

    fn treat_wounded(&mut self) {
        // Stagger the scans by unit ID so medics still work while moving.
        for &from in self.base.armor.iter().chain(&self.base.specialists) {
            let medic = from as usize;
            let (range, heal) = match self.kind[medic] {
                Kind::Medic => (MEDIC_RANGE, MEDIC_HEAL),
                Kind::FieldMedic => (FIELD_MEDIC_RANGE, FIELD_MEDIC_HEAL),
                _ => continue,
            };
            if !(self.tick + from as u64).is_multiple_of(TICKS_PER_SECOND as u64) {
                continue;
            }
            let rank = self.rank(medic);
            let range = rank.range(range);
            let heal = rank.boosted(heal, 25);
            let at = self.position[medic];
            let patient = self.position.iter().enumerate().filter_map(|(i, &p)| {
                if !self.alive[i] || i == medic || !self.kind[i].infantry() || self.army_of[i] != self.army_of[medic] || self.health[i] >= self.max_hp(i) {
                    return None;
                }
                let dx = (p[0] - at[0]) as i64;
                let dz = (p[1] - at[1]) as i64;
                let d2 = dx * dx + dz * dz;
                (d2 <= (range as i64).pow(2) && self.ground.sees(at, p)).then_some((self.health[i], d2, i))
            }).min();
            if let Some((hp, _, i)) = patient {
                self.health[i] = (hp + heal).min(self.max_hp(i));
                self.events.push(Event::Heal { from, to: i as u16 });
            }
        }
    }

    pub(crate) fn manage(&mut self) {
        if self.base.board.over.is_some() {
            return;
        }
        self.refresh();
        self.haul();
        for slot in 0..self.base.board.swarm.as_ref().map_or(1, |s| s.players) {
            self.base.board.focus_player(slot);
            self.builders();
        }
        self.base.board.focus_player(0);
        self.treat_wounded();
        self.produce();
        self.base.board.focus_player(0);
        let first = self.hits.len();
        self.guard();
        self.trigger_defenses();
        self.special_ammo(first);
        if self.base.board.swarm.is_some() {
            self.advance_swarm();
            return;
        }
        for army in 0..2u8 {
            if self.base.ai[army as usize] && self.tick.is_multiple_of(20) {
                self.think(army);
            }
        }
        for army in 0..2u8 {
            if !self.base.board.first_hq(army) && !self.base.board.sites.iter().any(|s| s.army == army && s.alive() && s.make.outpost()) {
                self.base.board.over = Some(1 - army);
            }
        }
    }

    pub(crate) fn tally(&self, add: &mut impl FnMut(i32)) {
        if let Some(s) = &self.base.board.swarm {
            add(s.wave as i32);
            add(s.wait as i32);
            add(s.players as i32);
            add(s.size as i32);
            s.tally(add);
            for &i in self.base.ant_slots.iter().take(s.size) {
                add(self.base.ant_levels[i] as i32);
                self.base.bugs[i].tally(add);
            }
        }
        for side in 0..2 {
            add(self.base.board.builder[side].unwrap_or(ALONE) as i32);
            add(self.base.board.project[side].unwrap_or(ALONE) as i32);
            add(self.base.board.replacement[side]);
        }
        for v in self.base.board.plastic {
            add(v);
        }
        for s in &self.base.board.sites {
            add(s.health);
            add(s.built);
            add(s.queue as i32 * 1000 + s.progress);
            if self.base.board.swarm.is_some() {
                add(s.owner as i32);
                add(s.rank.level as i32);
                add(s.rank.xp as i32);
                for perk in s.rank.perks { add(perk as i32); }
                for &buyer in &s.buyers[..s.queue as usize] { add(buyer as i32); }
            }
            if matches!(s.make, Make::VehicleDepot | Make::Barracks) {
                for &kind in s.production() { add(kind as i32); }
            }
            if s.make as u8 >= Make::Pillbox as u8 {
                for value in [s.make as i32, s.army as i32, s.at[0], s.at[1], s.reload as i32] { add(value); }
            }
            if let Some(weapon) = s.upgrade {
                add(s.upgrade_left as i32);
                add(1 + weapon as i32);
            }
            if let Some(weapon) = s.weapon {
                add(1 + weapon as i32);
                add(s.reload as i32);
            }
        }
        for p in &self.base.board.piles {
            add(p.amount);
        }
        for &u in self.base.armor.iter().chain(&self.base.specialists) { add(self.kind[u as usize] as i32); }
        for t in &self.base.trucks {
            add(t.load);
        }
    }
}

#[cfg(test)]
#[path = "defense_tests.rs"]
mod defense_tests;

#[cfg(test)]
#[path = "vehicle_tests.rs"]
mod vehicle_tests;

#[cfg(test)]
#[path = "specialist_tests.rs"]
mod specialist_tests;

#[cfg(test)]
fn established() -> World {
    let mut w = World::with_bases(&[], &[], [-118 * ONE, 34 * ONE], 5, [false; 2]);
    for army in 0..2u8 {
        let [x,z] = w.position[army as usize];
        w.decree(army, Act::Build { make: Make::Quarters as u8, x, z }, &[army as u16]);
    }
    for _ in 0..1100 { w.step(&[]); }
    assert!(w.board().sites.iter().all(Site::ready));
    assert_eq!(w.board().count, [1, 1]);
    w.base.board.plastic = [START; 2];
    w.events.clear();
    w
}

#[cfg(test)]
mod recovery_tests {
    use super::*;

    fn casualty(w: &mut World, army: u8, at: [i32; 2]) {
        let i = w.spawn(army, Kind::Soldier, at).unwrap();
        w.hits.push(Hit { due: w.tick, to: i as u16, from: (1 - army) as u16, harm: HEALTH });
        w.hurt();
        assert!(!w.alive[i]);
    }

    #[test]
    fn a_lone_casualty_is_collected_once_and_credited_only_on_delivery() {
        for side in 0..2 {
            let mut w = established();
            let at = w.board().sites[side].door();
            casualty(&mut w, 1 - side as u8, at);
            assert_eq!(w.board().piles[0].amount, SCRAP);
            for _ in 0..2 { w.spawn(side as u8, Kind::Truck, at).unwrap(); }
            let mut swept = 0;
            let mut delivered = false;
            for _ in 0..100 {
                w.events.clear();
                w.haul();
                for event in w.events() {
                    if let Event::Swept { worth, by, .. } = *event {
                        assert!(worth > 0 && worth <= GULP);
                        assert_eq!(w.army_of[by as usize] as usize, side);
                        swept += worth;
                    }
                }
                let credit = w.board().plastic[side] - START;
                let cargo = w.base.trucks.iter().map(|t| t.load).sum::<i32>();
                assert_eq!(credit + cargo + w.board().piles[0].amount, SCRAP);
                if credit > 0 { assert!(delivered); }
                delivered |= !w.board().deliveries.is_empty();
            }
            assert_eq!(swept, SCRAP);
            assert_eq!(w.board().plastic[side], START + SCRAP);
            assert!(w.board().salvage.is_empty());
        }
    }

    #[test]
    fn nearby_pools_mix_team_colours_and_fill_one_truck_before_returning() {
        let mut w = established();
        let a = [-85 * ONE, 34 * ONE];
        let b = [-70 * ONE, 34 * ONE];
        casualty(&mut w, 0, a);
        casualty(&mut w, 1, a);
        casualty(&mut w, 1, b);
        assert_eq!(w.board().piles.len(), 2);
        assert_eq!(w.board().piles[0].mix, [SCRAP, SCRAP]);
        let id = w.spawn(0, Kind::Truck, a).unwrap();
        w.decree(0, Act::Gather { pile: 0 }, &[id as u16]);
        for _ in 0..600 {
            w.step(&[]);
            if !w.board().deliveries.is_empty() { break; }
        }
        assert_eq!(w.board().deliveries.len(), 1);
        assert_eq!(w.load_of(id), LOAD);
        assert_eq!(w.board().salvage[0].mix, [SCRAP, SCRAP * 2]);
        assert!(w.board().piles.iter().all(|p| p.amount == 0 && p.mix == [0; 2]));
    }
}

#[cfg(test)]
#[test]
fn pickup_tracks_the_pile_until_the_load_tick() {
    let mut w = established();
    let at = [-94 * ONE, 74 * ONE];
    w.base.board.piles.push(Pile { at, amount: 2 * LOAD, full: 2 * LOAD, scrap: false, mix: [0; 2] });
    w.spawn(0, Kind::Truck, [at[0], at[1] - 8 * ONE]).unwrap();
    let truck = &mut w.base.trucks[0];
    let id = truck.unit as usize;
    truck.job = Job::Going;
    truck.pile = Some(0);
    for tick in 0..=LOADING {
        w.haul();
        let [pickup] = w.board().pickups.as_slice() else { panic!("missing pickup") };
        assert_eq!((pickup.unit as usize, pickup.pile), (id, 0));
        assert_eq!(pickup.progress(0.), tick as f32 / (LOADING + 1) as f32);
        assert_eq!(w.load_of(id), 0);
        assert_eq!(w.board().piles[0].amount, 2 * LOAD);
    }
    w.haul();
    assert!(w.board().pickups.is_empty());
    assert_eq!(w.load_of(id), LOAD);
    assert_eq!(w.board().piles[0].amount, LOAD);
}

#[cfg(test)]
#[test]
fn delivery_tracks_the_receiving_depot_until_the_credit_tick() {
    let mut w = established();
    let mut depot = w.board().sites[0];
    depot.make = Make::Depot;
    depot.at = [-85 * ONE, 34 * ONE];
    depot.built = depot.make.plan().ticks;
    let site = w.board().sites.len();
    w.base.board.sites.push(depot);
    w.spawn(0, Kind::Truck, depot.door()).unwrap();
    let truck = &mut w.base.trucks[0];
    let id = truck.unit as usize;
    truck.load = LOAD;
    truck.job = Job::Returning;
    w.position[id] = [depot.at[0] + 8 * ONE, depot.at[1]];
    let start = w.board().plastic[0];
    for tick in 0..=UNLOADING {
        w.haul();
        let [d] = w.board().deliveries.as_slice() else { panic!("missing transfer") };
        assert_eq!((d.unit as usize, d.site), (id, site));
        assert_eq!(d.progress(0.), tick as f32 / (UNLOADING + 1) as f32);
        assert_eq!(w.load_of(id), LOAD);
        assert_eq!(w.board().plastic[0], start);
    }
    w.haul();
    assert!(w.board().deliveries.is_empty());
    assert_eq!(w.load_of(id), 0);
    assert_eq!(w.board().plastic[0], start + LOAD);
}

#[cfg(test)]
mod opening_tests {
    use super::*;

    #[test]
    fn losing_the_starting_dozer_or_the_last_building_ends_the_match_for_either_army() {
        for side in 0..2 {
            for foundation in [false, true] {
                let mut w = World::with_bases(&[], &[], [-100 * ONE, 0], 5, [false; 2]);
                if foundation {
                    let [x, z] = w.position[side];
                    w.decree(side as u8, Act::Build { make: 0, x, z }, &[side as u16]);
                }
                w.hits.push(Hit { due: 1, to: side as u16, from: 1 - side as u16, harm: Kind::Dozer.health() });
                w.step(&[]);
                assert_eq!(w.board().over, Some(1 - side as u8));
            }
            let mut w = established();
            w.batter(side, Make::Quarters.plan().health, 1 - side as u16);
            w.step(&[]);
            assert_eq!(w.board().over, Some(1 - side as u8));
        }
    }
}

#[cfg(test)]
mod tower_tests {
    use super::*;
    use TowerWeapon::*;

    fn arena() -> World {
        let mut w = established();
        let tower = Site {
            make: Make::Tower, at: [0, 0], built: Make::Tower.plan().ticks,
            health: Make::Tower.plan().health, ..w.base.board.sites[0]
        };
        w.base.board.sites.push(tower);
        w.rebuild();
        w
    }

    fn finish_refit(w: &mut World) {
        for _ in 0..Site::REFIT { w.guard(); }
        assert!(w.board().sites[2].upgrade.is_none());
    }

    #[test]
    fn upgrades_validate_site_owner_and_price_and_charge_only_for_changes() {
        let mut w = arena();
        let upgrade = |site| Act::Upgrade { site, weapon: Sniper };
        w.decree(1, upgrade(2), &[]);
        w.decree(0, upgrade(0), &[]);
        w.decree(0, upgrade(u16::MAX), &[]);
        w.base.board.sites[2].built -= 1;
        w.decree(0, upgrade(2), &[]);
        assert_eq!(w.board().plastic, [START; 2]);
        assert_eq!(w.board().sites[2].weapon, None);
        w.base.board.sites[2].built += 1;
        w.base.board.plastic[0] = Sniper.cost() - 1;
        w.decree(0, upgrade(2), &[]);
        assert_eq!(w.board().sites[2].weapon, None);
        w.base.board.plastic[0] = 2 * Sniper.cost();
        w.decree(0, upgrade(2), &[]);
        w.decree(0, upgrade(2), &[]);
        assert_eq!(w.board().plastic[0], Sniper.cost());
        assert_eq!(w.board().sites[2].weapon, None);
        assert_eq!(w.board().sites[2].upgrade, Some(Sniper));
        w.decree(0, Act::Upgrade { site: 2, weapon: MachineGun }, &[]);
        assert_eq!(w.board().plastic[0], Sniper.cost());
        finish_refit(&mut w);
        assert_eq!(w.board().sites[2].weapon, Some(Sniper));
        w.decree(0, Act::Upgrade { site: 2, weapon: MachineGun }, &[]);
        assert_eq!(w.board().plastic[0], Sniper.cost() - MachineGun.cost());
        assert_eq!(w.board().sites[2].weapon, Some(Sniper));
        let enemy = w.spawn(1, Kind::Soldier, [30 * ONE, 0]).unwrap();
        finish_refit(&mut w);
        assert!(w.hits.iter().all(|h| h.to != enemy as u16));
        assert_eq!(w.board().sites[2].weapon, Some(MachineGun));
    }

    #[test]
    fn flamethrower_can_answer_rifle_fire_at_the_tower_wall_and_corner() {
        let mut w = arena();
        w.decree(0, Act::Upgrade { site: 2, weapon: Flamethrower }, &[]);
        finish_refit(&mut w);
        let range = RIFLE_RANGE_CM * ONE;
        let half = Make::Tower.plan().half[0];
        let enemy = w.spawn(1, Kind::Soldier, [half + range, 0]).unwrap();
        for (dx, dz, in_range) in [(range - 1, 0, true), (range, 0, false), (22 * ONE, 22 * ONE, true), (23 * ONE, 23 * ONE, false)] {
            let p = [half + dx, if dz == 0 { 0 } else { half + dz }];
            w.position[enemy] = p;
            w.base.board.sites[2].reload = 0;
            w.hits.clear();
            assert_eq!(w.besiege(p, 1, range as i64, false) == (SITE | 2), in_range);
            w.guard();
            assert_eq!(w.hits.iter().any(|hit| hit.to as usize == enemy), in_range);
        }
    }

    #[test]
    fn flames_only_hit_visible_enemies_in_the_cone() {
        let mut w = arena();
        w.decree(0, Act::Upgrade { site: 2, weapon: Flamethrower }, &[]);
        finish_refit(&mut w);
        let mut place = |army, x, z| w.spawn(army, Kind::Soldier, [x * ONE, z * ONE]).unwrap() as u16;
        let near = place(1, 10, 0);
        let beside = place(1, 16, 5);
        place(0, 13, 1);
        place(1, 12, 10);
        place(1, -14, 0);
        let distant = place(1, 28, 1);
        place(1, 35, 1);
        place(1, 23, -6);
        w.base.fixed.push(Obstacle::Circle { x: 17 * ONE, z: -4 * ONE, radius: 3 * ONE });
        w.rebuild();
        w.guard();
        assert_eq!(w.hits.iter().map(|h| h.to).collect::<Vec<_>>(), [near, beside, distant]);
    }

    #[test]
    fn machine_gun_fires_repeatedly_and_sniper_reaches_distant_targets() {
        let mut w = arena();
        let enemy = w.spawn(1, Kind::Soldier, [60 * ONE, 0]).unwrap();
        w.decree(0, Act::Upgrade { site: 2, weapon: MachineGun }, &[]);
        finish_refit(&mut w);
        w.guard();
        assert!(w.events.is_empty());
        w.position[enemy] = [35 * ONE, 0];
        for _ in 0..20 { w.guard(); }
        assert_eq!(w.events.len(), 4);
        w.decree(0, Act::Upgrade { site: 2, weapon: Sniper }, &[]);
        finish_refit(&mut w);
        w.position[enemy] = [60 * ONE, 0];
        w.hits.clear();
        for _ in 0..20 { w.guard(); }
        assert_eq!(w.hits.len(), 1);
        assert_eq!(w.hits[0].to as usize, enemy);
        assert!(w.hits[0].harm >= Kind::Soldier.health());
    }
}

#[cfg(test)]
mod builder_tests {
    use super::*;

    #[test]
    fn headquarters_replaces_a_lost_builder_and_resumes_the_queue() {
        let mut w = established();
        let builder = w.board().builder[0].unwrap();
        let build = |make, x, z| Order { army: 0, units: vec![builder], act: Act::Build { make, x: x * ONE, z: z * ONE } };
        w.step(&[build(Make::Barracks as u8, -89, 34), build(Make::Tower as u8, -120, 8)]);
        assert_eq!(w.board().sites.len(), 4);
        assert_eq!(w.board().project[0], Some(2));
        w.hits.push(Hit { due: w.tick + 1, to: builder, from: 1, harm: Kind::Dozer.health() });
        for _ in 1..Kind::Dozer.ticks() { w.step(&[]); }
        assert_eq!(w.board().builder[0], None);
        assert_eq!(w.board().sites[2].built, 0);
        w.step(&[]);
        let new = w.board().builder[0].unwrap();
        assert_ne!(new, builder);
        assert!(w.kind(new as usize) == Kind::Dozer);
        for _ in 0..160 { w.step(&[]); }
        assert!(w.board().sites[2].built > 0);
        assert_eq!(w.board().sites[3].built, 0);
        for _ in 0..620 { w.step(&[]); }
        assert!(w.board().sites[2].ready() && w.board().sites[3].ready());
        assert_eq!(w.board().project[0], None);
    }
}
