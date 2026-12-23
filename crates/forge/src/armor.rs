//! Moulded depot vehicles, facing the engine's local +Z axis.
use crate::mesher::{Model, Paint};
use crate::sdf::*;
use kit::math::{Vec3, vec3};

#[derive(Clone, Copy, PartialEq)]
pub enum Armor {
    HalfTrack,
    Tank,
    Artillery,
    Medic,
}

// Team-coloured cab, inset windows, a high treatment box and twin beacons.
fn ambulance(p: Vec3, q: Vec3) -> f32 {
    let mut d = road_wheel(vec3(q.x - 1.27, p.y - 0.71, p.z.abs() - 2.), 0.71, 0.32);
    d = d.min(cuboid(p - vec3(0., 1.08, 0.), vec3(0.99, 0.37, 3.04), 0.08));
    d = d.min(cuboid(p - vec3(0., 1.51, 0.), vec3(1.57, 0.13, 3.03), 0.08));
    d = d.min(cuboid(p - vec3(0., 1.84, 2.45), vec3(1.22, 0.38, 0.55), 0.14));
    d = d.min(cuboid(p - vec3(0., 1.18, 3.04), vec3(1.48, 0.13, 0.13), 0.05));
    d = d.min(sphere(q, vec3(0.92, 1.89, 2.97), 0.17));
    let cab = cuboid(p - vec3(0., 2.26, 1.43), vec3(1.32, 0.85, 0.74), 0.14);
    let window = cuboid(q - vec3(1.34, 2.64, 1.42), vec3(0.13, 0.28, 0.48), 0.06);
    let screen = cuboid(q - vec3(0.59, 2.64, 2.19), vec3(0.53, 0.28, 0.12), 0.06);
    d = d.min(cab.max(-window.min(screen)));
    d = d.min(cylinder_y(q - vec3(0.83, 3.21, 1.48), 0.24, 0.2, 0.07));
    d = d.min(cuboid(p - vec3(0., 2.54, -1.16), vec3(1.54, 1.09, 1.83), 0.16));
    d = d.min(cuboid(q - vec3(0.68, 2.53, -3.), vec3(0.63, 0.89, 0.06), 0.04));
    let roof = p - vec3(0., 3.65, -1.15);
    let side = q - vec3(1.55, 2.63, -1.15);
    d.min(cuboid(roof, vec3(1.08, 0.115, 0.34), 0.04))
        .min(cuboid(roof, vec3(0.34, 0.115, 1.08), 0.04))
        .min(cuboid(side, vec3(0.11, 0.73, 0.23), 0.04))
        .min(cuboid(side, vec3(0.11, 0.23, 0.73), 0.04))
}

fn road_wheel(p: Vec3, radius: f32, width: f32) -> f32 {
    let q = vec3(p.y, p.x, p.z);
    let tire = cylinder_y(q, radius, width, 0.07);
    let rim = cylinder_y(q - Vec3::UP * width, radius * 0.66, 0.09, 0.03);
    tire.max(-rim).min(cylinder_y(q, radius * 0.30, width + 0.03, 0.04))
}

fn tracks(p: Vec3, half: f32, count: i32) -> f32 {
    let r = p.y.hypot((p.z.abs() - half).max(0.));
    let belt = ((r - 0.65).abs() - 0.10).max(p.x.abs() - 0.37);
    let tread = p.z - (p.z / 0.31).round() * 0.31;
    let cleat = ((r - 0.72).abs() - 0.08).max(p.x.abs() - 0.40).max(tread.abs() - 0.07);
    let step = 2. * half / (count - 1) as f32;
    let axle = ((p.z + half) / step).round().clamp(0., (count - 1) as f32);
    let wheel = road_wheel(p - vec3(0., 0., axle * step - half), 0.56, 0.33);
    belt.min(cleat).min(wheel)
}

