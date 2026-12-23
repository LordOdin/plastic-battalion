pub mod specialist;
mod poses;
use crate::mesher::{Model, Paint};
use crate::sdf::*;
use kit::math::{Vec3, vec3};

pub struct Soldier {
    rifle: Frame,
    head: Frame,
    torso: Frame,
    left_leg: Leg,
    right_leg: Leg,
    left_arm: Arm,
    right_arm: Arm,
}

struct Leg {
    hip: Vec3,
    knee: Vec3,
    ankle: Vec3,
    heel: Vec3,
    toe: Vec3,
}

struct Arm {
    shoulder: Vec3,
    elbow: Vec3,
    wrist: Vec3,
}

impl Soldier {
    pub fn rifleman() -> Soldier {
        Soldier {
            rifle: Frame::new(vec3(-0.27, 3.86, 0.62), vec3(0.09, 0.05, 1.0), Vec3::UP),
            head: Frame::new(vec3(-0.12, 4.22, 0.26), vec3(-0.02, -0.06, 1.0), vec3(-0.12, 1.0, 0.0)),
            torso: Frame::new(vec3(0.0, 3.1, 0.04), vec3(-0.55, -0.08, 1.0), vec3(0.0, 1.0, 0.1)),
            left_leg: Leg {
                hip: vec3(0.2, 2.2, 0.08),
                knee: vec3(0.4, 1.42, 0.52),
                ankle: vec3(0.4, 0.74, 0.55),
                heel: vec3(0.4, 0.0, 0.52),
                toe: vec3(0.52, 0.0, 1.1),
            },
            right_leg: Leg {
                hip: vec3(-0.22, 2.2, -0.05),
                knee: vec3(-0.43, 1.45, -0.3),
                ankle: vec3(-0.52, 0.74, -0.68),
                heel: vec3(-0.53, 0.0, -0.7),
                toe: vec3(-0.92, 0.0, -0.3),
            },
            left_arm: Arm { shoulder: vec3(0.4, 3.56, 0.34), elbow: vec3(0.36, 3.16, 1.0), wrist: vec3(-0.06, 3.66, 1.34) },
            right_arm: Arm { shoulder: vec3(-0.44, 3.58, -0.1), elbow: vec3(-0.98, 3.42, 0.24), wrist: vec3(-0.42, 3.68, 0.56) },
        }
    }

    pub fn charging() -> Soldier {
        Soldier {
            rifle: Frame::new(vec3(-0.62, 2.98, 0.55), vec3(0.2, 0.1, 1.0), vec3(0.12, 1.0, 0.0)),
            head: Frame::new(vec3(-0.03, 4.2, 0.36), vec3(0.06, -0.04, 1.0), vec3(0.0, 1.0, 0.05)),
            torso: Frame::new(vec3(-0.01, 3.1, 0.1), vec3(-0.3, -0.2, 1.0), vec3(0.0, 1.0, 0.2)),
            left_leg: Leg {
                hip: vec3(0.2, 2.2, 0.1),
                knee: vec3(0.32, 1.52, 0.72),
                ankle: vec3(0.32, 0.74, 0.74),
                heel: vec3(0.32, 0.0, 0.72),
                toe: vec3(0.38, 0.0, 1.3),
            },
            right_leg: Leg {
                hip: vec3(-0.22, 2.2, -0.05),
                knee: vec3(-0.34, 1.42, -0.32),
                ankle: vec3(-0.38, 0.74, -0.86),
                heel: vec3(-0.38, 0.0, -0.88),
                toe: vec3(-0.46, 0.0, -0.3),
            },
            left_arm: Arm { shoulder: vec3(0.42, 3.54, 0.3), elbow: vec3(0.34, 2.86, 0.72), wrist: vec3(-0.3, 2.9, 1.18) },
            right_arm: Arm { shoulder: vec3(-0.48, 3.54, 0.0), elbow: vec3(-0.94, 3.06, -0.3), wrist: vec3(-0.76, 2.86, 0.4) },
        }
    }

