use super::*;
use glam::Vec2;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq)]
pub enum Shape {
    Stroke,
    Square,
}

#[derive(Default)]
pub struct Preview {
    pub lines: Vec<[Vec2; 2]>,
    pub slots: Vec<[i32; 2]>,
    pub valid: bool,
}

pub(super) struct Drawing {
    shape: Shape,
    press: [f32; 2],
    path: Vec<Vec2>,
    preview: Option<Preview>,
}

impl Command {
    pub fn preview(&self) -> Option<&Preview> {
        self.drawing.as_ref()?.preview.as_ref()
    }

    pub(super) fn draw_order(&mut self, input: &mut Input, camera: &Camera, aspect: f32, battle: &mut Battle, scenery: &[Obstacle]) {
        if input.lost_focus || input.halt || input.builder || input.press.is_some() || input.map_order.is_some()
            || input.ui_click || input.group.is_some() || input.everyone || self.placing.is_some()
        {
            self.drawing = None;
            return;
        }
        if let Some(press) = input.send {
            self.drawing = None;
            if let Some(shape) = input.draw && battle.count() > 0 && let Some(start) = camera.ground(press, aspect) {
                input.send = None;
                self.mouse = press;
                self.drawing = Some(Drawing { shape, press, path: vec![start.into()], preview: None });
            }
        }
        let Some(drawing) = &mut self.drawing else { return };
        let units = battle.picked();
        if units.is_empty() {
            self.drawing = None;
            return;
        }
        let at = input.send_up.or(input.mouse).unwrap_or(self.mouse);
        let delta = Vec2::from(at) - Vec2::from(drawing.press);
        if drawing.preview.is_some() || (delta.x.abs() * aspect).max(delta.y.abs()) > DRAG {
            let mut preview = Preview::default();
            if let Some(end) = camera.ground(at, aspect).map(Vec2::from) {
                let armored = units.iter().any(|&u| !battle.soldier(u as usize));
                let gap = if armored { sim::ARMOR_SLOT } else { sim::SLOT } as f32 / ONE as f32;
                let count = units.len();
                let points = match drawing.shape {
                    Shape::Square => preview.square(drawing.path[0], end, count, gap, battle.board.size),
                    Shape::Stroke => {
                        let path = &mut drawing.path;
                        if path.last().unwrap().distance(end) > 0.12 {
                            if path.len() == 1024 {
                                for i in 1..512 { path[i] = path[i * 2]; }
                                path.truncate(512);
                            }
                            path.push(end);
                        }
                        preview.stroke(path, count, gap)
                    }
                };
                if !points.is_empty() {
                    preview.place(points, gap, battle.board.size, &sim::blocks(scenery, &battle.board));
                }
            }
            drawing.preview = Some(preview);
        }
        if input.send_up.is_some() {
            let drawing = self.drawing.take().unwrap();
            match drawing.preview {
                None => {
                    // A modified click keeps its usual order, even if the key came up first.
                    input.send = Some(drawing.press);
                    input.hunt = drawing.shape == Shape::Stroke;
                }
                Some(p) if p.valid => {
                    battle.order(Order { army: battle.side, units, act: Act::Formation { slots: p.slots } });
                    self.marker = None;
                }
                _ => {}
            }
        }
    }
}

impl Preview {
    fn square(&mut self, start: Vec2, end: Vec2, count: usize, gap: f32, size: sim::MapSize) -> Vec<Vec2> {
        let n = (count - 1).isqrt() + 1;
        let delta = end - start;
        let limit = Vec2::new(size.x() as f32, size.z() as f32) - 2.;
        let side = delta.abs().max_element().max(n as f32 * gap).min(2. * limit.min_element());
        let step = side / n as f32;
        let corner = start.min(start + delta.signum() * side);
        let origin = corner.clamp(-limit, limit - side);
        for i in 0..=n {
            let t = i as f32 * step;
            self.lines.push([origin + Vec2::new(t, 0.), origin + Vec2::new(t, side)]);
            self.lines.push([origin + Vec2::new(0., t), origin + Vec2::new(side, t)]);
        }
        (0..count).map(|i| {
            origin + (Vec2::new((i % n) as f32, (i / n) as f32) + 0.5) * step
        }).collect()
    }

