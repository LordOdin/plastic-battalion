use crate::battle::Battle;
use crate::camera::Camera;
use crate::panel::{Action, MENU};
use crate::window::Input;
use kit::math::vec3;
use sim::{Act, FALLEN, Make, ONE, Obstacle, Order, Pile, Site};

mod formation;
pub use formation::{Preview, Shape};

const DRAG: f32 = 0.008;
const REACH: f32 = 2.6;
const MARKER: f32 = 0.7;

pub enum Ghost<'a> {
    Building(Make, [f32; 2], bool),
    Wall(&'a sim::WallPlan),
}

#[derive(Default)]
pub struct Command {
    press: Option<[f32; 2]>,
    drawing: Option<formation::Drawing>,
    mouse: [f32; 2],
    groups: [Vec<u16>; 9],
    marker: Option<([f32; 2], f32, bool)>,
    site: Option<u16>,
    placing: Option<Make>,
    wall_start: Option<[i32; 2]>,
    wall: Option<sim::WallPlan>,
}

fn pick_height(unit: &sim::UnitView) -> f32 {
    match unit.specialist() {
        Some(sim::Kind::MachineGunner) => 0.85,
        Some(sim::Kind::Sniper) => 1.8,
        _ => 2.2,
    }
}

fn fixed(v: f32) -> i32 {
    (v * ONE as f32) as i32
}

impl Command {
    pub fn wall_hint(&self) -> String {
        if let (Some(_), Some(wall)) = (self.wall_start, &self.wall) {
            let count = wall.sections.len();
            let cost = count as i32 * Make::Wall.plan().cost;
            let hint = if wall.valid { "Release to build" } else { "Invalid line" };
            return format!("{count} sections   /   {cost} plastic   /   {hint}");
        }
        "Drag to build a wall   /   Esc to cancel".into()
    }

    pub fn cancel_drag(&mut self) {
        self.drawing = None;
        self.wall_start = None;
        self.wall = None;
        self.press = None;
    }

    pub fn group(&self, n: usize) -> &[u16] {
        &self.groups[n]
    }

    pub fn starting_groups(&mut self, battle: &Battle) {
        if let Some(s) = &battle.board.swarm {
            self.groups[0] = s.squad(s.player).collect();
        }
    }

    pub fn forget(&mut self) {
        *self = Command { mouse: self.mouse, ..Default::default() };
    }

    pub fn area(&self, aspect: f32) -> Option<([f32; 2], [f32; 2])> {
        let (a, b) = (self.press?, self.mouse);
        let far = ((a[0] - b[0]).abs() * aspect).max((a[1] - b[1]).abs()) > DRAG;
        far.then_some(([a[0].min(b[0]), a[1].min(b[1])], [a[0].max(b[0]), a[1].max(b[1])]))
    }

    pub fn marker(&self) -> ([f32; 2], f32, bool) {
        self.marker.map_or(([0.0; 2], 1.0, false), |(at, age, hunt)| (at, age / MARKER, hunt))
    }

    pub fn picked_site(&self) -> Option<u16> {
        self.site
    }

