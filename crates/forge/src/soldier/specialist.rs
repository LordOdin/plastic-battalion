use super::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Kit {
    Sniper,
    Gunner,
    Flame,
    Grenadier,
    Rpg,
    Medic,
    Sergeant,
    Mortar,
}

pub struct Specialist(Soldier, Kit);

impl Kit {
    pub const ALL: [Self; 8] = [Self::Sniper, Self::Gunner, Self::Flame, Self::Grenadier, Self::Rpg, Self::Medic, Self::Sergeant, Self::Mortar];

    pub fn name(self) -> &'static str {
        ["sniper", "gunner", "flamer", "grenadier", "rpg", "field_medic", "sergeant", "mortar"][self as usize]
    }

    pub fn model(self) -> Specialist {
        let mut pose = if matches!(self, Self::Flame | Self::Medic | Self::Grenadier) { Soldier::charging() } else { Soldier::rifleman() };
        match self {
            Self::Sniper => {
                pose.left_leg.knee = vec3(0.4, 2.4, 1.1);
                pose.left_leg.ankle = vec3(0.4, 1.65, 0.98);
                pose.right_leg.knee = vec3(-0.39, 1.325, 0.32);
                pose.right_leg.ankle = vec3(-0.38, 1.34, -0.89);
                pose.left_arm.elbow = vec3(0.36, 2.81, 1.07);
            }
            Self::Gunner => {
                pose.head = Frame::new(vec3(0., 1.33, 1.42), vec3(-0.1, -0.05, 1.), Vec3::UP);
                pose.torso = Frame::new(vec3(0., 3.1, 0.04), vec3(0., 0., 1.), Vec3::UP);
                pose.left_arm = Arm { shoulder: vec3(0.42, 0.85, 0.91), elbow: vec3(0.59, 0.36, 1.56), wrist: vec3(-0.06, 0.85, 2.13) };
                pose.right_arm = Arm { shoulder: vec3(-0.42, 0.85, 0.9), elbow: vec3(-0.69, 0.37, 1.19), wrist: vec3(-0.48, 0.77, 1.46) };
            }
            Self::Grenadier => {
                pose.right_arm.elbow = vec3(-1.04, 3.84, -0.48);
                pose.right_arm.wrist = vec3(-0.9, 4.31, -0.65);
                pose.left_arm.elbow = vec3(0.53, 3.52, 1.02);
                pose.left_arm.wrist = vec3(0.46, 3.72, 1.65);
            }
            Self::Medic => {
                pose.right_arm.elbow = vec3(-0.87, 3.12, 0.16);
                pose.right_arm.wrist = vec3(-0.96, 2.69, 0.36);
                pose.left_arm.elbow = vec3(0.56, 3.02, 0.81);
                pose.left_arm.wrist = vec3(0.43, 3.24, 1.36);
            }
            Self::Sergeant => {
                pose.left_arm.elbow = vec3(0.44, 3.75, 1.01);
                pose.left_arm.wrist = vec3(0.43, 3.91, 1.71);
                pose.right_arm.elbow = vec3(-0.87, 3.53, 0.49);
                pose.right_arm.wrist = vec3(-0.65, 3.95, 0.35);
            }
            Self::Rpg => {
                pose.rifle = Frame::new(vec3(-0.56, 3.83, 0.44), vec3(0.035, 0.082, 1.), Vec3::UP);
                pose.left_arm.wrist = vec3(-0.37, 3.64, 1.2);
                pose.right_arm.wrist = vec3(-0.65, 3.61, 0.32);
            }
            _ => {}
        }
        Specialist(pose, self)
    }
}

