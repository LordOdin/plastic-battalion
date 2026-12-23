//! Rigid plastic parts. Layout coordinates are studs in X/Z and plates in Y.
use crate::mesher;
use kit::math::{Vec3, vec3};
use kit::mesh::{self, Vertex, encode_normal};

type Lod = (Vec<Vertex>, Vec<u16>);
const RED: [u8; 3] = [237, 38, 29];
const BLUE: [u8; 3] = [17, 105, 226];
const YELLOW: [u8; 3] = [255, 199, 15];
pub use kit::bricks::{BED, PITCH, PLATE};

type Color = [u8; 3];
const TEAM: Color = [255; 3];
const DARK: Color = [53, 64, 71];
const GLASS: Color = [38, 85, 109];
const IVORY: Color = [245, 239, 213];

struct Part {
    x: i32,
    z: i32,
    width: i32,
    depth: i32,
    y: i32,
    height: i32,
    stage: u8,
    color: Color,
}

struct Layout {
    origin: Vec3,
    parts: Vec<Part>,
    y: i32,
    stage: u8,
}

impl Layout {
    fn new(width: i32, depth: i32, bottom: Vec3) -> Self {
        Self {
            origin: bottom - vec3(width as f32, 0., depth as f32) * (PITCH * 0.5),
            parts: Vec::new(),
            y: 0,
            stage: 1,
        }
    }

    // Stage 1 is the foundation, 15 is the finished model.
    fn layer(&mut self, y: i32, stage: u8) {
        self.y = y;
        self.stage = stage;
    }

    fn brick(&mut self, x: i32, z: i32, width: i32, depth: i32, color: Color) {
        self.parts.push(Part {
            x,
            z,
            width,
            depth,
            y: self.y,
            height: 3,
            stage: self.stage,
            color,
        });
    }

    fn plate(&mut self, x: i32, z: i32, width: i32, depth: i32, color: Color) {
        self.parts.push(Part {
            x,
            z,
            width,
            depth,
            y: self.y,
            height: 1,
            stage: self.stage,
            color,
        });
    }

    // A compact load for the original truck well. The same four parts
    // appear at pickup and delivery, on the very same grid.
    fn cargo(&mut self, x: i32, z: i32, y: i32, stages: [u8; 4]) {
        self.layer(y, stages[0]);
        self.brick(x, z, 1, 2, BLUE);
        self.layer(y, stages[1]);
        self.brick(x + 1, z, 1, 2, YELLOW);
        self.layer(y + 3, stages[2]);
        self.brick(x, z, 2, 1, RED);
        self.layer(y + 3, stages[3]);
        self.brick(x, z + 1, 1, 1, YELLOW);
    }

    fn stack(&mut self, x: i32, z: i32, y: i32, stages: [u8; 3]) {
        self.layer(y, stages[0]);
        self.brick(x, z, 2, 4, BLUE);
        self.layer(y, stages[1]);
        self.brick(x + 2, z, 2, 4, YELLOW);
        self.layer(y + 3, stages[2]);
        self.brick(x, z, 4, 2, RED);
    }
}

