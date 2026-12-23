#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod battle;
mod benchmark;
mod camera;
mod command;
mod effects;
mod gpu;
mod net;
mod map;
mod pace;
mod panel;
mod png;
mod renderer;
mod scene;
mod sound;
mod text;
mod ui;
mod window;
mod workshop;

use battle::Battle;
use benchmark::{ARMIES, Benchmark, Step};
use camera::{Camera, Pose, START};
use command::Command;
use kit::math::vec3;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const VERSION: &str = env!("CARGO_PKG_VERSION");

const GAME: sim::Rules = sim::Rules { roam: [false, true], fight: true };
const DUEL: sim::Rules = sim::Rules { roam: [false, false], fight: true };
const SHOW: sim::Rules = sim::Rules { roam: [true, true], fight: false };

enum Lobby {
    Idle,
    Host(net::Host, String),
    Typing(String),
    Joining(net::Handshake),
    Guest(net::Link, net::Match),
    Error(String),
}

struct Options {
    editor: bool,
    project: Option<String>,
    map: Option<String>,
    size: (i32, i32),
    crowd: usize,
    vsync: bool,
    max_fps: u32,
    stats: bool,
    capture: Option<String>,
    sound: Option<bool>,
    record: Option<String>,
    bench: Option<String>,
    pose: Option<Pose>,
    validate: bool,
    frames: u32,
    benchmark: bool,
    menu: bool,
    play: Vec<(u32, String, f32, f32)>,
    skip: u32,
    host: Option<bool>,
    join: Option<String>,
}

fn options() -> Options {
    let mut o = Options {
        editor: false,
        project: None,
        map: None,
        size: (1600, 900),
        crowd: 0,
        vsync: true,
        max_fps: pace::DEFAULT_FPS_LIMIT,
        stats: false,
        capture: None,
        sound: None,
        record: None,
        bench: None,
        pose: None,
        validate: std::env::var_os("PB_VALIDATE").is_some(),
        frames: 40,
        benchmark: false,
        menu: false,
        play: Vec::new(),
        skip: 0,
        host: None,
        join: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut next = || args.next().unwrap_or_default();
        match a.as_str() {
            "--editor" => o.editor = true,
            "--project" => {
                o.editor = true;
                o.project = Some(next());
            }
            "--map" => o.map = Some(next()),
            "--size" => {
                if let Some((w, h)) = next().split_once('x') {
                    o.size = (w.parse().unwrap_or(1600), h.parse().unwrap_or(900));
                }
            }
            "--crowd" => o.crowd = next().parse().unwrap_or(1000).clamp(0, 5000),
            "--vsync" => o.vsync = true,
            "--no-vsync" => o.vsync = false,
            "--max-fps" => o.max_fps = next().parse().unwrap_or(pace::DEFAULT_FPS_LIMIT),
            "--stats" => o.stats = true,
            "--sound" => o.sound = Some(true),
            "--no-sound" => o.sound = Some(false),
            "--record" => o.record = Some(next()),
            "--capture" => o.capture = Some(next()),
            "--benchmark" => o.benchmark = true,
            "--skip" => o.skip = next().parse().unwrap_or(0),
            "--host" => o.host = Some(false),
            "--host-private" => o.host = Some(true),
            "--join" => o.join = Some(next()),
            "--menu" => o.menu = true,
            "--play" => {
                for step in next().split(';') {
                    let mut part = step.split_whitespace();
                    let frame = part.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                    let act = part.next().unwrap_or_default().to_string();
                    let mut number = || part.next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
                    o.play.push((frame, act, number(), number()));
                }
            }
            "--frames" => o.frames = next().parse().unwrap_or(40),
            "--bench" => {
                o.bench = Some(next());
                o.vsync = false;
                o.max_fps = 0;
            }
            "--view" => {
                let v: Vec<f32> = next().split(',').filter_map(|v| v.parse().ok()).collect();
                if let [x, y, z, distance, yaw, pitch] = v[..] {
                    o.pose = Some(Pose { focus: vec3(x, y, z), distance, yaw, pitch });
                }
            }
            _ => {}
        }
    }
    o
}

fn home_pose(side: u8, center: [i32; 2]) -> Pose {
    let k = if side == 0 { 1.0 } else { -1.0 };
    let at = center.map(|v| v as f32 / sim::ONE as f32);
    Pose { focus: vec3(at[0] + k * 10.0, 1.0, at[1]), distance: 105.0, yaw: 0.0, pitch: 0.85 }
}

