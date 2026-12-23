use crate::mesher::{Model, Paint};
use crate::sdf::*;
use crate::soldier::Soldier;
use kit::math::{Vec3, vec3};

fn moulded() -> (u32, Paint) {
    (0, Paint { color: [255, 255, 255], rough: 0.36, metal: 0.0, team: 1.0 })
}

fn hole(p: Vec3, half: Vec3, d: f32) -> f32 {
    smax(d, -cuboid(p, half, 0.05), 0.05)
}

// Accessories are sculpted separately from the rigid, stud-grid shells.
pub struct Radio;

impl Model for Radio {
    fn distance(&self, p: Vec3) -> f32 {
        let roof = 29.0 * crate::bricks::PLATE;
        let mast = vec3(-7.4, roof, -7.4);
        let mut d = cone(p, mast, mast + vec3(0.0, 3.4, 0.0), 0.21, 0.11);
        d = d.min(sphere(p, mast + vec3(0.0, 3.5, 0.0), 0.2));
        for h in [1.6, 2.4] {
            d = d.min(capsule(p, mast + vec3(0.0, h, -0.7), mast + vec3(0.0, h, 0.7), 0.09));
        }
        // Roof-mounted parabolic radar, on a pedestal facing the front of the post.
        let q = p - vec3(-3.49, roof + 1.1, -3.49);
        let h = 0.6 * q.x + 0.8 * q.y;
        let r = (0.8 * q.x - 0.6 * q.y).hypot(q.z);
        let bowl = ((h - 0.23 * r * r).abs() - 0.14).max(r - 2.25);
        d = d.min(bowl).min((r - 2.24).hypot(h - 1.14) - 0.17);
        d = d.min(cylinder_y(q + vec3(0.0, 0.55, 0.0), 0.63, 0.72, 0.12));
        d = d.min(capsule(q, Vec3::ZERO, vec3(1.17, 1.56, 0.0), 0.12));
        d = d.min(sphere(q, vec3(1.17, 1.56, 0.0), 0.3));

        let pole = vec3(10.89, crate::bricks::PLATE, -10.89);
        d = d.min(capsule(p, pole, pole + vec3(0.0, 10.6, 0.0), 0.15));
        d = d.min(sphere(p, pole + vec3(0.0, 10.75, 0.0), 0.25));
        let flag = p - pole - vec3(-1.75, 9.3, 0.0);
        d.min(cuboid(flag - vec3(0.0, 0.0, 0.18 * (flag.x * 2.1).sin()), vec3(1.65, 1.0, 0.09), 0.05) * 0.85)
    }

    fn paint(&self, p: Vec3) -> (u32, Paint) {
        if p.x > -6.5 && p.x < 2.0 {
            return trim(2, [218, 227, 222]);
        }
        moulded()
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-14.1, -0.1, -14.1), vec3(14.1, 14.4, 14.1))
    }
}

pub struct Guard(pub Soldier);

impl Model for Guard {
    fn distance(&self, p: Vec3) -> f32 {
        self.0.distance(vec3(-p.z, p.y - 18.0 * crate::bricks::PLATE, p.x + 0.45))
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        moulded()
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-2.8, -0.1, -2.8), vec3(2.8, 13.2, 2.8))
    }
}

fn trim(id: u32, color: [u8; 3]) -> (u32, Paint) {
    (id, Paint { color, rough: 0.42, metal: 0.0, team: 0.0 })
}

pub struct Dozer;

impl Model for Dozer {
    fn distance(&self, p: Vec3) -> f32 {
        // Mirror the crawler assemblies and hydraulic arms about the chassis.
        let q = vec3(p.x.abs(), p.y, p.z);
        let mut d = cuboid(p - vec3(0.0, 1.19, -0.4), vec3(1.29, 0.54, 2.08), 0.16);
        let track = vec3(q.x - 1.31, p.y - 0.72, p.z + 0.46);
        let band = track.y.hypot((track.z.abs() - 1.45).max(0.0));
        d = d.min((band - 0.68).max(track.x.abs() - 0.43));
        let groove = track.z - (track.z / 0.39).round() * 0.39;
        d = d.min((band - 0.74).max(track.x.abs() - 0.47).max(groove.abs() - 0.09));
        for z in [-1.46, -0.49, 0.49, 1.46] {
            let axle = vec3(track.y, track.x - 0.43, track.z - z);
            d = d.min(cylinder_y(axle, 0.43, 0.08, 0.04)).min(cylinder_y(axle, 0.19, 0.14, 0.04));
        }
        d = d.min(cuboid(p - vec3(0.0, 1.95, 0.86), vec3(0.98, 0.48, 0.94), 0.14));
        d = d.min(cuboid(p - vec3(0.0, 2.48, -1.05), vec3(0.99, 0.94, 0.89), 0.14));
        d = d.min(cuboid(p - vec3(0.0, 3.45, -1.05), vec3(1.16, 0.14, 1.04), 0.08));
        d = d.min(cuboid(vec3(q.x - 0.96, p.y - 2.65, (p.z + 1.05).abs() - 0.86), vec3(0.1, 0.72, 0.1), 0.04));
        d = d.min(cylinder_y(p - vec3(-0.63, 2.79, 0.47), 0.135, 0.6, 0.04));
        d = d.min(cylinder_y(p - vec3(0.62, 3.74, -1.36), 0.21, 0.21, 0.07));
        d = d.min(capsule(q, vec3(1.31, 1.44, 0.47), vec3(1.64, 0.67, 2.56), 0.16));
        d = d.min(capsule(q, vec3(0.78, 2.14, 1.5), vec3(1.42, 1.59, 2.51), 0.12));
        let blade = vec3(p.x, p.y - 1.09, p.z - 2.59 - 0.26 * (p.y - 1.09).powi(2));
        d = d.min(cuboid(blade, vec3(2.31, 0.99, 0.16), 0.075));
        d = d.min(cuboid(p - vec3(0.0, 0.21, 2.92), vec3(2.33, 0.14, 0.19), 0.045));
        d.min(cuboid(vec3(q.x - 2.22, p.y - 1.09, p.z - 2.82), vec3(0.11, 0.99, 0.33), 0.065))
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        moulded()
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-2.45, -0.11, -2.8), vec3(2.45, 4.1, 3.29))
    }
}