fn quarters() -> Layout {
    let mut a = Layout::new(32, 32, Vec3::ZERO);
    for x in (0..32).step_by(8) {
        for z in (0..32).step_by(8) {
            a.plate(x, z, 8, 8, DARK);
        }
    }
    // Broad lower storey. The front faces +X, with two window bays
    // flanking a central pair of doors under a projecting canopy.
    for (y, stage) in [(1, 2), (4, 3), (7, 4), (10, 5)] {
        a.layer(y, stage);
        let pane = if y == 4 || y == 7 { GLASS } else { TEAM };
        for z in [4, 26] {
            for x in [3, 9, 15] {
                a.brick(x, z, 2, 2, TEAM);
                a.brick(x + 2, z, 4, 2, pane);
            }
            a.brick(21, z, 4, 2, TEAM);
        }
        for z in [6, 12, 18] {
            a.brick(3, z, 2, 6, TEAM);
        }
        a.brick(3, 24, 2, 2, TEAM);
        for z in [6, 12, 18, 24] {
            a.brick(23, z, 2, 2, TEAM);
            if y < 10 || z == 6 || z == 24 {
                a.brick(25, z, 1, 2, if y == 7 { IVORY } else { TEAM });
            }
        }
        for z in [8, 20] {
            a.brick(23, z, 2, 4, pane);
        }
        if y < 10 {
            for z in [14, 16] {
                a.brick(23, z, 1, 2, if y == 7 { GLASS } else { DARK });
            }
        } else {
            a.brick(23, 14, 2, 4, TEAM);
            a.plate(25, 12, 4, 8, IVORY);
        }
    }
    // Front steps, parapets and striped gate posts.
    for (y, stage, w) in [(1, 2, 8), (2, 3, 6), (3, 4, 4)] {
        a.layer(y, stage);
        a.plate(24, 14, w, 4, if y == 2 { TEAM } else { DARK });
    }
    for (y, stage) in [(1, 2), (4, 3)] {
        a.layer(y, stage);
        for z in [1, 30] {
            for x in [1, 9, 17] {
                a.brick(x, z, 8, 1, TEAM);
            }
        }
        for z in [4, 8, 20, 24] {
            a.brick(30, z, 1, 4, TEAM);
        }
        for z in [11, 19] {
            a.brick(28, z, 2, 2, if y == 1 { TEAM } else { IVORY });
        }
    }
    a.layer(7, 4);
    for z in [11, 19] {
        a.plate(28, z, 2, 2, RED);
    }

    // Fit the double roof as a unit. Interior columns support the seams.
    for (y, stage) in [(1, 2), (4, 3), (7, 4), (10, 5)] {
        a.layer(y, stage);
        for x in [10, 18] {
            for z in [10, 20] {
                a.brick(x, z, 2, 2, TEAM);
            }
        }
    }
    for (y, stage, color) in [(13, 6, DARK), (14, 6, TEAM)] {
        a.layer(y, stage);
        for x in [2, 10, 18] {
            for z in [3, 11, 19] {
                a.plate(x, z, 8, if z == 19 { 10 } else { 8 }, color);
            }
        }
    }
    a.layer(15, 8);
    for z in [4, 10, 16, 22] {
        a.brick(25, z, 1, 6, TEAM);
    }
    for z in [3, 28] {
        for x in [2, 10, 18] {
            a.brick(x, z, 8, 1, TEAM);
        }
    }
    // H marking on the landing pad, with four amber corner lights.
    for x in [8, 16] {
        a.plate(x, 20, 2, 6, IVORY);
    }
    a.plate(10, 22, 6, 2, IVORY);
    for x in [6, 19] {
        for z in [19, 26] {
            a.plate(x, z, 1, 1, YELLOW);
        }
    }
    // Glazed command room, overhanging trim, radar and vent cabinet.
    for (y, stage) in [(15, 8), (18, 9), (21, 10), (24, 11)] {
        a.layer(y, stage);
        let band = if y == 18 || y == 21 { GLASS } else { TEAM };
        for z in [6, 16] {
            for x in [6, 11] {
                a.brick(x, z, 2, 2, TEAM);
                a.brick(x + 2, z, 3, 2, band);
            }
            a.brick(16, z, 2, 2, TEAM);
        }
        for x in [6, 16] {
            a.brick(x, 8, 2, 4, band);
            a.brick(x, 12, 2, 4, band);
        }
    }
    for (y, stage, color) in [(27, 12, IVORY), (28, 12, TEAM)] {
        a.layer(y, stage);
        for x in [5, 11] {
            for z in [5, 11] {
                a.plate(x, z, if x == 5 { 6 } else { 8 }, if z == 5 { 6 } else { 8 }, color);
            }
        }
    }
    a.layer(29, 14);
    a.brick(6, 15, 6, 2, DARK);
    a.layer(32, 15);
    for x in [6, 8, 10] {
        a.plate(x, 15, 1, 2, IVORY);
    }
    a
}