impl Specialist {
    fn kit(&self, p: Vec3) -> f32 {
        let q = self.0.rifle.to(p);
        let t = self.0.torso.to(p);
        let tube = |y, a, b, r| capsule(q, vec3(0., y, a), vec3(0., y, b), r);
        let pack = |x| capsule(t, vec3(x, -0.27, -0.7), vec3(x, 0.73, -0.7), 0.23);
        match self.1 {
            Kit::Mortar => {
                let base = vec3(0., 0.16, 1.05);
                let mouth = vec3(0., 3.95, 2.72);
                let axis = (mouth - base).normalize();
                let barrel = cone(p, base, mouth, 0.33, 0.29).min(cone(p, mouth - axis * 0.26, mouth, 0.39, 0.39)).max(-capsule(
                    p,
                    mouth - axis * 0.46,
                    mouth + axis * 0.2,
                    0.19,
                ));
                let leg = vec3(p.x.abs(), p.y, p.z);
                // The crewman holds a toy round in place of the usual rifle.
                let round = tube(0., -0.15, 0.75, 0.145).min(cone(q, vec3(0., 0., 0.75), vec3(0., 0., 1.12), 0.15, 0.035)).min(cone(
                    q,
                    vec3(0., 0., -0.15),
                    vec3(0., 0., -0.4),
                    0.08,
                    0.2,
                ));
                barrel
                    .min(round)
                    .min(cylinder_y(p - base, 0.64, 0.13, 0.05))
                    .min(capsule(leg, vec3(0., 2.05, 1.92), vec3(0.73, 0.1, 2.58), 0.095))
                    .min(pack(-0.26))
                    .min(pack(0.26))
            }
            Kit::Flame => pack(-0.26)
                .min(pack(0.26))
                .min(tube(0.05, 0.07, 1.9, 0.105))
                .min(cone(q, vec3(0., 0.05, 1.48), vec3(0., 0.05, 1.99), 0.1, 0.21))
                .min(capsule(p, self.0.torso.from(vec3(-0.26, -0.2, -0.7)), vec3(-0.93, 2.2, -0.1), 0.065))
                .min(capsule(p, vec3(-0.93, 2.2, -0.1), self.0.rifle.from(vec3(0., 0., 0.1)), 0.065)),
            Kit::Rpg => tube(0.09, -1.72, 1.78, 0.168)
                .min(cone(q, vec3(0., 0.09, -1.44), vec3(0., 0.09, -1.9), 0.16, 0.29))
                .min(cone(q, vec3(0., 0.09, 1.5), vec3(0., 0.09, 1.94), 0.14, 0.265))
                .min(cone(q, vec3(0., 0.09, 1.94), vec3(0., 0.09, 2.68), 0.265, 0.034)),
            _ => unreachable!(),
        }
    }
}

impl Model for Specialist {
    fn distance(&self, p: Vec3) -> f32 {
        let s = &self.0;
        let d = match self.1 {
            Kit::Sniper => return poses::sniper(s, p),
            Kit::Gunner => return poses::gunner(s, p),
            Kit::Medic => poses::medic(s, p),
            Kit::Sergeant => poses::sergeant(s, p),
            Kit::Grenadier => poses::grenadier(s, p),
            Kit::Rpg => {
                let q = s.rifle.to(p);
                let sight = cuboid(q - vec3(0.12, 0.28, 0.44), vec3(0.057, 0.165, 0.095), 0.022);
                let grips =
                    capsule(q, vec3(0., 0., 0.), vec3(0., -0.34, -0.04), 0.072).min(capsule(q, vec3(0., 0., 0.74), vec3(0., -0.28, 0.7), 0.075));
                s.body(p).min(self.kit(p)).min(sight).min(grips)
            }
            Kit::Flame => {
                let t = s.torso.to(p);
                let tanks = vec3(t.x.abs() - 0.26, t.y, t.z + 0.7);
                let bands = torus_y(tanks - Vec3::UP * 0.57, 0.235, 0.046).min(torus_y(tanks, 0.235, 0.046));
                let mask = s.head.to(p);
                let respirator = ellipsoid(mask, vec3(0., -0.136, 0.31), vec3(0.24, 0.19, 0.18)).min(cylinder_y(
                    vec3(mask.x, mask.z - 0.485, mask.y + 0.16),
                    0.137,
                    0.117,
                    0.022,
                ));
                let lens = ellipsoid(vec3(mask.x.abs(), mask.y, mask.z), vec3(0.125, 0.016, 0.288), vec3(0.124, 0.089, 0.072));
                s.body(p).min(self.kit(p)).min(bands).min(respirator).min(lens)
            }
            Kit::Mortar => s.body(p).min(self.kit(p)),
        };
        smin(d, s.base(p), 0.05)
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        match self.1 {
            Kit::Gunner => (vec3(-1.72, -0.08, -3.13), vec3(1.72, 2.13, 3.9)),
            Kit::Sniper => (vec3(-1.46, -0.08, -1.75), vec3(1.46, 4.1, 3.56)),
            _ => (vec3(-1.56, -0.08, -1.92), vec3(1.56, 5.64, 3.62)),
        }
    }

    fn paint(&self, p: Vec3) -> (u32, Paint) {
        self.0.paint(p)
    }
}
