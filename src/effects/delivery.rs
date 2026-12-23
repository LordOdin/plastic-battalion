use crate::battle::Battle;
use crate::scene::{CARGO, HEAP, Instance, TRUCK};
use kit::bricks::{BED, PITCH, PLATE};
use kit::math::{Quat, Vec3, smoothstep, vec3};
use sim::{Make, ONE};
use std::f32::consts::PI;

pub const PIECES: usize = 4;

// Each entry follows Layout::cargo's mesh order. Lift the top course first.
// Bed and landing coordinates are the centres of the bricks in stud units.
const LOAD: [(Vec3, Vec3, f32); PIECES] = [
    (vec3(-0.5, 0., 0.), vec3(0.5, 0., 0.), 0.24),
    (vec3(0.5, 0., 0.), vec3(1.5, 0., 0.), 0.36),
    (vec3(0., 1.2, -0.5), vec3(-1., 0., -0.5), 0.),
    (vec3(-0.5, 1.2, 0.5), vec3(-1.5, 0., 0.5), 0.12),
];

pub(super) fn truck_pose(battle: &Battle, id: usize) -> (Vec3, f32) {
    let unit = &battle.units[id];
    let [x, z] = battle.place(id);
    let facing = |i: usize| {
        let from = unit.facing_from[i] as f32;
        from + (unit.facing_to[i] as f32 - from) * battle.blend()
    };
    (vec3(x, 0., z), facing(0).atan2(facing(1)))
}

fn brick(i: usize, position: Vec3, rotation: Quat) -> Instance {
    Instance {
        position,
        rotation,
        scale: 1.,
        tint: vec3(1., 1., 1.),
        kind: CARGO | (i as u32 + 1) << 16,
    }
}

// Lift the upper pieces first and give them longer arcs so the bottom
// pair has time to lock into the bed underneath them.
const PICKUP: [(f32, f32, f32); PIECES] = [
    (0.32, 0.72, 4.0),
    (0.24, 0.64, 4.0),
    (0.16, 0.86, 5.8),
    (0.08, 0.95, 7.9),
];

pub(super) fn pile(battle: &Battle, n: usize, center: Vec3, stage: u32, out: &mut Vec<Instance>) {
    let heading = n as f32 * 2.1;
    let orientation = Quat::axis_angle(Vec3::UP, heading);
    let mut visible = stage;
    let mut refill = 1.0_f32;
    for pickup in battle.board.pickups.iter().filter(|p| p.pile == n) {
        let id = pickup.unit as usize;
        if battle.units[id].figure != TRUCK as u8 {
            continue;
        }
        let (truck, yaw) = truck_pose(battle, id);
        let bed_turn = Quat::axis_angle(Vec3::UP, yaw);
        let turn = (yaw - heading + PI).rem_euclid(2. * PI) - PI;
        let elapsed = pickup.progress(battle.blend());
        if elapsed > PICKUP[0].0 {
            refill = refill.min(smoothstep(0.59, 0.91, elapsed));
        }
        for (i, &(bed, _, _)) in LOAD.iter().enumerate() {
            let (begin, end, height) = PICKUP[i];
            if elapsed <= begin {
                continue;
            }
            // Stages 12–15 are the four loose bricks on top of the heap.
            if elapsed < 0.91 {
                visible = visible.min(11 + i as u32);
            }
            let t = ((elapsed - begin) / (end - begin)).min(1.);
            let travel = smoothstep(0.1, 0.9, t);
            let offset = bed * PITCH;
            let start = if stage >= 12 + i as u32 {
                center + orientation.rotate(offset) + Vec3::UP * (6. * PLATE)
            } else {
                // Depleted piles have fewer visible courses. Emerge from inside
                // the remaining bricks, including the off-centre final brick.
                let x = if stage == 1 { -PITCH } else { 0. };
                let y = if stage >= 9 { 3. * PLATE } else { 0. };
                center + orientation.rotate(vec3(x + offset.x, y, offset.z))
            };
            let target = truck + bed_turn.rotate(BED + offset);
            let arc = 4. * t * (1. - t);
            let position = start.lerp(target, travel) + Vec3::UP * (height * arc);
            let rotation = Quat::axis_angle(Vec3::UP, heading + turn * travel)
                * Quat::axis_angle(vec3(1., 0., 0.), 0.28 * (2. * PI * travel).sin());
            out.push(brick(i, position, rotation));
        }
    }
    // Each heap represents many trips. Raise just one replacement stack
    // from within it, even if several trucks are collecting together.
    if visible == 11 && refill > 0. && refill < 1. {
        for (i, &(bed, _, _)) in LOAD.iter().take((stage - 11) as usize).enumerate() {
            let position = center + orientation.rotate(bed * PITCH) + Vec3::UP * (6. * PLATE * refill);
            out.push(brick(i, position, orientation));
        }
    }
    out.push(Instance {
        position: center,
        rotation: orientation,
        scale: 1.,
        tint: vec3(1., 1., 1.),
        kind: HEAP | visible << 16,
    });
}

pub(super) fn draw(battle: &Battle, out: &mut Vec<Instance>) {
    let blend = battle.blend();
    for delivery in &battle.board.deliveries {
        if battle.board.salvage.iter().any(|s| s.unit == delivery.unit) { continue; }
        let id = delivery.unit as usize;
        let unit = &battle.units[id];
        if unit.figure != TRUCK as u8 + 1 {
            continue;
        }
        let site = &battle.board.sites[delivery.site];
        let (truck, yaw) = truck_pose(battle, id);
        let [x, z] = site.at.map(|v| v as f32 / ONE as f32);
        let center = vec3(x, 0., z);
        let depot = site.make == Make::Depot;
        let heading = PI * site.army as f32;
        let orientation = Quat::axis_angle(Vec3::UP, heading);
        let pad_center = if depot {
            // The clear 4x2 bay beside the stored plastic, mirrored for tan.
            vec3(3. * PITCH, PLATE, 3. * PITCH)
        } else {
            // Pick a clear roof strip once, even if the truck rolls around a corner.
            let [x, z] = delivery.approach.map(|v| v as f32 / ONE as f32);
            let local = orientation.rotate(vec3(x, 0., z) - center);
            let x = if local.x > 0. { 6. } else { -12. };
            let z = (local.z / PITCH).round().clamp(-11., 11.);
            vec3(x * PITCH, 15. * PLATE, z * PITCH)
        };
        let bed_turn = Quat::axis_angle(Vec3::UP, yaw);
        let turn = (heading - yaw + PI).rem_euclid(2. * PI) - PI;
        let elapsed = delivery.progress(blend);
        for (i, &(bed, pad, delay)) in LOAD.iter().enumerate() {
            let t = ((elapsed - delay) / 0.60).clamp(0., 1.);
            let travel = smoothstep(0.10, 0.88, t);
            let start = truck + bed_turn.rotate(BED + bed * PITCH);
            let end = center + orientation.rotate(pad_center + pad * PITCH);
            // Lift vertically out of the recessed bed, arc over the canopy,
            // then settle flat onto the receiving studs before crediting.
            let arc = 4. * t * (1. - t);
            let lift = if depot { 7. } else { 4.5 };
            let position = start.lerp(end, travel) + Vec3::UP * (lift * arc);
            let rotation = Quat::axis_angle(Vec3::UP, yaw + turn * travel)
                * Quat::axis_angle(vec3(1., 0., 0.), 0.32 * (2. * PI * travel).sin());
            out.push(brick(i, position, rotation));
        }
    }
}