fn barracks() -> Layout {
    let mut a = Layout::new(12, 10, Vec3::ZERO);
    for x in [0, 6] {
        a.plate(x, 0, 6, 6, DARK);
        a.plate(x, 6, 6, 4, DARK);
    }
    // Three narrow windows on each side of the open troop entrance.
    for (y, stage) in [(1, 2), (4, 4), (7, 6), (10, 8)] {
        a.layer(y, stage);
        for z in [0, 8] {
            for x in [0, 4, 8] {
                a.brick(x, z, 2, 2, TEAM);
                a.brick(x + 2, z, 2, 2, if y == 4 || y == 7 { GLASS } else { TEAM });
            }
        }
        a.brick(0, 2, 2, 6, TEAM);
        for z in [2, 7] {
            a.brick(10, z, 2, 1, TEAM);
        }
    }
    // Corbelled roof, steps narrowing by one stud on each side.
    for (y, stage, inset, color) in [(13, 9, 0, DARK), (14, 10, 1, TEAM), (15, 11, 2, TEAM), (16, 12, 3, TEAM)] {
        a.layer(y, stage);
        for x in [0, 4, 8] {
            a.plate(x, inset, 4, 10 - 2 * inset, color);
        }
    }
    a.layer(17, 13);
    for x in [0, 4, 8] {
        a.plate(x, 4, 4, 2, IVORY);
    }
    for x in [2, 8] {
        a.layer(18, 14);
        a.brick(x, 4, 2, 2, DARK);
        a.layer(21, 15);
        a.plate(x, 4, 2, 2, TEAM);
    }
    a
}

fn depot() -> Layout {
    let mut a = Layout::new(10, 10, Vec3::ZERO);
    for x in [0, 4] {
        let w = if x == 0 { 4 } else { 6 };
        a.plate(x, 0, w, 4, DARK);
        a.plate(x, 4, w, 6, DARK);
    }
    // Low side rails and a high back wall under a striped loading canopy.
    for (y, stage) in [(1, 2), (4, 4), (7, 6), (10, 8)] {
        a.layer(y, stage);
        for z in [0, 8] {
            a.brick(0, z, 2, 2, TEAM);
        }
        a.brick(0, 2, 2, 6, TEAM);
        if y <= 4 {
            for z in [0, 9] {
                a.brick(2, z, 4, 1, TEAM);
                a.brick(6, z, 4, 1, TEAM);
            }
        }
    }
    a.layer(13, 9);
    a.plate(0, 0, 4, 6, TEAM);
    a.plate(0, 6, 4, 4, TEAM);
    a.layer(14, 10);
    for z in 0..10 {
        a.plate(2, z, 2, 1, if z % 2 == 0 { YELLOW } else { DARK });
    }
    a.stack(2, 1, 1, [11, 11, 12]);
    a.stack(2, 5, 1, [11, 11, 12]);
    a.stack(6, 3, 1, [13, 14, 15]);
    a.cargo(7, 1, 1, [13, 13, 14, 15]);
    a
}

fn vehicle_depot() -> Layout {
    let mut a = Layout::new(16, 14, Vec3::ZERO);
    for x in [0, 8] {
        a.plate(x, 0, 8, 8, DARK);
        a.plate(x, 8, 8, 6, DARK);
    }
    // A drive-through-sized portal with striped jambs, clerestory and gantry.
    for (i, y) in [1, 4, 7, 10, 13].into_iter().enumerate() {
        a.layer(y, 2 + i as u8);
        for z in [0, 12] {
            a.brick(0, z, 4, 2, TEAM);
            a.brick(4, z, 4, 2, if y == 10 { GLASS } else { TEAM });
            a.brick(8, z, 4, 2, TEAM);
            a.brick(12, z, 2, 2, TEAM);
        }
        a.brick(0, 2, 2, 6, TEAM);
        a.brick(0, 8, 2, 4, TEAM);
        for z in [2, 10] {
            a.brick(12, z, 2, 2, if i % 2 == 0 { YELLOW } else { DARK });
        }
    }
    a.layer(16, 7);
    for z in [0, 6] {
        a.plate(0, z, 8, if z == 0 { 6 } else { 8 }, DARK);
        a.plate(8, z, 6, if z == 0 { 6 } else { 8 }, DARK);
    }
    a.layer(17, 9);
    for x in [0, 6] {
        for z in [0, 8] {
            a.plate(x, z, 6, if z == 0 { 8 } else { 6 }, TEAM);
        }
    }
    for z in (0..14).step_by(2) {
        a.plate(12, z, 4, 2, if z % 4 == 0 { YELLOW } else { DARK });
    }
    a.layer(18, 11);
    for z in [2, 8] {
        a.brick(1, z, 4, 4, DARK);
        a.plate(7, z, 4, 4, GLASS);
    }
    a.layer(21, 15);
    for z in [2, 4, 8, 10] {
        a.plate(1, z, 4, 1, IVORY);
    }
    a
}

