use super::*;

const CENTER: [i32; 2] = [-86 * ONE, 34 * ONE];

fn fortify(make: Make) -> World {
    let mut w = established();
    let [x, z] = CENTER;
    let builder = w.board().builder[0].unwrap();
    w.decree(0, Act::Build { make: make as u8, x, z }, &[builder]);
    assert_eq!(w.board().plastic[0], START - make.plan().cost);
    assert!(!w.board().sites[2].ready());
    for _ in 0..make.plan().ticks + 250 {
        w.step(&[]);
    }
    assert!(w.board().sites[2].ready(), "{make:?}");
    assert_eq!(w.ground.open(CENTER), make.walkable());
    w.events.clear();
    w
}

#[test]
fn pillbox_guards_the_base_and_cannot_take_tower_upgrades() {
    let mut w = fortify(Make::Pillbox);
    assert!(!w.board().sites[2].can_upgrade(TowerWeapon::Sniper, 999));
    let enemy = w.spawn(1, Kind::Soldier, [-65 * ONE, CENTER[1]]).unwrap();
    for _ in 0..70 {
        w.step(&[]);
    }
    assert!(!w.alive[enemy]);
    w.batter(0, Make::Quarters.plan().health, 1);
    w.step(&[]);
    assert_eq!(w.board().over, None);
}

#[test]
fn mortar_lobs_over_barrier_and_hits_a_cluster_after_flight() {
    let mut w = fortify(Make::Barricade);
    let [x, z] = CENTER;
    let crew = w.spawn(0, Kind::Mortar, [x, z + 24 * ONE]).unwrap();
    let target = [x, z - 24 * ONE];
    let enemy = w.spawn(1, Kind::Soldier, target).unwrap();
    let other = w.spawn(1, Kind::Soldier, [x + 4 * ONE, target[1]]).unwrap();
    assert!(!w.ground.sees(w.position[crew], target));
    w.facing[crew] = [0, -ONE];
    w.reload[crew] = 0;
    w.tick += 5 - (w.tick + crew as u64) % 5;
    w.shoot();
    let ticks = w.events.iter().find_map(|event| match *event {
        Event::Launch { from, point, ticks } if from as usize == crew && point == target => Some(ticks),
        _ => None,
    }).unwrap();
    assert!(ticks > 1);
    w.tick += ticks as u64 - 1;
    w.land_shells();
    w.hurt();
    assert_eq!(w.health[enemy], HEALTH);
    w.tick += 1;
    w.land_shells();
    w.hurt();
    assert!(!w.alive[enemy]);
    assert!((1..HEALTH).contains(&w.health[other]));
    assert_eq!(w.board().sites[2].health, Make::Barricade.plan().health);
}

#[test]
fn mines_fire_once_and_heavy_mines_ignore_infantry() {
    for make in [Make::Mine, Make::HeavyMine] {
        let mut w = fortify(make);
        let friend = w.spawn(0, Kind::Soldier, CENTER).unwrap();
        w.trigger_defenses();
        assert!(w.board().sites[2].ready());
        let troop = w.spawn(1, Kind::Soldier, CENTER).unwrap();
        w.trigger_defenses();
        let heavy = make == Make::HeavyMine;
        assert_eq!(w.board().sites[2].ready(), heavy);
        let tank = w.spawn(1, Kind::Tank, CENTER).unwrap();
        w.trigger_defenses();
        w.trigger_defenses();
        assert!(!w.board().sites[2].alive());
        assert_eq!(w.events.iter().filter(|e| matches!(e, Event::Blast { .. })).count(), 1);
        w.tick += 1;
        w.hurt();
        assert_eq!(w.health[friend], HEALTH);
        assert_eq!(w.alive[troop], heavy);
        assert_eq!(w.health[tank], Kind::Tank.health() - if heavy { 580 } else { 0 });
    }
}

#[test]
fn pads_affect_only_enemies_and_do_not_prevent_defeat() {
    for make in [Make::Spikes, Make::Glue] {
        let mut w = fortify(make);
        let friend = w.spawn(0, Kind::Soldier, CENTER).unwrap();
        let enemy = w.spawn(1, Kind::Soldier, CENTER).unwrap();
        for _ in 0..17 {
            w.trigger_defenses();
            w.tick += 1;
            w.hurt();
        }
        assert_eq!((w.glued[friend], w.health[friend]), (0, HEALTH));
        if make == Make::Glue {
            assert!(w.glued[enemy] > 0);
        } else {
            assert!(w.health[enemy] <= HEALTH - 90);
        }
        assert!(w.board().sites[2].ready());
        w.batter(0, Make::Quarters.plan().health, 1);
        w.step(&[]);
        assert_eq!(w.board().over, Some(1));
    }
}
