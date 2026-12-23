use super::*;

fn spawn(w: &mut World, side: u8, kind: Kind, x: i32, z: i32) -> usize {
    w.spawn(side, kind, [x * ONE, z * ONE]).unwrap()
}

#[test]
fn barracks_charges_refunds_and_spawns_each_specialist_in_order() {
    let mut w = established();
    let site = w.board().sites.len() as u16;
    let builder = w.board().builder[0].unwrap();
    w.decree(0, Act::Build { make: Make::Barracks as u8, x: -86 * ONE, z: 34 * ONE }, &[builder]);
    let train = |kind| Act::TrainInfantry { site, kind };
    w.decree(0, train(Kind::Sniper), &[]);
    assert_eq!(w.board().sites[site as usize].queue, 0);
    for _ in 0..550 {
        w.step(&[]);
    }
    assert!(w.board().sites[site as usize].ready());
    w.base.board.plastic = [1000; 2];
    w.decree(1, train(Kind::FieldMedic), &[]);
    w.decree(0, train(Kind::Tank), &[]);
    w.decree(0, Act::TrainInfantry { site: 0, kind: Kind::Rpg }, &[]);
    assert_eq!(w.board().plastic, [1000; 2]);
    let start = w.len();
    let mut cash = 1000;
    for kind in Kind::SPECIALISTS {
        w.decree(0, train(kind), &[]);
        cash -= kind.cost();
        assert_eq!(w.board().plastic[0], cash);
    }
    w.decree(0, train(Kind::Sergeant), &[]);
    w.decree(0, Act::Cancel { site }, &[]);
    assert_eq!(w.board().plastic[0], cash);
    for (n, kind) in Kind::SPECIALISTS.into_iter().enumerate() {
        for _ in 0..kind.ticks() {
            w.step(&[]);
        }
        assert_eq!(w.kind(start + n), kind);
        assert_eq!(w.health[start + n], HEALTH);
        assert_ne!(w.aim[start + n], w.position[start + n]);
    }
    let mut views = Vec::new();
    w.view(&mut views);
    for (v, kind) in views[start..].iter().zip(Kind::SPECIALISTS) {
        assert_eq!(v.specialist(), Some(kind));
    }
    assert_eq!(w.board().sites[site as usize].queue, 0);
}

#[test]
fn field_medic_heals_a_wounded_ally_only_within_reach() {
    for side in [0, 1] {
        let mut w = established();
        let medic = spawn(&mut w, side, Kind::FieldMedic, 0, 0);
        let other = spawn(&mut w, 1 - side, Kind::Soldier, 1, 0);
        let patient = spawn(&mut w, side, Kind::MachineGunner, 7, 0);
        let far = spawn(&mut w, side, Kind::Soldier, 13, 0);
        let truck = spawn(&mut w, side, Kind::Truck, 3, 0);
        for i in [medic, other, far, truck] {
            w.health[i] = 1;
        }
        w.health[patient] = 75;
        for expected in [91, 100, 100] {
            for _ in 0..TICKS_PER_SECOND {
                w.tick += 1;
                w.treat_wounded();
            }
            assert_eq!(w.health[patient], expected);
            for i in [medic, other, far, truck] {
                assert_eq!(w.health[i], 1);
            }
        }
        assert_eq!(w.events.iter().filter(|e| matches!(e,Event::Heal{from,to} if *from==medic as u16 && *to==patient as u16)).count(), 2);
    }
}

#[test]
fn sergeants_shorten_allied_reloads_without_stacking_or_lingering() {
    let mut w = established();
    let lead = spawn(&mut w, 0, Kind::Sergeant, 0, 0);
    let ally = spawn(&mut w, 0, Kind::Sniper, 17, 0);
    let tank = spawn(&mut w, 0, Kind::Tank, 5, 0);
    let enemy = spawn(&mut w, 1, Kind::MachineGunner, 8, 0);
    let far = spawn(&mut w, 0, Kind::Soldier, 19, 0);
    w.inspire();
    assert!(!w.board().inspired[lead]);
    let other = spawn(&mut w, 0, Kind::Sergeant, 0, 3);
    // Stay one tick short of firing, so the next shot cannot reset the cooldown.
    w.reload.fill(51);
    for _ in 0..40 {
        w.tick += 1;
        w.shoot();
    }
    assert_eq!([w.reload[ally], w.reload[tank], w.reload[enemy], w.reload[far]], [1, 1, 11, 11]);
    w.position[ally] = [30 * ONE, 0];
    w.inspire();
    assert!(!w.board().inspired[ally]);
    for id in [lead, other] {
        w.hits.push(Hit { due: w.tick, from: enemy as u16, to: id as u16, harm: 100 });
    }
    w.hurt();
    w.inspire();
    assert!(!w.board().inspired[tank]);
    assert_eq!(w.board().piles[0].amount, 2 * SCRAP);
}