fn pillbox() -> Layout {
    let mut a = Layout::new(8, 8, Vec3::ZERO);
    for x in [0, 4] { a.plate(x, 0, 4, 8, DARK); }
    // Interlocking lower courses, four recessed firing slits and an overhanging cap.
    for (y, stage) in [(1, 2), (4, 5), (7, 8)] {
        a.layer(y, stage);
        for x in [0, 6] {
            for z in [0, 6] { a.brick(x, z, 2, 2, TEAM); }
        }
        let inset = i32::from(y == 7);
        let color = if y == 7 { DARK } else { TEAM };
        for edge in [inset, 6 - inset] {
            a.brick(2, edge, 4, 2 - inset, color);
            a.brick(edge, 2, 2 - inset, 4, color);
        }
    }
    a.layer(10, 11);
    for z in [0, 4] { a.plate(0, z, 8, 4, TEAM); }
    a.layer(11, 13);
    for x in [1, 5] { a.plate(x, 1, 2, 6, TEAM); }
    for z in [1, 5] { a.plate(3, z, 2, 2, TEAM); }
    a.plate(3, 3, 2, 2, DARK);
    a.layer(12, 15);
    a.plate(3, 3, 2, 1, IVORY);
    a
}

fn barricade() -> Layout {
    let mut a = Layout::new(9, 3, Vec3::ZERO);
    for x in [0, 3, 6] { a.plate(x, 0, 3, 3, DARK); }
    a.layer(1, 4);
    for x in [0, 3, 6] { a.brick(x, 0, 3, 3, TEAM); }
    a.layer(4, 9);
    for x in 0..9 { a.brick(x, 1, 1, 1, if x % 2 == 0 { DARK } else { YELLOW }); }
    a.layer(7, 15);
    a.plate(0, 1, 5, 1, TEAM);
    a.plate(5, 1, 4, 1, TEAM);
    a
}

fn trap(spikes: bool) -> Layout {
    let mut a = Layout::new(5, 5, Vec3::ZERO);
    a.plate(0, 0, 5, 5, TEAM);
    a.layer(1, 5);
    if spikes {
        for x in [0, 2, 4] {
            for z in [0, 2, 4] { a.brick(x, z, 1, 1, DARK); }
        }
        a.layer(4, 15);
        for x in [0, 2, 4] {
            for z in [0, 2, 4] { a.plate(x, z, 1, 1, IVORY); }
        }
    } else {
        a.plate(0, 1, 5, 3, BLUE);
        for z in [0, 4] { a.plate(1, z, 3, 1, BLUE); }
        a.layer(2, 15);
        for (x, z) in [(1, 2), (2, 1), (3, 3)] { a.plate(x, z, 1, 1, [84, 225, 245]); }
    }
    a
}

fn mine(heavy: bool) -> Layout {
    let size = if heavy { 4 } else { 3 };
    let mut a = Layout::new(size, size, Vec3::ZERO);
    a.plate(0, 0, size, size, DARK);
    a.layer(1, 7);
    for edge in [0, size - 1] {
        a.plate(edge, 0, 1, size, TEAM);
        a.plate(1, edge, size - 2, 1, if heavy { YELLOW } else { TEAM });
    }
    a.plate(1, 1, size - 2, size - 2, DARK);
    a.layer(2, 15);
    a.plate(1, 1, size - 2, size - 2, RED);
    a
}

