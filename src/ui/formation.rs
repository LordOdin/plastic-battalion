use super::*;
use glam::Vec2;
use kit::math::vec3;

impl Ui {
    pub(super) fn draw_formation(&mut self, preview: &crate::command::Preview, camera: &Camera) {
        let size = Vec2::from(self.size);
        let clip = [0, 0, size.x as i32, size.y as i32];
        let project = |p: Vec2| {
            let [x, y, _] = camera.project(vec3(p.x, 0.15, p.y), size.x / size.y)?;
            Some(Vec2::new(x, y) * size)
        };
        let mut quad = |a: Vec2, b: Vec2, c: Vec2, d: Vec2, colour| {
            for p in [a, b, c, a, c, d] {
                self.guides.push(Point { position: p.to_array(), uv: [0.5 / ATLAS as f32; 2], colour, clip });
            }
        };
        let ink = if preview.valid { [109, 255, 218, 255] } else { [255, 102, 76, 255] };
        let shadow = [6, 26, 32, 205];
        for &[start, end] in &preview.lines {
            let (Some(a), Some(b)) = (project(start), project(end)) else { continue };
            let n = (b - a).normalize_or_zero().perp();
            for (r, colour) in [(1.8, shadow), (0.85, [ink[0], ink[1], ink[2], 188])] {
                quad(a - n * r, b - n * r, b + n * r, a + n * r, colour);
            }
        }
        for &point in &preview.slots {
            let world = Vec2::from(point.map(|v| v as f32 / sim::ONE as f32));
            let Some(p) = project(world) else { continue };
            let radius = (size.y * 0.95 / camera.now.distance).clamp(3.5, 8.);
            for (r, colour) in [(radius + 2., shadow), (radius, ink)] {
                let (x, y) = (Vec2::X * r, Vec2::Y * r);
                quad(p - y, p + x, p + y, p - x, colour);
            }
        }
    }
}
