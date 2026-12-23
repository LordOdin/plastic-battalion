//! Local PBM1 environment. Validate all offsets and indices before GPU upload.
use crate::scene::{Instance, MESHES, Scene};
use kit::{
    math::{Quat, Vec3, vec3},
    mesh,
};
use sim::{ONE, Obstacle};
use std::io::Read;
use std::path::{Path, PathBuf};

pub(crate) const LIMIT: usize = 256 << 20;
const BAD: &str = "Invalid or incomplete PBM1 map";

// Published Workshop maps live beside their projects. Skip editor caches and backups.
pub fn discover() -> Vec<PathBuf> {
    let mut roots = vec![crate::workshop::root()];
    if let Ok(exe) = std::env::current_exe() && let Some(dir) = exe.parent() {
        roots.push(dir.to_owned());
    }
    if let Ok(dir) = std::env::current_dir() { roots.push(dir); }
    roots.sort();
    roots.dedup();
    let mut maps = Vec::new();
    for root in roots {
        for folder in ["art", "maps"] {
            let dir = root.join(folder);
            let mut dirs = vec![dir.clone()];
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                if entry.file_type().is_ok_and(|t| t.is_dir()) { dirs.push(entry.path()); }
            }
            for dir in dirs {
                for file in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                    let path = file.path();
                    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pbmap")) && path.is_file() {
                        maps.push(path);
                    }
                }
            }
        }
    }
    maps.sort_by_cached_key(|p| (p.file_stem().unwrap_or_default().to_string_lossy().to_lowercase(), p.clone()));
    maps.dedup();
    maps
}

pub fn load(path: impl AsRef<Path>) -> Result<Vec<u8>, String> {
    let path = path.as_ref();
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(LIMIT as u64 + 1).read_to_end(&mut bytes))
        .map_err(|e| format!("Cannot read map {} ({e})", path.display()))?;
    if bytes.len() > LIMIT {
        return Err("Map exceeds 256 MiB".into());
    }
    Ok(bytes)
}

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let (part, rest) = self.0.split_at_checked(n).ok_or(BAD)?;
        self.0 = rest;
        Ok(part)
    }
    fn word(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn number(&mut self) -> Result<f32, String> {
        let x = f32::from_bits(self.word()?);
        if x.abs() <= 10000.0 {
            Ok(x)
        } else {
            Err(BAD.into())
        }
    }
}

fn validate(data: &[u8]) -> Result<(), String> {
    let mut r = Reader(data);
    if r.word()? != mesh::MAGIC || r.word()? != 1 {
        return Err(BAD.into());
    }
    for _ in 0..3 {
        r.number()?;
    }
    let extent = r.number()?;
    let (n, k) = (r.word()? as usize, r.word()? as usize);
    if extent <= 0.0 || !(3..=65535).contains(&n) || k == 0 || k % 3 != 0 {
        return Err(BAD.into());
    }
    r.take(n * mesh::VERTEX_SIZE)?;
    if r.0.len() != k * 2
        || r.0
            .chunks_exact(2)
            .any(|b| u16::from_le_bytes([b[0], b[1]]) as usize >= n)
    {
        return Err(BAD.into());
    }
    Ok(())
}