fn wall() -> Layout {
    let mut a = Layout::new(4, 4, Vec3::ZERO);
    a.plate(0, 0, 4, 4, DARK);
    for row in 0..4 {
        a.layer(1 + row * 3, 3 + 3 * row as u8);
        for offset in [0, 2] {
            if row % 2 == 0 {
                a.brick(0, offset, 4, 2, TEAM);
            } else {
                a.brick(offset, 0, 2, 4, TEAM);
            }
        }
    }
    a.layer(13, 14);
    a.plate(0, 0, 4, 4, DARK);
    a.layer(14, 15);
    for x in [0, 2] {
        for z in [0, 2] {
            a.plate(x, z, 2, 2, TEAM);
        }
    }
    a
}

fn tower() -> Layout {
    let mut a = Layout::new(6, 6, Vec3::ZERO);
    a.plate(0, 0, 6, 6, DARK);
    for (y, stage) in [(1, 2), (4, 3), (7, 4), (10, 5), (13, 6)] {
        a.layer(y, stage);
        for x in [0, 4] {
            for z in [0, 4] {
                a.brick(x, z, 2, 2, TEAM);
            }
        }
    }
    for (y, stage, color) in [(16, 7, DARK), (17, 8, TEAM), (33, 14, IVORY)] {
        a.layer(y, stage);
        for x in [0, 3] {
            a.plate(x, 0, 3, 6, color);
        }
    }
    // Thin corner supports leave room for the sentry and the firing slit.
    for (y, stage) in [(18, 9), (21, 10), (24, 11), (27, 12), (30, 13)] {
        a.layer(y, stage);
        for x in [0, 5] {
            for z in [0, 5] {
                a.brick(x, z, 1, 1, TEAM);
            }
        }
        if y == 18 {
            for z in [0, 5] {
                a.brick(1, z, 4, 1, TEAM);
            }
            for x in [0, 5] {
                a.brick(x, 1, 1, 4, TEAM);
            }
        }
    }
    a.layer(34, 15);
    a.plate(0, 0, 6, 6, TEAM);
    a.layer(35, 15);
    a.plate(1, 1, 4, 4, TEAM);
    a
}

fn heap() -> Layout {
    // Fifteen bricks, interlocked so removing the topmost part always leaves
    // a supported stack. The innermost ground bricks are collected last.
    let mut a = Layout::new(8, 8, Vec3::ZERO);
    for (stage, x, z, color) in [(1, 2, 2, BLUE), (2, 4, 2, YELLOW), (3, 0, 2, RED), (4, 6, 2, BLUE)] {
        a.layer(0, stage);
        a.brick(x, z, 2, 4, color);
    }
    for (stage, y, x, z, color) in [
        (5, 0, 0, 0, YELLOW),
        (6, 0, 4, 6, RED),
        (7, 0, 0, 6, BLUE),
        (8, 0, 4, 0, RED),
        (9, 3, 0, 2, BLUE),
        (10, 3, 4, 2, YELLOW),
        (11, 3, 2, 4, RED),
    ] {
        a.layer(y, stage);
        a.brick(x, z, 4, 2, color);
    }
    a.cargo(3, 3, 6, [12, 13, 14, 15]);
    a
}

struct Stack<'a> {
    mesh: &'a mut Lod,
    center: Vec3,
    extent: f32,
    sides: u16,
    building: bool,
}

