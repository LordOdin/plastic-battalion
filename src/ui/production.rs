use super::selection::training_portrait;
use sim::{Kind, Make, Site};
use std::fmt::Write;

pub(super) fn choices(site: &Site, plastic: i32) -> String {
    let mut html = String::from(r#"<div class="row training">"#);
    let vehicles = site.make == Make::VehicleDepot;
    let units: &[Kind] = if vehicles { &Kind::ARMOR } else { &Kind::SPECIALISTS };
    let soldier = (!vehicles).then_some(Kind::Soldier);
    for (n, kind) in soldier.into_iter().chain(units.iter().copied()).enumerate() {
        let (action, key, role) = if vehicles {
            let role = ["Rapid fire", "Heavy armor", "10 cm blast", "Heal troops"][n];
            (format!("armor{n}"), crate::panel::MENU[n].1, role)
        } else if n == 0 {
            ("train".to_owned(), "T", "")
        } else {
            (format!("recruit{}", n - 1), crate::panel::MENU[n - 1].1, "")
        };
        let state = if plastic < kind.cost() || site.queue as usize >= sim::QUEUE {
            "disabled"
        } else if site.production().first() == Some(&kind) {
            "active"
        } else {
            ""
        };
        let label = match kind {
            Kind::MachineGunner => "MG GUNNER".into(),
            Kind::Flamethrower => "FLAMER".into(),
            _ => kind.name().to_uppercase(),
        };
        let icon = training_portrait(kind, site.army);
        let price = kind.cost();
        let seconds = kind.ticks() as f32 / sim::TICKS_PER_SECOND as f32;
        write!(
            html,
            r#"<div class="key recruit {state}" action="{action}">
            {icon}<div class="shortcut">{key}</div><div>{label}</div><div class="role">{role}</div>
            <div class="row details"><span>{price}</span><div>{seconds}s</div></div>
        </div>"#
        )
        .unwrap();
    }
    let cancel = if site.queue > 0 { "" } else { "disabled" };
    let last = match site.production().last() {
        None => "Empty",
        Some(Kind::MachineGunner) => "Gunner",
        Some(Kind::Flamethrower) => "Flamer",
        Some(kind) => kind.name(),
    };
    write!(
        html,
        r#"<div class="queue">
        <div class="key weapon cancel {cancel}" action="undo"><div>G CANCEL</div><div>{last}</div><span>{}/{}</span></div>
        <div class="key close" action="deselect">BACK</div>
    </div></div>"#,
        site.queue,
        sim::QUEUE
    )
    .unwrap();
    html
}
