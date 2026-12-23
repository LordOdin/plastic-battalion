use super::*;

#[test]
fn depot_validates_orders_refunds_the_tail_and_delivers_in_order() {
    let mut w = established();
    let builder = w.board().builder[0].unwrap();
    let site = w.board().sites.len() as u16;
    let depot = site as usize;
    let train = |kind| Act::TrainVehicle { site, kind };
    let build = Act::Build { make: Make::VehicleDepot as u8, x: -86 * ONE, z: 34 * ONE };
    w.decree(0, build, &[builder]);
    assert_eq!(w.board().plastic[0], START - Make::VehicleDepot.plan().cost);
    w.decree(0, train(Kind::HalfTrack), &[]);
    assert_eq!(w.board().sites[depot].queue, 0);
    for _ in 0..600 { w.step(&[]); }
    assert!(w.board().sites[depot].ready());

    w.base.board.plastic = [1000; 2];
    w.decree(1, train(Kind::Tank), &[]);
    w.decree(0, Act::TrainVehicle { site: 0, kind: Kind::Tank }, &[]);
    w.decree(0, train(Kind::Truck), &[]);
    w.decree(0, Act::Train { site }, &[]);
    assert_eq!(w.board().plastic, [1000; 2]);
    w.decree(0, Act::Rally { site, x: -54 * ONE, z: 24 * ONE }, &[]);
    for kind in Kind::ARMOR { w.decree(0, train(kind), &[]); }
    w.step(&[]);
    let cash = w.board().plastic[0];
    w.decree(0, Act::Cancel { site }, &[]);
    assert_eq!(w.board().plastic[0], cash + Kind::Medic.cost());
    assert_eq!(w.board().sites[depot].progress, 1);
    w.decree(0, train(Kind::Medic), &[]);
    assert_eq!(w.board().sites[depot].production(), Kind::ARMOR);
    w.base.board.plastic[0] = 0;
    w.decree(0, train(Kind::HalfTrack), &[]);
    assert_eq!(w.board().sites[depot].queue, 4);

    let count = w.board().count[0];
    w.base.board.count[0] = CAP;
    for _ in 0..Kind::HalfTrack.ticks() { w.step(&[]); }
    assert_eq!(w.board().sites[depot].queue, 4);
    w.base.board.count[0] = count;
    w.step(&[]);
    assert_eq!(w.base.armor.len(), 1);
    for _ in 0..Kind::Tank.ticks() + Kind::Artillery.ticks() + Kind::Medic.ticks() { w.step(&[]); }
    assert_eq!(w.board().sites[depot].queue, 0);
    assert_eq!(w.board().count[0], count + 4);
    let mut view = Vec::new();
    w.view(&mut view);
    for (n, &u) in w.base.armor.iter().enumerate() {
        assert_eq!(w.kind(u as usize), Kind::ARMOR[n]);
        assert_eq!(view[u as usize].figure & 15, 11 + n as u8);
        assert_eq!(w.aim[u as usize][0], -49 * ONE);
    }
}

#[test]
fn medics_prioritize_visible_wounded_infantry_on_either_team() {
    for army in 0..2 {
        let mut w = established();
        w.base.fixed.push(Obstacle::Circle { x: -7 * ONE, z: 0, radius: 2 * ONE });
        w.rebuild();
        let medic = w.spawn(army, Kind::Medic, [0, 0]).unwrap();
        let near = w.spawn(army, Kind::Soldier, [0, 6 * ONE]).unwrap();
        let critical = w.spawn(army, Kind::Soldier, [MEDIC_RANGE, 0]).unwrap();
        let far = w.spawn(army, Kind::Soldier, [0, -MEDIC_RANGE - 1]).unwrap();
        let hidden = w.spawn(army, Kind::Soldier, [-13 * ONE, 0]).unwrap();
        let enemy = w.spawn(1 - army, Kind::Soldier, [6 * ONE, 0]).unwrap();
        let truck = w.spawn(army, Kind::Truck, [7 * ONE, 6 * ONE]).unwrap();
        let fallen = w.spawn(army, Kind::Soldier, [7 * ONE, -6 * ONE]).unwrap();
        w.alive[fallen] = false;
        for i in [far, hidden, enemy, truck, medic, fallen] { w.health[i] = 1; }
        w.health[near] = 90;
        w.health[critical] = 70;
        let pulse = |w: &mut World| {
            for _ in 0..TICKS_PER_SECOND {
                w.tick += 1;
                w.treat_wounded();
            }
        };
        pulse(&mut w);
        assert!(matches!(w.events.as_slice(), [Event::Heal { from, to }] if *from == medic as u16 && *to == critical as u16));
        assert_eq!((w.health[critical], w.health[near]), (95, 90));
        pulse(&mut w);
        assert_eq!((w.health[critical], w.health[near]), (95, HEALTH));
        pulse(&mut w);
        pulse(&mut w);
        assert_eq!(w.health[critical], HEALTH);
        assert_eq!(w.events.len(), 3);
        for i in [far, hidden, enemy, truck, medic, fallen] { assert_eq!(w.health[i], 1); }
    }
}

