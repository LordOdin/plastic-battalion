mod armor;
mod base;
mod bricks;
mod effects;
mod mesher;
mod props;
mod room;
mod sdf;
mod soldier;
mod sound;

use kit::math::{Vec3, vec3};
use std::path::Path;
use std::process::Command;
use std::time::Instant;

fn sculpt(name: &str, model: &dyn mesher::Model, cell: f32, targets: &[usize], far: Option<usize>, reach: f32) {
    let wanted: Vec<String> = std::env::args().skip(1).collect();
    if wanted.iter().any(|w| w == "only") && !wanted.iter().any(|w| w == name) {
        return;
    }
    // These assets ship with poses.bin from upstream c610f79. The legacy
    // sculptors have no bone weights and would also bake the turret into the hull.
    let base = name.split('_').next().unwrap_or(name);
    if matches!(base, "rifleman" | "charger" | "grenadier" | "rpg" | "gunner" | "sniper" | "mortar"
        | "tank" | "turret" | "track" | "grenade" | "bomb" | "rocket" | "shard" | "flag") {
        println!("Keeping imported {name}.mesh");
        return;
    }
    let start = Instant::now();
    let thickness = match name {
        "bomb" | "grenade" | "puff" | "rocket" | "turret" | "track" => effects::thickness,
        _ => mesher::thickness,
    };
    let raw = mesher::surface_nets(model, cell);
    let mut lods: Vec<_> = mesher::simplify(model, &raw, targets)
        .iter()
        .map(|lod| mesher::finish(model, lod, cell * 0.35, reach, thickness))
        .collect();
    if let Some(target) = far {
        let bold = mesher::Bold { model, grow: cell * 1.2 };
        let raw = mesher::surface_nets(&bold, cell * 3.4);
        let lod = &mesher::simplify(&bold, &raw, &[target])[0];
        lods.push(mesher::finish(&bold, lod, cell * 3.0, reach, thickness));
    }
    let (center, extent) = mesher::frame_of(model);
    bricks::append(name, center, extent, &mut lods);
    let sizes: Vec<_> = lods.iter().map(|l| l.1.len() / 3).collect();
    save(&format!("meshes/{name}.mesh"), &kit::mesh::write(center, extent, &lods));
    println!("{name}: {} triangles to {sizes:?} in {:.1?}", raw.triangles.len(), start.elapsed());
}

fn save(path: &str, data: &[u8]) {
    std::fs::write(Path::new("assets").join(path), data).unwrap();
}

fn slab(name: &str, half: Vec3, bevel: f32, color: [u8; 3], rough: f32) {
    let mesh = mesher::bevel_box(half, bevel, color, rough);
    save(&format!("meshes/{name}.mesh"), &kit::mesh::write(Vec3::ZERO, half.max_element(), &[mesh]));
}

fn shaders() {
    let stages = [
        ("cull", "compute", "main"),
        ("shadow", "vertex", "vertex_main"),
        ("depth", "vertex", "vertex_main"),
        ("scene_vs", "vertex", "vertex_main"),
        ("scene_fs", "fragment", "fragment_main"),
        ("screen_vs", "vertex", "vertex_main"),
        ("sky_fs", "fragment", "fragment_main"),
        ("wood", "compute", "main"),
        ("ao", "compute", "main"),
        ("ao_blur", "compute", "main"),
        ("lens_prepare", "compute", "main"),
        ("lens_blur", "compute", "main"),
        ("bloom_down", "compute", "main"),
        ("bloom_up", "compute", "main"),
        ("final_fs", "fragment", "fragment_main"),
        ("ring_vs", "vertex", "vertex_main"),
        ("ring_fs", "fragment", "fragment_main"),
        ("spark_vs", "vertex", "vertex_main"),
        ("spark_fs", "fragment", "fragment_main"),
        ("text_vs", "vertex", "vertex_main"),
        ("text_fs", "fragment", "fragment_main"),
    ];
    let slangc = std::env::var("SLANGC").unwrap_or("slangc".into());
    std::thread::scope(|s| {
        for (name, stage, entry) in stages {
            let slangc = &slangc;
            s.spawn(move || {
                let out = Command::new(slangc)
                    .args([&format!("shaders/{name}.slang"), "-target", "spirv", "-profile", "spirv_1_6"])
                    .args(["-entry", entry, "-stage", stage, "-O3", "-warnings-disable", "41012", "-matrix-layout-column-major"])
                    .args(["-fvk-use-scalar-layout", "-o", &format!("assets/shaders/{name}.spv")])
                    .output()
                    .expect("slangc not found: install Slang or set SLANGC");
                let log = String::from_utf8_lossy(&out.stderr);
                if !log.trim().is_empty() {
                    eprintln!("{name}: {log}");
                }
                if !out.status.success() {
                    std::process::exit(1);
                }
            });
        }
    });
    println!("{} shaders", stages.len());
}

