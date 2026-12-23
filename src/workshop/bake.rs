use super::*;
use kit::mesh;
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
};
pub fn kv(v: Vec3) -> kit::math::Vec3 {
    kit::math::vec3(v.x, v.y, v.z)
}

pub fn contains(poly: &[Vec2], p: Vec2) -> bool {
    let mut inside = false;
    for (&a, &b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
    }
    inside
}
pub fn simple(poly: &[Vec2]) -> bool {
    let mut area = 0.;
    for (i, &a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        area += a.perp_dot(b);
        if a == b {
            return false;
        }
        for j in i + 2..poly.len() {
            if i == 0 && j + 1 == poly.len() {
                continue;
            }
            let (c, d) = (poly[j], poly[(j + 1) % poly.len()]);
            if a.max(b).cmplt(c.min(d)).any() || c.max(d).cmplt(a.min(b)).any() {
                continue;
            }
            let side = |x: Vec2, y: Vec2, z: Vec2| (y - x).perp_dot(z - x);
            if side(a, b, c) * side(a, b, d) <= 0. && side(c, d, a) * side(c, d, b) <= 0. {
                return false;
            }
        }
    }
    area.abs() > 1.
}
impl Block {
    pub fn center(&self) -> Vec2 {
        Vec2::new(self.x, self.z)
    }
    pub fn covers(&self, p: Vec2, r: f32) -> bool {
        let u = p - self.center();
        if self.shape == "circle" {
            return u.length_squared() < (self.width * 0.5 + r).powi(2);
        }
        let q = Vec2::from_angle(self.angle).rotate(u).abs();
        q.x < self.width * 0.5 + r && q.y < self.depth * 0.5 + r
    }
}
impl Marker {
    pub fn pos(&self) -> Vec2 {
        Vec2::new(self.x, self.z)
    }
}
#[derive(Default)]
pub struct Nav {
    pub blocks: Vec<Block>,
    pub size: Vec2,
    pub danger: Vec<u8>,
    pub state: Vec<u8>,
    pub homes: [Vec2; 2],
    pub piles: Vec<Vec2>,
    pub error: String,
    pub route: Vec<Vec2>,
}
impl Nav {
    pub fn center(&self, i: usize) -> Vec2 {
        let w = self.size.x as usize;
        Vec2::new((i % w) as f32, (i / w) as f32) * 2. + Vec2::ONE - self.size
    }
    pub fn cell(&self, v: Vec2) -> usize {
        let p = ((v + self.size) * 0.5).clamp(Vec2::ZERO, self.size - Vec2::ONE);
        p.y as usize * self.size.x as usize + p.x as usize
    }
    pub fn path(&self, a: Vec2, b: Vec2) -> Vec<Vec2> {
        let (from, to) = (self.cell(a), self.cell(b));
        let w = self.size.x as usize;
        let n = self.state.len();
        if self.state[from] == 2 || self.state[to] == 2 {
            return vec![];
        }
        let mut best = vec![u32::MAX; n];
        let mut prev = vec![n; n];
        best[from] = 0;
        let mut heap = BinaryHeap::from([Reverse((0, from))]);
        while let Some(Reverse((cost, i))) = heap.pop() {
            if cost != best[i] {
                continue;
            }
            if i == to {
                let mut p = vec![];
                let mut j = i;
                while j != n {
                    p.push(self.center(j));
                    j = prev[j]
                }
                p.reverse();
                return p;
            }
            for dx in -1isize..=1 {
                for dy in -1isize..=1 {
                    let x = (i % w) as isize + dx;
                    let j = (i as isize + dx + dy * w as isize) as usize;
                    if x < 0 || x >= w as isize || j >= n || self.state[j] == 2 {
                        continue;
                    }
                    let diag = dx * dy != 0;
                    if diag && (self.state[i.wrapping_add_signed(dx)] == 2 || self.state[j.wrapping_add_signed(-dx)] == 2) {
                        continue;
                    }
                    let v = cost + if diag { 14 } else { 10 } + 4 * self.state[j] as u32 + self.danger[j] as u32;
                    if v < best[j] {
                        best[j] = v;
                        prev[j] = i;
                        heap.push(Reverse((v, j)))
                    }
                }
            }
        }
        vec![]
    }
    pub fn build(d: &Project) -> Self {
        let (w, h) = (150 * d.scale, 90 * d.scale);
        let mut a = Self {
            blocks: d.blocks.clone(),
            size: Vec2::new(w as f32, h as f32),
            state: vec![0; w * h],
            danger: vec![0; w * h],
            ..Default::default()
        };
        let walk = d.areas.iter().any(|s| s.kind == "walk");
        let mut previous: HashMap<(usize, usize), usize> = HashMap::new();
        for y in 0..h {
            let mut next = HashMap::new();
            let mut start = None;
            for x in 0..=w {
                let i = y * w + x;
                let p = a.center(i);
                let mut on = !walk;
                let mut cut = false;
                if x < w {
                    for ar in &d.areas {
                        if contains(&ar.points, p) {
                            match ar.kind.as_str() {
                                "walk" => on = true,
                                "cut" => cut = true,
                                "danger" => a.danger[i] = a.danger[i].max(ar.cost),
                                _ => {}
                            }
                        }
                    }
                }
                if x < w && (!on || cut) {
                    start.get_or_insert(x);
                    continue;
                }
                if let Some(l) = start.take() {
                    let k = (l, x);
                    let j = if let Some(&j) = previous.get(&k) {
                        a.blocks[j].depth += 2.;
                        a.blocks[j].z += 1.;
                        j
                    } else {
                        a.blocks.push(Block {
                            name: String::new(),
                            shape: "rect".into(),
                            x: (l + x) as f32 - w as f32,
                            z: p.y,
                            width: 2. * (x - l) as f32,
                            depth: 2.,
                            angle: 0.,
                        });
                        a.blocks.len() - 1
                    };
                    next.insert(k, j);
                }
            }
            previous = next;
        }
        let validate = |a: &mut Self| -> Res<()> {
            if a.blocks.len() > 512 {
                return Err("Simplify outlines to fit 512 blockers".into());
            }
            if a.blocks.iter().any(|b| b.width <= 0. || b.depth <= 0.) {
                return Err("Use positive blocker dimensions".into());
            }
            if d.areas.iter().any(|v| !simple(&v.points)) {
                return Err("Fix overlapping polygon edges".into());
            }
            for (i, k) in ["green", "tan"].into_iter().enumerate() {
                let mut spawns = d.markers.iter().filter(|m| m.kind == k);
                let Some(m) = spawns.next() else { return Err(format!("Place the {k} bulldozer spawn")) };
                if spawns.next().is_some() { return Err(format!("Only one {k} bulldozer spawn is allowed")); }
                let p = m.pos();
                a.homes[i] = p;
                if (p.abs() + Vec2::splat(SPAWN_RADIUS)).cmpgt(a.size).any() || a.blocks.iter().any(|b| b.covers(p, SPAWN_RADIUS)) {
                    return Err(format!("Clear ground around {k} bulldozer spawn"));
                }
            }
            if a.homes[0].distance(a.homes[1]) < 2. * SPAWN_RADIUS {
                return Err("Separate the two bulldozer spawns".into());
            }
            for (i, &p) in a.piles.iter().enumerate() {
                if i >= 64 {
                    return Err("Maximum of 64 brick stacks".into());
                }
                if (p.abs() + Vec2::splat(5.)).cmpgt(a.size).any()
                    || a.blocks.iter().any(|b| b.covers(p, 5.))
                    || a.homes.iter().any(|q| p.distance(*q) < SPAWN_RADIUS + 5.)
                    || a.piles[..i].iter().any(|q| p.distance(*q) < 11.)
                {
                    return Err(format!("Clear ground near stack {}", i + 1));
                }
            }
            Ok(())
        };
        a.piles = d.markers.iter().filter(|m| m.kind == "pile").map(Marker::pos).collect();
        if let Err(e) = validate(&mut a) {
            a.error = e;
        }
        // Rasterize only the cells near each shape, including clearance for large formations.
        for i in 0..w * h {
            if (a.center(i).abs() + Vec2::splat(2.)).cmpgt(a.size).any() {
                a.state[i] = 2
            }
        }
        for b in a.blocks.iter().cloned().chain(a.piles.iter().map(|p| Block {
            x: p.x,
            z: p.y,
            width: 10.,
            depth: 10.,
            shape: "circle".into(),
            ..Block::default()
        })) {
            let r = Vec2::splat(b.width.hypot(b.depth) * 0.5 + 8.);
            let lo = a.cell(b.center() - r);
            let hi = a.cell(b.center() + r);
            for y in lo / w..=hi / w {
                for x in lo % w..=hi % w {
                    let i = y * w + x;
                    let p = a.center(i);
                    if b.covers(p, 1.5) {
                        a.state[i] = 2
                    } else if b.covers(p, 7.5) {
                        a.state[i] = a.state[i].max(1)
                    }
                }
            }
        }
        if a.error.is_empty() {
            a.route = a.path(a.homes[0], a.homes[1]);
            if a.route.is_empty() {
                a.error = "No route between bulldozer spawns".into()
            }
        }
        a
    }
    pub fn pack(&self, chunks: &[Vec<u8>], sun: Option<Vec3>) -> Res<Vec<u8>> {
        if !self.error.is_empty() {
            return Err(self.error.clone());
        }
        if chunks.is_empty() {
            return Err("Import visible geometry first".into());
        }
        let mut out = b"PBM1".to_vec();
        let u = |v: usize| (v as u32).to_le_bytes();
        out.extend(u(chunks.len()));
        out.extend(u(self.blocks.len()));
        for b in &self.blocks {
            out.extend(u((b.shape == "circle") as usize));
            for f in [b.x, b.z, b.width / 2., b.depth / 2., b.angle] {
                out.extend(f.to_le_bytes())
            }
        }
        for c in chunks {
            out.extend(u(c.len()));
            out.extend(c);
        }
        if self.size.x > 150. {
            out.extend(b"NAV2");
            out.extend(u(300));
            out.extend(u(180));
        } else {
            out.extend(b"NAV1")
        }
        let point = |p: Vec2| p.to_array().into_iter().flat_map(f32::to_le_bytes);
        for p in self.homes {
            out.extend(point(p))
        }
        out.extend(u(self.piles.len()));
        for &p in &self.piles {
            out.extend(point(p))
        }
        out.extend(&self.danger);
        if let Some(s) = sun {
            out.extend(b"SUN1");
            for f in s.to_array() {
                out.extend(f.to_le_bytes())
            }
        }
        crate::map::parse(&out)?;
        Ok(out)
    }
}
pub fn sun(objects: &[Object]) -> Option<Vec3> {
    objects.iter().filter(|o| !o.hidden).find_map(|o| o.node.sun.map(|v| o.world.transform_vector3(v).normalize_or_zero()))
}
pub fn color(text: &str) -> Res<Vec3> {
    let s = text.trim_start_matches('#');
    if s.len() != 6 || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("Use a six-digit RGB hex color".into());
    }
    let c = u32::from_str_radix(s, 16).map_err(err)?;
    Ok(Vec3::from_array([c >> 16, c >> 8 & 255, c & 255].map(|n| (n as f32 / 255.).powf(2.2))))
}