impl Stack<'_> {
    fn encode(&self, p: Vec3) -> [i16; 3] {
        let q = (p - self.center) * (32767.0 / self.extent);
        [q.x, q.y, q.z].map(|v| {
            assert!(v.abs() <= 32767.5);
            v.round() as i16
        })
    }

    fn stud(&mut self, p: Vec3, color: Color, visibility: u8) {
        // Covered studs are seen only briefly during construction.
        let n = if visibility != 0 && self.building { 4 } else { self.sides };
        let start = u16::try_from(self.mesh.0.len()).unwrap();
        // Lower edge, smooth wall, rolled lip and flat cap.
        let profile: &[(f32, f32, f32, u8)] = if n >= 12 {
            &[
                (0.30, -0.01, 0., 171),
                (0.30, 0.193, 0., 249),
                (0.29, 0.215, 0.65, 255),
                (0.27, 0.225, 1., 255),
            ]
        } else if n <= 5 {
            &[(0.30, -0.01, 0., 177), (0.30, 0.225, 1., 255)]
        } else {
            &[(0.30, -0.01, 0., 177), (0.30, 0.20, 0., 249), (0.27, 0.225, 1., 255)]
        };
        assert!(self.mesh.0.len() + profile.len() * n as usize <= u16::MAX as usize);
        for (ring, &(radius, y, up, ao)) in profile.iter().enumerate() {
            for i in 0..n {
                let (s, c) = (std::f32::consts::TAU * i as f32 / n as f32).sin_cos();
                let radial = vec3(c, 0., -s);
                let normal = (radial * (1.0 - up) + Vec3::UP * up).normalize();
                let position = self.encode(p + (radial * radius + Vec3::UP * y) * PITCH);
                self.mesh.0.push(Vertex {
                    position,
                    thickness: 65535,
                    normal: encode_normal(normal),
                    color: [color[0], color[1], color[2], ao],
                    surface: [64, 0, if color == TEAM { 255 } else { 0 }, visibility],
                });
                if ring > 0 {
                    let lower = start + (ring as u16 - 1) * n;
                    let a = lower + i;
                    let b = lower + (i + 1) % n;
                    self.mesh.1.extend([a, b, b + n, a, b + n, a + n]);
                }
            }
        }
        let cap = start + (profile.len() as u16 - 1) * n;
        for i in 1..n - 1 {
            self.mesh.1.extend([cap, cap + i, cap + i + 1]);
        }
    }

    fn build(&mut self, layout: &Layout) {
        // Give every rigid brick a stable one-based ordinal, including its studs.
        // Place low pieces first so later drops never pass through a roof.
        let mut order: Vec<usize> = (0..layout.parts.len()).collect();
        order.sort_by_key(|&i| (layout.parts[i].y, layout.parts[i].stage));
        let mut ids = vec![0; order.len()];
        for (n, &i) in order.iter().enumerate() {
            ids[i] = u16::try_from(n + 1).unwrap();
        }
        for (part_index, part) in layout.parts.iter().enumerate() {
            let Part {
                x,
                z,
                width,
                depth,
                y,
                height,
                stage,
                color,
            } = *part;
            let corner = layout.origin + vec3(x as f32 * PITCH, y as f32 * PLATE, z as f32 * PITCH);
            let size = vec3(width as f32 * PITCH, height as f32 * PLATE, depth as f32 * PITCH);
            let half = (size - vec3(0.028, 0., 0.028) * PITCH) * 0.5;
            let (vertices, indices) = mesher::bevel_box(half, 0.043 * PITCH, color, 0.275);
            assert!(self.mesh.0.len() + vertices.len() <= u16::MAX as usize);
            let offset = self.mesh.0.len() as u16;
            for mut v in vertices {
                let [dx, dy, dz] = v.position.map(|i| i as f32 * half.max_element() / 32767.);
                v.position = self.encode(corner + size * 0.5 + vec3(dx, dy, dz));
                v.surface[2] = if color == TEAM { 255 } else { 0 };
                v.surface[3] = if self.building { 0 } else { stage };
                v.color[3] = if dy < 0. { 200 } else { 255 };
                self.mesh.0.push(v);
            }
            self.mesh.1.extend(indices.into_iter().map(|i| i + offset));
            for col in 0..width {
                for row in 0..depth {
                    let cover = layout.parts.iter().position(|p| {
                        p.y == y + height && (p.x..p.x + p.width).contains(&(x + col)) && (p.z..p.z + p.depth).contains(&(z + row))
                    });
                    // Buildings store the distance to the brick covering this stud.
                    // Loose cargo and piles retain the original two four-bit stages.
                    let visibility = if self.building {
                        cover.map_or(0, |i| {
                            let delta = ids[i] - ids[part_index];
                            assert!((1..255).contains(&delta));
                            delta as u8
                        })
                    } else {
                        let until = cover.map_or(0, |i| layout.parts[i].stage);
                        if until == stage { continue; }
                        stage | until << 4
                    };
                    let pos = corner + vec3((col as f32 + 0.5) * PITCH, size.y, (row as f32 + 0.5) * PITCH);
                    self.stud(pos, color, visibility);
                }
            }
            if self.building {
                // All bricks have constant optical thickness, freeing this word for the ID.
                for v in &mut self.mesh.0[offset as usize..] {
                    v.thickness = ids[part_index];
                }
            }
        }
    }
}

