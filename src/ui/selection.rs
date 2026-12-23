use super::{Battle, Command, Ui};
use std::fmt::Write;

const LABELS: [&str; 16] = [
    "RIFLEMAN",
    "CHARGER",
    "TRUCK",
    "DOZER",
    "HALF-TRK",
    "TANK",
    "ARTILLERY",
    "MEDIC",
    "SNIPER",
    "GUNNER",
    "FLAMER",
    "GRENADIER",
    "RPG",
    "DOC",
    "SERGEANT",
    "MORTAR",
];

// Recruitment buttons and roster cards use the same team-colored sprites.
pub(super) fn training_portrait(kind: sim::Kind, army: u8) -> String {
    let k = match kind {
        sim::Kind::Soldier => 0,
        sim::Kind::Truck => 2,
        sim::Kind::Dozer => 3,
        _ => 4 + sim::Kind::ARMOR.into_iter().chain(sim::Kind::SPECIALISTS).position(|unit| unit == kind).expect("unit portrait"),
    };
    portrait(k, army as usize, false)
}

fn portrait(k: usize, side: usize, loaded: bool) -> String {
    let (source, x, y) = match k {
        0 | 1 => ("icons", (side * 2 + k) * 48, 0),
        2 => ("icons", side * 96 + 48 * usize::from(loaded), 232),
        3 => ("icons", side * 48, 280),
        _ => ("armor", (k - 4) * 48, side * 48),
    };
    format!(r#"<img src="{source}" rect="{x} {y} 48 48"/>"#)
}

#[test]
fn production_uses_distinct_roster_icons_for_both_armies() {
    let mut seen = std::collections::HashSet::new();
    for army in [0, 1] {
        let infantry = sim::Kind::SPECIALISTS.into_iter().enumerate().map(|(i, kind)| (kind, 128 | i as u8));
        let vehicles = sim::Kind::ARMOR.into_iter().enumerate().map(|(i, kind)| (kind, 11 + i as u8));
        for (kind, figure) in [(sim::Kind::Soldier, 0), (sim::Kind::Truck, 8)].into_iter().chain(infantry).chain(vehicles) {
            let icon = training_portrait(kind, army);
            assert_eq!(icon, portrait(category(figure), army as usize, false));
            assert!(seen.insert(icon), "duplicate portrait for {kind:?} on army {army}");
        }
    }
}

fn category(figure: u8) -> usize {
    if figure & 128 != 0 {
        return 8 + (figure & 15) as usize;
    }
    match figure & 15 {
        0 => 0,
        1 => 1,
        8 | 9 => 2,
        10 => 3,
        id @ 11..=14 => (id - 7) as usize,
        _ => unreachable!(),
    }
}

#[derive(Default)]
pub(super) struct Roster {
    pub alive: [usize; 2],
    pub count: [usize; LABELS.len()],
    pub chosen: [usize; LABELS.len()],
    hp: [usize; LABELS.len()],
    picked_hp: [usize; LABELS.len()],
    pub loaded: usize,
}

impl Roster {
    pub fn read(battle: &Battle) -> Self {
        let mut data = Self::default();
        for (n, u) in battle.units.iter().enumerate() {
            if u.figure == sim::FALLEN {
                continue;
            }
            let side = u.army & 127;
            data.alive[side as usize] += 1;
            if side != battle.side || !battle.board.controls(n) {
                continue;
            }
            let k = category(u.figure);
            data.count[k] += 1;
            data.loaded += usize::from(u.figure & 15 == 9);
            data.hp[k] += battle.health[n] as usize;
            if u.army & 128 != 0 {
                data.chosen[k] += 1;
                data.picked_hp[k] += battle.health[n] as usize;
            }
        }
        data
    }

    pub fn visible(&self, based: bool) -> usize {
        self.count.iter().filter(|&&n| n > 0).count() + usize::from(based && self.count[3] == 0)
    }

    pub fn select(battle: &mut Battle, k: usize, add: bool) {
        let units: Vec<_> = battle
            .units
            .iter()
            .enumerate()
            .filter(|(n, u)| battle.board.controls(*n) && u.army & 127 == battle.side && u.figure != sim::FALLEN && category(u.figure) == k)
            .map(|(n, _)| n as u16)
            .collect();
        if !units.is_empty() {
            battle.choose(&units, add);
        }
    }
}

fn meter(html: &mut String, hp: usize) {
    let color = match hp {
        0..=25 => "critical",
        26..=55 => "hurt",
        _ => "",
    };
    write!(html, r#"<div class="meter"><div class="{color}" style="width: {hp}%;"></div></div>"#).unwrap();
}

fn profile(battle: &Battle, n: usize) -> String {
    let rank = battle.board.swarm.as_ref().unwrap().units[n];
    let unit = &battle.units[n];
    let category = category(unit.figure);
    let icon = portrait(category, battle.side as usize, unit.figure == 9);
    veteran(rank, &icon, LABELS[category], battle.health[n] as i32)
}

fn veteran(rank: sim::Rank, icon: &str, label: &str, hp: i32) -> String {
    let mut html = format!(r#"<div class="row veteran">{icon}<div>{}  /  RANK {}<br/><span>{}% HP</span></div><div>XP {} / {}</div></div>"#,
        label, rank.level as u16 + 1, hp, rank.xp, rank.needed());
    let mut cards = 0;
    for (k, perk) in sim::Perk::ALL.into_iter().enumerate() {
        let stacks = rank.stacks(perk);
        if stacks == 0 { continue; }
        use sim::Perk::*;
        let (name, effect) = match perk {
            Sniper => ("SNIPER", "+30% range"),
            Incendiary => ("INCENDIARY", "Burn on hit"),
            Explosive => ("EXPLOSIVE", "Splash damage"),
            RapidFire => ("RAPID FIRE", "+35% fire rate"),
            Shotgun => ("SHOTGUN", "+4 pellets"),
            DualWield => ("DUAL WIELD", "+1 shot"),
            Speed => ("SPEED", "+20% speed"),
            Tank => ("TANK", "+30% armor"),
            Regen => ("REGEN", "+3% HP / sec"),
        };
        let count = if stacks > 1 { format!(" x{stacks}") } else { String::new() };
        if cards % 3 == 0 { html.push_str(r#"<div class="row perkrow">"#); }
        write!(html, r#"<div class="row perk"><img src="icons" rect="{} 48 7 9"/><div><span>{name}{count}</span><br/>{effect}</div></div>"#, 128 + 7*k).unwrap();
        cards += 1;
        if cards % 3 == 0 { html.push_str("</div>"); }
    }
    if cards % 3 != 0 { html.push_str("</div>"); }
    html
}

impl Ui {
    pub(super) fn draw_selection(&mut self, battle: &Battle, command: &Command, roster: &Roster) {
        // Keep a held button in the document until the click is delivered.
        if self.captured {
            return;
        }
        let side = battle.side as usize;
        let total: usize = roster.chosen.iter().sum();
        if total == 1 && battle.board.swarm.is_some() && command.picked_site().is_none() {
            self.html("profile", &profile(battle, battle.picked()[0] as usize));
            self.class("profile", "panel");
        } else if battle.board.swarm.is_some() && let Some(site) = command.site(battle).filter(|s| s.ready() && s.ranks_up()) {
            let hp = (site.health as i64 * 100 / site.max_health() as i64).max(1) as i32;
            let icon = match site.make {
                sim::Make::Tower => r#"<img src="icons" rect="144 136 48 48"/>"#.to_string(),
                sim::Make::Wall => String::new(),
                make => {
                    let x = (4 + sim::Kind::SPECIALISTS.len() + make as usize - sim::Make::Pillbox as usize) * 48;
                    format!(r#"<img src="armor" rect="{x} 0 48 48"/>"#)
                }
            };
            self.html("profile", &veteran(site.rank, &icon, &site.make.plan().name.to_uppercase(), hp));
            self.class("profile", "panel");
        } else {
            self.class("profile", "hidden");
        }
        let mut cards = String::new();
        let visible = roster.visible(battle.based);
        let columns = if visible > 8 { visible.div_ceil(2) } else { visible };
        let mut index = 0;
        // The dozer and trucks stay first as new combat classes join the roster.
        for k in [3, 2, 0, 1].into_iter().chain(4..LABELS.len()) {
            let (n, chosen) = (roster.count[k], roster.chosen[k]);
            if n == 0 && !(battle.based && k == 3) {
                continue;
            }
            if index == columns {
                cards.push_str(r#"</div><div class="row deck">"#);
            }
            index += 1;
            let icon = portrait(k, side, roster.loaded > 0);
            let state = if n == 0 {
                "disabled"
            } else if chosen > 0 {
                "active"
            } else {
                ""
            };
            let action = if k == 3 { "builder".into() } else { format!("unit{k}") };
            let badge = if k == 3 {
                let b = &battle.board;
                if b.replacement[side] > 0 {
                    format!("{}s", (b.replacement[side] + 19) / 20)
                } else if let Some(project) = b.project[side] {
                    let site = &b.sites[project as usize];
                    format!("{}%", 100 * site.built / site.make.plan().ticks)
                } else if n == 0 {
                    "0".into()
                } else {
                    "B".into()
                }
            } else if chosen > 0 && chosen < n {
                format!("{chosen}/{n}")
            } else {
                n.to_string()
            };
            let compact = if badge.len() > 6 { " compact" } else { "" };
            write!(
                cards,
                r#"<div class="card key {state}" action="{action}">{icon}<div class="qty{compact}">{badge}</div><div class="tag">{}</div>"#,
                LABELS[k]
            )
            .unwrap();
            meter(&mut cards, if chosen > 0 { roster.picked_hp[k] / chosen } else { roster.hp[k] / n.max(1) });
            cards.push_str("</div>");
        }
        // Panel borders and padding, one button for all units, then portrait columns.
        let width = 18 + 72 + columns * 92;
        let tall = if visible > 8 { " tall" } else { "" };
        let combat = if battle.based { "COMBAT" } else { "ALL" };
        let header = if total == 0 { String::new() } else { format!("{total} SELECTED") };
        let html = format!(
            r#"<div style="width: {width}px;">
                <div class="plate">
                    <div>UNITS</div><div class="line"></div><span>{header}</span>
                </div>
                <div class="steel row">
                    <div><div class="row deck">{cards}</div></div>
                    <div class="key card every{tall}" action="all">
                        <img src="icons" rect="0 48 16 16"/><span>CTRL+A</span><div class="tag">{combat}</div>
                    </div>
                </div>
            </div>"#
        );
        self.html("units", &html);

        let mut groups = String::new();
        for n in 0..9 {
            let (mut count, mut health, mut overlap) = (0, 0, 0);
            for &id in command.group(n) {
                let i = id as usize;
                if battle.units.get(i).is_none_or(|u| u.figure == sim::FALLEN) {
                    continue;
                }
                count += 1;
                health += battle.health[i] as usize;
                overlap += usize::from(battle.chosen(id));
            }
            let state = if count == 0 {
                ""
            } else if overlap == total && count == total {
                "filled active"
            } else {
                "filled"
            };
            write!(groups, r#"<div class="key {state}" action="group{n}">{}"#, n + 1).unwrap();
            if count > 0 {
                let compact = if count > 999 { " compact" } else { "" };
                write!(groups, r#"<div class="strength{compact}">{count}</div>"#).unwrap();
                meter(&mut groups, health / count);
            }
            groups.push_str("</div>");
        }
        self.html("groups", &groups);
    }
}