#[derive(Default)]
struct Chunk {
    bounds: Bounds,
    verts: Vec<(Vec3, mesh::Vertex)>,
    ix: Vec<u16>,
    result: Vec<Vec<u8>>,
    total: usize,
}
impl Chunk {
    fn flush(&mut self) -> Res<()> {
        if self.verts.is_empty() {
            return Ok(());
        }
        let center = self.bounds.center();
        let extent = self.bounds.size().max_element() * 0.5;
        if extent <= 0. || extent.max(center.abs().max_element()) > 10000. {
            return Err("Check model size and position (10,000 cm limit)".into());
        }
        let verts = self
            .verts
            .drain(..)
            .map(|(p, mut v)| {
                v.position = ((p - center) / extent * 32767.).round().to_array().map(|x| x as i16);
                v
            })
            .collect();
        self.bounds = Bounds::default();
        let bytes = mesh::write(kv(center), extent, &[(verts, std::mem::take(&mut self.ix))]);
        self.total += bytes.len();
        if self.result.len() >= 256 || self.total > 255 << 20 {
            return Err("Simplify geometry to fit 256 chunks and 255 MiB".into());
        }
        self.result.push(bytes);
        Ok(())
    }
}
pub fn compile(list: &[Object], only: Option<usize>) -> Res<Vec<Vec<u8>>> {
    let mut batch = Chunk::default();
    let start = only.unwrap_or(0);
    let mut lookup = Vec::new();
    let byte = |x: f32| (x.clamp(0., 1.) * 255.).round() as u8;
    for (i, o) in list.iter().enumerate().skip(start) {
        if only.is_some() && i != start && o.depth <= list[start].depth {
            break;
        }
        if o.hidden {
            continue;
        }
        let Some(g) = &o.node.geo else { continue };
        let mut m = o.world;
        if only.is_some() {
            m.w_axis -= list[start].world.w_axis.truncate().extend(0.);
        }
        let flip = m.determinant() < 0.;
        let nm = glam::Mat3::from_mat4(m).inverse().transpose();
        let (tint, rough, metal) =
            if let Some(p) = &o.paint { (color(&p.color)?, p.rough, p.metal) } else { (g.tint, g.rough, g.metal) };
        lookup.clear();
        lookup.resize(g.v.len(), u16::MAX);
        for tri in g.ix.chunks_exact(3) {
            if batch.verts.len() > 65532 {
                batch.flush()?;
                lookup.fill(u16::MAX)
            }
            let mut idx = [0; 3];
            for (n, &id) in tri.iter().enumerate() {
                let id = id as usize;
                if lookup[id] == u16::MAX {
                    let v = g.v[id];
                    let p = m.transform_point3(v.p);
                    let normal = (nm * v.n).normalize_or_zero();
                    if !p.is_finite() || !normal.is_finite() {
                        return Err(format!("Bad transform on {}", o.node.edit.name));
                    }
                    batch.bounds.add(p);
                    let [r, g, b] = (v.rgb * tint).to_array().map(|v| byte(v.max(0.).powf(1. / 2.2)));
                    lookup[id] = batch.verts.len() as u16;
                    batch.verts.push((
                        p,
                        mesh::Vertex {
                            thickness: 65535,
                            normal: mesh::encode_normal(kv(normal)),
                            color: [r, g, b, 255],
                            surface: [byte(rough), byte(metal), 0, 0],
                            ..Default::default()
                        },
                    ));
                }
                idx[n] = lookup[id];
            }
            if flip {
                idx.swap(1, 2);
            }
            batch.ix.extend(idx);
            if g.double {
                idx.swap(1, 2);
                batch.ix.extend(idx);
            }
        }
    }
    batch.flush()?;
    Ok(batch.result)
}
