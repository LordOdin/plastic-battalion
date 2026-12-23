use sim::Kind;

pub(super) fn hint(kind: Kind) -> &'static str {
    match kind {
        Kind::Sniper => "Precision fire against infantry at up to 62 cm",
        Kind::MachineGunner => "Rapid fire at up to 34 cm",
        Kind::Flamethrower => "Burns groups in a 14 cm cone",
        Kind::Grenadier => "Lobs grenades over cover with a 6 cm blast",
        Kind::Rpg => "Prioritizes vehicles and hits buildings hard",
        Kind::FieldMedic => "Heals 16 HP per second within 12 cm",
        Kind::Mortar => "Lobs shells over cover up to 60 cm   /   8 cm blast",
        Kind::Sergeant => "Allies within 18 cm reload 20% sooner. Does not stack.",
        _ => "Right-click to move or attack",
    }
}
