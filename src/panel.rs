use crate::battle::Battle;
use crate::camera::Camera;
use crate::command::Command;
use crate::text::{BLACK, GREEN, PLASTIC, RED, Text, WHITE};
use kit::math::vec3;
use sim::{Make, ONE};

pub const MENU: [(Make, &str); 12] = [(Make::Barracks, "Z"), (Make::Depot, "X"), (Make::Tower, "C"), (Make::Quarters, "V"), (Make::VehicleDepot, "N"), (Make::Wall, "L"),
    (Make::Pillbox, "J"), (Make::Barricade, "K"), (Make::Spikes, "Y"), (Make::Glue, "U"), (Make::Mine, "I"), (Make::HeavyMine, "O")];

fn defense_hint(make: Make) -> Option<&'static str> {
    Some(match make {
        Make::Pillbox => "Automatic fire within 34 cm",
        Make::Barricade => "Heavy barrier blocks movement and fire",
        Make::Spikes => "Repeated damage to passing enemies",
        Make::Glue => "Slows passing enemies to quarter speed",
        Make::Mine => "Single use   /   Blasts nearby enemies",
        Make::HeavyMine => "Single use   /   Enemy vehicles only",
        _ => return None,
    })
}


#[derive(Clone, Copy, PartialEq)]
pub enum Action {
    Place(Make),
    Train,
    Cancel,
}

fn ranks(text: &mut Text, size: (u32, u32), battle: &Battle, camera: &Camera, swarm: &sim::Swarm) {
    let (w,h) = (size.0 as f32, size.1 as f32);
    for (i, u) in battle.units.iter().enumerate() {
        if u.figure == sim::FALLEN { continue; }
        let rank = swarm.units[i];
        let ant = u.army & 1 != 0;
        let [x,z] = battle.place(i);
        let height = if ant { 2.4 * (1u32 << rank.bug_size()) as f32 } else if battle.soldier(i) { 5.8 } else { 6.1 };
        let Some([px,py,depth]) = camera.project(vec3(x,height,z), w/h) else { continue };
        if px < 0. || px > 1. || py < 0. || py > 1. { continue; }
        let small = h/depth < 10.;
        let pixel = (text.scale - small as u8 as f32).max(1.);
        let color = if rank.boss { 3 } else if ant { RED } else if battle.board.controls(i) { GREEN } else { PLASTIC };
        let width = (h/depth*1.85).clamp(10.*pixel, 19.*pixel) * if rank.boss { 1.8 } else { 1. };
        let y = (py*h - 3.*pixel).round();
        let left = (px*w - width*0.5).round();
        text.fill([left-1., y-1.], [width+2., pixel+2.], BLACK, 242);
        text.fill([left, y], [width*battle.health[i] as f32/100., pixel], color, 255);
        badges(text, rank, px*w, y, color, small);
    }
}

fn badges(text: &mut Text, rank: sim::Rank, center: f32, y: f32, color: u32, small: bool) {
    let pixel = (text.scale - small as u8 as f32).max(1.);
    let number = rank.level as usize + 1;
    let digits = if number >= 4 { number.ilog10() + 1 } else { 0 };
    let icons = rank.perks.iter().filter(|&&n| n>0).count() + digits as usize + rank.boss as usize + rank.ranged as usize;
    let mut at = [(center - (icons as f32*7.+5.)*pixel/2.).round(), y-9.*pixel];
    let chevrons = match rank.level {
        0 => [0,0,4,10,17,0,0],
        1 => [0,4,10,21,10,17,0],
        2 => [4,10,21,10,21,10,17],
        _ => [4,14,31,14,4,10,17],
    };
    text.badge(at, chevrons, if rank.level >= 3 { 3 } else { color }, small);
    for d in (0..digits).rev() {
        at[0] += 7.*pixel;
        text.badge_number(at, number / 10usize.pow(d) % 10, small);
    }
    if rank.boss {
        at[0] += 7.*pixel;
        text.badge(at, [0,21,21,31,31,0,31], 3, small);
    }
    if rank.ranged {
        at[0] += 7.*pixel;
        text.badge(at, [4,4,14,14,31,31,14], GREEN, small);
    }
    for (k,&n) in rank.perks.iter().enumerate() {
        if n == 0 { continue; }
        at[0] += 7.*pixel;
        text.badge(at, crate::text::PERK_ICONS[k], crate::text::PERK_COLORS[k], small);
    }
}