fn layout(name: &str) -> Option<Layout> {
    Some(match name {
        "quarters" => quarters(),
        "barracks" => barracks(),
        "tower" => tower(),
        "wall" => wall(),
        "pillbox" => pillbox(),
        "barricade" => barricade(),
        "spikes" => trap(true),
        "glue" => trap(false),
        "mine" => mine(false),
        "heavy_mine" => mine(true),
        "vehicle_depot" => vehicle_depot(),
        "depot" => depot(),
        "heap" => heap(),
        "truck_full" => {
            // The original truck well takes two studs in each direction.
            let mut a = Layout::new(2, 2, BED);
            a.cargo(0, 0, 0, [1; 4]);
            a
        }
        _ => return None,
    })
}

pub fn append(name: &str, center: Vec3, extent: f32, lods: &mut [Lod]) {
    let Some(layout) = layout(name) else { return };
    // The HQ also needs temporary studs between individual roof plates. Keep its indices within u16.
    let detail = if name == "quarters" { [7, 6, 5, 4] } else { [16, 12, 8, 6] };
    for (mesh, sides) in lods.iter_mut().zip(detail) {
        // Radio equipment and the guard arrive on completion.
        if name == "quarters" || name == "tower" {
            for v in &mut mesh.0 {
                v.surface[3] = 255;
            }
        }
        let mut stack = Stack {
            mesh,
            center,
            extent,
            sides,
            building: name != "heap" && name != "truck_full",
        };
        stack.build(&layout);
    }
}

