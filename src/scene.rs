use kit::math::{Quat, Vec3, vec3};
use sim::{ONE, Obstacle};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Instance {
    pub position: Vec3,
    pub scale: f32,
    pub rotation: Quat,
    pub tint: Vec3,
    pub kind: u32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Model {
    Table,
    Book,
    Block,
    Pencil,
    Mug,
}

pub const DEFENSE: usize = SPECIALIST + sim::Kind::SPECIALISTS.len();
pub const SPECIALIST_PARTS: usize = ANT + 3;
pub const FIGURES: usize = SPECIALIST_PARTS + 5 * 3;
pub const ANT: usize = DEFENSE + sim::Make::ALL.len() - sim::Make::Pillbox as usize;
pub const GRENADE: u32 = 33;
pub const ROCKET: u32 = 34;
pub const SPECIALIST: usize = 35;
pub const PUFF: u32 = 29;
pub const BOMB: u32 = 30;
pub const TURRET: usize = 31;
pub const TRACK: usize = 32;
pub const POOL: u32 = 24;
pub const BLOB: u32 = 25;
pub const HOSE: u32 = 26;
pub const NOZZLE: u32 = 27;
pub const CARGO: u32 = 20;
pub const FLAG: u32 = 19;
pub const PARTS: usize = 7 * 3;
pub const SHARD: usize = 11;
pub const BUILDING: u32 = 12;
pub const HEAP: u32 = 18;
pub const TRUCK: u32 = 8;
pub const DOZER: u32 = 10;
pub const TALL: [f32; sim::Make::ALL.len()] = [14.0, 7.9, 5.5, 12.8, 7.9, 5.5, 4.7, 3.0, 1.9, 1.2, 1.2, 1.2];
pub const SOLDIERS: usize = 2;
pub const FIRST_FIGURE: usize = 5;
pub const MESHES: [&[u8]; FIRST_FIGURE + FIGURES] = [
    include_bytes!("../assets/meshes/table.mesh"),
    include_bytes!("../assets/meshes/book.mesh"),
    include_bytes!("../assets/meshes/block.mesh"),
    include_bytes!("../assets/meshes/pencil.mesh"),
    include_bytes!("../assets/meshes/mug.mesh"),
    include_bytes!("../assets/meshes/rifleman.mesh"),
    include_bytes!("../assets/meshes/charger.mesh"),
    include_bytes!("../assets/meshes/rifleman_legs.mesh"),
    include_bytes!("../assets/meshes/rifleman_chest.mesh"),
    include_bytes!("../assets/meshes/rifleman_head.mesh"),
    include_bytes!("../assets/meshes/charger_legs.mesh"),
    include_bytes!("../assets/meshes/charger_chest.mesh"),
    include_bytes!("../assets/meshes/charger_head.mesh"),
    include_bytes!("../assets/meshes/truck.mesh"),
    include_bytes!("../assets/meshes/truck_full.mesh"),
    include_bytes!("../assets/meshes/dozer.mesh"),
    include_bytes!("../assets/meshes/shard.mesh"),
    include_bytes!("../assets/meshes/quarters.mesh"),
    include_bytes!("../assets/meshes/barracks.mesh"),
    include_bytes!("../assets/meshes/depot.mesh"),
    include_bytes!("../assets/meshes/tower.mesh"),
    include_bytes!("../assets/meshes/vehicle_depot.mesh"),
    include_bytes!("../assets/meshes/wall.mesh"),
    include_bytes!("../assets/meshes/heap.mesh"),
    include_bytes!("../assets/meshes/flag.mesh"),
    include_bytes!("../assets/meshes/cargo.mesh"),
    include_bytes!("../assets/meshes/halftrack.mesh"),
    include_bytes!("../assets/meshes/tank.mesh"),
    include_bytes!("../assets/meshes/artillery.mesh"),
    include_bytes!("../assets/meshes/pool.mesh"),
    include_bytes!("../assets/meshes/blob.mesh"),
    include_bytes!("../assets/meshes/hose.mesh"),
    include_bytes!("../assets/meshes/nozzle.mesh"),
    include_bytes!("../assets/meshes/medic.mesh"),
    include_bytes!("../assets/meshes/puff.mesh"),
    include_bytes!("../assets/meshes/bomb.mesh"),
    include_bytes!("../assets/meshes/turret.mesh"),
    include_bytes!("../assets/meshes/track.mesh"),
    include_bytes!("../assets/meshes/grenade.mesh"),
    include_bytes!("../assets/meshes/rocket.mesh"),
    include_bytes!("../assets/meshes/sniper.mesh"),
    include_bytes!("../assets/meshes/gunner.mesh"),
    include_bytes!("../assets/meshes/flamer.mesh"),
    include_bytes!("../assets/meshes/grenadier.mesh"),
    include_bytes!("../assets/meshes/rpg.mesh"),
    include_bytes!("../assets/meshes/field_medic.mesh"),
    include_bytes!("../assets/meshes/sergeant.mesh"),
    include_bytes!("../assets/meshes/mortar.mesh"),
    include_bytes!("../assets/meshes/pillbox.mesh"),
    include_bytes!("../assets/meshes/barricade.mesh"),
    include_bytes!("../assets/meshes/spikes.mesh"),
    include_bytes!("../assets/meshes/glue.mesh"),
    include_bytes!("../assets/meshes/mine.mesh"),
    include_bytes!("../assets/meshes/heavy_mine.mesh"),
    include_bytes!("../art/sugar_siege/ant.mesh"),
    include_bytes!("../art/sugar_siege/cricket.mesh"),
    include_bytes!("../art/sugar_siege/beetle.mesh"),
    include_bytes!("../assets/meshes/grenadier_legs.mesh"),
    include_bytes!("../assets/meshes/grenadier_chest.mesh"),
    include_bytes!("../assets/meshes/grenadier_head.mesh"),
    include_bytes!("../assets/meshes/rpg_legs.mesh"),
    include_bytes!("../assets/meshes/rpg_chest.mesh"),
    include_bytes!("../assets/meshes/rpg_head.mesh"),
    include_bytes!("../assets/meshes/gunner_legs.mesh"),
    include_bytes!("../assets/meshes/gunner_chest.mesh"),
    include_bytes!("../assets/meshes/gunner_head.mesh"),
    include_bytes!("../assets/meshes/sniper_legs.mesh"),
    include_bytes!("../assets/meshes/sniper_chest.mesh"),
    include_bytes!("../assets/meshes/sniper_head.mesh"),
    include_bytes!("../assets/meshes/mortar_legs.mesh"),
    include_bytes!("../assets/meshes/mortar_chest.mesh"),
    include_bytes!("../assets/meshes/mortar_head.mesh"),
];

const WHITE: Vec3 = vec3(1.0, 1.0, 1.0);
const RED: Vec3 = vec3(0.42, 0.035, 0.03);
const BLUE: Vec3 = vec3(0.03, 0.13, 0.2);
const YELLOW: Vec3 = vec3(0.55, 0.32, 0.05);
const TEAL: Vec3 = vec3(0.04, 0.24, 0.2);

pub struct Scene {
    pub map_sun: Option<Vec3>,
    pub props: Vec<(usize, Instance)>,
    pub obstacles: Vec<Obstacle>,
    pub setup: Option<Setup>,
}

pub struct Setup {
    pub survival: Option<sim::Arena>,
    pub size: sim::MapSize,
    pub homes: [[i32; 2]; 2],
    pub piles: Vec<[i32; 2]>,
    pub danger: Vec<u8>,
}

fn fixed(v: f32) -> i32 {
    (v * ONE as f32).round() as i32
}

impl Scene {
    fn put(&mut self, model: Model, position: Vec3, turn: f32, tint: Vec3) {
        let rotation = Quat::axis_angle(Vec3::UP, turn);
        self.props.push((model as usize, Instance { position, scale: 1.0, rotation, tint, kind: 0 }));
    }

    fn wall(&mut self, x: f32, z: f32, half_x: f32, half_z: f32, turn: f32) {
        self.obstacles.push(Obstacle::Rect {
            x: fixed(x),
            z: fixed(z),
            half_x: fixed(half_x),
            half_z: fixed(half_z),
            cos: fixed(turn.cos()),
            sin: fixed(turn.sin()),
        });
    }

    fn books(&mut self, x: f32, z: f32, turn: f32, colors: &[Vec3]) {
        for (i, tint) in colors.iter().enumerate() {
            let twist = ((i * 37 % 11) as f32 - 5.0) * 0.035;
            let shift = (i * 53 % 7) as f32 * 0.25 - 0.75;
            self.put(Model::Book, vec3(x + shift, 1.4 + i as f32 * 2.8, z - shift * 0.6), turn + twist, *tint);
        }
        self.wall(x, z, 11.6, 8.8, turn);
    }

    fn blocks(&mut self, x: f32, z: f32, turn: f32, tower: bool) {
        for (side, twist) in [(-1.95, 0.12), (1.95, -0.16)] {
            let (s, c) = turn.sin_cos();
            self.put(Model::Block, vec3(x + c * side, 1.68, z - s * side), turn + twist, WHITE);
        }
        if tower {
            self.put(Model::Block, vec3(x, 5.0, z), turn + 0.3, WHITE);
            let top = self.props.last_mut().unwrap();
            top.1.rotation = Quat::axis_angle(Vec3::UP, turn + 0.3) * Quat::axis_angle(vec3(0.0, 0.0, 1.0), std::f32::consts::FRAC_PI_2);
        }
        self.wall(x, z, 3.9, 2.0, turn);
    }

    fn pencil(&mut self, x: f32, z: f32, turn: f32) {
        self.put(Model::Pencil, vec3(x, 0.37, z), 0.0, WHITE);
        let lying = Quat::axis_angle(vec3(1.0, 0.0, 0.0), 0.52);
        self.props.last_mut().unwrap().1.rotation = Quat::axis_angle(Vec3::UP, turn) * lying;
        self.wall(x, z, 8.5, 0.4, turn);
    }

    fn mug(&mut self, x: f32, z: f32, turn: f32) {
        self.put(Model::Mug, vec3(x, 0.0, z), turn, WHITE);
        self.obstacles.push(Obstacle::Circle { x: fixed(x), z: fixed(z), radius: fixed(4.1) });
        self.obstacles.push(Obstacle::Circle { x: fixed(x + turn.cos() * 5.0), z: fixed(z - turn.sin() * 5.0), radius: fixed(1.6) });
    }

    pub fn arena() -> Scene {
        let mut s = Scene { props: Vec::new(), obstacles: Vec::new(), setup: None, map_sun: None };
        s.put(Model::Table, vec3(0.0, -2.0, 0.0), 0.0, WHITE);
        s.props[0].1.kind = 1;
        let half = std::f32::consts::PI;
        for (k, turn) in [(1.0, 0.0), (-1.0, half)] {
            s.books(k * 22.0, k * -22.0, 0.2 + turn, if k > 0.0 { &[RED, BLUE, YELLOW] } else { &[TEAL, YELLOW, RED] });
            s.books(k * -76.0, k * -46.0, 0.9 + turn, if k > 0.0 { &[YELLOW, TEAL] } else { &[BLUE, RED] });
            s.blocks(k * -48.0, k * 22.0, 0.35 + turn, true);
            s.blocks(k * -18.0, k * 70.0, 1.2 + turn, k > 0.0);
            s.mug(k * 26.0, k * -66.0, 0.7 + turn);
            s.pencil(k * -52.0, k * -8.0, 0.9 + turn);
        }
        s
    }

    pub fn tabletop() -> Scene {
        let mut s = Scene { props: Vec::new(), obstacles: Vec::new(), setup: None, map_sun: None };
        s.put(Model::Table, vec3(0.0, -2.0, 0.0), 0.0, WHITE);
        s.props[0].1.kind = 1;
        s.blocks(-14.0, -10.0, 0.25, true);
        s.blocks(30.0, 34.0, -0.7, true);
        s.blocks(-62.0, 30.0, 1.1, false);
        s.blocks(84.0, -18.0, 0.5, true);
        s.books(20.0, -26.0, 0.2, &[RED, BLUE, YELLOW]);
        s.books(-78.0, -40.0, -0.5, &[TEAL, RED]);
        s.books(-30.0, 56.0, 0.9, &[YELLOW, TEAL, BLUE, RED]);
        s.books(92.0, 48.0, -0.15, &[BLUE]);
        s.mug(-34.0, -50.0, 0.7);
        s.mug(62.0, -60.0, 2.6);
        s.pencil(4.0, 12.0, 0.42);
        s.pencil(-46.0, 4.0, -0.9);
        s.pencil(58.0, 10.0, 1.3);
        s
    }
}

const HEAPS: [[i32; 2]; 5] = [[-132, -2], [-94, 74], [-108, -70], [-46, 52], [-12, -58]];

pub const HOME: [i32; 2] = [-118 * ONE, 36 * ONE];

pub fn heaps() -> Vec<[i32; 2]> {
    HEAPS.iter().flat_map(|p| [p.map(|v| v * ONE), p.map(|v| -v * ONE)]).collect()
}

#[test]
fn toy_units_are_moulded_in_team_plastic_at_every_lod() {
    use kit::mesh;
    let models = [0, 1, TRUCK, TRUCK + 1, DOZER, CARGO + 1, CARGO + 2, CARGO + 3, 28];
    let specialists = SPECIALIST..SPECIALIST + sim::Kind::SPECIALISTS.len();
    for model in models.into_iter().map(|id| id as usize).chain(specialists) {
        let file = mesh::read(MESHES[FIRST_FIGURE + model]);
        for (level, lod) in file.lods.iter().enumerate() {
            // The resource bricks are separate, staged parts in the loaded truck mesh.
            for vertex in lod.vertices.chunks_exact(mesh::VERTEX_SIZE) {
                if model == TRUCK as usize + 1 && vertex[19] != 0 { continue; }
                // Skinned meshes repurpose the surface bytes for bone indices and blend weight.
                if matches!(model, 0 | 1 | 35 | 36 | 38 | 39 | 42) {
                    let (a, b) = (vertex[17] & 15, vertex[17] >> 4);
                    assert!(a < 10 && (b < 10 || (b == 15 && vertex[18] == 255)), "invalid skin on {model}");
                    continue;
                }
                assert_eq!(vertex[18], 255, "fixed paint on unit {model} at level {level}");
            }
        }
    }
}