    fn boot(&self, p: Vec3, ankle: Vec3, toe: Vec3) -> f32 {
        let f = Frame::new(vec3(ankle.x, 0.0, ankle.z), vec3(toe.x - ankle.x, 0.0, toe.z - ankle.z), Vec3::UP);
        let q = f.to(p);
        let mut d = cone(q, vec3(0.0, 0.42, -0.02), vec3(0.0, 0.36, 0.38), 0.17, 0.13);
        d = smin(d, capsule(q, vec3(0.0, 0.42, -0.03), vec3(0.0, 0.78, 0.0), 0.175), 0.1);
        d = smin(d, cuboid(q - vec3(0.0, 0.27, 0.16), vec3(0.165, 0.05, 0.38), 0.045), 0.03);
        d = smin(d, torus_y(q - vec3(0.0, 0.8, 0.0), 0.175, 0.035), 0.03);
        for i in 0..3 {
            let t = i as f32 / 2.0;
            let c = vec3(0.0, 0.5 + t * 0.2, 0.17 - t * 0.02);
            d = smin(d, capsule(q, c - vec3(0.07, 0.0, 0.0), c + vec3(0.07, 0.0, 0.0), 0.018), 0.02);
        }
        d
    }

    fn cloth(&self, p: Vec3) -> f32 {
        let t = self.torso.to(p);
        let mut torso = ellipsoid(t, vec3(0.0, 0.12, 0.0), vec3(0.52, 0.66, 0.37));
        torso = smin(torso, ellipsoid(t, vec3(0.0, 0.42, -0.02), vec3(0.56, 0.3, 0.32)), 0.15);
        torso = smin(torso, ellipsoid(p, vec3(-0.01, 2.36, 0.0), vec3(0.44, 0.4, 0.38)), 0.2);
        torso = smin(torso, cone(p, vec3(0.0, 2.45, 0.01), vec3(-0.01, 3.05, 0.04), 0.415, 0.4), 0.12);
        let skirt = cone(p, vec3(0.0, 2.5, 0.01), vec3(0.0, 2.2, 0.01), 0.41, 0.47).max(2.08 - p.y).max(p.y - 2.62);
        torso = smin(torso, skirt, 0.06);

        let limb = |l: &Leg| {
            let d = smin(cone(p, l.hip, l.knee, 0.33, 0.225), cone(p, l.knee, l.ankle, 0.225, 0.2), 0.06);
            let cuff = vec3(l.ankle.x + 0.01, l.ankle.y + 0.12, l.ankle.z + if l.ankle.z > 0.0 { 0.0 } else { 0.05 });
            smin(d, ellipsoid(p, cuff, vec3(0.235, 0.12, 0.235)), 0.05)
        };
        let legs = smin(limb(&self.left_leg), limb(&self.right_leg), 0.05);
        let sleeve = |a: &Arm| smin(cone(p, a.shoulder, a.elbow, 0.215, 0.17), cone(p, a.elbow, a.wrist, 0.165, 0.125), 0.05);
        let arms = sleeve(&self.left_arm).min(sleeve(&self.right_arm));

        let mut d = smin(torso, legs, 0.1);
        d = smin(d, arms, 0.09);
        d = smin(d, cone(p, vec3(-0.03, 3.66, 0.1), vec3(-0.07, 3.86, 0.16), 0.24, 0.2), 0.07);
        if d < 0.15 {
            let folds = noise(vec3(p.x * 3.2 + p.y * 1.1, p.y * 5.5, p.z * 3.2 - p.y * 0.9));
            let ridge = 1.0 - folds.abs() * 2.4;
            let fine = noise(p * 9.0);
            d -= ridge.max(0.0) * 0.024 + fine * 0.006 - 0.006;
        }
        d
    }