pub fn standalone(name: &str) -> Vec<u8> {
    if name == "cargo" {
        // Use the truck's real load, with each piece pivoting about its own base.
        // A one-stage visibility interval selects one rigid piece per instance.
        let mut lods = vec![Lod::default(); 4];
        for (i, part) in layout("truck_full").unwrap().parts.iter().enumerate() {
            let mut single = Layout::new(part.width, part.depth, Vec3::ZERO);
            single.brick(0, 0, part.width, part.depth, part.color);
            for (mesh, sides) in lods.iter_mut().zip([16, 12, 8, 6]) {
                let start = mesh.0.len();
                Stack { mesh, center: Vec3::ZERO, extent: 1.3, sides, building: false }.build(&single);
                let stage = i as u8 + 1;
                for v in &mut mesh.0[start..] {
                    v.surface[3] = stage | (stage + 1) << 4;
                }
            }
        }
        return mesh::write(Vec3::ZERO, 1.3, &lods);
    }
    let (center, extent) = match name {
        "pillbox" | "barricade" => (vec3(0., 2., 0.), 4.3),
        "spikes" | "glue" | "mine" | "heavy_mine" => (vec3(0., 1., 0.), 2.4),
        "wall" => (vec3(0., 2.7, 0.), 3.),
        "heap" => (vec3(0., 2.3, 0.), 3.5),
        "vehicle_depot" => (vec3(0., 4., 0.), 7.),
        "barracks" => (vec3(0., 4., 0.), 5.3),
        "depot" => (vec3(0., 3., 0.), 4.4),
        _ => unreachable!(),
    };
    let mut lods = vec![Lod::default(); 4];
    append(name, center, extent, &mut lods);
    mesh::write(center, extent, &lods)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_piece_is_supported_and_clear_at_placement() {
        for name in ["quarters", "barracks", "vehicle_depot", "tower", "wall", "depot", "heap", "truck_full"] {
            let layout = layout(name).unwrap();
            let mut cells = std::collections::HashMap::new();
            for part in &layout.parts {
                assert!((1..=15).contains(&part.stage));
                for x in part.x..part.x + part.width {
                    for z in part.z..part.z + part.depth {
                        for y in part.y..part.y + part.height {
                            assert!(cells.insert((x, y, z), part.stage).is_none(), "{name} overlap at {x}/{y}/{z}");
                        }
                    }
                }
            }
            for p in &layout.parts {
                let supported = (p.x..p.x + p.width)
                    .any(|x| (p.z..p.z + p.depth).any(|z| cells.get(&(x, p.y - 1, z)).is_some_and(|&stage| stage <= p.stage)));
                assert!(p.y == 0 || supported, "{name} unsupported at {}/{}/{}", p.x, p.y, p.z);
            }
        }
    }

    #[test]
    fn cargo_matches_salvage_at_every_detail_level() {
        let cargo = layout("truck_full").unwrap();
        for name in ["heap", "depot", "truck_full"] {
            let parts = layout(name).unwrap().parts;
            let mut lods = vec![Lod::default(); 4];
            let center = vec3(0., 2., 0.);
            let extent = 5.;
            append(name, center, extent, &mut lods);
            for (vertices, indices) in lods {
                assert!(indices.iter().all(|&i| (i as usize) < vertices.len()));
                for tri in indices.chunks_exact(3) {
                    assert!(
                        tri.iter()
                            .all(|&i| vertices[i as usize].surface[3] == vertices[tri[0] as usize].surface[3])
                    );
                }
                // All three layouts finish with the same four bevelled brick bodies.
                let bodies: Vec<_> = vertices.iter().filter(|v| v.surface[0] != 64).collect();
                assert_eq!(bodies.len(), 24 * parts.len());
                for (body, part) in bodies[bodies.len() - 24 * cargo.parts.len()..].chunks_exact(24).zip(&cargo.parts) {
                    let mut lo = vec3(10., 10., 10.);
                    let mut hi = -lo;
                    for v in body {
                        assert_eq!(v.color[..3], part.color);
                        assert_eq!(v.surface[2], 0);
                        let [x, y, z] = v.position.map(|c| c as f32 * extent / 32767.);
                        let p = center + vec3(x, y, z);
                        lo = lo.min(p);
                        hi = hi.max(p);
                    }
                    let d = hi - lo;
                    assert!((d.x - (part.width as f32 - 0.028) * PITCH).abs() < 0.001);
                    assert!((d.z - (part.depth as f32 - 0.028) * PITCH).abs() < 0.001);
                    assert!((d.y - 3. * PLATE).abs() < 0.001);
                    if name == "truck_full" {
                        assert!(lo.x >= -1.1 && hi.x <= 1.1 && lo.z >= -2.67 && hi.z <= -0.13);
                        assert!(lo.y >= BED.y - 0.001);
                    }
                }
            }
        }
    }

    #[test]
    fn pile_depletes_by_one_piece_and_fits_the_collection_obstacle() {
        let heap = heap();
        for stage in 1..=15 {
            assert_eq!(heap.parts.iter().filter(|p| p.stage <= stage).count(), stage as usize);
        }
        let data = standalone("heap");
        let mesh = mesh::read(&data);
        assert_eq!(mesh.lods.len(), 4);
        let mut previous = u32::MAX;
        for lod in mesh.lods {
            assert!(lod.index_count < previous && lod.index_count % 3 == 0);
            previous = lod.index_count;
            let mut bottom = f32::MAX;
            let mut top = f32::MIN;
            for v in lod.vertices.chunks_exact(mesh::VERTEX_SIZE) {
                let axis = |i: usize| i16::from_le_bytes([v[i], v[i + 1]]) as f32 * mesh.extent / 32767.;
                let p = mesh.center + vec3(axis(0), axis(2), axis(4));
                assert!(p.x.hypot(p.z) <= 5.);
                bottom = bottom.min(p.y);
                top = top.max(p.y);
                assert_eq!(v[18], 0);
            }
            assert!(bottom.abs() < 0.001 && (top - (12. * PLATE + 0.225 * PITCH)).abs() < 0.001);
        }
    }
}
