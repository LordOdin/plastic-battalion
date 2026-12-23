use super::*;
use glam::{Quat, Vec3Swizzles};
use state::{Sel::*, Tab, Tool::*};
pub fn flat(p: Vec2) -> Vec3 {
    Vec3::new(p.x, 0., p.y)
}
pub struct View {
    pub size: Vec2,
    pub target: Vec3,
    pub dist: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub fly: bool,
    pub top: bool,
}
impl View {
    pub fn new() -> Self {
        Self { size: Vec2::new(1600., 900.), target: Vec3::ZERO, dist: 500., yaw: 0., pitch: 0.95, fly: false, top: false }
    }
    pub fn home(&mut self, scale: usize) {
        self.target = Vec3::ZERO;
        self.dist = scale as f32 * 535.;
        self.yaw = 0.;
        self.pitch = 0.99;
        self.fly = false
    }
    pub fn set_fly(&mut self, on: bool) {
        if self.fly == on {
            return;
        }
        let eye = self.eye();
        self.fly = on;
        if on {
            self.dist = self.dist.min(70.)
        }
        self.target = eye + self.forward() * self.dist;
    }
    pub fn forward(&self) -> Vec3 {
        if self.top { Vec3::NEG_Y } else { Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(-self.pitch) * Vec3::NEG_Z }
    }
    pub fn right(&self) -> Vec3 {
        if self.top { Vec3::X } else { Quat::from_rotation_y(self.yaw) * Vec3::X }
    }
    pub fn eye(&self) -> Vec3 {
        self.target - self.forward() * self.dist
    }
    fn scale(&self) -> f32 {
        2. * (crate::camera::FOV * 0.5).tan() / self.size.y
    }
    fn dir(&self, p: Vec2) -> Vec3 {
        let d = (p - self.size * 0.5) * self.scale();
        self.right() * d.x - self.right().cross(self.forward()) * d.y
    }
    fn ray(&self, p: Vec2) -> (Vec3, Vec3) {
        if self.top {
            (self.target + self.dir(p) * self.dist + Vec3::Y * 10000., Vec3::NEG_Y)
        } else {
            (self.eye(), (self.forward() + self.dir(p)).normalize())
        }
    }
    pub fn ground(&self, p: Vec2) -> Option<Vec2> {
        let (eye, ray) = self.ray(p);
        if ray.y >= -0.001 {
            return None;
        }
        Some((eye - ray * (eye.y / ray.y)).xz())
    }
    pub fn project(&self, p: Vec3) -> Option<Vec2> {
        let f = self.forward();
        let q = p - self.eye();
        let depth = if self.top { self.dist } else { q.dot(f) };
        if depth < 0.05 {
            return None;
        }
        Some(self.size * 0.5 + Vec2::new(q.dot(self.right()), -q.dot(self.right().cross(f))) / (depth * self.scale()))
    }
    pub fn pose(&self) -> Pose {
        Pose {
            focus: kv(self.target),
            distance: self.dist,
            yaw: if self.top { 0. } else { self.yaw },
            pitch: if self.top { 1.5707 } else { self.pitch },
        }
    }
    fn pick(&self, p: Vec2, objects: &[Object], alt: bool) -> Option<Sel> {
        let (eye, dir) = self.ray(p);
        let mut best = f32::INFINITY;
        let mut picked = None;
        for (i, o) in objects.iter().enumerate() {
            if o.hidden {
                continue;
            }
            let Some(g) = &o.node.geo else { continue };
            let a = (o.bounds.min - eye) / dir;
            let b = (o.bounds.max - eye) / dir;
            let t = a.min(b).max_element();
            if t > best || a.max(b).min_element() < t.max(0.) {
                continue;
            }
            let inv = o.world.inverse();
            let (origin, d) = (inv.transform_point3(eye), inv.transform_vector3(dir));
            for tri in g.ix.chunks_exact(3) {
                let v = |i: usize| g.v[tri[i] as usize].p;
                let (x, y) = (v(1) - v(0), v(2) - v(0));
                let h = d.cross(y);
                let det = x.dot(h);
                if det.abs() < 1e-12 {
                    continue;
                }
                let s = origin - v(0);
                let u = s.dot(h) / det;
                if !(0.0..=1.0).contains(&u) {
                    continue;
                }
                let q = s.cross(x);
                let v = d.dot(q) / det;
                if v < 0. || u + v > 1. {
                    continue;
                }
                let t = y.dot(q) / det;
                if t > 0. && t < best {
                    best = t;
                    picked = Some(i)
                }
            }
        }
        picked.map(|mut i| {
            if !alt
                && let Some(j) = objects[i].node.parent
                && objects[j].node.layer
            {
                i = j
            }
            Obj(i)
        })
    }
}
#[derive(Clone, Copy)]
pub enum Drag {
    Orbit,
    Pan,
    Click(Vec2, bool),
    Vertex(usize, usize),
    Transform(Option<usize>),
}
pub fn segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let d = b - a;
    p.distance(a + d * ((p - a).dot(d) / d.length_squared().max(0.001)).clamp(0., 1.))
}
impl Editor {
    pub fn axis(&self, s: Sel, i: usize) -> Option<(Vec2, Vec2)> {
        let at = self.bounds(s).center();
        let a = self.view.project(at)?;
        let b = self.view.project(at + Vec3::AXES[i] * self.view.dist * 0.05)?;
        if !a.is_finite() || b.distance(a) < 3. {
            return None;
        }
        Some((a, a + (b - a).normalize() * 78.))
    }
    fn snap_point(&self, p: Vec2) -> Vec2 {
        if self.snap { p.round() } else { p }
    }
    fn hit(&self, p: Vec2, alt: bool) -> Option<Sel> {
        if let Some(v) = self.view.ground(p) {
            if self.overlay || matches!(self.tab, Tab::Nav | Tab::Pins) {
                for (i, m) in self.doc.markers.iter().enumerate().rev() {
                    if m.pos().distance(v)
                        < match m.kind.as_str() {
                            "green" | "tan" => 9.,
                            "pile" => 6.,
                            _ => 3.,
                        }
                        || self.view.project(flat(m.pos())).is_some_and(|u| u.distance(p) < 10.)
                    {
                        return Some(Mark(i));
                    }
                }
            }
            if self.tab == Tab::Nav {
                return self.doc.areas.iter().rposition(|a| contains(&a.points, v)).map(Area);
            }
            if (self.overlay || self.tab == Tab::Collision)
                && let Some(i) = self.doc.blocks.iter().rposition(|b| b.covers(v, 0.))
            {
                return Some(Block(i));
            }
        }
        self.view.pick(p, &self.objects, alt)
    }
    pub fn down(&mut self, b: u8, double: bool, alt: bool) -> Res<()> {
        let p = self.mouse;
        if self.view.fly {
            self.drag = Some(Drag::Orbit);
            return Ok(());
        }
        if b == 2 {
            self.drag = Some(Drag::Orbit);
            return Ok(());
        }
        let ground = self.view.ground(p).map(|v| self.snap_point(v));
        if self.tab == Tab::Nav
            && let Some(v) = ground
        {
            if b == 1 {
                match self.tool {
                    Walk | Cut | Danger => {
                        if self.drawing.len() >= 3
                            && self.view.project(flat(self.drawing[0])).is_some_and(|q| q.distance(p) < 12.)
                        {
                            self.finish_area()?
                        } else if self.drawing.last() != Some(&v) {
                            self.drawing.push(v)
                        }
                        return Ok(());
                    }
                    Green | Tan | Pile => {
                        self.place(
                            match self.tool {
                                Green => "green",
                                Tan => "tan",
                                _ => "pile",
                            },
                            v,
                        );
                        return Ok(());
                    }
                    Probe => {
                        if self.probe.len() == 2 {
                            self.probe.clear()
                        }
                        self.probe.push(v);
                        if self.probe.len() == 2 {
                            self.nav.route = self.nav.path(self.probe[0], v);
                            self.route = true;
                            self.status = if self.nav.route.is_empty() {
                                "No clear route".into()
                            } else {
                                format!("Test route / {} steps", self.nav.route.len())
                            }
                        }
                        return Ok(());
                    }
                    _ => {}
                }
            }
            if let Some(Area(i)) = self.selected {
                let pts = &self.doc.areas[i].points;
                if let Some(k) = pts.iter().position(|&a| self.view.project(flat(a)).is_some_and(|q| q.distance(p) < 12.)) {
                    if b == 3 {
                        if pts.len() > 3 {
                            self.remember();
                            self.doc.areas[i].points.remove(k);
                            self.rebake()
                        }
                    } else {
                        self.remember();
                        self.drag = Some(Drag::Vertex(i, k))
                    }
                    return Ok(());
                }
                if double
                    && b == 1
                    && let Some(k) = (0..pts.len()).find(|&j| {
                        let a = self.view.project(flat(pts[j]));
                        let c = self.view.project(flat(pts[(j + 1) % pts.len()]));
                        a.zip(c).is_some_and(|(a, c)| segment(p, a, c) < 14.)
                    })
                {
                    self.remember();
                    self.doc.areas[i].points.insert(k + 1, v);
                    self.rebake();
                    return Ok(());
                }
            }
        }
        if b == 3 {
            self.drag = Some(Drag::Pan);
            return Ok(());
        }
        if b != 1 {
            return Ok(());
        }
        if matches!(self.tool, Move | Rotate | Scale)
            && let Some(sel) = self.selected
        {
            let axis = (0..3).find(|&i| self.axis(sel, i).is_some_and(|(a, z)| segment(p, a, z) < 9. && a.distance(p) > 12.));
            if axis.is_some() || self.hit(p, alt) == Some(sel) {
                self.begin_transform(axis);
                return Ok(());
            }
        }
        if self.tab == Tab::Nav || self.tab == Tab::Collision || self.tab == Tab::Pins {
            let hit = self.hit(p, alt);
            self.choose(hit);
            if matches!(hit, Some(Mark(_) | Block(_))) {
                self.begin_transform(None)
            }
        } else {
            self.drag = Some(Drag::Click(p, alt))
        }
        Ok(())
    }
    fn begin_transform(&mut self, axis: Option<usize>) {
        self.remember();
        self.look = Vec3::ZERO;
        self.drag = Some(Drag::Transform(axis));
    }
    pub fn motion(&mut self, p: Vec2) {
        let prev = self.mouse;
        self.mouse = p;
        let delta = p - prev;
        let Some(mut drag) = self.drag else { return };
        if let Drag::Click(start, _) = drag {
            if start.distance(p) < 4. {
                return;
            }
            drag = Drag::Orbit;
            self.drag = Some(drag)
        }
        match drag {
            Drag::Pan => {
                let k = self.view.dist * self.view.scale();
                let right = self.view.right();
                self.view.target += (-right * delta.x + right.cross(Vec3::Y) * delta.y) * k;
            }
            Drag::Orbit if !self.view.top => {
                let eye = self.view.eye();
                self.view.yaw -= delta.x * 0.006;
                self.view.pitch = (self.view.pitch + delta.y * 0.006).clamp(if self.view.fly { -1.55 } else { 0.04 }, 1.55);
                if self.view.fly {
                    self.view.target = eye + self.view.forward() * self.view.dist
                }
            }
            Drag::Vertex(i, k) => {
                if let Some(v) = self.view.ground(p) {
                    self.doc.areas[i].points[k] = self.snap_point(v)
                }
            }
            Drag::Transform(axis) => {
                if let Some(sel) = self.selected {
                    let k = self.view.dist * self.view.scale();
                    let d = match self.tool {
                        Rotate => Vec3::AXES[axis.unwrap_or(1)] * (delta.x - delta.y) * 0.012,
                        Scale => axis.map_or(Vec3::ONE, |n| Vec3::AXES[n]) * (delta.x - delta.y) * 0.01,
                        _ => {
                            if let Some(n) = axis {
                                if let Some((a, b)) = self.axis(sel, n) {
                                    Vec3::AXES[n] * delta.dot((b - a).normalize()) * k
                                } else {
                                    Vec3::ZERO
                                }
                            } else {
                                self.view.ground(prev).zip(self.view.ground(p)).map_or(Vec3::ZERO, |(a, b)| flat(b - a))
                            }
                        }
                    };
                    self.look += d;
                    let step = match self.tool {
                        Rotate => 15f32.to_radians(),
                        Scale => 0.1,
                        _ => 1.,
                    };
                    let v = if self.snap { (self.look / step).round() * step } else { self.look };
                    self.look -= v;
                    match sel {
                        Obj(i) => {
                            let e = &mut self.objects[i].node.edit;
                            match self.tool {
                                Rotate => e.r += v,
                                Scale => e.s = (e.s + v).max(Vec3::splat(0.001)),
                                _ => self.translate(i, v),
                            }
                            update(&mut self.objects);
                            self.refresh = true;
                        }
                        Mark(i) => {
                            let m = &mut self.doc.markers[i];
                            m.x += v.x;
                            m.z += v.z
                        }
                        Block(i) => {
                            let b = &mut self.doc.blocks[i];
                            match self.tool {
                                Rotate => b.angle += v.y,
                                Scale => {
                                    b.width = (b.width + v.x * 10.).max(0.1);
                                    b.depth = if b.shape == "circle" { b.width } else { (b.depth + v.z * 10.).max(0.1) }
                                }
                                _ => {
                                    b.x += v.x;
                                    b.z += v.z
                                }
                            }
                        }
                        Area(i) => {
                            for p in &mut self.doc.areas[i].points {
                                *p += v.xz()
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    pub fn up(&mut self) {
        match self.drag.take() {
            Some(Drag::Click(p, alt)) => {
                let s = self.hit(p, alt);
                self.choose(s)
            }
            Some(Drag::Transform(_)) => {
                if let Some(Obj(i)) = self.selected {
                    self.commit(i)
                } else {
                    self.rebake()
                }
            }
            Some(Drag::Vertex(_, _)) => self.rebake(),
            _ => {}
        }
    }
}
