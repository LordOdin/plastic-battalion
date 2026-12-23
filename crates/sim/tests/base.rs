use sim::{Act, HALF_X, HALF_Z, Kind, Make, ONE, Obstacle, Order, World};

const HOME: [i32; 2] = [-118 * ONE, 34 * ONE];

fn scenery() -> Vec<Obstacle> {
    let book = |x: i32, z: i32| Obstacle::Rect { x: x * ONE, z: z * ONE, half_x: 11 * ONE, half_z: 8 * ONE, cos: ONE, sin: 0 };
    vec![book(-40, -20), book(40, 20)]
}

fn piles() -> Vec<[i32; 2]> {
    [[-126, -6], [-84, 62], [-20, 50], [126, 6], [84, -62], [20, -50]].iter().map(|p| p.map(|v| v * ONE)).collect()
}

fn build_hq(army: u8, at: [i32; 2]) -> Order {
    Order { army, units: vec![army as u16], act: Act::Build { make: Make::Quarters as u8, x: at[0], z: at[1] } }
}

fn begin(ai: [bool; 2]) -> World {
    let mut w = World::with_bases(&scenery(), &piles(), HOME, 5, ai);
    let mut orders = vec![build_hq(0, HOME)];
    if !ai[1] { orders.push(build_hq(1, HOME.map(|v| -v))); }
    w.step(&orders);
    for _ in 0..1000 { w.step(&[]); }
    assert!(w.board().sites[0].ready() && w.board().sites[1].ready());
    let train = |army| Order { army, units: vec![], act: Act::Train { site: army as u16 } };
    let mut trucks = vec![train(0)];
    if !ai[1] { trucks.push(train(1)); }
    w.step(&trucks);
    for _ in 0..Kind::Truck.ticks() { w.step(&[]); }
    assert!(w.board().builder.iter().all(Option::is_some));
    w
}

#[test]
fn both_start_with_one_idle_bulldozer_and_can_build_one_free_hq_far_from_spawn() {
    let mut w = World::with_bases(&[], &[], HOME, 5, [false; 2]);
    for _ in 0..100 { w.step(&[]); }
    assert!(w.board().sites.is_empty() && w.board().over.is_none());
    assert_eq!(w.positions(), &[HOME, HOME.map(|v| -v)]);
    assert_eq!(w.board().count, [1, 1]);
    assert_eq!(w.board().builder, [Some(0), Some(1)]);
    for army in 0..2 {
        assert_eq!(w.kind(army), Kind::Dozer);
        let wrong = Order { army: army as u8, units: vec![1 - army as u16], ..build_hq(army as u8, HOME) };
        let other = Order { act: Act::Build { make: 1, x: 0, z: 0 }, ..build_hq(army as u8, HOME) };
        w.step(&[wrong, other, build_hq(army as u8, [150 * ONE, 0])]);
    }
    assert!(w.board().sites.is_empty());
    let drive = |army, x| Order { army, units: vec![army as u16], act: Act::March { x, z: 0 } };
    w.step(&[drive(0, -92 * ONE), drive(1, 92 * ONE)]);
    for _ in 0..140 { w.step(&[]); }
    assert!(w.positions().iter().all(|p| p[1].abs() < 2 * ONE));
    let before = w.board().plastic;
    w.step(&[build_hq(0, [-38 * ONE, 0]), build_hq(1, [38 * ONE, 0]), build_hq(0, HOME), build_hq(1, HOME.map(|v| -v))]);
    assert_eq!(w.board().plastic, before);
    assert_eq!(w.board().sites.len(), 2);
    assert!(w.board().sites.iter().all(|s| s.built == 0));
    for _ in 0..1100 { w.step(&[]); }
    assert!(w.board().sites.iter().all(|s| s.ready()));
    assert_eq!(w.board().builder, [Some(0), Some(1)]);
    assert_eq!(w.board().count, [1, 1]);
    for army in 0..2 {
        assert_eq!(w.board().build_cost(army, Make::Quarters), Some(Make::Quarters.plan().cost));
        w.step(&[Order { army, units: vec![], act: Act::Train { site: army as u16 } }]);
    }
    for _ in 0..Kind::Truck.ticks() { w.step(&[]); }
    assert_eq!(w.board().count, [2, 2]);
    for army in 0..2 {
        assert_eq!(w.kind(army + 2), Kind::Truck);
        assert_eq!(w.kind(army), Kind::Dozer);
    }
}

fn give(act: Act) -> Order {
    let units = if matches!(act, Act::Build { .. }) { vec![0] } else { Vec::new() };
    Order { army: 0, units, act }
}

