//! Projectile, smoke and detached tank meshes from main be5ab9a0.
use crate::mesher::{Model, Paint};
use crate::sdf::*;
use kit::math::{Vec3, vec3};

fn moulded() -> (u32, Paint) {
    (0, Paint { color: [255, 255, 255], rough: 0.36, metal: 0.0, team: 1.0 })
}

fn bomb(q: Vec3) -> f32 {
    let mut d = ellipsoid(q, vec3(0.0, 0.0, 0.06), vec3(0.155, 0.155, 0.34));
    d = smin(d, cylinder_y(vec3(q.x, q.z + 0.36, q.y), 0.05, 0.2, 0.01), 0.04);
    for u in [q, vec3(q.y, q.x, q.z)] {
        d = smin(d, cuboid(u - vec3(0.0, 0.0, -0.48), vec3(0.15, 0.022, 0.11), 0.01), 0.02);
    }
    d
}

fn grenade(q: Vec3) -> f32 {
    let mut d = ellipsoid(q, Vec3::ZERO, vec3(0.16, 0.2, 0.16));
    let turn = q.x.atan2(q.z) / std::f32::consts::TAU * 8.0;
    let ring = q.y / 0.09;
    let groove = ((turn - turn.round()).abs() * 0.11).min((ring - ring.round()).abs() * 0.09);
    d += (0.018 - groove).max(0.0) * 0.8;
    d = smin(d, cylinder_y(q - vec3(0.0, 0.22, 0.0), 0.06, 0.06, 0.015), 0.02);
    d = d.min(cuboid(q - vec3(0.07, 0.27, 0.0), vec3(0.1, 0.02, 0.035), 0.01));
    d.min(cuboid(q - vec3(0.17, 0.13, 0.0), vec3(0.018, 0.14, 0.035), 0.01))
}

pub struct Grenade;

impl Model for Grenade {
    fn distance(&self, p: Vec3) -> f32 {
        grenade(p * (1.0 / 2.2)) * 2.2
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        (0, Paint { color: [255, 255, 255], rough: 0.36, metal: 0.0, team: 1.0 })
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-0.45, -0.5, -0.45), vec3(0.5, 0.75, 0.45))
    }
}

pub struct Puff;

impl Model for Puff {
    fn distance(&self, p: Vec3) -> f32 {
        let mut d = ellipsoid(p, Vec3::ZERO, vec3(0.62, 0.56, 0.62));
        for i in 0..14 {
            let n = i as f32;
            let y = 1.0 - (n + 0.5) / 7.0;
            let (s, c) = (n * 2.39996).sin_cos();
            let flat = (1.0 - y * y).sqrt();
            let size = 0.3 + 0.12 * (n * 5.7).sin();
            let at = vec3(c * flat, y * 0.85, s * flat) * 0.6;
            d = smin(d, ellipsoid(p, at, vec3(size, size, size)), 0.05);
        }
        let curl = (p.x * 13.0 + (p.y * 9.0).sin() * 1.6).sin() * (p.y * 12.0 + (p.z * 8.0).sin() * 1.6).sin() * (p.z * 13.0 + (p.x * 9.0).sin() * 1.6).sin();
        d - curl * 0.035
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        (0, Paint { color: [255, 255, 255], rough: 0.98, metal: 0.0, team: 1.0 })
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-1.15, -1.1, -1.15), vec3(1.15, 1.1, 1.15))
    }
}

pub struct Rocket;

pub struct Shell;

impl Model for Shell {
    fn distance(&self, p: Vec3) -> f32 {
        bomb(vec3(p.x, p.z, p.y) * (1.0 / 1.9)) * 1.9
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        (0, Paint { color: [255, 255, 255], rough: 0.36, metal: 0.0, team: 1.0 })
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-0.4, -1.25, -0.4), vec3(0.4, 0.85, 0.4))
    }
}

impl Model for Rocket {
    fn distance(&self, p: Vec3) -> f32 {
        let mut d = cylinder_y(p, 0.19, 0.55, 0.04);
        d = smin(d, cone(p, vec3(0.0, 0.5, 0.0), vec3(0.0, 1.05, 0.0), 0.24, 0.04), 0.03);
        for q in [p, vec3(p.z, p.y, p.x)] {
            let fin = q - vec3(0.0, -0.45 - q.x.abs() * 0.3, 0.0);
            d = smin(d, cuboid(fin, vec3(0.46, 0.2, 0.035), 0.02), 0.02);
        }
        d
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        (0, Paint { color: [255, 255, 255], rough: 0.36, metal: 0.0, team: 1.0 })
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-0.55, -0.95, -0.55), vec3(0.55, 1.15, 0.55))
    }
}