#[test]
fn medics_heal_during_play_and_stop_on_destruction() {
    let mut w = established();
    let medic = w.spawn(0, Kind::Medic, [0, 0]).unwrap();
    let patient = w.spawn(0, Kind::Soldier, [7 * ONE, 0]).unwrap();
    w.health[patient] = 40;
    for _ in 0..TICKS_PER_SECOND { w.step(&[]); }
    assert_eq!(w.health[patient], 65);
    w.hits.push(Hit { from: 1, to: medic as u16, harm: Kind::Medic.health(), due: w.tick });
    for _ in 0..TICKS_PER_SECOND { w.step(&[]); }
    assert!(!w.alive[medic]);
    assert_eq!(w.health[patient], 65);
}

#[test]
fn combat_vehicles_engage_and_artillery_splashes_enemies_over_cover() {
    for (kind, distance) in [(Kind::HalfTrack, 30), (Kind::Tank, 43), (Kind::Artillery, 70)] {
        let mut w = World::with_bases(&[], &[], [-118 * ONE, 34 * ONE], 5, [false; 2]);
        if kind == Kind::Artillery {
            w.base.fixed.push(Obstacle::Circle { x: 35 * ONE, z: 0, radius: 6 * ONE });
            w.rebuild();
        }
        w.spawn(0, kind, [0, 0]).unwrap();
        let at = distance * ONE;
        let target = w.spawn(1, Kind::Truck, [at, 0]).unwrap();
        let near = w.spawn(1, Kind::Truck, [at, 4 * ONE]).unwrap();
        let ally = w.spawn(0, Kind::Truck, [at, -4 * ONE]).unwrap();
        for _ in 0..120 {
            w.step(&[]);
            if w.health[target] < Kind::Truck.health() { break; }
        }
        assert!(w.health[target] < Kind::Truck.health(), "{kind:?}");
        assert_eq!(w.health[near] < Kind::Truck.health(), kind == Kind::Artillery);
        assert_eq!(w.health[ally], Kind::Truck.health());
    }
}

#[test]
fn shells_damage_the_impact_area_not_the_original_target() {
    let mut w = established();
    let gun = w.spawn(0, Kind::Artillery, [-60 * ONE, 0]).unwrap();
    let dodger = w.spawn(1, Kind::Truck, [0, 0]).unwrap();
    let incoming = w.spawn(1, Kind::Truck, [20 * ONE, 0]).unwrap();
    let near = w.spawn(1, Kind::Truck, [5 * ONE, 0]).unwrap();
    let edge = w.spawn(1, Kind::Truck, [BLAST_RADIUS, 0]).unwrap();
    let ally = w.spawn(0, Kind::Truck, [0, 4 * ONE]).unwrap();
    w.fire_vehicle(gun, dodger as u16, [0, 0], 60 * ONE as i64);
    let Some(Event::Launch { ticks, .. }) = w.events.pop() else { panic!() };
    w.position.swap(dodger, incoming);
    w.tick += ticks as u64 - 1;
    w.land_shells();
    assert!(w.hits.is_empty() && w.events.is_empty());
    w.tick += 1;
    w.land_shells();
    w.hurt();
    assert!(matches!(w.events.as_slice(), [Event::Blast { at: [0, 0], .. }]));
    for i in [ally, dodger, edge] { assert_eq!(w.health[i], Kind::Truck.health()); }
    assert_eq!(w.health[incoming], Kind::Truck.health() - 210);
    assert_eq!(w.health[near], Kind::Truck.health() - 105);
}