    fn gear(&self, p: Vec3) -> f32 {
        let t = self.torso.to(p);
        let body = ellipsoid(t, vec3(0.0, 0.12, 0.0), vec3(0.52, 0.66, 0.37));
        let belt_shell = (((p.x * p.x) / 1.1 + (p.z - 0.01) * (p.z - 0.01)).sqrt() - 0.45).abs() - 0.02;
        let mut d = smax(belt_shell, (p.y - 2.6).abs() - 0.055, 0.02);
        d = d.min(cuboid(p - vec3(-0.1, 2.6, 0.47), vec3(0.07, 0.065, 0.03), 0.012));

        for s in [-1.0, 1.0] {
            let strap = smax((body - 0.02).abs() - 0.022, (t.x - s * 0.24 - t.y * s * 0.04).abs() - 0.05, 0.015);
            d = d.min(smax(strap, -(t.y + 0.55), 0.02));
        }
        for (x, z) in [(0.33, 0.33), (-0.36, 0.29)] {
            let f = Frame::new(vec3(x, 2.5, z), vec3(x, 0.0, z), Vec3::UP);
            let q = f.to(p);
            d = d.min(cuboid(q - vec3(0.0, 0.0, 0.03), vec3(0.12, 0.14, 0.075), 0.03));
            d = d.min(cuboid(q - vec3(0.0, 0.09, 0.045), vec3(0.128, 0.06, 0.078), 0.02));
        }
        let pack = t - vec3(0.0, 0.2, -0.46);
        let mut bag = cuboid(pack, vec3(0.31, 0.36, 0.15), 0.07);
        bag = smin(bag, cuboid(pack - vec3(0.0, 0.2, -0.02), vec3(0.325, 0.17, 0.165), 0.06), 0.015);
        for s in [-1.0, 1.0] {
            bag = bag.min(cuboid(pack - vec3(s * 0.14, 0.0, -0.165), vec3(0.028, 0.3, 0.018), 0.01));
        }
        let roll_a = self.torso.from(vec3(-0.36, 0.63, -0.45));
        let roll_b = self.torso.from(vec3(0.36, 0.63, -0.45));
        bag = smin(bag, capsule(p, roll_a, roll_b, 0.115), 0.02);
        d = smin(d, bag, 0.03);

        let can = Frame::new(vec3(-0.3, 2.38, -0.4), vec3(-0.6, 0.0, -0.8), Vec3::UP).to(p);
        d = d.min(ellipsoid(can, Vec3::ZERO, vec3(0.16, 0.2, 0.1)));
        d = d.min(cylinder_y(can - vec3(0.0, 0.2, 0.0), 0.045, 0.045, 0.01));
        let holster = Frame::new(vec3(0.46, 2.22, -0.16), vec3(1.0, 0.0, -0.2), Vec3::UP).to(p);
        d.min(cuboid(holster, vec3(0.09, 0.22, 0.05), 0.03))
    }

    fn head(&self, p: Vec3) -> f32 {
        let q = self.head.to(p);
        let mut d = ellipsoid(q, vec3(0.0, 0.05, -0.02), vec3(0.255, 0.33, 0.3));
        d = smin(d, ellipsoid(q, vec3(0.0, -0.17, 0.09), vec3(0.17, 0.14, 0.17)), 0.09);
        d = smin(d, cuboid(q - vec3(0.0, 0.055, 0.265), vec3(0.17, 0.02, 0.025), 0.018), 0.04);
        for s in [-1.0, 1.0] {
            d = smax(d, -sphere(q, vec3(s * 0.095, 0.01, 0.33), 0.055), 0.045);
            d = smin(d, sphere(q, vec3(s * 0.093, 0.005, 0.252), 0.03), 0.015);
            d = smin(d, ellipsoid(q, vec3(s * 0.262, -0.02, -0.01), vec3(0.035, 0.085, 0.06)), 0.025);
            d = smin(d, sphere(q, vec3(s * 0.12, -0.08, 0.2), 0.05), 0.06);
        }
        d = smin(d, cone(q, vec3(0.0, 0.03, 0.28), vec3(0.0, -0.06, 0.335), 0.022, 0.042), 0.035);
        d = smax(d, -capsule(q, vec3(-0.055, -0.165, 0.272), vec3(0.055, -0.165, 0.272), 0.013), 0.02);
        d = smin(d, sphere(q, vec3(0.0, -0.25, 0.2), 0.05), 0.05);
        d = smin(d, capsule(q, vec3(0.0, -0.1, -0.05), vec3(0.03, -0.5, -0.16), 0.17), 0.07);

        let h = q - vec3(0.0, 0.12, -0.03);
        let dome = ellipsoid(h, Vec3::ZERO, vec3(0.39, 0.4, 0.44));
        let level = h.y + 0.03 - h.z * h.z * 0.16 + (h.z - 0.2).max(0.0) * 0.12;
        let mut helmet = smax(dome, -level, 0.03);
        let r = ((h.x / 0.4).powi(2) + (h.z / 0.455).powi(2)).sqrt();
        let brim = smax(((r - 1.0) * 0.42).abs() - 0.042, (level - 0.02).abs() - 0.017, 0.02);
        helmet = smin(helmet, brim, 0.05);
        let band = smax(dome.abs() - 0.014, (level - 0.085).abs() - 0.025, 0.012);
        helmet = helmet.min(band);
        d = d.min(helmet);
        let strap = (((q.x / 0.245).powi(2) + ((q.y + 0.04) / 0.31).powi(2)).sqrt() - 1.0).abs() * 0.24 - 0.012;
        d.min(smax(smax(strap, (q.z - 0.09 + q.y * 0.15).abs() - 0.022, 0.01), q.y, 0.01))
    }