#[test]
fn trucks_bring_plastic() {
    let mut world = begin([false; 2]);
    let before = world.board().plastic;
    for _ in 0..2400 {
        world.step(&[]);
    }
    let after = world.board().plastic;
    println!("two minutes: {before:?} to {after:?}");
    assert!((0..2).all(|a| after[a] > before[a] + 300));
}

#[test]
fn only_the_owning_dozer_can_build_or_resume() {
    let mut world = begin([false; 2]);
    let before = world.board().plastic[0];
    let build = Act::Build { make: Make::Barracks as u8, x: -90 * ONE, z: 34 * ONE };
    let [Some(ours), Some(theirs)] = world.board().builder else { panic!() };
    assert!(world.kind(ours as usize) == Kind::Dozer);
    for units in [vec![], vec![2], vec![13], vec![theirs]] {
        world.step(&[Order { army: 0, units, act: build.clone() }]);
    }
    assert_eq!(world.board().sites.len(), 2);
    assert_eq!(world.board().plastic[0], before);
    let order = |act| Order { army: 0, units: vec![ours], act };
    world.step(&[order(build)]);
    let paused = world.board().sites[2].built;
    world.step(&[order(Act::Halt)]);
    for _ in 0..120 { world.step(&[]); }
    assert_eq!(world.board().sites[2].built, paused);
    world.step(&[order(Act::Work { site: 2 })]);
    for _ in 0..460 { world.step(&[]); }
    assert!(world.board().sites[2].ready());
    assert!(world.board().project[0].is_none());
}

#[test]
fn close_buildings_leave_room_for_construction_and_training() {
    let mut w = World::with_bases(&[], &[], HOME, 5, [false; 2]);
    w.step(&[build_hq(0, HOME), build_hq(1, HOME.map(|v| -v))]);
    for _ in 0..1050 { w.step(&[]); }
    let [home, z] = HOME;
    let x = home + Make::Quarters.plan().half[0] + Make::Barracks.plan().half[0] + ONE;
    let fits = |at| sim::fits(&[], w.board(), std::iter::empty(), 0, Make::Barracks, [at, z]);
    assert!(fits(x));
    assert!(!fits(x - 1));
    assert!(!fits(home));
    // Tan must drive around the HQ when the closest face is too narrow.
    w.step(&[Order { army: 1, units: vec![1], act: Act::Build {
        make: Make::Barracks as u8, x: -home + (x - home), z: -z,
    } }]);
    // Block the usual barracks exit with a tower one centimeter farther out.
    let tower = x + Make::Barracks.plan().half[0] + Make::Tower.plan().half[0] + ONE;
    w.step(&[
        give(Act::Build { make: Make::Barracks as u8, x, z }),
        give(Act::Build { make: Make::Tower as u8, x: tower, z }),
    ]);
    assert_eq!(w.board().sites.len(), 5);
    for _ in 0..900 { w.step(&[]); }
    assert!(w.board().sites.iter().all(|s| s.ready()), "{:?}", w.board().sites);
    w.step(&[give(Act::Train { site: 3 }), give(Act::Train { site: 0 })]);
    for _ in 0..Kind::Truck.ticks().max(Kind::Soldier.ticks()) { w.step(&[]); }
    assert_eq!(w.board().count[0], 3);
    for &[x, z] in &w.positions()[2..] {
        for s in &w.board().sites {
            let [a, b] = s.make.plan().half;
            assert!((x - s.at[0]).abs() > a || (z - s.at[1]).abs() > b);
        }
    }
}

#[test]
fn a_base_grows() {
    let mut world = begin([false; 2]);
    let before = world.board().plastic[0];
    world.step(&[give(Act::Build { make: Make::Barracks as u8, x: -89 * ONE, z: 34 * ONE })]);
    assert_eq!(world.board().sites.len(), 3);
    assert_eq!(world.board().plastic[0], before - Make::Barracks.plan().cost);
    for _ in 0..420 {
        world.step(&[]);
    }
    assert!(world.board().sites[2].ready());
    let before = world.board().count[0];
    for _ in 0..5 {
        world.step(&[give(Act::Train { site: 2 })]);
    }
    for _ in 0..400 {
        world.step(&[]);
    }
    assert_eq!(world.board().count[0], before + 5);
}