pub fn parse(data: &[u8]) -> Result<(Scene, Vec<&[u8]>), String> {
    let mut r = Reader(data);
    if r.take(4)? != b"PBM1" {
        return Err(BAD.into());
    }
    let count = r.word()? as usize;
    let blocks = r.word()?;
    if !(1..=crate::renderer::MAX_PROPS).contains(&count) || blocks > 512 {
        return Err(BAD.into());
    }
    let fixed = |x: f32| (x * ONE as f32).round() as i32;
    let mut obstacles = Vec::new();
    for _ in 0..blocks {
        let kind = r.word()?;
        let (x, z) = (fixed(r.number()?), fixed(r.number()?));
        let (half_x, half_z, turn) = (fixed(r.number()?), fixed(r.number()?), r.number()?);
        obstacles.push(match kind {
            0 if half_x > 0 && half_z > 0 => Obstacle::Rect {
                x,
                z,
                half_x,
                half_z,
                cos: fixed(turn.cos()),
                sin: fixed(turn.sin()),
            },
            1 if half_x > 0 => Obstacle::Circle {
                x,
                z,
                radius: half_x,
            },
            _ => return Err(BAD.into()),
        });
    }
    let mut props = Vec::new();
    let mut geometry = Vec::new();
    for i in 0..count {
        let size = r.word()? as usize;
        let bytes = r.take(size)?;
        validate(bytes)?;
        geometry.push(bytes);
        props.push((
            MESHES.len() + i,
            Instance {
                position: vec3(0., 0., 0.),
                rotation: Quat::axis_angle(Vec3::UP, 0.),
                scale: 1.,
                tint: vec3(1., 1., 1.),
                kind: 0,
            },
        ));
    }
    // Optional match metadata. Buildings and collectible resources belong to the simulation.
    let mut setup = if r.0.starts_with(b"NAV1") || r.0.starts_with(b"NAV2") {
        // NAV1 has a fixed 150 by 90 grid. NAV2 specifies cell counts before the match layout.
        let size = if r.take(4)? == b"NAV2" {
            match (r.word()?, r.word()?) {
                (300, 180) => sim::MapSize::Double,
                _ => return Err(BAD.into()),
            }
        } else {
            sim::MapSize::Standard
        };
        let mut homes = [[0; 2]; 2];
        for home in &mut homes {
            *home = [fixed(r.number()?), fixed(r.number()?)];
            let margin = 4 * ONE; // Allow the bulldozer blade to turn.
            if home[0].abs() > size.x() * ONE - margin || home[1].abs() > size.z() * ONE - margin {
                return Err(BAD.into());
            }
        }
        let n = r.word()?;
        if n > 64 {
            return Err(BAD.into());
        }
        let mut piles = Vec::new();
        for _ in 0..n {
            let p = [fixed(r.number()?), fixed(r.number()?)];
            if p[0].abs() > (size.x() - 5) * ONE || p[1].abs() > (size.z() - 5) * ONE {
                return Err(BAD.into());
            }
            piles.push(p);
        }
        let danger = r.take(size.cells())?.to_vec();
        Some(crate::scene::Setup {
            survival: None,
            size,
            homes,
            piles,
            danger,
        })
    } else {
        None
    };
    // Optional world-space direction towards the authored map Sun (Y up).
    let map_sun = if r.0.starts_with(b"SUN1") {
        r.take(4)?;
        let dir = vec3(r.number()?, r.number()?, r.number()?);
        if dir.y <= 0.0 || (dir.length() - 1.0).abs() > 0.001 {
            return Err(BAD.into());
        }
        Some(dir.normalize())
    } else {
        None
    };
    // Survival layouts use a central HQ. The four squad pads and eight nests
    // are authored with the terrain and travel in the same map download.
    if r.0.starts_with(b"BUG1") {
        r.take(4)?;
        let layout = setup.as_mut().ok_or(BAD)?;
        let mut arena = sim::Arena::default();
        let mut clear = vec![[0i32; 2]];
        for point in arena.pads.iter_mut().chain(&mut arena.nests) {
            *point = [fixed(r.number()?), fixed(r.number()?)];
            if point[0].abs() > (layout.size.x() - 8) * ONE || point[1].abs() > (layout.size.z() - 8) * ONE
                || point[0].abs().max(point[1].abs()) < 22 * ONE
                || clear.iter().any(|p| (p[0]-point[0]).abs().max((p[1]-point[1]).abs()) < 12 * ONE)
                || obstacles.iter().any(|o| o.covers(point[0], point[1], 6 * ONE)) {
                return Err(BAD.into());
            }
            clear.push(*point);
        }
        if obstacles.iter().any(|o| o.covers(0, 0, 18 * ONE)) { return Err(BAD.into()); }
        layout.survival = Some(arena);
    }
    if !r.0.is_empty() {
        return Err(BAD.into());
    }
    Ok((
        Scene {
            map_sun,
            props,
            obstacles,
            setup,
        },
        geometry,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sugar_siege_opens_in_the_center_and_ants_reach_the_hq() {
        let bytes = load("art/sugar_siege/Sugar Siege.pbmap").unwrap();
        assert!(parse(&bytes[..bytes.len()-1]).is_err());
        let (scene, _) = parse(&bytes).unwrap();
        let layout = scene.setup.unwrap();
        let arena = layout.survival.unwrap();
        for players in 1..=4 {
            let mut w = sim::World::survival(&scene.obstacles, &layout.piles, arena, players, 77, layout.size, sim::Difficulty::Easy);
            assert!(w.board().sites[0].ready());
            assert_eq!(w.board().count, [players as usize * 13, 0]);
            for p in w.positions() { assert!(p.iter().all(|v| v.abs() < 35 * ONE)); }
            for _ in 0..30 * sim::TICKS_PER_SECOND { w.step(&[]); }
            assert_eq!(w.board().over, None);
            assert_eq!(w.board().swarm.as_ref().unwrap().wave, 1);
            for nest in arena.nests {
                assert!(w.positions().iter().any(|p| (p[0]-nest[0]).abs().max((p[1]-nest[1]).abs()) < 7 * ONE));
            }
            if players == 1 {
                // Each nest sends one bug. Both groups must round the far bend,
                // double back, and enter through opposite sides of the clearing.
                let mut bent = [false; 8];
                let mut arrival = [0; 8];
                for t in 1..180 * sim::TICKS_PER_SECOND {
                    w.step(&[]);
                    for (i, &[x, z]) in w.positions()[13..21].iter().enumerate() {
                        let side = arena.nests[i][0].signum();
                        bent[i] |= z * side > 77 * ONE && x * side > 80 * ONE;
                        if arrival[i] == 0 && x.abs().max(z.abs()) <= 60 * ONE {
                            assert!(bent[i] && z * side < -40 * ONE, "ant {i} skipped its loop");
                            arrival[i] = t / sim::TICKS_PER_SECOND;
                        }
                    }
                    if w.board().over.is_some() { break; }
                }
                assert!(arrival.iter().all(|s| (40..=85).contains(s)), "seconds to clearing {arrival:?}");
                assert_eq!(w.board().over, Some(1), "remaining {:?}, hp {}, wave {}", w.board().count, w.board().sites[0].health, w.board().swarm.as_ref().unwrap().wave);
            }
        }
    }

    #[test]
    fn sugar_siege_defense_reaches_the_second_cycle() {
        let bytes = load("art/sugar_siege/Sugar Siege.pbmap").unwrap();
        let (scene, _) = parse(&bytes).unwrap();
        let layout = scene.setup.unwrap();
        for (players, seed) in [(1,77), (4,77), (4,181), (4,450)] {
            let mut w = sim::World::survival(&scene.obstacles, &layout.piles, layout.survival.unwrap(), players, seed, layout.size, sim::Difficulty::Easy);
            let mut orders = Vec::new();
            for [x, z] in [[23,-23], [-23,-23], [-23,23], [23,23], [32,0], [0,-32], [-32,0], [0,32]] {
                orders.push(sim::Order { army: 0, units: vec![0], act: sim::Act::Build {
                    make: sim::Make::Tower as u8, x: x * ONE, z: z * ONE,
                }});
            }
            w.step(&orders);
            assert_eq!(w.board().sites.len(), 9);
            // Ten roughly minute-long approaches plus preparation time and combat.
            for tick in 0..1200 * sim::TICKS_PER_SECOND {
                let upgrades = if tick % 20 == 0 {
                    w.board().sites.iter().enumerate().skip(1)
                        .filter(|(_,s)| s.ready() && s.weapon.is_none())
                        .map(|(i,_)| sim::Order { army: 0, units: vec![], act: sim::Act::Upgrade {
                            site: i as u16, weapon: sim::TowerWeapon::Flamethrower,
                        }}).collect()
                } else { vec![] };
                w.step(&upgrades);
                if w.board().over.is_some() || w.board().swarm.as_ref().unwrap().wave == 11 { break; }
            }
            assert_eq!(w.board().over, None, "remaining {:?}, hp {}, wave {}, defenses {:?}", w.board().count,
                w.board().sites[0].health, w.board().swarm.as_ref().unwrap().wave,
                w.board().sites.iter().map(|s| (s.built, s.health, s.weapon)).collect::<Vec<_>>());
            if w.board().swarm.as_ref().unwrap().wave != 11 {
                let mut view = vec![];
                w.view(&mut view);
                for (i,u) in view.iter().enumerate().filter(|(_,u)| u.army==1 && u.figure!=sim::FALLEN).take(8) {
                    eprintln!("players {players} seed {seed} alive {} id {i} at {:?} figure {} {:?}",w.board().count[1],u.to,u.figure,w.board().swarm.as_ref().unwrap().units[i]);
                }
            }
            assert_eq!(w.board().swarm.as_ref().unwrap().wave, 11);
        }
    }

    #[test]
    fn workshop_yard_playtest() {
        let Ok(file) = std::env::var("PB_TEST_YARD") else {
            return;
        };
        let bytes = load(&file).unwrap();
        let (scene, _) = parse(&bytes).unwrap();
        let setup = scene.setup.unwrap();
        assert!(setup.danger.iter().any(|&c| c > 0));
        let mut world = sim::World::with_layout(
            &scene.obstacles,
            &setup.piles,
            setup.homes,
            &setup.danger,
            42,
            [false; 2],
            setup.size,
        );
        assert_eq!(world.positions(), setup.homes);
        assert!(world.board().sites.is_empty());
        for (army, [x, z]) in setup.homes.into_iter().enumerate() {
            world.step(&[sim::Order { army: army as u8, units: vec![army as u16], act: sim::Act::Build { make: 0, x, z } }]);
        }
        for _ in 0..1100 { world.step(&[]); }
        assert_eq!(world.board().sites.len(), 2);
        for army in 0..2 {
            assert!(world.board().sites[army].ready());
            let mut slots = 0;
            for x in 5 - setup.size.x()..setup.size.x() - 5 {
                for z in 5 - setup.size.z()..setup.size.z() - 5 {
                    if sim::fits(
                        &scene.obstacles,
                        world.board(),
                        std::iter::empty(),
                        army as u8,
                        sim::Make::Barracks,
                        [x * ONE, z * ONE],
                    ) {
                        slots += 1;
                    }
                }
            }
            println!("Army {army} can place barracks at {slots} grid points");
            assert!(slots > 0);
        }
        let initial = world.board().plastic;
        for _ in 0..450 {
            world.step(&[]);
        }
        assert!(
            world
                .board()
                .plastic
                .iter()
                .zip(initial)
                .all(|(v, start)| *v > start)
        );
    }
    #[test]
    fn enlarged_yard_crossing() {
        let Ok(file) = std::env::var("PB_TEST_YARD") else {
            return;
        };
        let bytes = load(&file).unwrap();
        let (scene, _) = parse(&bytes).unwrap();
        let setup = scene.setup.unwrap();
        assert_eq!(setup.size, sim::MapSize::Double);
        assert_eq!(setup.piles.len(), 8);
        // Close the other two crossings so a squad has to use each bridge in turn.
        let lanes = [-116, 0, 116];
        for lane in lanes {
            let mut obstacles = scene.obstacles.clone();
            for z in lanes {
                if z != lane {
                    obstacles.push(Obstacle::Rect {
                        x: 0, z: z * ONE, half_x: 4 * ONE, half_z: 30 * ONE, cos: ONE, sin: 0,
                    });
                }
            }
            let mut world = sim::World::with_layout(
                &obstacles, &setup.piles, setup.homes, &setup.danger, 42, [false; 2], setup.size,
            );
            let [x, z] = setup.homes[0];
            let order = |units, act| sim::Order { army: 0, units, act };
            world.step(&[order(vec![0], sim::Act::Build { make: 0, x, z })]);
            for _ in 0..1100 { world.step(&[]); }
            let dozer = world.board().builder[0].unwrap();
            world.step(&[order(vec![dozer], sim::Act::Build { make: 1, x: x + 32 * ONE, z })]);
            for _ in 0..450 { world.step(&[]); }
            assert!(world.board().sites[1].ready());
            let first = world.len();
            for _ in 0..12 {
                world.step(&[order(vec![], sim::Act::Train { site: 1 })]);
                for _ in 0..50 { world.step(&[]); }
            }
            assert_eq!(world.len(), first + 12);
            world.step(&[order((first as u16..world.len() as u16).collect(), sim::Act::March { x: 165 * ONE, z: 0 })]);
            let mut crossed = [false; 12];
            for _ in 0..2200 {
                world.step(&[]);
                for (done, &[x, z]) in crossed.iter_mut().zip(&world.positions()[first..]) {
                    if x.abs() < ONE && (z - lane * ONE).abs() < 20 * ONE {
                        *done = true;
                    }
                }
            }
            let arrived = world.positions()[first..].iter().filter(|p| p[0] > 150 * ONE).count();
            println!("Lane {lane} cm: {arrived} soldiers reached the far side, crossings {crossed:?}");
            assert!(crossed.into_iter().all(|v| v));
            assert_eq!(arrived, 12);
        }
    }

    #[test]
    fn optional_sun_requires_an_upward_unit_direction() {
        let mesh = MESHES[1];
        let mut bytes = b"PBM1".to_vec();
        for n in [1, 0, mesh.len() as u32] {
            bytes.extend(n.to_le_bytes());
        }
        bytes.extend(mesh);
        assert_eq!(parse(&bytes).unwrap().0.map_sun, None);
        bytes.extend(b"SUN1");
        assert!(parse(&bytes).is_err());
        let with_sun = |y: f32| {
            let mut data = bytes.clone();
            for n in [0., y, 0.] {
                data.extend(n.to_le_bytes());
            }
            parse(&data).map(|(scene, _)| scene.map_sun)
        };
        assert_eq!(with_sun(1.).unwrap(), Some(Vec3::UP));
        for y in [0., -1., 2., f32::NAN] {
            assert!(with_sun(y).is_err());
        }
    }
    #[test]
    fn rejects_truncation_and_bad_indices() {
        let mesh = MESHES[1];
        let mut bytes = b"PBM1".to_vec();
        for n in [1, 0, mesh.len() as u32] {
            bytes.extend(n.to_le_bytes());
        }
        bytes.extend(mesh);
        assert_eq!(parse(&bytes).unwrap().0.props.len(), 1);
        for i in 0..bytes.len() {
            assert!(parse(&bytes[..i]).is_err());
        }
        *bytes.last_mut().unwrap() = 255;
        assert!(parse(&bytes).is_err());
    }
}