pub struct Truck;

impl Model for Truck {
    fn distance(&self, p: Vec3) -> f32 {
        let side = vec3(p.x.abs(), p.y, p.z);
        let mut d = cuboid(p - vec3(0.0, 0.85, -0.1), vec3(0.75, 0.16, 2.6), 0.06);
        let mut cab = cuboid(p - vec3(0.0, 1.95, 0.75), vec3(1.12, 1.0, 0.72), 0.16);
        cab = hole(p - vec3(0.0, 2.35, 1.5), vec3(0.92, 0.36, 0.16), cab);
        cab = hole(side - vec3(1.12, 2.35, 0.75), vec3(0.14, 0.34, 0.46), cab);
        d = smin(d, cab, 0.05);
        let mut hood = cuboid(p - vec3(0.0, 1.45, 1.95), vec3(0.82, 0.52, 0.72), 0.16);
        hood = hood.max(-(0.05 - ((p.x / 0.24) - (p.x / 0.24).round()).abs() * 0.24).max(-(p.z - 2.6)).max((p.y - 1.45).abs() - 0.3).min(0.03));
        d = smin(d, hood, 0.06);
        let fender = smax(cylinder_y(vec3(p.y - 0.62, p.x.abs() - 0.98, p.z - 1.85), 0.82, 0.3, 0.06), 0.72 - p.y, 0.04);
        d = smin(d, fender, 0.05);
        d = smin(d, cuboid(p - vec3(0.0, 0.8, 2.72), vec3(1.15, 0.15, 0.12), 0.05), 0.04);
        d = d.min(sphere(side, vec3(0.62, 1.5, 2.66), 0.2));
        let mut bed = cuboid(p - vec3(0.0, 1.6, -1.4), vec3(1.25, 0.6, 1.42), 0.07);
        bed = smax(bed, -cuboid(p - vec3(0.0, 2.1, -1.4), vec3(1.1, 0.85, 1.27), 0.04), 0.03);
        bed = bed.min(cuboid(vec3(side.x - 1.27, p.y - 1.6, (p.z + 1.4) - ((p.z + 1.4) / 0.9).round().clamp(-1.0, 1.0) * 0.9), vec3(0.07, 0.6, 0.09), 0.03));
        d = smin(d, bed, 0.03);
        for z in [1.85, -0.75, -2.05] {
            let q = vec3(p.y - 0.62, side.x - 1.02, p.z - z);
            let mut wheel = cylinder_y(q, 0.62, 0.23, 0.1);
            wheel = smax(wheel, -cylinder_y(q - vec3(0.0, 0.25, 0.0), 0.34, 0.1, 0.04), 0.03);
            wheel = wheel.min(cylinder_y(q, 0.15, 0.22, 0.05));
            d = smin(d, wheel, 0.02);
        }
        d
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        moulded()
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-1.45, -0.05, -3.0), vec3(1.45, 3.4, 3.0))
    }
}

pub struct Shard;

impl Model for Shard {
    fn distance(&self, p: Vec3) -> f32 {
        let mut d = cuboid(p, vec3(1.4, 0.13, 0.9), 0.03);
        for (a, b, c) in [(0.8, 0.6, 1.15), (-0.7, 0.72, 1.05), (-0.5, -0.86, 0.95), (0.9, -0.42, 1.1)] {
            let rough = noise(vec3(p.x * 3.0, 2.0, p.z * 3.0)) * 0.05;
            d = smax(d, (p.x * a + p.z * b - c + rough) * 0.8, 0.03);
        }
        d
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        moulded()
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-1.5, -0.3, -1.0), vec3(1.5, 0.3, 1.0))
    }
}

pub struct Flag;

impl Model for Flag {
    fn distance(&self, p: Vec3) -> f32 {
        let mut d = smax(ellipsoid(p, Vec3::ZERO, vec3(1.25, 0.42, 1.25)), -p.y, 0.03);
        d = smin(d, capsule(p, vec3(0.0, 0.2, 0.0), vec3(0.0, 6.6, 0.0), 0.13), 0.15);
        d = d.min(sphere(p, vec3(0.0, 6.75, 0.0), 0.24));
        let q = p - vec3(0.0, 5.1, 0.16 * (p.x * 1.6).sin());
        let point = q.y.abs() + q.x * 0.36 - 1.5;
        d.min(smax(smax(point * 0.93, q.z.abs() - 0.09, 0.04), -q.x, 0.03) * 0.85)
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        moulded()
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-1.35, -0.1, -1.35), vec3(4.4, 7.1, 1.35))
    }
}