#[test]
fn bad_orders_do_nothing() {
    let mut world = begin([false; 2]);
    let before = world.board().plastic;
    let build = |make, x, z| give(Act::Build { make, x, z });
    world.step(&[
        build(1, 100 * ONE, 0),
        build(1, HOME[0], HOME[1]),
        build(u8::MAX, -89 * ONE, 34 * ONE),
        build(1, i32::MIN, i32::MAX),
        build(1, i32::MAX, 0),
        give(Act::Train { site: 1 }),
        give(Act::Train { site: 77 }),
        give(Act::Cancel { site: 0 }),
        give(Act::Rally { site: 0, x: i32::MIN, z: i32::MAX }),
        give(Act::Rally { site: 1, x: 0, z: 0 }),
        Order { army: 0, units: vec![0, 12, 13, 60000], act: Act::Gather { pile: 999 } },
        Order { army: 7, units: vec![1], act: Act::Build { make: 1, x: 0, z: 0 } },
        Order { army: 0, units: vec![1, 2], act: Act::March { x: i32::MIN, z: i32::MAX } },
    ]);
    assert_eq!(world.board().sites.len(), 2);
    assert_eq!(world.board().plastic, before);
    for _ in 0..200 {
        world.step(&[]);
    }
}

fn play(ticks: u32) -> World {
    let mut world = begin([false, true]);
    for t in 0..ticks {
        let orders = if t == 0 {
            vec![Order { army: 0, units: vec![world.board().builder[0].unwrap()], act: Act::Build { make: Make::Barracks as u8, x: -89 * ONE, z: 34 * ONE } }]
        } else {
            world.board().sites.iter().position(|s| s.army == 0 && s.make == Make::Barracks)
                .map(|n| give(Act::Train { site: n as u16 })).into_iter().collect()
        };
        world.step(&orders);
        for (i, p) in world.positions().iter().enumerate() {
            assert!(p[0].abs() <= HALF_X * ONE && p[1].abs() <= HALF_Z * ONE, "{i} at {p:?}");
        }
        if world.board().over.is_some() {
            break;
        }
    }
    world
}

#[test]
fn the_computer_wins_against_a_weak_player() {
    let start = std::time::Instant::now();
    let world = play(30000);
    let trucks = (0..world.len()).filter(|&i| world.alive(i) && world.kind(i) == Kind::Truck).count();
    let b = world.board();
    println!("over {:?}, {} made, now {:?}, {trucks} trucks, plastic {:?}, {} sites, {:?}", b.over, world.len(), b.count, b.plastic, b.sites.len(), start.elapsed());
    assert_eq!(b.over, Some(1));
}

#[test]
fn same_match_every_time() {
    let (a, b) = (play(6000), play(6000));
    println!("match {:#x}, {:?}", a.checksum(), a.board().count);
    assert_eq!(a.checksum(), b.checksum());
    assert_eq!(a.checksum(), 0x9d5f8b03195b6e6d);
}

#[test]
fn soldiers_step_out_of_a_new_building() {
    let mut world = begin([false; 2]);
    world.step(&[give(Act::Build { make: Make::Barracks as u8, x: -91 * ONE, z: 34 * ONE })]);
    assert_eq!(world.board().sites.len(), 3);
    for _ in 0..200 {
        world.step(&[]);
    }
    let site = world.board().sites[2];
    let half = site.make.plan().half;
    let inside = (0..world.len()).filter(|&i| {
        let p = world.positions()[i];
        (p[0] - site.at[0]).abs() < half[0] && (p[1] - site.at[1]).abs() < half[1]
    });
    assert_eq!(inside.count(), 0);
}

#[test]
fn computers_finish_their_matches() {
    let matches: Vec<_> = (0..4u64).map(|n| {
        std::thread::spawn(move || {
            let mut world = World::with_bases(&scenery(), &piles(), HOME, 31 + n * 991, [true; 2]);
            for t in 0..60000 {
                world.step(&[]);
                if let Some(army) = world.board().over {
                    return Some((army, t / 1200));
                }
            }
            None
        })
    }).collect();
    let ends: Vec<_> = matches.into_iter().map(|m| m.join().unwrap()).collect();
    println!("ends {ends:?}");
    assert!(ends.iter().all(Option::is_some));
}

#[test]
fn the_trail_goes_round_things() {
    let mut world = begin([false; 2]);
    world.step(&[give(Act::Rally { site: 0, x: -20 * ONE, z: -20 * ONE })]);
    let trail = sim::walk(&scenery(), world.board(), &world.board().sites[0]);
    assert_eq!(trail.last(), Some(&[-20 * ONE, -20 * ONE]));
    for p in trail.windows(2) {
        assert!((p[0][0] - p[1][0]).abs() <= 2 * ONE && (p[0][1] - p[1][1]).abs() <= 2 * ONE);
        assert!(scenery().iter().all(|o| !o.covers(p[0][0], p[0][1], 0)), "{:?}", p[0]);
    }
}