pub fn show(text: &mut Text, size: (u32, u32), battle: &Battle, command: &Command, camera: &Camera) {
    let s = text.scale;
    // Above small selections, keep the meter close to the model. Large
    // formations use the aggregate portrait meters to leave the board legible.
    if let Some(swarm) = &battle.board.swarm {
        ranks(text, size, battle, camera, swarm);
    } else if (1..=24).contains(&battle.count()) {
        for id in battle.picked() {
            let n = id as usize;
            let [x, z] = battle.place(n);
            let y = match battle.units[n].figure & 15 {
                _ if battle.units[n].specialist() == Some(sim::Kind::MachineGunner) => 2.7,
                _ if battle.units[n].specialist() == Some(sim::Kind::Sniper) => 4.9,
                _ if battle.soldier(n) => 5.9,
                13 => 6.2,
                _ => 4.55,
            };
            let Some(p) = camera.project(vec3(x, y, z), size.0 as f32 / size.1 as f32) else { continue };
            let (span, cap) = if battle.soldier(n) { (2.1, 17.) } else { (3.4, 25.) };
            let width = (span / p[2] * size.1 as f32).clamp(10. * s, cap * s);
            let (left, top) = (p[0] * size.0 as f32 - width / 2., p[1] * size.1 as f32);
            let hp = battle.health[n];
            if battle.board.inspired.get(n) == Some(&true) {
                text.fill([left, top - 3. * s], [width, s], PLASTIC, 255);
            }
            text.fill([left - 1., top - 1.], [width + 2., s + 2.], BLACK, 210);
            text.fill([left, top], [width * hp as f32 / 100., s], if hp <= 30 { RED } else { GREEN }, 255);
        }
    }
    let board = &battle.board;
    for (n, site) in board.sites.iter().enumerate().filter(|(_, s)| s.alive()) {
        let plan = site.make.plan();
        let picked = command.picked_site() == Some(n as u16);
        let building = site.built < plan.ticks;
        let wall = site.make == Make::Wall;
        if wall && !picked && site.built == 0 && site.health == plan.health / 10 {
            continue;
        }
        let ranked = board.swarm.is_some() && site.ranks_up() && site.ready();
        if !picked && !building && !ranked && site.upgrade.is_none() && site.health >= site.max_health() && site.queue == 0 {
            continue;
        }
        let at = site.at.map(|v| v as f32 / ONE as f32);
        let Some(p) = camera.project(vec3(at[0], crate::scene::TALL[site.make as usize] + 0.5, at[1]), size.0 as f32 / size.1 as f32) else { continue };
        let wide = if wall {
            (3.0 / p[2] * size.1 as f32).clamp(5.0 * s, 22.0 * s)
        } else {
            (9.0 / p[2] * size.1 as f32).clamp(20.0 * s, 70.0 * s)
        };
        let low = [p[0] * size.0 as f32 - wide * 0.5, p[1] * size.1 as f32 - 6.0 * s];
        let mut bar = |row: f32, part: f32, color| {
            let y = low[1] - row * 5.0 * s;
            text.fill([low[0] - s, y - s], [wide + 2.0 * s, 5.0 * s], BLACK, 150);
            text.fill([low[0], y], [wide * part.clamp(0.0, 1.0), 3.0 * s], color, 255);
        };
        let health = site.health as f32 / site.max_health() as f32;
        bar(0.0, health, if health > 0.35 { GREEN } else { RED });
        if building {
            bar(1.0, site.built as f32 / plan.ticks as f32, WHITE);
        } else if site.upgrade.is_some() {
            bar(1.0, 1. - site.upgrade_left as f32 / sim::Site::REFIT as f32, PLASTIC);
        } else if let Some(kind) = site.production().first().filter(|_| site.army == battle.side) {
            bar(1.0, site.progress as f32 / kind.ticks() as f32, PLASTIC);
        }
        if ranked {
            let y = low[1] - if site.upgrade.is_some() { 5.*s } else { 0. };
            let color = if board.controls_site(n) { GREEN } else { PLASTIC };
            badges(text, site.rank, low[0]+wide*0.5, y, color, size.1 as f32/p[2] < 10.);
        }
    }

}

pub fn building_tip(battle: &Battle, command: &Command) -> Option<String> {
    if let Some(make) = command.placing() {
        if make == Make::Wall { return Some(command.wall_hint()); }
        if battle.board.first_hq(battle.side) {
            return Some("Free HQ   /   Click clear ground anywhere   /   Esc to cancel".into());
        }
        if let Some(hint) = defense_hint(make) {
            return Some(format!("{}   /   {hint}", make.plan().name));
        }
        return Some(format!("{}   /   Place near your base   /   Esc to cancel", make.plan().name));
    }
    let site = command.site(battle)?;
    let hint = match site.make {
        _ if !site.ready() && battle.board.project[battle.side as usize] != command.picked_site() => "Press B and right-click here to resume",
        _ if !site.ready() => "Under construction",
        Make::Quarters => "T to train a truck   /   Right-click plastic to set a route",
        Make::Barracks => {
            if let Some(kind) = site.production().first() {
                let progress = if battle.board.count[battle.side as usize] >= sim::CAP { "Army full".into() }
                    else { format!("{}%", 100 * site.progress / kind.ticks()) };
                return Some(format!("{}   /   {progress}   /   {} queued   /   G cancels last", kind.name(), site.queue));
            }
            "Barracks   /   Shift for five   /   Right-click to rally"
        }
        Make::VehicleDepot => {
            if let Some(kind) = site.production().first() {
                if battle.board.count[battle.side as usize] >= sim::CAP {
                    return Some(format!("{}   /   Army full   /   G cancels last", kind.name()));
                }
                return Some(format!("{}   /   {}%   /   {} queued   /   G cancels last", kind.name(), site.progress * 100 / kind.ticks(), site.queue));
            }
            "Vehicle Depot   /   Right-click to set a rally point"
        }
        Make::Wall => "Wall section   /   Blocks movement and direct fire",
        Make::Depot => "Trucks deliver plastic here",
        make @ (Make::Pillbox | Make::Barricade | Make::Spikes | Make::Glue | Make::Mine | Make::HeavyMine) => defense_hint(make).unwrap(),
        Make::Tower if site.upgrade.is_some() => return Some(format!("Refitting tower   /   Offline for {}s", site.upgrade_left.div_ceil(sim::TICKS_PER_SECOND))),
        Make::Tower => match site.weapon {
            None => "Tower   /   Choose a weapon upgrade",
            Some(sim::TowerWeapon::Flamethrower) => "Flamethrower   /   Burns groups in a cone",
            Some(sim::TowerWeapon::MachineGun) => "Machine gun   /   Rapid single-target fire",
            Some(sim::TowerWeapon::Sniper) => "Sniper   /   Slow, precise shots",
        },
    };
    Some(format!("{} HP   /   {hint}", site.health))
}