fn treads(p: Vec3) -> f32 {
    let q = vec3(p.x.abs() - 1.72, p.y, p.z);
    let spine = |r: f32| {
        let u = q.z.abs() - (q.y - 0.85).max(0.0) * 0.35;
        let long = (u - 2.35).max(0.0);
        long.hypot(q.y - 0.85) - r
    };
    let mut belt = smax(spine(0.82), q.x.abs() - 0.46, 0.05);
    let link = q.z / 0.34;
    belt += 0.045 * (1.0 - ((link - link.round()).abs() * 5.0).min(1.0));
    belt = smax(belt, -smax(spine(0.62), 0.3 - q.x, 0.03), 0.03);
    for i in 0..5 {
        let z = (i as f32 - 2.0) * 1.05;
        let w = vec3(q.y - 0.72, q.x, q.z - z);
        let mut wheel = cylinder_y(w, 0.49, 0.4, 0.06);
        wheel = smax(wheel, -cylinder_y(w - vec3(0.0, 0.42, 0.0), 0.31, 0.1, 0.03), 0.03);
        belt = belt.min(wheel).min(cylinder_y(w, 0.13, 0.42, 0.04));
    }
    belt
}

pub struct Turret;

impl Model for Turret {
    fn distance(&self, p: Vec3) -> f32 {
        let narrow = p.z.max(0.0) * 0.16 + p.y.max(0.0) * 0.18;
        let mut d = cuboid(vec3(p.x.abs() + narrow, p.y - 0.58, p.z + 0.25), vec3(1.42, 0.52, 1.5), 0.24) * 0.95;
        d = smax(d, (p.y - 0.75) * 0.8 + (p.z - 0.95) * 0.6, 0.1);
        d = smin(d, cylinder_y(p, 1.12, 0.12, 0.03), 0.04);
        d = smin(d, cuboid(p - vec3(0.0, 0.6, 1.25), vec3(0.62, 0.36, 0.26), 0.12), 0.05);
        let along = |z: f32, r: f32, h: f32| cylinder_y(vec3(p.x, p.z - z, p.y - 0.62), r, h, 0.03);
        d = smin(d, along(1.75, 0.27, 0.35), 0.04);
        d = d.min(along(3.1, 0.17, 1.6)).min(along(3.0, 0.23, 0.3));
        let mut brake = along(4.75, 0.28, 0.32);
        brake = smax(brake, -cuboid(p - vec3(0.0, 0.62, 4.75), vec3(0.5, 0.11, 0.13), 0.02), 0.02);
        brake = smax(brake, -along(5.1, 0.1, 0.4), 0.02);
        d = d.min(brake);
        let cupola = p - vec3(-0.55, 1.18, -0.5);
        d = smin(d, cylinder_y(cupola, 0.45, 0.16, 0.04), 0.04);
        d = d.min(cylinder_y(cupola - vec3(0.0, 0.2, 0.0), 0.36, 0.07, 0.04));
        d = smin(d, cylinder_y(p - vec3(0.55, 1.12, -0.35), 0.36, 0.08, 0.03), 0.03);
        d = smin(d, cuboid(p - vec3(0.0, 0.62, -1.9), vec3(0.95, 0.34, 0.3), 0.08), 0.05);
        d.min(capsule(p, vec3(0.85, 1.0, -1.2), vec3(0.95, 2.9, -1.45), 0.055))
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        moulded()
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-1.6, -0.2, -2.4), vec3(1.6, 3.05, 5.2))
    }
}

pub struct Track;

impl Model for Track {
    fn distance(&self, p: Vec3) -> f32 {
        let torn = noise(vec3(p.x * 2.0, p.y * 2.0, 3.0)) * 0.25;
        smax(treads(p + vec3(1.72, 0.85, 0.0)), p.z.abs() - 1.5 + torn, 0.05)
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        moulded()
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-0.6, -0.95, -1.9), vec3(0.6, 0.95, 1.9))
    }
}

// Match the 64-ray thickness bake used by the original effect meshes.
pub fn thickness(m: &dyn Model, p: Vec3, n: Vec3, reach: f32) -> f32 {
    let side = if n.y.abs() < 0.9 { Vec3::UP } else { vec3(1.0, 0.0, 0.0) };
    let t = side.cross(n).normalize();
    let b = n.cross(t);
    let mut sum = 0.0;
    for i in 0..64 {
        let r = ((i as f32 + 0.5) / 64.0).sqrt() * 0.8;
        let phi = i as f32 * 2.399_963;
        let d = t * (r * phi.cos()) + b * (r * phi.sin()) - n * (1.0 - r * r).sqrt();
        let mut travel = reach * 0.01;
        while travel < reach {
            let gap = -m.distance(p + d * travel);
            if gap < reach * 0.001 {
                break;
            }
            travel += gap.max(reach * 0.01);
        }
        sum += travel.min(reach);
    }
    sum / 64.0
}