fn battle_home(scene: &scene::Scene, side: u8) -> Pose {
    if scene.setup.as_ref().is_some_and(|s| s.survival.is_some()) {
        return Pose { focus: vec3(0., 1., 0.), distance: 145., pitch: 1.05, yaw: 0. };
    }
    let homes = scene.setup.as_ref().map_or([scene::HOME, scene::HOME.map(|v| -v)], |s| s.homes);
    home_pose(side, homes[side as usize])
}

fn switch_map(data: Option<&[u8]>, renderer: &mut renderer::Renderer) -> Result<Option<scene::Scene>, String> {
    if let Some(data) = data {
        let (scene, geometry) = map::parse(data)?;
        renderer.replace_models(&geometry)?;
        Ok(Some(scene))
    } else {
        renderer.replace_models(&[] as &[&[u8]])?;
        Ok(None)
    }
}

fn run() -> Result<(), String> {
    let o = options();
    let started = Instant::now();
    let mut window = window::Window::new(o.size.0, o.size.1, o.capture.is_some())?;
    let gpu = gpu::Gpu::new(&window, o.validate)?;
    let (mut custom_scene, mut renderer) = if let Some(path) = &o.map {
        if o.join.is_some() {
            return Err("The host selects the multiplayer map".into());
        }
        let bytes = map::load(path)?;
        let (custom, geometry) = map::parse(&bytes)?;
        (Some(custom), renderer::Renderer::new(gpu, o.vsync, &geometry)?)
    } else {
        (None, renderer::Renderer::new(gpu, o.vsync, &[])?)
    };
    if o.editor {
        return workshop::run(o, window, renderer, 0);
    }
    let loaded = started.elapsed().as_secs_f32() * 1000.0;
    let scenes = [scene::Scene::arena(), scene::Scene::tabletop()];
    let mut scene = custom_scene.as_ref().unwrap_or(&scenes[(o.crowd > 0) as usize]);
    let mut difficulty = sim::Difficulty::Easy;
    let mut battle = Battle::start(o.crowd, &scene.obstacles, 0, GAME, battle::SEED, None, scene.setup.as_ref(), difficulty);
    battle.skip(o.skip);
    let mut armies = o.crowd;
    let mut benchmark: Option<(Benchmark, Pose, bool, usize)> = None;
    let mut notice = (String::new(), 0.0f32);
    let mut lobby = Lobby::Idle;
    let mut address = String::new();
    if let Some(private) = o.host {
        let address = if private { "127.0.0.1".into() } else { net::own_address() };
        lobby = Lobby::Host(net::Host::new(net::Match { count: o.crowd as u32, seed: battle::SEED, difficulty }, private, o.map.as_deref().map(std::path::Path::new))?, address);
    }
    if let Some(to) = &o.join {
        lobby = Lobby::Joining(net::join(to, VERSION));
    }
    let mut effects = effects::Effects::new(&scene.obstacles);
    let mut command = Command::default();
    command.starting_groups(&battle);
    let mut camera = Camera::new(o.pose.unwrap_or(if o.crowd == 0 { battle_home(scene, 0) } else { START }));
    if o.crowd == 0 {
        camera.home = battle_home(scene, 0);
    }
    camera.map_size = battle.board.size;
    let mut text = text::Text::new();
    let interactive = o.capture.is_none() && o.play.is_empty() && o.bench.is_none();
    let mut ui = ui::Ui::new(((interactive && o.map.is_none()) || o.menu) && !o.benchmark && matches!(lobby, Lobby::Idle))?;
    ui.map_size = camera.map_size;
    ui.skirmish.active = o.map.as_ref().map(std::path::PathBuf::from);
    if o.host.is_some() {
        ui.host_map = ui.skirmish.active.clone();
        ui.host_survival = battle.board.swarm.is_some();
    }
    let loud = o.sound.unwrap_or(o.capture.is_none() && o.bench.is_none() && !o.benchmark);
    let prefs = if interactive && !o.benchmark && o.record.is_none() { sound::preferences() } else { None };
    let mut audio = sound::Sound::new(loud, o.record.clone(), prefs);
    let mut fps = o.max_fps;
    let mut stats = o.stats;
    let mut pace = pace::Pace::new(o.max_fps);
    let mut free = pace::Pace::new(0);
    let mut last = Instant::now();
    let mut smooth = 1.0 / 60.0;
    let mut frames = 0u32;
    let mut times: Vec<f32> = Vec::new();
    loop {
        if benchmark.is_some() { free.wait() } else { pace.wait() }
        for (_, act, x, y) in o.play.iter().filter(|p| p.0 == frames) {
            window.pretend(act, *x, *y);
        }
        ui.resize(window.pixels());
        let mut input = window.input(&mut ui);
        let old_fps = fps;
        ui.input(&mut input, &lobby, &mut battle, &mut command, &mut camera, &mut fps, benchmark.is_some());
        if input.browse_map && let Some(path) = workshop::dialog(&window, "pbmap", false) {
            ui.skirmish.browse(path);
            last = Instant::now();
        }
        if input.skirmish {
            // Keep the current match paused until parsing and GPU upload both succeed.
            let data = ui.skirmish.path().map(map::load).transpose();
            match data.and_then(|data| switch_map(data.as_deref(), &mut renderer)) {
                Ok(selected) => {
                    custom_scene = selected;
                    scene = custom_scene.as_ref().unwrap_or(&scenes[0]);
                    difficulty = ui.skirmish.difficulty;
                    ui.skirmish.active = ui.skirmish.path().map(ToOwned::to_owned);
                    ui.resume();
                    input.restart = Some(0);
                }
                Err(e) => ui.skirmish.error = Some(e),
            }
            last = Instant::now();
        }
        if (input.mute || input.volume != 0) && !matches!(lobby, Lobby::Typing(_)) {
            if input.mute { audio.silence(); } else { audio.change(input.volume); }
            notice = (audio.says(), 2.);
        }
        if input.mute_music { audio.toggle_music(); }
        if input.mute_narrator && !matches!(lobby, Lobby::Typing(_)) {
            audio.toggle_narrator();
            notice = (if audio.narrator_muted { "Narrator off" } else { "Narrator on" }.into(), 2.);
        }
        if input.ui_click { audio.play(sound::Noise::Click); }
        if input.editor {
            drop(audio);
            drop(ui);
            drop(battle);
            return workshop::run(o, window, renderer, frames + 1);
        }
        if fps != old_fps { pace = pace::Pace::new(fps); }
        let busy = !matches!(lobby, Lobby::Idle);
        if input.quit {
            break;
        }
        stats ^= input.stats;
        if input.vsync {
            renderer.set_vsync(!renderer.vsync());
        }
        renderer.blur ^= input.blur;
        if input.fullscreen {
            window.toggle_fullscreen();
        }
        let dt = last.elapsed().as_secs_f32();
        last = Instant::now();
        smooth += (dt - smooth) * 0.05;
        let size = window.pixels();
        if size.0 == 0 || size.1 == 0 {
            audio.reset();
            window.rest();
            if !ui.modal(&lobby) || battle.link.is_some() { battle.update(dt); }
            battle.events.clear();
            continue;
        }
        let mut found = None;
        if input.cancel && busy {
            lobby = Lobby::Idle;
            ui.network_menu(armies);
            input.cancel = false;
            input.again = false;
        } else if benchmark.is_none() && battle.link.is_none() && !busy {
            if input.host {
                match net::Host::new(net::Match { count: ui.host_size.unwrap_or(armies) as u32, seed: battle::SEED ^ started.elapsed().as_nanos() as u64, difficulty: ui.host_difficulty }, false, ui.host_map.as_deref()) {
                    Ok(host) => lobby = Lobby::Host(host, net::own_address()),
                    Err(e) => lobby = Lobby::Error(e),
                }
            } else if input.join {
                lobby = Lobby::Typing(address.clone());
            }
        }
        match &mut lobby {
            Lobby::Idle | Lobby::Error(_) => {}
            Lobby::Host(host, _) => found = host.poll(VERSION, input.start_match),
            Lobby::Typing(text) => {
                for _ in 0..input.erase {
                    text.pop();
                }
                text.push_str(&input.typed);
                text.truncate(60);
                address = text.clone();
                if input.again && !address.is_empty() {
                    lobby = Lobby::Joining(net::join(&address, VERSION));
                }
                input = window::Input { screenshot: input.screenshot, ..Default::default() };
            }
            Lobby::Joining(joining) => match joining.answer.try_recv() {
                Ok(Ok((link, game))) => lobby = Lobby::Guest(link, game),
                Ok(Err(e)) => lobby = Lobby::Error(e),
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(_) => lobby = Lobby::Error("Connection lost".into()),
            },
            Lobby::Guest(link, _) => match link.lobby_started() {
                Ok(true) => {
                    if let Lobby::Guest(link, game) = std::mem::replace(&mut lobby, Lobby::Idle) {
                        found = Some((link, game));
                    }
                }
                Ok(false) => {}
                Err(e) => lobby = Lobby::Error(e),
            },
        }
        if let Some((mut link, game)) = found {
            lobby = Lobby::Idle;
            let selected = link.map.take();
            if custom_scene.is_some() || selected.is_some() {
                match switch_map(selected.as_ref().map(|m| m.bytes.as_slice()), &mut renderer) {
                    Ok(map) => custom_scene = map,
                    Err(e) => {
                        lobby = Lobby::Error(e);
                        continue;
                    }
                }
            }
            ui.skirmish.active = if link.side == 0 { ui.host_map.clone() } else { None };
            armies = game.count as usize;
            difficulty = game.difficulty;
            scene = custom_scene.as_ref().unwrap_or(&scenes[(armies > 0) as usize]);
            ui.resume();
            command.forget();
            audio.reset();
            effects.clear(&scene.obstacles);
            battle = Battle::start(armies, &scene.obstacles, battle.version + 1, DUEL, game.seed, Some(link), scene.setup.as_ref(), difficulty);
            command.starting_groups(&battle);
            camera.map_size = battle.board.size;
            ui.map_size = camera.map_size;
            camera.home = if battle.based { battle_home(scene, battle.side) } else { START };
            camera.jump(camera.home);
        }
        let over = battle.trouble().is_some() || battle.winner().is_some();
        if battle.based && !over {
            input.again = false;
        }
        if battle.link.is_some() {
            input.benchmark = false;
            input.army = None;
            input.again &= over;
            input.again |= input.cancel;
            input.restart = None;
        }
        if (input.benchmark || (o.benchmark && frames == 0)) && benchmark.is_none() && matches!(lobby, Lobby::Idle) {
            let title = format!(
                "Plastic Battalion {VERSION}\n{}\n{}x{}, {} processor threads\n\n",
                renderer.name(), size.0, size.1, std::thread::available_parallelism().map_or(0, |n| n.get())
            );
            benchmark = Some((Benchmark::new(title), camera.goal(), renderer.vsync(), armies));
            renderer.set_vsync(false);
            camera.jump(benchmark::VIEW);
            scene = &scenes[1];
            command.forget();
            audio.reset();
            effects.clear(&scene.obstacles);
            battle = Battle::new(ARMIES[0], &scene.obstacles, battle.version + 1, SHOW, battle::SEED, None);
        }
        let mut finished = input.cancel && benchmark.is_some();
        if let Some((run, ..)) = &mut benchmark {
            match run.frame(dt, renderer.stats.units, renderer.stats.gpu) {
                Step::Run => {}
                Step::Next(n) => battle = Battle::new(n, &scene.obstacles, battle.version + 1, SHOW, battle::SEED, None),
                Step::Finished => finished = true,
            }
        } else if !ui.modal(&lobby) {
            if input.army.is_some() || input.again || input.restart.is_some() {
                armies = input.restart.unwrap_or_else(|| input.army.map_or(if over { armies } else { 0 }, |n| ARMIES[n]));
                ui.resume();
                scene = custom_scene.as_ref().unwrap_or(&scenes[(armies > 0) as usize]);
                command.forget();
                audio.reset();
                effects.clear(&scene.obstacles);
                battle = Battle::start(armies, &scene.obstacles, battle.version + 1, GAME, battle::SEED ^ frames as u64, None, scene.setup.as_ref(), difficulty);
                command.starting_groups(&battle);
                camera.map_size = battle.board.size;
                ui.map_size = camera.map_size;
                camera.home = if battle.based { battle_home(scene, 0) } else { START };
                camera.jump(camera.home);
            }
            camera.update(&input, dt.min(0.1));
            command.update(&mut input, &mut camera, size, &mut battle, &scene.obstacles, dt);
        }
        if finished && let Some((run, pose, vsync, count)) = benchmark.take() {
            notice = if input.cancel {
                ("Benchmark cancelled".into(), 3.0)
            } else {
                match std::fs::write(benchmark::FILE, &run.report) {
                    Ok(()) => (format!("{}\nSaved as {}", run.report, benchmark::FILE), 30.0),
                    Err(e) => (format!("{}\nCould not be saved: {e}", run.report), 30.0),
                }
            };
            renderer.set_vsync(vsync);
            camera.jump(pose);
            if o.benchmark {
                break;
            }
            armies = count;
            scene = custom_scene.as_ref().unwrap_or(&scenes[(armies > 0) as usize]);
            audio.reset();
            effects.clear(&scene.obstacles);
            battle = Battle::start(armies, &scene.obstacles, battle.version + 1, GAME, battle::SEED, None, scene.setup.as_ref(), difficulty);
            command.starting_groups(&battle);
        }
        if !ui.modal(&lobby) || battle.link.is_some() {
            battle.update(dt);
            if benchmark.is_none() { audio.watch(&battle, dt); }
            for event in std::mem::take(&mut battle.events) {
                effects.take(event, &battle);
            }
            effects.update(dt);
        }
        let ghost = if ui.blocks_table(&lobby) { None } else {
            command.ghost(&camera, size.0 as f32 / size.1 as f32, &battle, &scene.obstacles)
        };
        effects.stand(&battle, command.picked_site(), ghost);
        let moving = benchmark.is_none() && (!ui.modal(&lobby) || battle.link.is_some());
        audio.hear(&mut effects.noises, &battle, &camera, 1., moving && battle.board.over.is_none());
        audio.accompany(ui.modal(&lobby) && benchmark.is_none());
        audio.record(dt);
        notice.1 -= dt;
        text.clear(if size.1 > 1300 { 3.0 } else { 2.0 });
        if stats && !ui.modal(&lobby) {
            text.skip((size.1 as f32 * 0.09 / (9.0 * text.scale)).ceil());
            let s = &renderer.stats;
            text.line(format_args!("{:.0} fps  {:.2} ms", 1.0 / smooth, smooth * 1000.0));
            text.line(format_args!("gpu {:.2} ms", s.gpu));
            for (name, ms) in renderer::PASSES.iter().zip(s.passes) {
                text.line(format_args!("  {name:<8}{ms:.2}"));
            }
            text.line(format_args!("battle {:.2} ms a step", battle.cost));
            text.line(format_args!("{} soldiers  {} in view  {}k triangles", battle.units.len(), s.units, s.triangles / 1000));
            text.line(format_args!("vsync {}", if renderer.vsync() { "on" } else { "off" }));
            text.line(format_args!("{} mb video memory", s.video_memory >> 20));
            text.line(format_args!("{}x{}  {}", size.0, size.1, renderer.name()));
        }
        if let Some((run, ..)) = &benchmark {
            let (at, of) = run.progress();
            text.line(format_args!("Benchmark {at} of {of}: {} soldiers  Esc to cancel", battle.units.len()));
        }
        let message = if !moving || ui.modal(&lobby) { "" }
            else if notice.1 > 0.0 { notice.0.as_str() }
            else { audio.caption() };
        let settings = ui::Settings {
            full: window.full, stats, fps, vsync: renderer.vsync(), blur: renderer.blur,
            volume: audio.volume, mute: audio.mute, narrator_muted: audio.narrator_muted, music_muted: audio.music_muted,
        };
        ui.draw(&battle, &command, &camera, &lobby, armies, settings, benchmark.is_some(), message)?;
        if benchmark.is_none() && !ui.modal(&lobby) {
            panel::show(&mut text, size, &battle, &command, &camera);
            let (w, h) = (size.0 as f32, size.1 as f32);
            if let Some((low, high)) = command.area(w / h) {
                text.frame([low[0] * w, low[1] * h], [high[0] * w, high[1] * h]);
            }
        }
        frames += 1;
        let mut capture = None;
        if o.capture.is_some() && frames == o.frames {
            capture = o.capture.clone();
        } else if input.screenshot {
            let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
            let name = format!("plastic-battalion-{now}.png");
            notice = (format!("Screenshot saved as {name}"), 4.0);
            capture = Some(name);
        }
        renderer.draw(size, scene, &battle, &effects, &camera, command.marker(), &text, &ui, started.elapsed().as_secs_f32(), capture.as_deref())?;
        if o.capture.is_some() && frames >= o.frames {
            break;
        }
        if let Some(path) = &o.bench {
            if frames > 60 {
                times.push(dt * 1000.0);
            }
            if started.elapsed().as_secs_f32() > 8.0 {
                times.sort_by(f32::total_cmp);
                let s = &renderer.stats;
                let mean = times.iter().sum::<f32>() / times.len() as f32;
                let mut report = format!(
                    "{VERSION}\n{}\n{}x{} units {} triangles {}\nstart {loaded:.0} ms\nframe mean {mean:.2} ms ({:.0} fps), 99th {:.2} ms\ngpu {:.2} ms\n",
                    renderer.name(), size.0, size.1, s.units, s.triangles, 1000.0 / mean, times[times.len() * 99 / 100], s.gpu
                );
                for (name, ms) in renderer::PASSES.iter().zip(s.passes) {
                    report += &format!("  {name} {ms:.2}\n");
                }
                report += &format!("video memory {} MB\n", s.video_memory >> 20);
                std::fs::write(path, report).map_err(|e| e.to_string())?;
                break;
            }
        }
    }
    Ok(())
}

fn main() {
    if let Err(message) = run() {
        eprintln!("{message}");
        window::alert(&message);
        std::process::exit(1);
    }
}
