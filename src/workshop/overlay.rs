use super::*;
use state::{Sel::*, Tab, Tool::*};
use ui::{ATLAS, Point};
type Color = [u8; 4];
const GOLD: Color = [255, 215, 80, 255];
const CYAN: Color = [74, 237, 246, 255];
const RED: Color = [245, 100, 77, 255];
const GREEN: Color = [146, 237, 89, 255];

struct Canvas<'a> {
    v: &'a View,
    points: Vec<Point>,
    clip: [i32; 4],
}
impl Canvas<'_> {
    fn quad(&mut self, pts: [Vec2; 4], c: Color) {
        if self.points.len() > 47500 {
            return;
        }
        let [l, t, r, b] = self.clip;
        if pts.iter().all(|p| p.x < l as f32)
            || pts.iter().all(|p| p.y < t as f32)
            || pts.iter().all(|p| p.x > r as f32)
            || pts.iter().all(|p| p.y > b as f32)
        {
            return;
        }
        let a = c[3] as u16;
        let colour = [(c[0] as u16 * a / 255) as u8, (c[1] as u16 * a / 255) as u8, (c[2] as u16 * a / 255) as u8, c[3]];
        for i in [0, 1, 2, 2, 3, 0] {
            self.points.push(Point { position: pts[i].to_array(), uv: [0.5 / ATLAS as f32; 2], colour, clip: self.clip })
        }
    }
    fn line(&mut self, a: Vec2, b: Vec2, w: f32, c: Color) {
        let n = (b - a).normalize_or_zero().perp() * w * 0.5;
        self.quad([a - n, b - n, b + n, a + n], c)
    }
    fn world(&mut self, a: Vec3, b: Vec3, w: f32, c: Color) {
        if let Some((x, y)) = self.v.project(a).zip(self.v.project(b)) {
            self.line(x, y, w, c)
        }
    }
    fn edge(&mut self, a: Vec2, b: Vec2, w: f32, c: Color) {
        self.world(flat(a), flat(b), w, c)
    }
    fn dot(&mut self, p: Vec2, r: f32, c: Color) {
        self.line(p - Vec2::X * r, p + Vec2::X * r, r * 2., c)
    }
    fn ring(&mut self, p: Vec2, r: f32, c: Color) {
        let at = |n: usize| p + r * Vec2::from_angle(n as f32 * std::f32::consts::TAU / 24.);
        for i in 0..24 {
            self.edge(at(i), at(i + 1), 2., c)
        }
    }
    fn poly(&mut self, v: &[Vec2], w: f32, c: Color) {
        for (&a, &b) in v.iter().zip(v.iter().cycle().skip(1)) {
            self.edge(a, b, w, c)
        }
    }
    fn bounds(&mut self, b: Bounds) {
        if !b.min.is_finite() {
            return;
        }
        let a = b.corners();
        for i in 0..8 {
            for j in [1, 2, 4] {
                if i & j == 0 {
                    self.world(a[i], a[i | j], 2., GOLD)
                }
            }
        }
    }
    fn grid(&mut self, n: &Nav, mesh: bool) {
        let w = n.size.x as usize;
        let h = n.size.y as usize;
        for y in 0..h {
            let mut x = 0;
            let class = |i| {
                if n.state[i] == 2 {
                    2
                } else if n.danger[i] > 0 {
                    3
                } else {
                    n.state[i]
                }
            };
            while x < w {
                let i = y * w + x;
                let k = class(i);
                let mut j = x + 1;
                while j < w && class(y * w + j) == k {
                    j += 1
                }
                let a = n.center(i) - Vec2::ONE;
                let b = n.center(y * w + j - 1) + Vec2::ONE;
                let corners = [a, Vec2::new(b.x, a.y), b, Vec2::new(a.x, b.y)].map(|p| self.v.project(flat(p)));
                if let [Some(a), Some(b), Some(c), Some(d)] = corners {
                    self.quad(
                        [a, b, c, d],
                        [[98, 220, 111, 50], [245, 190, 45, 88], [232, 47, 42, 95], [40, 153, 255, 110]][k as usize],
                    );
                }
                x = j;
            }
        }
        // Merge contiguous cell edges. The diagonals give a triangle per half-cell.
        if mesh {
            let ink = [182, 254, 232, 102];
            let mut scan = |mut x: i32, mut y: i32, dx: i32, dy: i32| {
                let mut start = None;
                loop {
                    let p = Vec2::new(x as f32, y as f32) * 2. - n.size;
                    let end = x >= w as i32 || y >= h as i32;
                    if end || n.state[y as usize * w + x as usize] == 2 {
                        if let Some(a) = start.take() {
                            self.edge(a, p, 0.85, ink)
                        }
                        if end {
                            break;
                        }
                    } else {
                        start.get_or_insert(p);
                    }
                    x += dx;
                    y += dy;
                }
            };
            for y in 0..h as i32 {
                scan(0, y, 1, 0);
                scan(0, y, 1, 1)
            }
            for x in 0..w as i32 {
                scan(x, 0, 0, 1);
                if x != 0 {
                    scan(x, 0, 1, 1)
                }
            }
        }
    }
}
impl Editor {
    pub fn overlay_points(&self) -> Vec<Point> {
        let size = self.view.size;
        let mut c = Canvas { v: &self.view, points: vec![], clip: [274, 112, size.x as i32 - 274, size.y as i32 - 42] };
        if self.pending.is_some() {
            return vec![];
        }
        let nav = self.tab == Tab::Nav;
        let s = self.nav.size;
        if self.grid || self.objects.is_empty() {
            for (a, b) in [(s.x, s.y), (-s.y, s.x)] {
                for i in -(a.abs() as i32 / 10)..=a.abs() as i32 / 10 {
                    let at = |z| if a < 0. { Vec2::new(z, i as f32 * 10.) } else { Vec2::new(i as f32 * 10., z) };
                    c.edge(at(-b), at(b), if i == 0 { 2. } else { 1. }, [216, 241, 179, 95]);
                }
            }
        }
        if nav {
            if self.cells || self.triangles {
                c.grid(&self.nav, self.triangles)
            }
            for (i, a) in self.doc.areas.iter().enumerate() {
                let picked = self.selected == Some(Area(i));
                let color = if picked {
                    GOLD
                } else {
                    match a.kind.as_str() {
                        "walk" => GREEN,
                        "cut" => RED,
                        _ => CYAN,
                    }
                };
                c.poly(&a.points, if picked { 4. } else { 2. }, color);
                if picked {
                    for &pt in &a.points {
                        if let Some(p) = self.view.project(flat(pt)) {
                            c.dot(p, 7., [15, 25, 25, 255]);
                            c.dot(p, 5., GOLD)
                        }
                    }
                }
            }
            if self.route {
                for q in self.nav.route.windows(2) {
                    c.edge(q[0], q[1], 4., GOLD)
                }
                for &p in &self.probe {
                    c.ring(p, 4., CYAN)
                }
            }
            for q in self.drawing.windows(2) {
                c.edge(q[0], q[1], 3., GOLD)
            }
            for &p in &self.drawing {
                if let Some(q) = self.view.project(flat(p)) {
                    c.dot(q, 5., GOLD)
                }
            }
            if let Some(pt) = self.drawing.last()
                && let Some(p) = self.view.project(flat(*pt))
            {
                c.line(p, self.mouse, 2., GOLD)
            }
        }
        if self.overlay || self.tab == Tab::Collision {
            for (i, b) in self.doc.blocks.iter().enumerate() {
                let color = if self.selected == Some(Block(i)) { GOLD } else { [255, 101, 81, 210] };
                if b.shape == "circle" {
                    c.ring(b.center(), b.width / 2., color)
                } else {
                    let q = Vec2::from_angle(-b.angle);
                    let p = [Vec2::new(-1., -1.), Vec2::new(1., -1.), Vec2::ONE, Vec2::new(-1., 1.)]
                        .map(|u| b.center() + q.rotate(u * Vec2::new(b.width, b.depth) * 0.5));
                    c.poly(&p, 2., color);
                    if let [Some(a), Some(b), Some(d), Some(e)] = p.map(|p| self.view.project(flat(p))) {
                        c.quad([a, b, d, e], [255, 80, 40, 52])
                    }
                }
            }
        }
        if self.overlay || nav || self.tab == Tab::Pins {
            for (i, m) in self.doc.markers.iter().enumerate() {
                let (r, hue) = match m.kind.as_str() {
                    "green" => (SPAWN_RADIUS, GREEN),
                    "tan" => (SPAWN_RADIUS, [255, 147, 65, 255]),
                    "pile" => (5., CYAN),
                    _ => (2., GOLD),
                };
                let col = if self.selected == Some(Mark(i)) { GOLD } else { hue };
                c.ring(m.pos(), r, col);
                if let Some(q) = self.view.project(flat(m.pos())) {
                    c.dot(q, 4., col)
                }
            }
        }
        if let Some(s) = self.selected {
            if matches!(s, Obj(_)) {
                c.bounds(self.bounds(s));
            }
            if matches!(self.tool, Move | Scale | Rotate) {
                for (i, color) in [RED, GREEN, CYAN].into_iter().enumerate() {
                    if let Some((a, b)) = self.axis(s, i) {
                        c.line(a, b, 4., color);
                        c.dot(b, 6., color);
                        c.dot(a, 4., GOLD)
                    }
                }
            }
        }
        c.points
    }
}