    fn weapon(&self, p: Vec3) -> f32 {
        let q = self.rifle.to(p);
        let stock_top = |z: f32| 0.03 + (z + 0.1).min(0.0) * 0.12;
        let sq = q - vec3(0.0, stock_top(q.z) - 0.09, -0.36);
        let taper = 0.105 + (-(q.z + 0.1)).max(0.0) * 0.1;
        let mut d = cuboid(sq, vec3(0.055, taper, 0.29), 0.04) * 0.9;
        d = smin(d, cuboid(q - vec3(0.0, 0.03, 0.1), vec3(0.06, 0.085, 0.28), 0.03), 0.04);
        d = smin(d, cuboid(q - vec3(0.0, 0.02, 0.75), vec3(0.055, 0.065, 0.45), 0.045), 0.03);
        d = smin(d, capsule(q, vec3(0.0, 0.06, 0.8), vec3(0.0, 0.06, 1.86), 0.042), 0.015);
        d = d.min(cylinder_y(vec3(q.x, q.z - 1.84, q.y - 0.06), 0.058, 0.07, 0.015));
        d = d.min(cuboid(q - vec3(0.0, 0.14, 1.74), vec3(0.018, 0.05, 0.035), 0.01));
        d = d.min(cuboid(q - vec3(0.0, 0.14, 0.2), vec3(0.03, 0.035, 0.05), 0.01));
        d = d.min(cuboid(q - vec3(0.0, -0.13, 0.26), vec3(0.045, 0.12, 0.09), 0.02));
        d = d.min(capsule(q, vec3(-0.05, 0.05, 0.1), vec3(-0.13, 0.03, 0.08), 0.022));
        smin(d, cone(q, vec3(0.0, -0.04, -0.03), vec3(0.0, -0.2, -0.12), 0.055, 0.05), 0.03)
    }

    fn hands(&self, p: Vec3) -> f32 {
        let q = self.rifle.to(p);
        let mut left = ellipsoid(q, vec3(0.04, -0.085, 0.76), vec3(0.11, 0.09, 0.13));
        for i in 0..4 {
            let z = 0.67 + i as f32 * 0.062;
            left = smin(left, capsule(q, vec3(-0.02, -0.09, z), vec3(-0.085, 0.03, z + 0.01), 0.034), 0.015);
        }
        left = smin(left, capsule(q, vec3(0.08, -0.05, 0.78), vec3(0.085, 0.05, 0.86), 0.036), 0.02);
        left = smin(left, capsule(p, self.rifle.from(vec3(0.07, -0.12, 0.74)), self.left_arm.wrist, 0.1), 0.05);
        let mut right = ellipsoid(q, vec3(-0.055, -0.1, -0.06), vec3(0.09, 0.11, 0.11));
        for i in 0..3 {
            let y = -0.06 - i as f32 * 0.06;
            right = smin(right, capsule(q, vec3(-0.05, y, 0.0), vec3(0.055, y - 0.01, 0.02), 0.034), 0.015);
        }
        right = smin(right, capsule(q, vec3(-0.06, -0.03, 0.0), vec3(-0.05, -0.02, 0.13), 0.03), 0.02);
        right = smin(right, capsule(p, self.rifle.from(vec3(-0.06, -0.12, -0.08)), self.right_arm.wrist, 0.1), 0.05);
        left.min(right)
    }

