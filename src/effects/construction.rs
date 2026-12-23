//! One airborne brick per active construction site. The opaque building uses the
//! same ordinals for all detail levels, so zooming never changes build progress.
use crate::scene::{BUILDING, FIRST_FIGURE, MESHES, TALL};
use kit::mesh;

pub(super) fn figure(make: sim::Make) -> u32 {
    let first = sim::Make::Pillbox as u32;
    if (make as u32) < first {
        BUILDING + make as u32
    } else {
        crate::scene::DEFENSE as u32 + make as u32 - first
    }
}

#[derive(Clone, Copy, Default)]
struct Part {
    first: u32,
    count: u32,
    base: f32,
}

pub(super) struct Assembly {
    parts: Vec<Part>,
    height: f32,
}

pub struct Drop {
    pub fixture: usize,
    pub first: u32,
    pub count: u32,
    pub lift: f32,
    pub opacity: f32,
}

impl Assembly {
    pub(super) fn load(make: usize) -> Self {
        let file = mesh::read(MESHES[FIRST_FIGURE + figure(sim::Make::ALL[make]) as usize]);
        let lod = &file.lods[0];
        let mut parts = Vec::new();
        // Forge emits each brick's body and studs as a contiguous run of indices.
        // Reuse those indices directly, without a separate set of moving meshes.
        for (index, bytes) in lod.indices.chunks_exact(2).enumerate() {
            let vertex = u16::from_le_bytes([bytes[0], bytes[1]]) as usize;
            let v = &lod.vertices[vertex * mesh::VERTEX_SIZE..];
            if v[19] == 255 { continue; } // Guard and radio only appear at completion.
            let id = u16::from_le_bytes([v[6], v[7]]) as usize;
            if id > parts.len() { parts.resize(id, Part::default()); }
            let part = &mut parts[id - 1];
            let y = file.center.y + i16::from_le_bytes([v[2], v[3]]) as f32 * file.extent / 32767.;
            if part.count == 0 {
                part.first = index as u32;
                part.base = y;
            }
            debug_assert_eq!(part.first + part.count, index as u32);
            part.count += 1;
            part.base = part.base.min(y);
        }
        Self { parts, height: TALL[make] }
    }

    // A zero ordinal requests the complete mesh. A positive one is the first
    // brick that has not landed and is omitted from all opaque passes.
    pub(super) fn frame(&self, fixture: usize, progress: f32, active: bool) -> (u32, Option<Drop>) {
        let cursor = progress.clamp(0., 1.) * self.parts.len() as f32;
        let landed = cursor as usize;
        let Some(part) = self.parts.get(landed) else { return (0, None) };
        let t = cursor.fract();
        let drop = active.then(|| Drop {
            fixture,
            first: part.first,
            count: part.count,
            lift: (3. * self.height - part.base) * (1. - t * t),
            opacity: t * t * (3. - 2. * t),
        });
        (landed as u32 + 1, drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_brick_falls_and_fades_in_at_a_time() {
        for make in sim::Make::ALL {
            let assembly = Assembly::load(make as usize);
            let count = assembly.parts.len();
            assert!(count > 1 && count < make.plan().ticks as usize);
            for (n, part) in assembly.parts.iter().enumerate() {
                assert!(part.count > 0 && part.count % 3 == 0);
                assert!(n == 0 || part.base >= assembly.parts[n - 1].base - 0.001);
                let mut height = f32::INFINITY;
                let mut opacity = -1.;
                for phase in [0.001, 0.25, 0.5, 0.75, 0.999] {
                    let progress = (n as f32 + phase) / count as f32;
                    let (next, drop) = assembly.frame(2, progress, true);
                    let drop = drop.unwrap();
                    assert_eq!(next, n as u32 + 1);
                    assert_eq!((drop.first, drop.count), (part.first, part.count));
                    assert!(drop.lift < height && drop.opacity > opacity);
                    if phase < 0.01 {
                        assert!((drop.lift + part.base - 3. * assembly.height).abs() < 0.001);
                        assert!(drop.opacity < 0.001);
                    }
                    height = drop.lift;
                    opacity = drop.opacity;
                    let (paused, air) = assembly.frame(2, progress, false);
                    assert_eq!(paused, next);
                    assert!(air.is_none());
                }
                assert!(height < 0.1 && opacity > 0.999);
            }
            let (complete, air) = assembly.frame(0, 1., true);
            assert!(complete == 0 && air.is_none());
        }
    }

    #[test]
    fn baked_parts_have_matching_ids_at_every_zoom() {
        for make in sim::Make::ALL {
            let count = Assembly::load(make as usize).parts.len();
            let file = mesh::read(MESHES[FIRST_FIGURE + figure(make) as usize]);
            for lod in file.lods {
                let mut bodies = vec![0; count];
                for v in lod.vertices.chunks_exact(mesh::VERTEX_SIZE) {
                    if v[19] == 255 { continue; }
                    let id = u16::from_le_bytes([v[6], v[7]]) as usize;
                    assert!((1..=count).contains(&id) && id + v[19] as usize <= count);
                    if v[16] != 64 { bodies[id - 1] += 1; }
                }
                assert!(bodies.iter().all(|&n| n == 24), "{make:?}");
            }
        }
    }
}
