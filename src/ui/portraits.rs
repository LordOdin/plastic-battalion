//! Draw the specialist and vehicle portraits once from the same geometry used in battle.
use crate::scene::{CARGO, FIRST_FIGURE, MESHES};
use kit::{
    math::{Vec3, vec3},
    mesh,
};
use std::sync::OnceLock;

pub fn atlas() -> &'static [u8] {
    static ATLAS: OnceLock<Vec<u8>> = OnceLock::new();
    ATLAS.get_or_init(|| {
        // Four vehicles, then the contiguous specialist and fortification meshes.
        const COUNT: usize = 4 + crate::scene::ANT - crate::scene::SPECIALIST;
        const WIDTH: usize = COUNT * 48;
        const _: () = assert!(WIDTH == 864); // ui/bridge.cpp
        let mut rgba = vec![255; WIDTH * 96 * 4];
        for model in 0..COUNT {
            let role = model.checked_sub(4).and_then(|n| sim::Kind::SPECIALISTS.get(n)).copied();
            let infantry = role.is_some();
            let medic = sim::Kind::ARMOR.get(model) == Some(&sim::Kind::Medic) || role == Some(sim::Kind::FieldMedic);
            let figure = match model {
                0..=2 => CARGO as usize + 1 + model,
                3 => 28,
                _ => crate::scene::SPECIALIST + model - 4,
            };
            let file = mesh::read(MESHES[FIRST_FIGURE + figure]);
            let lod = &file.lods[0];
            let eye = if infantry { vec3(-0.83, 0.24, 0.81) } else { vec3(0.85, 0.63, 0.65) }.normalize();
            let right = eye.cross(Vec3::UP).normalize();
            let up = right.cross(eye);
            let light = vec3(0.3, 1., 0.4).normalize();
            let mut points: Vec<_> = lod
                .vertices
                .chunks_exact(mesh::VERTEX_SIZE)
                .map(|v| {
                    let decode = |i: usize| i16::from_le_bytes([v[i], v[i + 1]]) as f32;
                    let p = vec3(decode(0), decode(2), decode(4)) * (file.extent / 32767.) + file.center;
                    vec3(p.dot(right), -p.dot(up), p.dot(eye))
                })
                .collect();
            let lo = points.iter().fold(vec3(10., 10., 10.), |a, b| vec3(a.x.min(b.x), a.y.min(b.y), 0.));
            let hi = points.iter().fold(-vec3(10., 10., 10.), |a, b| vec3(a.x.max(b.x), a.y.max(b.y), 0.));
            let scale = match role {
                Some(sim::Kind::MachineGunner) => 11.,
                Some(sim::Kind::FieldMedic | sim::Kind::Grenadier | sim::Kind::Sergeant) => 11.8,
                Some(_) => 14.,
                None => 44. / (hi.x - lo.x).max(hi.y - lo.y),
            };
            let focus = if infantry {
                let p = match role {
                    Some(sim::Kind::MachineGunner) => vec3(0., 1., 1.48),
                    Some(sim::Kind::Sniper) => vec3(0., 2.7, 0.59),
                    Some(sim::Kind::FieldMedic) => vec3(-0.21, 3.28, 0.42),
                    Some(sim::Kind::Grenadier | sim::Kind::Sergeant) => vec3(0., 3.7, 0.28),
                    _ => vec3(0., 3.59, 0.78),
                };
                vec3(p.dot(right), -p.dot(up), 0.)
            } else {
                (lo + hi) * 0.5
            };
            for p in &mut points {
                *p = (*p - focus) * scale + vec3(23.5, 21., 0.);
            }
            let mut depth = [f32::NEG_INFINITY; 48 * 48];
            let mut shade = [0.; 48 * 48];
            let mut trim = [None; 48 * 48];
            for face in lod.indices.chunks_exact(6) {
                let vertex = |i: usize| points[u16::from_le_bytes([face[i], face[i + 1]]) as usize];
                let offset = u16::from_le_bytes([face[0], face[1]]) as usize * mesh::VERTEX_SIZE;
                let material = &lod.vertices[offset..];
                let (a, b, c) = (vertex(0), vertex(2), vertex(4));
                let (u, v) = (b - a, c - a);
                let n = u.cross(v);
                if n.z.abs() < 1e-6 {
                    continue;
                }
                let normal = (right * n.x - up * n.y + eye * n.z).normalize() * n.z.signum();
                let luminance = 0.17 + normal.dot(light).max(0.) * 0.76 + normal.dot((eye + light).normalize()).max(0.).powi(14) * 0.28;
                let range = |a: f32, b: f32, c: f32| (a.min(b).min(c).ceil() as usize)..=(a.max(b).max(c) as usize).min(47);
                for y in range(a.y, b.y, c.y) {
                    for x in range(a.x, b.x, c.x) {
                        let q = vec3(x as f32, y as f32, 0.) - a;
                        let s = q.cross(v).z / n.z;
                        let t = u.cross(q).z / n.z;
                        if s < 0. || t < 0. || s + t > 1. {
                            continue;
                        }
                        let z = a.z + s * u.z + t * v.z;
                        let i = y * 48 + x;
                        if z > depth[i] {
                            depth[i] = z;
                            shade[i] = luminance;
                            trim[i] = (material[18] < 128)
                                .then(|| [material[12], material[13], material[14]].map(|v| (v as f32 * (luminance + 0.2)) as u8));
                        }
                    }
                }
            }
            for i in 0..48 * 48 {
                let (x, y) = (i % 48, i / 48);
                let edge = x > 0 && x < 47 && y > 0 && y < 47 && [i - 1, i + 1, i - 48, i + 48].iter().any(|&j| depth[j] > depth[i] + 4.);
                for side in 0..2 {
                    let palette = if side == 0 {
                        [[10, 29, 27], [19, 59, 35], [28, 92, 42], [60, 133, 46], [113, 182, 59], [182, 223, 91], [242, 255, 185]]
                    } else {
                        [[42, 28, 28], [81, 45, 38], [131, 72, 43], [180, 106, 56], [222, 156, 77], [251, 204, 118], [255, 242, 181]]
                    };
                    // A medical badge stays legible on the small production and roster icons.
                    let color = if medic && x >= 36 && y < 12 {
                        let (dx, dy) = (x.abs_diff(42), y.abs_diff(5));
                        if dx.min(dy) <= 1 && dx.max(dy) <= 4 { [122, 255, 218] } else { [11, 42, 39] }
                    } else if edge {
                        [9, 18, 18]
                    } else if !depth[i].is_finite() {
                        let k = ((x + y) % 6 < 2) as u8 * 6 + ((47 - y) / 4) as u8;
                        [21 + k, 35 + k, 32 + k]
                    } else {
                        trim[i].unwrap_or(palette[((shade[i] * 6.) as usize).min(6)])
                    };
                    let offset = ((side * 48 + y) * WIDTH + model * 48 + x) * 4;
                    rgba[offset..offset + 3].copy_from_slice(&color);
                }
            }
        }
        rgba
    })
}
