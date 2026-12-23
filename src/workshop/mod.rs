use crate::{Camera, Options, Pose, renderer, scene, ui, window};
use glam::{Vec2, Vec3};
use std::path::{Path, PathBuf};
mod input;
pub(crate) use input::dialog;
mod state;
use state::*;
mod view;
use view::*;
mod bake;
mod overlay;
mod panels;
mod project;
use bake::*;
use project::*;
// Include the outer blade corners in the turning circle.
const SPAWN_RADIUS: f32 = 4.;

type Res<T> = Result<T, String>;
fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}
pub(crate) fn root() -> PathBuf {
    static ROOT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    ROOT.get_or_init(|| {
        if let Ok(exe) = std::env::current_exe() {
            for p in exe.ancestors().skip(1).take(4) {
                if p.join("editor/convert.py").is_file() {
                    return p.into();
                }
            }
        }
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    })
    .clone()
}
fn sample() -> PathBuf {
    root().join("art/hosepipe_hollow/Hosepipe Hollow.workshop")
}
fn extension(p: &Path) -> String {
    p.extension().unwrap_or_default().to_string_lossy().to_lowercase()
}
pub fn run(o: Options, mut win: window::Window, mut renderer: renderer::Renderer, mut frames: u32) -> Res<()> {
    use kit::math::{Quat, vec3};
    use std::time::Instant;
    std::fs::create_dir_all(cache()).map_err(err)?;

    unsafe {
        sdl3_sys::everything::SDL_SetWindowTitle(win.raw, c"Plastic Battalion / Workshop".as_ptr());
    }
    renderer.reset_atlas();
    renderer.blur = false;
    let mut ui =
        ui::Ui::document(false, include_str!("../../ui/workshop.rml").replace("@style", include_str!("../../ui/workshop.rcss")))?;
    let mut ed = Editor::new();
    if let Some(path) = &o.capture {
        ed.capture_playtest = Some(std::path::absolute(path).map_err(err)?.with_extension("match.png"));
    }
    let file = o.project.map(std::path::absolute).transpose().map_err(err)?.or_else(|| sample().exists().then(sample));
    if let Err(e) = ed.load(file) {
        ed.load(None)?;
        ed.status = e
    }
    let mut scene = scene::Scene { map_sun: None, props: Vec::new(), obstacles: vec![], setup: None };
    let mut battle = crate::Battle::new(2, &[], 1, crate::GAME, crate::battle::SEED, None);
    battle.units.clear();
    let text = crate::text::Text::new();
    let mut effects = crate::effects::Effects::new(&[]);
    let start = Instant::now();
    let mut last = start;
    let mut pace = crate::pace::Pace::new(if o.max_fps == 0 { 90 } else { o.max_fps.min(90) });

    let mut panels = String::new();
    while !ed.quit {
        pace.wait();
        let dt = last.elapsed().as_secs_f32().min(0.1);
        last = Instant::now();
        let size = win.pixels();
        if size.0 == 0 || size.1 == 0 {
            win.rest();
            continue;
        }
        let dims = Vec2::new(size.0 as f32, size.1 as f32);
        ed.view.size = (dims / (dims.x / 1540.).min(dims.y / 900.)).round();
        ui.editor_size(ed.view.size.x, ed.view.size.y);
        for (_, act, x, y) in o.play.iter().filter(|p| p.0 == frames) {
            win.pretend(act, *x, *y)
        }
        if let Err(e) = ed.events(&mut win, &mut ui, dt) {
            ed.status = e;
        }
        if let Err(e) = ed.sync() {
            ed.status = e;
            ed.refresh = false;
            ed.preview = None;
            ed.chunks.clear();
            ed.staged = true
        }
        if ed.staged {
            renderer.replace_models(&ed.chunks)?;
            scene.props = (0..ed.chunks.len())
                .map(|i| {
                    (
                        scene::MESHES.len() + i,
                        scene::Instance {
                            position: vec3(0., 0., 0.),
                            rotation: Quat::axis_angle(kit::math::Vec3::UP, 0.),
                            scale: 1.,
                            tint: vec3(1., 1., 1.),
                            kind: 0,
                        },
                    )
                })
                .collect();
            scene.map_sun = sun(&ed.objects).filter(|s| s.y > 0.).map(kv);
            ed.staged = false;
        } else if let Some(first) = ed.patch.take() {
            renderer.patch_models(first, &ed.chunks[first..])?;
        }
        effects.fixtures.clear();
        let mut pile = 0;
        for m in &ed.doc.markers {
            let (kind, angle, tint) = match m.kind.as_str() {
                "green" => (scene::DOZER, std::f32::consts::FRAC_PI_2, vec3(0.075, 0.17, 0.04)),
                "tan" => (scene::DOZER, -std::f32::consts::FRAC_PI_2, vec3(0.56, 0.36, 0.165)),
                "pile" => {
                    pile += 1;
                    (scene::HEAP, (pile - 1) as f32 * 2.1, vec3(1., 1., 1.))
                }
                _ => continue,
            };
            effects.fixtures.push(scene::Instance {
                position: vec3(m.x, 0., m.z),
                rotation: Quat::axis_angle(kit::math::Vec3::UP, angle),
                scale: 1.,
                tint,
                kind,
            });
        }
        let mut camera = Camera::new(ed.view.pose());
        camera.map_size = if ed.doc.scale == 2 { sim::MapSize::Double } else { sim::MapSize::Standard };
        renderer.overhead = ed.view.top;
        if !ui.holding() || panels.is_empty() {
            panels = ed.panels()
        }
        ui.editor_frame(&panels, ed.overlay_points())?;
        frames += 1;
        let shot = if frames >= o.frames { o.capture.as_deref() } else { None };
        renderer.draw(
            size,
            &scene,
            &battle,
            &effects,
            &camera,
            ([0.; 2], 1., false),
            &text,
            &ui,
            start.elapsed().as_secs_f32(),
            shot,
        )?;
        if shot.is_some() {
            break;
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires Blender with the glTF exporter and sample source"]
    fn real_project() {
        assert!(sample().exists());
        std::fs::create_dir_all(cache()).unwrap();
        let d = Project::read(&sample()).unwrap();
        let objects = Library::default().load(&d, None).unwrap();
        println!("{} objects, {} tris {:?}", objects.len(), objects[0].tris, objects[0].bounds.size());
        assert!(objects[0].tris > 0);
        let nav = Nav::build(&d);
        println!("{} blocks, {} steps", nav.blocks.len(), nav.route.len());
        let packed = nav.pack(&compile(&objects, None).unwrap(), sun(&objects)).unwrap();
        atomic(&cache().join("native-smoke.pbmap"), &packed).unwrap();
        let mut e = Editor::new();
        e.load(Some(sample())).unwrap();
        let i = e.objects.iter().position(|o| o.node.geo.is_some() && o.tris < 15000 && o.tris > 10).unwrap();
        e.choose(Some(Sel::Obj(i)));
        e.publish(cache().join("native-smoke.mesh"), true, false).unwrap();
        e.duplicate().unwrap();
        e.edit_value("color", "#ba720a").unwrap();
        e.edit_value("p0", "11").unwrap();
        e.tool = Tool::Danger;
        e.drawing = vec![Vec2::ZERO, Vec2::new(5., 1.), Vec2::new(5., 10.)];
        e.finish_area().unwrap();
        let m = e.doc.markers.iter().position(|m| m.kind == "green").unwrap();
        let initial = e.doc.markers[m].pos();
        e.place("green", initial + Vec2::X);
        let dest = cache().join("native-roundtrip.workshop");
        e.save(dest.clone()).unwrap();
        e.load(Some(dest)).unwrap();
        assert_eq!(e.doc.markers[m].pos(), initial + Vec2::X);
        assert!(
            e.objects.iter().any(|o| o.node.id == "d0" && o.node.edit.p.x == 11. && o.paint.as_ref().unwrap().color == "#ba720a")
        );
        assert_eq!(e.doc.areas.len(), d.areas.len() + 1);
        e.publish(cache().join("native-edited.pbmap"), false, false).unwrap();
        let mut mesh = Project::empty();
        mesh.assets.push(Asset { file: cache().join("native-smoke.mesh"), ..Default::default() });
        assert!(e.library.load(&mesh, None).unwrap()[0].tris > 0);
    }
    #[test]
    fn project_history_and_transforms() {
        let mut e = Editor::new();
        e.load(None).unwrap();
        e.doc.assets.push(Asset { file: root().join("assets/meshes/dozer.mesh"), ..Default::default() });
        e.rebuild().unwrap();
        e.choose(Some(Sel::Obj(2)));
        e.duplicate().unwrap();
        let Some(Sel::Obj(copy)) = e.selected else { panic!() };
        e.edit_value("p0", "20").unwrap();
        e.edit_value("r1", "45").unwrap();
        e.edit_value("s0", "2").unwrap();
        e.edit_value("metal", "0.75").unwrap();
        let bounds = e.objects[copy].bounds;
        e.history(false).unwrap();
        assert!(e.objects[copy].paint.is_none());
        e.history(true).unwrap();
        assert_eq!(e.objects[copy].paint.as_ref().unwrap().metal, 0.75);
        assert!((bounds.center().x - 20.).abs() < 1.);
        let data = compile(&e.objects, Some(copy)).unwrap();
        assert_eq!(data.len(), 1);
        assert!(kit::mesh::read(&data[0]).center.x.abs() < 1.);
        e.sync().unwrap();
        e.preview_drag(copy).unwrap();
        e.translate(copy, Vec3::X);
        update(&mut e.objects);
        e.preview_drag(copy).unwrap();
        assert!(e.patch.is_some());
    }
    #[test]
    fn bulldozer_spawns_need_vehicle_clearance_and_are_unique() {
        let mut e = Editor::new();
        e.place("green", Vec2::new(-145., 0.));
        e.place("tan", Vec2::new(145., 0.));
        assert!(e.nav.error.is_empty(), "{}", e.nav.error);
        assert_eq!(e.doc.markers[0].name, "Green bulldozer spawn");
        e.place("green", Vec2::new(-148., 0.));
        assert!(e.nav.error.contains("bulldozer spawn"));
        e.place("green", Vec2::new(-145., 0.));
        e.doc.markers.push(e.doc.markers[0].clone());
        assert!(Nav::build(&e.doc).error.contains("Only one"));
    }

    #[test]
    fn nav_sizes_clearance_and_route() {
        for scale in [1, 2] {
            let mut e = Editor::new();
            e.doc.scale = scale;
            e.place("green", Vec2::new(-80., 0.));
            e.place("tan", Vec2::new(80., 0.));
            assert!(e.nav.error.is_empty());
            let poly = vec![Vec2::new(-20., -10.), Vec2::new(20., -10.), Vec2::new(20., 10.), Vec2::new(-20., 10.)];
            e.tool = Tool::Danger;
            e.drawing = poly.clone();
            e.finish_area().unwrap();
            assert!(e.nav.route.iter().any(|p| p.y.abs() >= 10.));
            let center = e.nav.cell(Vec2::ZERO);
            assert_eq!(e.nav.danger[center], 40);
            assert_eq!(e.nav.state[center], 0);
            e.tool = Tool::Cut;
            e.drawing = poly;
            e.finish_area().unwrap();
            assert_eq!(e.nav.state[center], 2);
            let sample = include_bytes!("../../assets/meshes/book.mesh");
            let packed = e.nav.pack(&[sample.to_vec()], Some(Vec3::Y)).unwrap();
            let (s, _) = crate::map::parse(&packed).unwrap();
            assert_eq!(s.setup.unwrap().size.scale() as usize, scale);
            assert_eq!(s.map_sun.unwrap().y, 1.);
        }
        assert!(!simple(&[Vec2::ZERO, Vec2::splat(10.), Vec2::X * 10., Vec2::Y * 10.]));
    }
    #[test]
    fn overhead_and_perspective_pick_ground() {
        let mut v = View::new();
        v.home(2);
        for top in [true, false] {
            v.top = top;
            let p = Vec2::new(-125., -40.);
            let at = v.project(flat(p)).unwrap();
            assert!(v.ground(at).unwrap().distance(p) < 0.001);
        }
    }
}