fn main() {
    let wanted: Vec<String> = std::env::args().skip(1).collect();
    let want = |n: &str| wanted.is_empty() || wanted.iter().any(|w| w == n);
    if want("shaders") {
        shaders();
    }
    if want("sounds") {
        for (name, data) in sound::bake() {
            save(&format!("sounds/{name}.wav"), &data);
        }
        println!("sounds");
    }
    if want("effects") {
        use effects::*;
        std::thread::scope(|s| {
            s.spawn(|| sculpt("bomb", &Shell, 0.035, &[1600, 600, 240], Some(90), 0.5));
            s.spawn(|| sculpt("grenade", &Grenade, 0.035, &[1600, 600, 240], Some(90), 0.5));
            s.spawn(|| sculpt("puff", &Puff, 0.045, &[2400, 900, 320], Some(120), 0.6));
            s.spawn(|| sculpt("rocket", &Rocket, 0.035, &[1600, 600, 240], Some(90), 0.5));
            s.spawn(|| sculpt("turret", &Turret, 0.03, &[6000, 2200, 800], Some(300), 0.9));
            s.spawn(|| sculpt("track", &Track, 0.035, &[3000, 1000, 400], Some(160), 0.9));
        });
    }
    if want("room") {
        save("room.bin", &room::bake());
        println!("room");
    }
    if want("specialists") {
        std::thread::scope(|s| {
            for kit in soldier::specialist::Kit::ALL {
                s.spawn(move || sculpt(kit.name(), &kit.model(), 0.027, &[24000, 6000, 1800], Some(700), 0.9));
            }
        });
    }
    if want("soldier") {
        let targets = [24000, 6000, 1800];
        std::thread::scope(|s| {
            s.spawn(|| sculpt("rifleman", &soldier::Soldier::rifleman(), 0.025, &targets, Some(700), 0.9));
            s.spawn(|| sculpt("charger", &soldier::Soldier::charging(), 0.025, &targets, Some(700), 0.9));
        });
    }
    if want("pieces") {
        use soldier::{Broken, Part, Soldier};
        std::thread::scope(|s| {
            for (name, pose) in [("rifleman", Soldier::rifleman as fn() -> Soldier), ("charger", Soldier::charging)] {
                for (piece, part) in [("legs", Part::Legs), ("chest", Part::Chest), ("head", Part::Head)] {
                    s.spawn(move || sculpt(&format!("{name}_{piece}"), &Broken { whole: pose(), part }, 0.032, &[5000, 1500, 600], Some(260), 0.9));
                }
            }
        });
    }
    if want("base") {
        use base::*;
        std::thread::scope(|s| {
            s.spawn(|| sculpt("dozer", &Dozer, 0.036, &[11000, 4500, 1500], Some(600), 0.9));
            s.spawn(|| sculpt("quarters", &Radio, 0.065, &[6000, 2200, 900], Some(400), 0.9));
            s.spawn(|| sculpt("tower", &Guard(soldier::Soldier::rifleman()), 0.04, &[6000, 2200, 900], Some(400), 0.9));
            for name in ["heap", "barracks", "depot", "cargo", "vehicle_depot", "wall",
                         "pillbox", "barricade", "spikes", "glue", "mine", "heavy_mine"] {
                if want(name) || !want("only") {
                    save(&format!("meshes/{name}.mesh"), &bricks::standalone(name));
                }
            }
            use armor::Armor::*;
            for (name, model) in [("halftrack", HalfTrack), ("tank", Tank), ("artillery", Artillery), ("medic", Medic)] {
                s.spawn(move || sculpt(name, &model, 0.04, &[12000, 4500, 1600], Some(650), 0.85));
            }
            for name in ["truck", "truck_full"] {
                s.spawn(move || sculpt(name, &Truck, 0.035, &[9000, 3500, 1300], Some(500), 0.9));
            }
            s.spawn(|| sculpt("flag", &Flag, 0.045, &[3000, 1200, 500], Some(250), 0.5));
            s.spawn(|| sculpt("shard", &Shard, 0.045, &[900, 400, 160], Some(80), 0.5));
        });
    }
    if want("props") {
        sculpt("pencil", &props::Pencil, 0.045, &[3000], None, 0.8);
        let block = props::Block { letters: ['B', 'P', 'A'], colors: [[196, 40, 32], [30, 94, 178], [40, 140, 62]] };
        sculpt("block", &block, 0.035, &[7000], None, 0.8);
        sculpt("mug", &props::Mug, 0.1, &[16000], None, 4.0);
        slab("table", vec3(150.0, 2.0, 90.0), 0.35, [255, 255, 255], 0.4);
        slab("book", vec3(11.0, 1.4, 8.0), 0.18, [255, 255, 255], 0.5);
    }
}
