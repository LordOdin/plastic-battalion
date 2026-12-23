use crate::net::Link;
use crate::scene;
use sim::{Board, Event, FALLEN, Obstacle, Order, Rules, TICKS_PER_SECOND, UnitView, World};
use std::sync::mpsc::{Receiver, Sender, channel};

const TICK: f32 = 1.0 / TICKS_PER_SECOND as f32;
pub const SEED: u64 = 20261222;

struct Work {
    health: Vec<u8>,
    board: Board,
    events: Vec<Event>,
    space: Vec<UnitView>,
    orders: Vec<Order>,
}

struct Done {
    health: Vec<u8>,
    board: Board,
    events: Vec<Event>,
    units: Vec<UnitView>,
    orders: Vec<Order>,
    cost: f32,
    check: Option<(u32, u64)>,
}

pub struct Battle {
    send: Sender<Work>,
    receive: Receiver<Done>,
    orders: Vec<Order>,
    chosen: Vec<bool>,
    pub units: Vec<UnitView>,
    pub health: Vec<u8>,
    health_buffer: Vec<u8>,
    pub events: Vec<Event>,
    pub board: Board,
    pub building: [Option<u16>; 2],
    pub based: bool,
    pub version: u64,
    pub cost: f32,
    clock: f32,
    pub link: Option<Link>,
    pub side: u8,
    tick: u32,
    planned: u32,
    working: bool,
    check: Option<(u32, u64)>,
    spare: Option<(Vec<UnitView>, Vec<Order>, Vec<Event>, Board)>,
}

impl Battle {
    pub fn new(count: usize, obstacles: &[Obstacle], version: u64, rules: Rules, seed: u64, link: Option<Link>) -> Battle {
        Self::start(count, obstacles, version, rules, seed, link, None, sim::Difficulty::Easy)
    }

    pub fn start(count: usize, obstacles: &[Obstacle], version: u64, rules: Rules, seed: u64, link: Option<Link>, setup: Option<&scene::Setup>, difficulty: sim::Difficulty) -> Battle {
        let (send, work) = channel::<Work>();
        let (finish, receive) = channel::<Done>();
        let survival = setup.filter(|s| s.survival.is_some());
        let based = count == 0 || survival.is_some();
        let mut world = if let Some(layout) = survival {
            let players = link.as_ref().map_or(1, |l| l.players);
            World::survival(obstacles, &layout.piles, layout.survival.unwrap(), players, seed, layout.size, difficulty)
        } else if !based {
            World::new_sized(count, obstacles, seed, rules, setup.map(|s| s.size).unwrap_or_default())
        } else if let Some(layout) = setup {
            World::with_layout(obstacles, &layout.piles, layout.homes, &layout.danger, seed, [false, link.is_none()], layout.size)
        } else {
            World::with_bases(obstacles, &scene::heaps(), scene::HOME, seed, [false, link.is_none()])
        };
        let mut units = Vec::with_capacity(count);
        world.view(&mut units);
        let mut health = Vec::with_capacity(count);
        world.health_percent(&mut health);
        let player = link.as_ref().map_or(0, |l| l.slot);
        let mut board = world.board().clone();
        board.focus_player(player);
        std::thread::spawn(move || {
            let mut tick = 0;
            while let Ok(Work { mut health, space: mut units, mut orders, mut events, mut board }) = work.recv() {
                let start = std::time::Instant::now();
                world.step(&orders);
                world.view(&mut units);
                world.health_percent(&mut health);
                orders.clear();
                events.clear();
                board.clone_from(world.board());
                board.focus_player(player);
                events.extend_from_slice(world.events());
                let check = (tick % 20 == 0).then(|| (tick, world.checksum()));
                tick += 1;
                let cost = start.elapsed().as_secs_f32() * 1000.0;
                if finish.send(Done { health, units, orders, events, cost, check, board }).is_err() {
                    break;
                }
            }
        });
        let side = if survival.is_some() { 0 } else { link.as_ref().map_or(0, |l| l.side) };
        let mut battle = Battle {
            send,
            receive,
            orders: Vec::with_capacity(8),
            chosen: vec![false; units.len()],
            health,
            health_buffer: Vec::with_capacity(count),
            units,
            board,
            building: [None; 2],
            based,
            events: Vec::new(),
            version,
            cost: 0.0,
            clock: 0.0,
            link,
            side,
            tick: 0,
            planned: 0,
            working: false,
            check: None,
            spare: Some((Vec::with_capacity(count), Vec::with_capacity(8), Vec::new(), Board::default())),
        };
        if let Some(s) = &battle.board.swarm {
            let slot = battle.link.as_ref().map_or(0, |l| l.slot);
            battle.choose(&s.squad(slot).collect::<Vec<_>>(), false);
        } else if let Some(u) = battle.board.builder[side as usize] { battle.choose(&[u], false); }
        battle.dispatch();
        battle
    }

