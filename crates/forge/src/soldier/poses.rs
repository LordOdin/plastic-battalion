//! One-piece toy poses. The base and the gear are sculpted into the same mould.
use super::*;

pub(super) fn fist(p: Vec3, wrist: Vec3, grip: Vec3) -> f32 {
    let hand = capsule(p, wrist, grip, 0.125);
    hand.min(ellipsoid(p, grip, vec3(0.145, 0.17, 0.15))).min(capsule(p, grip + vec3(-0.12, 0.07, 0.), grip + vec3(0., 0.095, 0.11), 0.06))
}

fn cross(q: Vec3, extent: f32, width: f32, depth: f32) -> f32 {
    cuboid(q, vec3(extent, width, depth), 0.026).min(cuboid(q, vec3(width, extent, depth), 0.026))
}

fn sleeves(p: Vec3, a: &Arm) -> f32 {
    smin(cone(p, a.shoulder, a.elbow, 0.21, 0.17), cone(p, a.elbow, a.wrist, 0.18, 0.12), 0.065)
}

pub(super) fn sniper(s: &Soldier, p: Vec3) -> f32 {
    // The raised knee supports the elbow. The other boot is folded back along the plinth.
    let local = p + vec3(0., 0.91, 0.21);
    let front = s.boot(p, vec3(0.4, 0.74, 0.77), vec3(0.51, 0., 1.28));
    let rear =
        ellipsoid(p, vec3(-0.38, 0.46, -1.13), vec3(0.2, 0.3, 0.23)).min(cuboid(p - vec3(-0.38, 0.45, -1.32), vec3(0.19, 0.35, 0.075), 0.06));
    let legs = s.cloth(local).min(front).min(rear);
    let body = smin(legs, s.gear(local), 0.022);
    let body = smin(body, s.head(local), 0.03);
    let gun = smin(s.weapon(local), s.hands(local), 0.025);
    let q = s.rifle.to(local);
    let scope = capsule(q, vec3(0., 0.315, 0.11), vec3(0., 0.315, 1.12), 0.103)
        .min(cuboid(q - vec3(0., 0.18, 0.57), vec3(0.065, 0.14, 0.19), 0.025))
        .min(cone(q, vec3(0., 0.315, 0.83), vec3(0., 0.315, 1.15), 0.1, 0.16))
        .min(cylinder_y(q - vec3(0., 0.418, 0.46), 0.064, 0.06, 0.012));
    let barrel = capsule(q, vec3(0., 0.06, 1.1), vec3(0., 0.06, 2.83), 0.068).min(capsule(q, vec3(0., 0.06, 2.32), vec3(0., 0.06, 2.78), 0.113));
    smin(smin(body, gun, 0.03).min(scope).min(barrel), s.base(p), 0.05)
}