#[test]
fn wall_orders_are_atomic_and_share_joints() {
    let mut w = established();
    let start = [-91 * ONE, 21 * ONE];
    let end = [-91 * ONE, 42 * ONE];
    let order = Act::Wall { start, end };
    w.decree(0, order.clone(), &[1]);
    w.decree(0, Act::Wall { start, end: [i32::MIN, 0] }, &[0]);
    w.decree(0, Act::Wall { start, end: [-119 * ONE, 42 * ONE] }, &[0]);
    assert_eq!(w.board().sites.len(), 2);
    let cost = Make::Wall.plan().cost;
    w.base.board.plastic[0] = 7 * cost - 1;
    w.decree(0, order.clone(), &[0]);
    assert_eq!(w.board().sites.len(), 2);
    assert_eq!(w.board().plastic[0], 7 * cost - 1);
    w.base.board.plastic[0] = START;
    w.decree(0, order.clone(), &[0]);
    w.decree(0, order, &[0]);
    assert_eq!(w.board().sites.len(), 9);
    assert_eq!(w.board().plastic[0], START - 7 * cost);
    w.decree(0, Act::Wall { start: end, end: [-84 * ONE, 49 * ONE] }, &[0]);
    w.decree(0, Act::Wall { start: [-84 * ONE, 49 * ONE], end }, &[0]);
    assert_eq!(w.board().sites.len(), 13);
    assert_eq!(w.board().plastic[0], START - 11 * cost);
    for sites in w.board().sites[2..].windows(2) {
        let gap = |i: usize| (sites[0].at[i] - sites[1].at[i]).abs();
        assert_eq!(gap(0) + gap(1), WALL_STEP);
    }
    for _ in 0..1200 { w.step(&[]); }
    assert!(w.board().sites[2..].iter().all(Site::ready), "project {:?}, builder {:?}", w.board().project, w.position[0]);
}

#[test]
fn a_new_wall_interrupts_direct_fire_at_a_previous_target() {
    let mut w = established();
    let shooter = w.spawn(1, Kind::Tank, [-80 * ONE, 32 * ONE]).unwrap();
    let truck = w.spawn(0, Kind::Truck, [-101 * ONE, 32 * ONE]).unwrap();
    w.facing[shooter] = [-ONE, 0];
    w.reload[shooter] = 0;
    w.target[shooter] = truck as u16;
    while (w.tick + shooter as u64).is_multiple_of(40) { w.tick += 1; }
    assert!(w.ground.sees(w.position[shooter], w.position[truck]));
    w.decree(0, Act::Wall { start: [-91 * ONE, 21 * ONE], end: [-91 * ONE, 42 * ONE] }, &[0]);
    w.shoot();
    assert_eq!(w.target[shooter], ALONE);
    assert_eq!(w.reload[shooter], 0);
}

#[test]
fn blast_breaches_wall_and_opens_a_route_between_surviving_sections() {
    let mut w = established();
    let order = Act::Wall { start: [-91 * ONE, 21 * ONE], end: [-91 * ONE, 42 * ONE] };
    w.decree(0, order, &[0]);
    for _ in 0..900 { w.step(&[]); }
    assert!(w.board().sites[2..].iter().all(Site::ready));
    let at = w.board().sites[5].at;
    assert!(!w.ground.open(at));
    let hp = Make::Wall.plan().health;
    let gun = w.spawn(1, Kind::Artillery, [-36 * ONE, at[1]]).unwrap();
    for _ in 0..5 {
        w.launch(gun as u16, at, 55 * ONE as i64, 210);
        w.tick += 20;
        w.land_shells();
        w.hurt();
    }
    let wall = &w.board().sites;
    assert!(!wall[5].alive());
    assert!(wall[4].alive() && wall[4].health < wall[3].health && wall[3].health < hp);
    assert_eq!(wall[4].health, wall[6].health);
    assert!(w.ground.open(at));
    w.batter(0, Make::Quarters.plan().health, gun as u16);
    w.step(&[]);
    assert_eq!(w.board().over, Some(1));
}