    pub fn skip(&mut self, seconds: u32) {
        for _ in 0..seconds * TICKS_PER_SECOND {
            self.clock = TICK;
            self.update(0.0);
        }
        self.events.clear();
    }

    pub fn order(&mut self, order: Order) {
        self.orders.push(order);
    }

    fn dispatch(&mut self) {
        let next = match &mut self.link {
            None => None,
            Some(link) => {
                if self.planned == self.tick {
                    link.plan(self.tick, std::mem::take(&mut self.orders), self.check.take());
                    self.planned += 1;
                }
                match link.orders(self.tick) {
                    Some(orders) => Some(orders),
                    None => return,
                }
            }
        };
        let Some((space, empty, events, board)) = self.spare.take() else { return };
        let orders = next.unwrap_or_else(|| std::mem::replace(&mut self.orders, empty));
        let health = std::mem::take(&mut self.health_buffer);
        let _ = self.send.send(Work { health, space, orders, events, board });
        self.tick += 1;
        self.working = true;
    }

    pub fn trouble(&self) -> Option<&'static str> {
        self.link.as_ref().and_then(|l| l.trouble)
    }

    pub fn update(&mut self, dt: f32) {
        if self.trouble().is_some() {
            return;
        }
        self.clock = (self.clock + dt).min(TICK * 4.0);
        while self.clock >= TICK {
            if !self.working {
                self.dispatch();
                if !self.working {
                    self.clock = TICK;
                    return;
                }
            }
            let Ok(done) = self.receive.recv() else { return };
            self.working = false;
            self.clock -= TICK;
            self.events.extend_from_slice(&done.events);
            self.cost += (done.cost - self.cost) * 0.1;
            if done.check.is_some() {
                self.check = done.check;
            }
            self.health_buffer = std::mem::replace(&mut self.health, done.health);
            let space = std::mem::replace(&mut self.units, done.units);
            let board = std::mem::replace(&mut self.board, done.board);
            // Interpolate only real construction ticks, including the final one.
            self.building = self.board.project.map(|project| project.filter(|&n| {
                let i = n as usize;
                self.board.sites[i].built > board.sites.get(i).map_or(0, |s| s.built)
            }));
            self.spare = Some((space, done.orders, done.events, board));
            self.mark();
            self.dispatch();
        }
    }

    fn mark(&mut self) {
        self.chosen.resize(self.units.len(), false);
        for (u, chosen) in self.units.iter_mut().zip(&mut self.chosen) {
            *chosen &= u.figure != FALLEN;
            u.army = u.army & 127 | (*chosen as u8) << 7;
        }
        self.version += 1;
    }

    pub fn choose(&mut self, units: &[u16], add: bool) {
        if !add {
            self.chosen.fill(false);
        }
        for &u in units {
            if self.board.controls(u as usize) { self.chosen[u as usize] = true; }
        }
        self.mark();
    }

    pub fn drop(&mut self, unit: u16) {
        self.chosen[unit as usize] = false;
        self.mark();
    }

    pub fn selected_builder(&self) -> Option<u16> {
        self.board.builder[self.side as usize].filter(|&u| self.chosen(u))
    }

    pub fn soldier(&self, i: usize) -> bool {
        self.units[i].figure & 15 < 2 || self.units[i].specialist().is_some()
    }

    pub fn armor(&self, i: usize) -> Option<sim::Kind> {
        let code = (self.units[i].figure & 15).checked_sub(11)?;
        sim::Kind::ARMOR.get(code as usize).copied()
    }

    pub fn medics_selected(&self) -> bool {
        let mut found = false;
        for (i, &selected) in self.chosen.iter().enumerate() {
            if selected {
                if self.armor(i) != Some(sim::Kind::Medic) { return false; }
                found = true;
            }
        }
        found
    }

    pub fn truck(&self, i: usize) -> bool {
        matches!(self.units[i].figure & 15, 8 | 9) && self.units[i].figure != FALLEN
    }

    pub fn winner(&self) -> Option<u8> {
        if self.based {
            return self.board.over;
        }
        (0..2).find(|&a| self.living(1 - a) == 0)
    }

    pub fn living(&self, army: u8) -> usize {
        self.units.iter().filter(|u| u.army & 127 == army && u.figure != FALLEN).count()
    }

    pub fn chosen(&self, unit: u16) -> bool {
        self.chosen[unit as usize]
    }

    pub fn count(&self) -> usize {
        self.chosen.iter().filter(|c| **c).count()
    }

    pub fn picked(&self) -> Vec<u16> {
        (0..self.chosen.len()).filter(|&i| self.chosen[i]).map(|i| i as u16).collect()
    }

    pub fn place(&self, i: usize) -> [f32; 2] {
        let (u, t) = (&self.units[i], self.blend());
        [u.from[0] + (u.to[0] - u.from[0]) * t, u.from[1] + (u.to[1] - u.from[1]) * t]
    }

    pub fn blend(&self) -> f32 {
        (self.clock / TICK).min(1.0)
    }
}