    pub fn site<'a>(&self, battle: &'a Battle) -> Option<&'a Site> {
        battle.board.sites.get(self.site? as usize)
    }

    pub fn placing(&self) -> Option<Make> {
        self.placing
    }

    pub fn escape(&mut self) -> bool {
        if self.drawing.take().is_some() { return true; }
        self.wall_start = None;
        self.placing.take().is_some() || self.site.take().is_some()
    }

    pub fn ghost(&self, camera: &Camera, aspect: f32, battle: &Battle, scenery: &[Obstacle]) -> Option<Ghost<'_>> {
        battle.selected_builder()?;
        let make = self.placing?;
        if make == Make::Wall { return self.wall.as_ref().map(Ghost::Wall); }
        let at = camera.ground(self.mouse, aspect)?.map(f32::round);
        let foes = battle.units.iter().filter(|u| u.figure != FALLEN && u.army & 127 != battle.side).map(|u| u.to.map(fixed));
        let cost = battle.board.build_cost(battle.side, make)?;
        let good = battle.board.plastic[battle.side as usize] >= cost && sim::fits(scenery, &battle.board, foes, battle.side, make, at.map(fixed));
        Some(Ghost::Building(make, at, good))
    }

    fn building(&self, at: [f32; 2], camera: &Camera, aspect: f32, battle: &Battle) -> Option<u16> {
        // The narrow tower roof projects well beyond its base at oblique angles.
        [12.0, 10.0, 8.0, 6.0, 4.0, 2.0, 1.0, 0.0].into_iter().find_map(|height| {
            let p = camera.level(at, aspect, height)?.map(fixed);
            let over = |s: &Site| {
                if height > crate::scene::TALL[s.make as usize] { return false; }
                if height > 6.0 && (s.make != Make::Tower || !s.ready()) {
                    return false;
                }
                let half = s.make.plan().half;
                s.alive() && (p[0] - s.at[0]).abs() < half[0] && (p[1] - s.at[1]).abs() < half[1]
            };
            battle.board.sites.iter().position(over).map(|n| n as u16)
        })
    }

    fn act(&mut self, action: Action, battle: &mut Battle) {
        let order = |act| Order { army: battle.side, units: Vec::new(), act };
        match (action, self.site) {
            (Action::Place(make), _) => {
                self.wall_start = None;
                self.placing = if self.placing == Some(make) { None } else { Some(make) };
                self.site = None;
            }
            (Action::Train, Some(site)) => battle.order(order(Act::Train { site })),
            (Action::Cancel, Some(site)) => battle.order(order(Act::Cancel { site })),
            _ => {}
        }
    }

    fn manage(&mut self, input: &mut Input, size: (u32, u32), camera: &mut Camera, battle: &mut Battle, scenery: &[Obstacle]) {
        let aspect = size.0 as f32 / size.1 as f32;
        if !battle.based {
            return;
        }
        if self.site(battle).is_none_or(|s| !s.alive()) {
            self.site = None;
        }
        if input.builder {
            if let Some(u) = battle.board.builder[battle.side as usize] {
                battle.choose(&[u], input.shift);
                self.site = None;
                self.placing = None;
            }
        }
        let builder = battle.selected_builder();
        if self.placing.is_some_and(|m| battle.board.build_cost(battle.side, m).is_none()) || builder.is_none() || input.halt || input.everyone || input.group.is_some() {
            self.placing = None;
        }
        if input.work && let Some(u) = builder
            && let Some(site) = battle.board.sites.iter().position(|s| s.army == battle.side && s.owner == battle.board.player() && s.alive() && !s.ready())
        {
            self.placing = None;
            battle.order(Order { army: battle.side, units: vec![u], act: Act::Work { site: site as u16 } });
        }
        if input.gather {
            let units = battle.picked().into_iter().filter(|&n| battle.truck(n as usize)).collect();
            battle.order(Order { army: battle.side, units, act: Act::Gather { pile: u16::MAX } });
        }
        if let Some(site) = self.site && battle.board.sites[site as usize].make == Make::Barracks
            && let Some(kind) = input.recruit.or_else(|| input.menu.and_then(|n| sim::Kind::SPECIALISTS.get(n).copied()))
        {
            for _ in 0..if input.shift { 5 } else { 1 } {
                battle.order(Order { army: battle.side, units: Vec::new(), act: Act::TrainInfantry { site, kind } });
            }
        } else if let Some(n) = input.menu {
            if builder.is_some() {
                if battle.board.build_cost(battle.side, MENU[n].0).is_some() { self.act(Action::Place(MENU[n].0), battle); }
            } else if let Some(site) = self.site
                && battle.board.sites[site as usize].make == Make::VehicleDepot
                && let Some(&kind) = sim::Kind::ARMOR.get(n)
            {
                for _ in 0..if input.shift { 5 } else { 1 } {
                    battle.order(Order { army: battle.side, units: Vec::new(), act: Act::TrainVehicle { site, kind } });
                }
            } else if let Some(site) = self.site
                && let Some(&weapon) = sim::TowerWeapon::ALL.get(n)
                && battle.board.sites[site as usize].can_upgrade(weapon, battle.board.plastic[battle.side as usize])
            {
                battle.order(Order { army: battle.side, units: Vec::new(), act: Act::Upgrade { site, weapon } });
            }
        }
        for _ in 0..if input.shift { 5 } else { 1 } {
            if input.train {
                self.act(Action::Train, battle);
            }
            if input.undo {
                self.act(Action::Cancel, battle);
            }
        }
        if self.placing == Some(Make::Wall) && let Some(u) = builder {
            let ground = |at| camera.ground(at, aspect).map(|p| p.map(fixed));
            if let Some((at, _)) = input.press.take() {
                self.press = None;
                self.mouse = at;
                self.wall_start = ground(at);
            }
            let release = input.release.take();
            let end = ground(release.or(input.mouse).unwrap_or(self.mouse)).map(|mut point| {
                // Perspective can shift a straight drag into the neighboring stud column.
                if let Some(start) = self.wall_start {
                    let dx = (point[0] - start[0]).abs();
                    let dz = (point[1] - start[1]).abs();
                    if dx * 6 < dz { point[0] = start[0]; }
                    if dz * 6 < dx { point[1] = start[1]; }
                }
                point
            });
            self.wall = end.map(|end| {
                let foes = battle.units.iter().filter(|u| u.figure != FALLEN && u.army & 127 != battle.side).map(|u| u.to.map(fixed));
                sim::wall_plan(scenery, &battle.board, foes, battle.side, self.wall_start.unwrap_or(end), end)
            });
            if release.is_some() && let (Some(start), Some(end)) = (self.wall_start.take(), end)
                && self.wall.as_ref().is_some_and(|w| w.valid) && input.send.is_none() && input.map_order.is_none()
            {
                battle.order(Order { army: battle.side, units: vec![u], act: Act::Wall { start, end } });
                if !input.shift { self.placing = None; }
            }
        } else {
            self.wall_start = None;
            self.wall = None;
        }
        if let Some((at, _)) = input.press {
            self.mouse = at;
            if let (Some(make), Some(u)) = (self.placing, builder) {
                if let Some(Ghost::Building(_, [x, z], true)) = self.ghost(camera, aspect, battle, scenery) {
                    battle.order(Order { army: battle.side, units: vec![u], act: Act::Build { make: make as u8, x: fixed(x), z: fixed(z) } });
                    if !input.shift || battle.board.first_hq(battle.side) { self.placing = None; }
                }
                input.press = None;
            }
        }
        if input.send.is_some() || input.map_order.is_some() {
            if self.placing.take().is_some() {
                input.send = None;
                input.map_order = None;
                return;
            }
            let ground = input.map_order.or_else(|| camera.ground(input.send?, aspect));
            let Some([x, z]) = ground else {
                input.send = None;
                return;
            };
            if let Some(u) = builder && let Some(at) = input.send
                && let Some(site) = self.building(at, camera, aspect, battle)
                && let s = &battle.board.sites[site as usize]
                && s.army == battle.side && battle.board.controls_site(site as usize) && !s.ready()
            {
                battle.order(Order { army: battle.side, units: vec![u], act: Act::Work { site } });
                input.send = None;
                return;
            }
            if battle.count() == 0 {
                if let Some(site) = self.site.filter(|&s| battle.board.sites[s as usize].army == battle.side) {
                    battle.order(Order { army: battle.side, units: Vec::new(), act: Act::Rally { site, x: fixed(x), z: fixed(z) } });
                    self.marker = Some(([x, z], 0.0, false));
                }
                input.send = None;
            }
        }
    }

    fn haul(p: [f32; 2], building: Option<u16>, battle: &Battle) -> Option<u16> {
        if let Some(n) = building {
            return (battle.board.sites[n as usize].army == battle.side).then_some(u16::MAX);
        }
        let away = |q: &Pile| {
            let d = q.at.map(|v| v as f32 / ONE as f32);
            (d[0] - p[0]).hypot(d[1] - p[1])
        };
        let piles = battle.board.piles.iter().enumerate();
        let near = piles.filter(|(_, q)| q.amount > 0 && away(q) < if q.scrap { 5.0 } else { 7.0 });
        near.min_by(|a, b| away(a.1).total_cmp(&away(b.1))).map(|(n, _)| n as u16)
    }

    pub fn update(&mut self, input: &mut Input, camera: &mut Camera, size: (u32, u32), battle: &mut Battle, scenery: &[Obstacle], dt: f32) {
        self.draw_order(input, camera, size.0 as f32 / size.1 as f32, battle, scenery);
        self.manage(input, size, camera, battle, scenery);
        let (camera, aspect) = (&*camera, size.0 as f32 / size.1 as f32);
        if let Some((_, age, _)) = &mut self.marker {
            *age += dt;
            if *age >= MARKER {
                self.marker = None;
            }
        }
        if let Some(at) = input.mouse {
            self.mouse = at;
        }
        if let Some((at, clicks)) = input.press {
            self.press = Some(at);
            if clicks == 2 && !input.shift {
                self.press = None;
                self.alike(at, camera, aspect, battle);
            }
        }
        if let Some(at) = input.release {
            self.mouse = at;
            if self.press.is_some() {
                match self.area(aspect) {
                    Some((low, high)) => {
                        let inside = |p: [f32; 3]| (0..2).all(|i| p[i] >= low[i] && p[i] <= high[i]);
                        let mut found = Self::seen(camera, aspect, battle, inside);
                        let combat = |&u: &u16| battle.soldier(u as usize) || battle.armor(u as usize).is_some();
                        if found.iter().any(combat) {
                            found.retain(combat);
                        }
                        self.site = None;
                        battle.choose(&found, input.shift);
                    }
                    None => match self.under(battle.side, at, camera, aspect, battle) {
                        Some(u) if input.shift && battle.chosen(u) => battle.drop(u),
                        Some(u) => {
                            battle.choose(&[u], input.shift);
                            self.site = None;
                        }
                        None if !input.shift => {
                            battle.choose(&[], false);
                            self.site = self.building(at, camera, aspect, battle).filter(|&n| battle.board.sites[n as usize].army == battle.side && battle.board.controls_site(n as usize));
                            return self.press = None;
                        }
                        None => {}
                    },
                }
            }
            self.press = None;
        }
        if input.everyone {
            let all: Vec<u16> = (0..battle.units.len()).filter(|&i| battle.board.controls(i) && battle.units[i].army & 127 == battle.side && (battle.soldier(i) || battle.armor(i).is_some())).map(|i| i as u16).collect();
            self.site = None;
            battle.choose(&all, false);
        }
        if let Some((n, save)) = input.group {
            if save {
                self.groups[n] = battle.picked();
            } else if self.groups[n].iter().any(|&i| battle.units[i as usize].figure != FALLEN) {
                self.site = None;
                battle.choose(&self.groups[n], input.shift);
            }
        }
        if input.halt {
            battle.order(Order { army: battle.side, units: battle.picked(), act: Act::Halt });
        }
        if let Some(at) = input.send.or(input.map_order)
            && battle.count() > 0
            && let Some(ground) = input.map_order.or_else(|| camera.ground(at, aspect))
        {
            let table = input.map_order.is_none();
            let foe = table.then(|| self.under(1 - battle.side, at, camera, aspect, battle)).flatten();
            let building = table.then(|| self.building(at, camera, aspect, battle)).flatten();
            let fort = building.filter(|&n| battle.board.sites[n as usize].army != battle.side);
            let [x, z] = match (foe, fort) {
                (Some(u), _) => battle.place(u as usize),
                (_, Some(n)) => battle.board.sites[n as usize].at.map(|v| v as f32 / ONE as f32),
                _ => ground,
            };
            let hunt = foe.is_some() || fort.is_some() || input.hunt;
            let (mut trucks, mut soldiers): (Vec<u16>, Vec<u16>) = battle.picked().into_iter().partition(|&u| battle.truck(u as usize));
            let army = battle.side;
            if !trucks.is_empty() && let Some(pile) = Self::haul(ground, building, battle) {
                battle.order(Order { army, units: std::mem::take(&mut trucks), act: Act::Gather { pile } });
            }
            soldiers.append(&mut trucks);
            if !soldiers.is_empty() {
                let (x, z) = (fixed(x), fixed(z));
                battle.order(Order { army, units: soldiers, act: if hunt { Act::Hunt { x, z } } else { Act::March { x, z } } });
            }
            self.marker = Some(([x, z], 0.0, hunt));
        }
    }

    fn seen(camera: &Camera, aspect: f32, battle: &Battle, inside: impl Fn([f32; 3]) -> bool) -> Vec<u16> {
        let mine = |i: &usize| battle.board.controls(*i) && battle.units[*i].army & 127 == battle.side && battle.units[*i].figure != FALLEN;
        let shown = |i: &usize| {
            let [x, z] = battle.place(*i);
            camera.project(vec3(x, pick_height(&battle.units[*i]), z), aspect).is_some_and(&inside)
        };
        (0..battle.units.len()).filter(mine).filter(shown).map(|i| i as u16).collect()
    }

    fn under(&self, army: u8, at: [f32; 2], camera: &Camera, aspect: f32, battle: &Battle) -> Option<u16> {
        let mut best = None;
        let mut least = f32::MAX;
        for (i, u) in battle.units.iter().enumerate() {
            if u.army & 127 != army || u.figure == FALLEN || (army == battle.side && !battle.board.controls(i)) {
                continue;
            }
            let [x, z] = battle.place(i);
            let Some(p) = camera.project(vec3(x, pick_height(u), z), aspect) else { continue };
            let gap = ((p[0] - at[0]) * aspect).hypot(p[1] - at[1]);
            let reach = (REACH / p[2]).max(0.012);
            let score = gap + p[2] * 1e-5;
            if gap < reach && score < least {
                least = score;
                best = Some(i as u16);
            }
        }
        best
    }

    fn alike(&mut self, at: [f32; 2], camera: &Camera, aspect: f32, battle: &mut Battle) {
        let Some(u) = self.under(battle.side, at, camera, aspect, battle) else { return };
        self.site = None;
        let figure = battle.units[u as usize].figure & 0x8f & !(battle.truck(u as usize) as u8);
        let mut found = Self::seen(camera, aspect, battle, |p| (0..2).all(|i| (0.0..=1.0).contains(&p[i])));
        found.retain(|&i| battle.units[i as usize].figure & 0x8f & !(battle.truck(i as usize) as u8) == figure);
        battle.choose(&found, false);
    }
}