#[test]
fn flames_fan_forward_and_grenades_land_with_falloff() {
    let mut w = established();
    let flamer = spawn(&mut w, 0, Kind::Flamethrower, 0, 0);
    let center = spawn(&mut w, 1, Kind::Soldier, 10, 0);
    let edge = spawn(&mut w, 1, Kind::Soldier, 10, 3);
    let outside = spawn(&mut w, 1, Kind::Soldier, 10, 7);
    let rear = spawn(&mut w, 1, Kind::Soldier, -4, 0);
    let friend = spawn(&mut w, 0, Kind::Soldier, 9, 1);
    w.fire_specialist(flamer, center as u16, w.position[center], 10 * ONE as i64);
    w.tick += 1;
    w.hurt();
    assert_eq!([w.health[center], w.health[edge]], [79; 2]);
    w.health.fill(100);
    let grenadier = spawn(&mut w, 0, Kind::Grenadier, -16, 0);
    w.fire_specialist(grenadier, center as u16, w.position[center], 26 * ONE as i64);
    assert!(matches!(w.events.last(), Some(Event::Launch { .. })));
    w.land_shells();
    assert!(w.hits.is_empty());
    w.tick += 20;
    w.land_shells();
    w.hurt();
    assert_eq!([w.health[center], w.health[edge]], [10, 55]);
    for i in [outside, rear, friend] {
        assert_eq!(w.health[i], 100);
    }
}

#[test]
fn sniper_outreaches_rifles_gunner_fires_rapidly_and_rpg_prefers_vehicles() {
    let mut w = established();
    let sniper = spawn(&mut w, 0, Kind::Sniper, 0, 0);
    let target = spawn(&mut w, 1, Kind::Soldier, 55, 0);
    w.encamp();
    assert_eq!(w.spot(sniper, (RIFLE_RANGE_CM * ONE) as i64, false), ALONE);
    assert_eq!(w.spot(sniper, (Kind::Sniper.infantry_range() * ONE) as i64, false), target as u16);
    let gunner = spawn(&mut w, 0, Kind::MachineGunner, 23, 0);
    let rocket = spawn(&mut w, 0, Kind::Rpg, 45, 0);
    let tank = spawn(&mut w, 1, Kind::Tank, 70, 0);
    w.encamp();
    assert_eq!(w.spot(rocket, (Kind::Rpg.infantry_range() * ONE) as i64, false), tank as u16);
    for (i, victim) in [(sniper, target), (gunner, target), (rocket, tank)] {
        for _ in 0..16 {
            w.fire_specialist(i, victim as u16, w.position[victim], 26 * ONE as i64);
            if w.hits.last().is_some_and(|h| h.from as usize == i) {
                break;
            }
        }
        let hit = w.hits.last().unwrap();
        assert_eq!(hit.from as usize, i);
        assert_eq!(
            hit.harm,
            if i == sniper {
                120
            } else if i == gunner {
                14
            } else {
                235
            }
        );
    }
    assert!(w.reload[gunner] < w.reload[sniper] / 5);
    w.fire_specialist(rocket, SITE | 1, [100 * ONE, 0], 30 * ONE as i64);
    assert_eq!(w.hits.last().unwrap().harm, 235);
}

#[test]
fn both_ai_armies_mix_specialists_with_regular_infantry() {
    let supplies = [[-126, -6], [-84, 62], [126, 6], [84, -62]].map(|p| p.map(|v| v * ONE));
    let mut w = World::with_bases(&[], &supplies, [-118 * ONE, 34 * ONE], 31, [true; 2]);
    // With ample plastic neither commander has to substitute cheaper soldiers.
    w.base.board.plastic = [3000; 2];
    for _ in 0..3500 {
        w.step(&[]);
    }
    for army in 0..2 {
        let trained = |role: Kind| (0..w.len()).any(|i| w.army_of[i] == army && w.kind(i) == role);
        assert!(trained(Kind::Soldier));
        for kind in Kind::SPECIALISTS {
            assert!(trained(kind), "army {army} never trained {kind:?}");
        }
    }
}