    fn stroke(&mut self, path: &[Vec2], count: usize, gap: f32) -> Vec<Vec2> {
        if path.len() < 2 { return vec![]; }
        self.lines.extend(path.windows(2).map(|p| [p[0], p[1]]));
        let length: f32 = self.lines.iter().map(|[a, b]| a.distance(*b)).sum();
        // Sample by distance along the stroke, independent of mouse speed.
        let width = (1 + (length / gap) as usize).max(count.isqrt()).min(count);
        let rows = count.div_ceil(width);
        let mut points = Vec::with_capacity(count);
        for row in 0..rows {
            let columns = count / rows + usize::from(row < count % rows);
            let offset = (row as f32 - (rows - 1) as f32 * 0.5) * gap;
            let mut segment = 0;
            let mut before = 0.;
            let span = length.max((columns - 1) as f32 * gap);
            for col in 0..columns {
                let along = if columns == 1 { length * 0.5 } else {
                    (length - span) * 0.5 + span * col as f32 / (columns - 1) as f32
                };
                while segment + 2 < path.len() {
                    let next = before + path[segment].distance(path[segment + 1]);
                    if next >= along { break; }
                    before = next;
                    segment += 1;
                }
                let dir = (path[segment + 1] - path[segment]).normalize();
                points.push(path[segment] + dir * (along - before) + dir.perp() * offset);
            }
        }
        points
    }