pub(super) fn gunner(s: &Soldier, p: Vec3) -> f32 {
    let local = vec3(p.x, p.z + 2.77, 0.67 - p.y);
    let mut body = ellipsoid(p, vec3(0., 0.68, 0.23), vec3(0.51, 0.4, 0.94)).min(ellipsoid(p, vec3(0., 0.78, 0.81), vec3(0.59, 0.38, 0.53)));
    body = smin(body, s.gear(local), 0.04);
    body = smin(body, capsule(p, vec3(0., 0.87, 0.95), vec3(0., 1.17, 1.35), 0.25), 0.13);
    body = smin(body, s.head(p), 0.05);
    for sign in [-1., 1.] {
        let hip = vec3(0.22 * sign, 0.59, -0.39);
        let knee = if sign < 0. { vec3(-0.79, 0.42, -1.11) } else { vec3(0.31, 0.46, -1.38) };
        let ankle = vec3(0.51 * sign, 0.49, knee.z - 0.83);
        let leg = smin(cone(p, hip, knee, 0.35, 0.22), cone(p, knee, ankle, 0.23, 0.18), 0.065);
        let foot = ankle + vec3(0., 0., -0.25);
        let boot = capsule(p, ankle, foot, 0.185).min(capsule(p, foot, foot + vec3(sign * 0.32, -0.16, 0.), 0.17)).min(capsule(
            p,
            foot - vec3(0., 0., 0.14),
            foot + vec3(sign * 0.32, -0.16, -0.14),
            0.095,
        ));
        body = smin(body, leg.min(boot), 0.08);
    }
    let mut gun = cuboid(p - vec3(-0.34, 1.01, 1.84), vec3(0.17, 0.16, 0.6), 0.045)
        .min(capsule(p, vec3(-0.34, 1.05, 1.92), vec3(-0.34, 1.05, 3.46), 0.105))
        .min(capsule(p, vec3(-0.34, 1.05, 3.27), vec3(-0.34, 1.05, 3.48), 0.15))
        .min(cuboid(p - vec3(-0.34, 1.2, 3.18), vec3(0.045, 0.105, 0.04), 0.015));
    for sign in [-1., 1.] {
        gun = gun.min(capsule(p, vec3(-0.34, 1.04, 2.83), vec3(-0.34 + sign * 0.46, 0.15, 3.04), 0.066));
    }
    // A belt of linked rounds feeds out of the open ammunition box.
    gun = gun.min(cuboid(p - vec3(-1., 0.45, 1.97), vec3(0.34, 0.31, 0.42), 0.05));
    for n in 0..7 {
        let t = n as f32 / 6.;
        let link = vec3(-0.46 - 0.64 * t, 1.04 - 0.32 * t * t, 1.96);
        gun = gun.min(capsule(p, link, link + vec3(0., 0., 0.25), 0.066));
    }
    body = smin(body, sleeves(p, &s.left_arm).min(sleeves(p, &s.right_arm)), 0.09);
    body = body.min(fist(p, s.right_arm.wrist, vec3(-0.37, 0.86, 1.55))).min(fist(p, s.left_arm.wrist, vec3(-0.2, 0.92, 2.18)));
    let base = s.base(vec3(p.x * 0.75, p.y, (p.z - 0.1) * 0.48));
    smin(body.min(gun), base, 0.05)
}

fn pineapple(p: Vec3) -> f32 {
    let mut d = ellipsoid(p, Vec3::ZERO, vec3(0.215, 0.285, 0.215));
    for y in [-0.12, 0., 0.12] {
        d = d.max(-torus_y(p - Vec3::UP * y, if y == 0. { 0.216 } else { 0.195 }, 0.018));
    }
    d.min(cylinder_y(p - vec3(0., 0.29, 0.), 0.082, 0.081, 0.017)).min(capsule(p, vec3(0., 0.34, 0.), vec3(0.19, 0.1, 0.), 0.04))
}

pub(super) fn grenadier(s: &Soldier, p: Vec3) -> f32 {
    let hand = vec3(-0.83, 4.42, -0.63);
    let mut kit = fist(p, s.right_arm.wrist, hand).min(pineapple(p - hand - Vec3::UP * 0.22));
    let palm = vec3(0.46, 3.76, 1.79);
    kit = kit.min(fist(p, s.left_arm.wrist, palm)).min(capsule(p, palm, palm + vec3(0., 0.08, 0.31), 0.07));
    kit = kit.min(cuboid(p - vec3(-0.39, 2.6, 0.), vec3(0.09, 0.084, 0.36), 0.04));
    for j in [-1., 0., 1.] {
        kit = kit.min(pineapple((p - vec3(-0.48, 2.6, j * 0.32)) * 1.45) * (1. / 1.45));
    }
    // A slung rifle leaves both hands free for the throwing pose.
    let strap = capsule(p, vec3(0.59, 2.03, -0.48), vec3(-0.51, 4.63, -0.89), 0.068);
    let stock = cone(p, vec3(0.59, 2.03, -0.48), vec3(0.13, 3.12, -0.65), 0.15, 0.092);
    s.dressed(p).min(kit).min(strap).min(stock)
}