    fn base(&self, p: Vec3) -> f32 {
        let wobble = noise(vec3(p.x * 0.9, 0.0, p.z * 0.9)) * 0.1;
        let r = ((p.x / 1.12).powi(4) + ((p.z - 0.08) / 1.5).powi(4)).powf(0.25);
        let side = (r - 1.0) * 1.05 + wobble + p.y * 0.18;
        let top = p.y - 0.2 - noise(vec3(p.x * 2.2, 7.0, p.z * 2.2)) * 0.012;
        smax(smax(side, top, 0.09), -p.y, 0.02)
    }
}

impl Soldier {
    fn dressed(&self, p: Vec3) -> f32 {
        let boots = self
            .boot(p, self.left_leg.heel, self.left_leg.toe)
            .min(self.boot(p, self.right_leg.heel, self.right_leg.toe));
        let mut d = smin(self.cloth(p), boots, 0.025);
        d = smin(d, self.gear(p), 0.022);
        smin(d, self.head(p), 0.03)
    }

    fn body(&self, p: Vec3) -> f32 {
        smin(self.dressed(p), self.hands(p), 0.025)
    }
}

impl Model for Soldier {
    fn distance(&self, p: Vec3) -> f32 {
        let d = smin(self.body(p), self.weapon(p), 0.022);
        smin(d, self.base(p), 0.05)
    }

    fn paint(&self, _: Vec3) -> (u32, Paint) {
        (0, Paint { color: [255, 255, 255], rough: 0.36, metal: 0.0, team: 1.0 })
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        (vec3(-1.4, -0.08, -1.65), vec3(1.4, 4.85, 2.7))
    }
}

#[derive(Clone, Copy)]
pub enum Part {
    Legs,
    Chest,
    Head,
}

pub struct Broken {
    pub whole: Soldier,
    pub part: Part,
}

impl Broken {
    fn waist(p: Vec3) -> f32 {
        p.y - 2.68 - noise(vec3(p.x * 3.1, 1.0, p.z * 3.1)) * 0.13
    }

    fn skull(&self, p: Vec3) -> f32 {
        let neck = 3.86 + noise(vec3(p.x * 5.0, 4.0, p.z * 5.0)) * 0.07 - p.y;
        smax((p - self.whole.head.from(Vec3::ZERO) - vec3(0.0, 0.05, 0.0)).length() - 0.57, neck, 0.02)
    }
}

impl Model for Broken {
    fn distance(&self, p: Vec3) -> f32 {
        let d = self.whole.distance(p);
        match self.part {
            Part::Legs => smax(d, Self::waist(p), 0.03),
            Part::Chest => smax(smax(d, -Self::waist(p), 0.03), -self.skull(p), 0.03),
            Part::Head => smax(d, self.skull(p), 0.03),
        }
    }

    fn paint(&self, p: Vec3) -> (u32, Paint) {
        self.whole.paint(p)
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        let c = self.whole.head.from(Vec3::ZERO);
        match self.part {
            Part::Legs => (vec3(-1.4, -0.08, -1.65), vec3(1.4, 2.95, 1.8)),
            Part::Chest => (vec3(-1.4, 2.45, -1.0), vec3(0.9, 4.4, 2.7)),
            Part::Head => (c - vec3(0.68, 0.55, 0.68), c + vec3(0.68, 0.68, 0.68)),
        }
    }
}