impl Model for Armor {
    fn distance(&self, p: Vec3) -> f32 {
        let q = vec3(p.x.abs(), p.y, p.z);
        if *self == Self::Medic {
            return ambulance(p, q);
        }
        if *self == Self::HalfTrack {
            let mut d = tracks(q - vec3(1.21, 0.8, -1.2), 1.33, 4);
            d = d.min(road_wheel(q - vec3(1.24, 0.72, 2.03), 0.72, 0.31));
            d = d.min(cuboid(p - vec3(0., 1.13, -0.11), vec3(1.03, 0.4, 2.98), 0.11));
            d = d.min(cuboid(p - vec3(0., 1.71, 2.02), vec3(0.97, 0.48, 0.91), 0.11));
            d = d.min(cuboid(q - vec3(1.23, 1.53, 2.02), vec3(0.42, 0.10, 0.94), 0.06));
            d = d.min(sphere(q, vec3(0.77, 1.82, 2.91), 0.16));
            d = d.min(cuboid(p - vec3(0., 1.01, 3.02), vec3(1.51, 0.13, 0.11), 0.06));
            let cab = cuboid(p - vec3(0., 2.12, 0.52), vec3(1.23, 0.81, 0.77), 0.13);
            let windscreen = cuboid(q - vec3(0.56, 2.53, 1.28), vec3(0.48, 0.21, 0.1), 0.04);
            let window = cuboid(q - vec3(1.24, 2.53, 0.56), vec3(0.12, 0.23, 0.5), 0.04);
            d = d.min(cab.max(-window.min(windscreen)));
            let tub = cuboid(p - vec3(0., 2., -1.66), vec3(1.42, 0.49, 1.46), 0.09);
            let inside = cuboid(p - vec3(0., 2.55, -1.66), vec3(1.21, 0.72, 1.22), 0.06);
            d = d.min(tub.max(-inside));
            d = d.min(cylinder_y(p - vec3(0., 2.61, -0.9), 0.33, 0.87, 0.08));
            d = d.min(cuboid(p - vec3(0., 3.39, -0.57), vec3(0.26, 0.22, 0.69), 0.07));
            d = d.min(cuboid(p - vec3(0., 3.28, -0.19), vec3(0.76, 0.42, 0.11), 0.07));
            return d.min(capsule(p, vec3(0., 3.42, 0.), vec3(0., 3.42, 1.96), 0.105));
        }
        let gun = *self == Self::Artillery;
        let mut d = tracks(q - vec3(1.58, 0.8, 0.), 2.25, 5);
        d = d.min(cuboid(p - vec3(0., 1.31, 0.), vec3(1.48, 0.64, 2.86), 0.24));
        d = d.min(cuboid(p - vec3(0., 1.75, 0.), vec3(2.04, 0.17, 2.87), 0.09));
        d = d.min(cylinder_y(p - vec3(0., 1.98, -0.29), 1.19, 0.23, 0.09));
        let (base, tip) = if gun {
            // Open fighting compartment and a high-angle howitzer.
            d = d.min(cuboid(q - vec3(1.13, 2.62, -0.6), vec3(0.18, 0.73, 1.32), 0.1));
            d = d.min(cuboid(p - vec3(0., 2.62, 0.56), vec3(1.22, 0.74, 0.16), 0.07));
            d = d.min(cuboid(p - vec3(0., 2.41, -0.58), vec3(0.55, 0.44, 0.94), 0.09));
            (vec3(0., 2.52, -0.36), vec3(0., 5.5, 3.97))
        } else {
            d = d.min(cuboid(p - vec3(0., 2.62, -0.29), vec3(1.47, 0.63, 1.63), 0.4));
            d = d.min(cylinder_y(p - vec3(-0.48, 3.26, -0.73), 0.58, 0.18, 0.07));
            d = d.min(cuboid(p - vec3(0.57, 3.32, 0.21), vec3(0.34, 0.15, 0.24), 0.06));
            d = d.min(cuboid(p - vec3(0., 2.66, 1.31), vec3(0.56, 0.4, 0.37), 0.15));
            (vec3(0., 2.66, 1.4), vec3(0., 2.86, 4.61))
        };
        let barrel = Frame::new(tip, tip - base, Vec3::UP).to(p);
        let collar = cuboid(barrel + vec3(0., 0., 0.24), vec3(0.3, 0.3, 0.35), 0.08);
        let bore = capsule(barrel, vec3(0., 0., -0.25), vec3(0., 0., 0.3), 0.13);
        d.min(cone(p, base, tip, if gun { 0.35 } else { 0.26 }, 0.18))
            .min(collar)
            .max(-bore)
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        (0, Paint { color: [255; 3], rough: 0.36, metal: 0., team: 1. })
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-2.25, -0.14, -3.4), vec3(2.25, 6., 5.))
    }
}