pub(super) fn medic(s: &Soldier, p: Vec3) -> f32 {
    let h = s.head.to(p);
    // Relief follows the curved helmet, so the emblem catches light from both sides.
    let crest = cross(vec3(h.x, h.z + 0.03, h.y - 0.52 + 1.14 * (h.x * h.x + (h.z + 0.03).powi(2))), 0.31, 0.088, 0.05);
    let bag = vec3(-0.98, 1.99, 0.41);
    let t = p - bag;
    let handle =
        cuboid(t - vec3(0., 0.52, 0.), vec3(0.07, 0.16, 0.28), 0.036).max(-cuboid(t - vec3(0., 0.51, 0.), vec3(0.15, 0.087, 0.17), 0.025));
    let mut case = cuboid(t, vec3(0.25, 0.425, 0.61), 0.084)
        .min(cuboid(t - vec3(0., 0.28, 0.), vec3(0.276, 0.053, 0.627), 0.03))
        .min(cross(vec3(t.z, t.y + 0.035, t.x.abs() - 0.25), 0.267, 0.088, 0.061))
        .min(handle);
    let pack = s.torso.to(p) - vec3(0., 0.14, -0.6);
    case = case.min(cuboid(pack, vec3(0.45, 0.48, 0.25), 0.075)).min(cross(pack + vec3(0., 0., 0.25), 0.325, 0.1, 0.067));
    let grip = vec3(0.42, 3.31, 1.46);
    s.dressed(p).min(crest).min(case).min(sidearm(p, grip)).min(fist(p, s.left_arm.wrist, grip)).min(fist(
        p,
        s.right_arm.wrist,
        bag + Vec3::UP * 0.61,
    ))
}

fn sidearm(p: Vec3, grip: Vec3) -> f32 {
    cuboid(p - grip - vec3(0., 0.16, 0.13), vec3(0.082, 0.088, 0.33), 0.03).min(capsule(
        p,
        grip - Vec3::UP * 0.09,
        grip + Vec3::UP * 0.16,
        0.068,
    ))
}

pub(super) fn sergeant(s: &Soldier, p: Vec3) -> f32 {
    let t = s.torso.to(p);
    let radio = cuboid(t - vec3(0., 0.2, -0.59), vec3(0.42, 0.5, 0.225), 0.065)
        .min(capsule(t, vec3(0.29, 0.61, -0.65), vec3(0.43, 2.17, -0.75), 0.048))
        .min(cylinder_y(t - vec3(-0.16, 0.75, -0.61), 0.077, 0.108, 0.02));
    let handset = capsule(p, vec3(-0.56, 3.8, 0.4), vec3(-0.5, 4.33, 0.19), 0.086)
        .min(sphere(p, vec3(-0.56, 3.8, 0.4), 0.13))
        .min(sphere(p, vec3(-0.5, 4.33, 0.19), 0.13))
        .min(capsule(p, vec3(-0.56, 3.8, 0.4), vec3(-0.86, 3., -0.12), 0.044))
        .min(capsule(p, vec3(-0.86, 3., -0.12), s.torso.from(vec3(-0.28, 0.52, -0.68)), 0.044));
    let point = vec3(0.43, 3.95, 1.84);
    let hand = fist(p, s.left_arm.wrist, point).min(sidearm(p, point)).min(fist(p, s.right_arm.wrist, vec3(-0.58, 4.06, 0.3)));
    let h = s.head.to(p);
    let mut stripes = 10.0_f32;
    for z in [-0.23, -0.047, 0.136] {
        let q = vec3(h.x.abs(), h.y, h.z);
        stripes = stripes.min(capsule(
            q,
            vec3(0., 0.515 - 1.14 * (z + 0.03_f32).powi(2), z),
            vec3(0.244, 0.441 - 1.14 * (z - 0.092).powi(2), z - 0.122),
            0.055,
        ));
    }
    s.dressed(p).min(hand).min(handset).min(radio).min(stripes)
}