    // Resolve crossings, scenery and map edges before sending the exact preview to both peers.
    fn place(&mut self, points: Vec<Vec2>, gap: f32, size: sim::MapSize, blocks: &[Obstacle]) {
        let limit = Vec2::new(size.x() as f32, size.z() as f32) - 2.;
        let mut occupied = HashMap::<(i32, i32), Vec<Vec2>>::new();
        self.valid = true;
        for point in points {
            let origin = point.clamp(-limit, limit);
            let mut try_slot = |p: Vec2| {
                if p.abs().cmpgt(limit).any() { return false; }
                let (x, z) = ((p.x / gap).floor() as i32, (p.y / gap).floor() as i32);
                for a in x - 1..=x + 1 {
                    for b in z - 1..=z + 1 {
                        if let Some(near) = occupied.get(&(a, b))
                            && near.iter().any(|q| p.distance_squared(*q) < (gap - 0.05).powi(2))
                        { return false; }
                    }
                }
                let at = p.to_array().map(fixed);
                if blocks.iter().any(|o| o.covers(at[0], at[1], ONE)) { return false; }
                occupied.entry((x, z)).or_default().push(p);
                self.slots.push(at);
                true
            };
            if try_slot(origin) { continue; }
            let found = (1..=12).any(|r| {
                (-r..r).any(|d| {
                    [[r, d], [-d, r], [-r, -d], [d, -r]].into_iter()
                        .any(|[x, z]| try_slot(origin + Vec2::new(x as f32, z as f32) * gap))
                })
            });
            if !found {
                self.valid = false;
                self.slots.push(origin.to_array().map(fixed));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn square_resizes_with_cursor_and_keeps_minimum_spacing() {
        for (edge, gap) in [(24., 8.), (-15., 5.), (1., 3.)] {
            let mut preview = Preview::default();
            let slots = preview.square(Vec2::ZERO, Vec2::splat(edge), 8, 3., sim::MapSize::Standard);
            assert_eq!(slots.len(), 8);
            assert_eq!(slots[1] - slots[0], Vec2::X * gap);
            assert_eq!(slots[3] - slots[0], Vec2::Y * gap);
            assert_eq!(preview.lines.len(), 8);
        }
    }

    #[test]
    fn large_grid_stays_on_the_table_near_a_corner() {
        let mut preview = Preview::default();
        let size = sim::MapSize::Standard;
        let points = preview.square(Vec2::new(122., 65.), Vec2::new(140., 84.), 2500, 2.8, size);
        preview.place(points, 2.8, size, &[]);
        assert!(preview.valid);
        assert_eq!(preview.slots.len(), 2500);
        assert!(preview.slots.iter().all(|[x, z]| x.abs() <= 148 * ONE && z.abs() <= 88 * ONE));
    }

    #[test]
    fn short_stroke_balances_the_ranks() {
        let mut preview = Preview::default();
        let slots = preview.stroke(&[Vec2::ZERO, Vec2::new(12., 0.)], 7, 3.);
        assert_eq!(slots.iter().filter(|p| p.y < 0.).count(), 4);
        assert_eq!(slots.iter().filter(|p| p.y > 0.).count(), 3);
        assert_eq!(slots.first().unwrap().x, 0.);
        assert_eq!(slots.last().unwrap().x, 12.);
    }

    #[test]
    fn stroke_samples_both_legs_evenly_and_moves_blocked_slots() {
        let mut p = Preview::default();
        let path = [Vec2::ZERO, Vec2::X, Vec2::new(8., 0.), Vec2::new(8., 8.)];
        let points = p.stroke(&path, 5, 3.);
        assert_eq!(points, [Vec2::ZERO, Vec2::new(4., 0.), path[2], Vec2::new(8., 4.), path[3]]);
        let rock = Obstacle::Circle { x: 0, z: 0, radius: ONE };
        p.place(points, 3., sim::MapSize::Standard, &[rock]);
        assert!(p.valid);
        assert!(p.slots.iter().all(|&[x, z]| !rock.covers(x, z, ONE)));
        p.slots.sort();
        p.slots.dedup();
        assert_eq!(p.slots.len(), 5);
    }

    #[test]
    fn release_moves_units_to_the_preview_and_escape_preserves_selection() {
        let mut camera = Camera::new(crate::camera::START);
        let mut command = Command::default();
        let rules = sim::Rules { roam: [false; 2], fight: false };
        let mut battle = Battle::new(96, &[], 0, rules, 7, None);
        battle.choose(&[0, 1, 2, 3, 4, 5], false);
        let start = [0.34, 0.38];
        let end = [0.65, 0.58];
        for shape in [Shape::Square, Shape::Stroke] {
            let mut down = Input { send: Some(start), draw: Some(shape), ..Default::default() };
            command.update(&mut down, &mut camera, (1280, 720), &mut battle, &[], 0.);
            assert!(down.send.is_none() && command.preview().is_none());
            let mut motion = Input { mouse: Some(end), ..Default::default() };
            command.update(&mut motion, &mut camera, (1280, 720), &mut battle, &[], 0.);
            let slots = command.preview().unwrap().slots.clone();
            assert_eq!(slots.len(), 6);
            let mut up = Input { send_up: Some(end), ..Default::default() };
            command.update(&mut up, &mut camera, (1280, 720), &mut battle, &[], 0.);
            assert!(command.preview().is_none());
            battle.skip(32);
            for [x, z] in slots {
                assert!((0..6).any(|i| {
                    let pos = Vec2::from(battle.place(i));
                    pos.distance(Vec2::new(x as f32, z as f32) / ONE as f32) < 1.
                }), "empty slot at {x}, {z}");
            }
        }
        let mut down = Input { send: Some(start), draw: Some(Shape::Stroke), ..Default::default() };
        command.update(&mut down, &mut camera, (1280, 720), &mut battle, &[], 0.);
        assert!(command.escape());
        assert_eq!(battle.count(), 6);
        let mut click = Input { send: Some(start), draw: Some(Shape::Stroke), send_up: Some(start), ..Default::default() };
        command.update(&mut click, &mut camera, (1280, 720), &mut battle, &[], 0.);
        assert!(command.marker().2);
    }
}
