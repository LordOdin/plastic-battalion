mod skirmish;
mod portraits;
mod selection;
mod formation;
mod infantry;
mod production;
use crate::{Lobby, battle::Battle, camera::Camera, command::Command, window::Input};
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char};

#[derive(Default, Clone, Copy)]
pub struct Settings {
    pub full: bool,
    pub stats: bool,
    pub fps: u32,
    pub vsync: bool,
    pub blur: bool,
    pub volume: i32,
    pub mute: bool,
    pub narrator_muted: bool,
    pub music_muted: bool,
}

pub const ATLAS: u32 = 1536;
pub const MAX_POINTS: usize = 131072;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Point {
    pub position: [f32; 2],
    pub uv: [f32; 2],
    pub colour: [u8; 4],
    pub clip: [i32; 4],
}
const _: () = assert!(size_of::<Point>() == 36);

unsafe extern "C" {
    fn pb_init(doc: *const c_char, font: *const u8, length: usize, icons: *const u8, armor: *const u8) -> bool;
    fn pb_shutdown();
    fn pb_size(width: i32, height: i32);
    fn pb_pointer(x: i32, y: i32, button: i32) -> bool;
    fn pb_action() -> *const c_char;
    fn pb_set(id: *const c_char, markup: *const c_char, classes: *const c_char);
    fn pb_render(map: *mut f32) -> bool;
    fn pb_copy(out: *mut u8, capacity: usize) -> usize;
    fn pb_atlas(previous: u32, out: *mut u8, capacity: usize) -> u32;
}

#[derive(Clone, Copy, PartialEq, Default)]
enum Page {
    #[default]
    Play,
    Pause,
    Settings,
    Battle,
    Skirmish,
    HostMap,
    Network,
    Controls,
    Leave,
    Quit,
    Benchmark,
}

// RmlUi owns a single process-global context and must stay on the SDL thread.
static ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub struct Ui {
    pub map_size: sim::MapSize,
    pub skirmish: skirmish::Skirmish,
    _thread: std::marker::PhantomData<*mut ()>,
    pub size: [f32; 2],
    page: Page,
    title: bool,
    cache: HashMap<(&'static str, bool), String>,
    target: Option<bool>,
    assign: bool,
    pub host_size: Option<usize>,
    pub host_survival: bool,
    pub host_difficulty: sim::Difficulty,
    pub host_map: Option<std::path::PathBuf>,
    captured: bool,
    mapping: bool,
    hover: bool,
    mouse: [f32; 2],
    map: [f32; 4],
    dots: Vec<Point>,
    guides: Vec<Point>,
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

// Apply the same team palette to the blade as the cab in both bulldozer portraits.
const fn team_icons() -> [u8; 192 * 328 * 4] {
    let mut atlas = *include_bytes!("../ui/icons.rgba");
    let mut y = 280;
    while y < 328 {
        let mut x = 0;
        while x < 96 {
            let i = (y * 192 + x) * 4;
            let team = x / 48;
            let rgb = match [atlas[i], atlas[i + 1], atlas[i + 2]] {
                [64, 37, 25] => [[9, 30, 31], [40, 28, 36]][team],
                [134, 73, 26] => [[20, 57, 43], [86, 48, 44]][team],
                [201, 116, 11] => [[36, 85, 51], [153, 79, 48]][team],
                [229, 154, 22] => [[56, 131, 55], [200, 121, 65]][team],
                [255, 191, 38] => [[109, 191, 65], [232, 162, 81]][team],
                [255, 219, 69] => [[175, 232, 91], [255, 217, 132]][team],
                [255, 245, 172] => [[239, 255, 169], [255, 242, 188]][team],
                other => other,
            };
            [atlas[i], atlas[i + 1], atlas[i + 2]] = rgb;
            x += 1;
        }
        y += 1;
    }
    // The final two 48px cells are reserved for the vehicle depot.
    let garage = [
        b"................",
        b"...##########...",
        b"..#**********#..",
        b".#GGGGGGGGGGGG#.",
        b"#@@@@@@@@@@@@@@#",
        b"#YY##YY##YY##YY#",
        b".#G##########G#.",
        b".#G#........#G#.",
        b".#G#..****..#G#.",
        b".#G#.GGGGG****#.",
        b".#G#********#G#.",
        b".#GGGGGGGGGGGG#.",
        b".##@#@#@#@#@###.",
        b"..###########...",
        b"................",
        b"................",
    ];
    let mut i = 0;
    while i < 96 * 48 {
        let x = i % 96;
        let y = i / 96;
        let tan = x >= 48;
        let rgb = match garage[y / 3][x % 48 / 3] {
            b'#' => [11, 24, 28],
            b'Y' => [255, 210, 56],
            b'@' => [153, 174, 166],
            b'*' if tan => [255, 218, 131],
            b'*' => [175, 232, 91],
            b'G' if tan => [192, 109, 55],
            b'G' => [59, 137, 63],
            _ => [28, 44, 43],
        };
        let j = ((280 + y) * 192 + 96 + x) * 4;
        [atlas[j], atlas[j+1], atlas[j+2]] = rgb;
        atlas[j+3] = 255;
        i += 1;
    }
    // Nine matching pixel badges in the unused strip alongside the command icons.
    let mut k = 0;
    while k < 9 * 7 * 9 {
        let (perk, x, y) = (k / 63, k % 7, k / 7 % 9);
        let i = ((48+y)*192 + 128 + perk*7 + x)*4;
        let ink = [[199,255,115],[255,249,232],[8,12,10],[255,190,85],[255,80,45],[98,185,255]];
        let lit = x>0 && x<6 && y>0 && y<8 && crate::text::PERK_ICONS[perk][y-1] & (1<<(5-x)) != 0;
        let color = if lit { crate::text::PERK_COLORS[perk] as usize } else { 2 };
        [atlas[i],atlas[i+1],atlas[i+2]] = ink[color];
        atlas[i+3] = 255;
        k += 1;
    }
    atlas
}

impl Ui {
    pub fn new(title_screen: bool) -> Result<Self, String> {
        Self::document(title_screen, include_str!("../ui/battle.rml").replace("@style", include_str!("../ui/battle.rcss")))
    }

    pub fn holding(&self) -> bool {
        self.captured
    }
    pub fn editor_action(&self) -> String {
        unsafe { CStr::from_ptr(pb_action()) }.to_string_lossy().into_owned()
    }

    pub fn editor_frame(&mut self, panels: &str, overlay: Vec<Point>) -> Result<(), String> {
        self.html("workshop", panels);
        self.dots = overlay;
        self.guides.clear();
        if !unsafe { pb_render(self.map.as_mut_ptr()) } {
            return Err("Workshop atlas full".into());
        }
        Ok(())
    }

    pub fn editor_size(&mut self, width: f32, height: f32) {
        self.size = [width, height];
        unsafe { pb_size(width as i32, height as i32) };
    }

    pub fn document(title_screen: bool, source: String) -> Result<Self, String> {
        let font = include_bytes!("../ui/Jersey10-Regular.ttf");
        static ICONS: [u8; 192 * 328 * 4] = team_icons();
        let doc = CString::new(source).unwrap();
        if ACTIVE.swap(true, std::sync::atomic::Ordering::AcqRel) {
            return Err("RmlUi already active".into());
        }
        let ui = Self {
            map_size: sim::MapSize::Standard,
            skirmish: Default::default(),
            _thread: std::marker::PhantomData,
            size: [1600., 900.],
            title: title_screen,
            page: if title_screen { Page::Pause } else { Page::Play },
            cache: HashMap::new(),
            target: None,
            assign: false,
            host_size: None,
            host_survival: false,
            host_difficulty: sim::Difficulty::Easy,
            host_map: None,
            captured: false,
            mapping: false,
            hover: false,
            mouse: [0.; 2],
            map: [0.; 4],
            dots: Vec::new(),
            guides: Vec::new(),
        };
        if !unsafe { pb_init(doc.as_ptr(), font.as_ptr(), font.len(), ICONS.as_ptr(), portraits::atlas().as_ptr()) } {
            return Err("Could not initialise RmlUi".into());
        }
        Ok(ui)
    }

    fn set(&mut self, id: &'static str, value: &str, class: bool) {
        let key = (id, class);
        if self.cache.get(&key).is_some_and(|s| s == value) {
            return;
        }
        self.cache.insert(key, value.to_string());
        let id = CString::new(id).unwrap();
        let text = CString::new(value).unwrap_or_default();
        let null = std::ptr::null();
        unsafe { pb_set(id.as_ptr(), if class { null } else { text.as_ptr() }, if class { text.as_ptr() } else { null }) };
    }

    fn html(&mut self, id: &'static str, value: &str) {
        self.set(id, value, false);
    }
    fn class(&mut self, id: &'static str, value: &str) {
        self.set(id, value, true);
    }

    pub fn resize(&mut self, (w, h): (u32, u32)) {
        if w == 0 || h == 0 {
            return;
        }
        let scale = (w as f32 / 1220.0).min(h as f32 / 900.0);
        self.size = [(w as f32 / scale).round(), (h as f32 / scale).round()];
        unsafe { pb_size(self.size[0] as i32, self.size[1] as i32) };
    }

    // Route a complete click to its original owner, even when a drag crosses the HUD.
    pub fn pointer(&mut self, at: [f32; 2], button: i32) -> bool {
        self.mouse = [at[0] * self.size[0], at[1] * self.size[1]];
        self.hover = unsafe { pb_pointer(self.mouse[0] as i32, self.mouse[1] as i32, button) };
        match button {
            1 => {
                self.captured = self.hover;
                self.mapping = self.map_point().is_some();
            }
            2 => {
                self.mapping = false;
                return std::mem::take(&mut self.captured);
            }
            _ => {}
        }
        self.hover
    }

    pub fn map_point(&self) -> Option<[f32; 2]> {
        let [x, y, w, h] = self.map;
        if w <= 0. || h <= 0. {
            return None;
        }
        let u = (self.mouse[0] - x) / w;
        let v = (self.mouse[1] - y) / h;
        ((0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v))
            .then_some([(u * 2. - 1.) * self.map_size.x() as f32, (v * 2. - 1.) * self.map_size.z() as f32])
    }

    pub fn blocks_table(&self, lobby: &Lobby) -> bool {
        self.hover || self.modal(lobby)
    }

    pub fn modal(&self, lobby: &Lobby) -> bool {
        self.page != Page::Play || !matches!(lobby, Lobby::Idle)
    }

    pub fn resume(&mut self) {
        self.page = Page::Play;
        self.title = false;
        self.host_size = None;
        self.target = None;
        self.assign = false;
    }

    pub fn network_menu(&mut self, armies: usize) {
        self.host_size.get_or_insert(armies);
        self.page = Page::Network;
    }

    pub fn input(
        &mut self,
        i: &mut Input,
        lobby: &Lobby,
        battle: &mut Battle,
        command: &mut Command,
        camera: &mut Camera,
        fps: &mut u32,
        benchmarking: bool,
    ) {
        let action = unsafe { CStr::from_ptr(pb_action()) }.to_string_lossy();
        if benchmarking {
            *i = Input { quit: i.quit, cancel: i.cancel, screenshot: i.screenshot, ..Default::default() };
            return;
        }
        let busy = !matches!(lobby, Lobby::Idle);
        let online = battle.link.is_some();
        let enter = i.again && !busy;
        if self.title && self.page == Page::Pause && enter && !battle.based {
            self.resume();
            i.again = false;
        }
        if self.modal(lobby) {
            command.cancel_drag();
            *i = Input {
                quit: i.quit,
                cancel: i.cancel,
                screenshot: i.screenshot,
                blur: i.blur,
                fullscreen: i.fullscreen,
                vsync: i.vsync,
                mute: i.mute,
                mute_narrator: i.mute_narrator,
                mute_music: i.mute_music,
                volume: i.volume,
                stats: i.stats,
                typed: std::mem::take(&mut i.typed),
                erase: i.erase,
                again: busy && i.again,
                army: if busy { None } else { i.army },
                host: !busy && i.host,
                join: !busy && i.join,
                benchmark: !busy && i.benchmark,
                ..Default::default()
            };
        }
        i.ui_click = !action.is_empty() && action != "radar";
        if busy {
            i.cancel |= action == "cancel";
            i.start_match = matches!(lobby, Lobby::Host(host, _) if host.ready()) && (i.again || action == "launch");
            i.again = matches!(lobby, Lobby::Typing(_)) && (i.again || action == "connect");
            return;
        }
        if i.cancel {
            i.cancel = false;
            if self.assign || self.target.is_some() {
                self.resume();
                return;
            }
            if self.page == Page::Play && command.escape() {
                return;
            }
            self.page = match self.page {
                Page::HostMap => Page::Network,
                Page::Play => Page::Pause,
                Page::Pause => {
                    self.title = false;
                    Page::Play
                }
                _ => Page::Pause,
            };
        }
        if self.hover {
            i.wheel = 0.0;
            i.drag = [0.0; 2];
        }
        if (self.mapping || action == "radar")
            && !self.modal(lobby)
            && let Some(at) = self.map_point()
        {
            if let Some(hunt) = self.target {
                if action == "radar" {
                    i.map_order = Some(at);
                    i.hunt = hunt;
                    self.target = None;
                }
            } else {
                camera.look(at);
            }
        }
        if i.builder || i.menu.is_some() || action.starts_with("build") {
            self.target = None;
            self.assign = false;
        }
        let action = if enter && self.title && self.page == Page::Pause && battle.based {
            "skirmish"
        } else if enter && matches!(self.page, Page::Skirmish | Page::HostMap) {
            "start"
        } else {
            action.as_ref()
        };
        match action {
            "skirmish" if !online => {
                self.skirmish.difficulty = battle.board.swarm.as_ref().map_or(sim::Difficulty::Easy, |s| s.difficulty);
                self.skirmish.open(self.skirmish.active.clone());
                self.page = Page::Skirmish;
            }
            "host_map" if self.page == Page::Network => {
                self.skirmish.difficulty = self.host_difficulty;
                self.skirmish.open(self.host_map.clone());
                self.page = Page::HostMap;
            }
            "back" if self.page == Page::HostMap => self.page = Page::Network,
            "start" if self.page == Page::HostMap && self.skirmish.error.is_none() => {
                self.host_map = self.skirmish.path().map(ToOwned::to_owned);
                self.host_survival = self.skirmish.survival;
                self.host_difficulty = if self.host_survival { self.skirmish.difficulty } else { sim::Difficulty::Easy };
                self.page = Page::Network;
            }
            a if matches!(self.page, Page::Skirmish | Page::HostMap) && self.skirmish.survival && a.starts_with("difficulty") => {
                if let Ok(index) = a["difficulty".len()..].parse::<usize>() && let Some(&level) = sim::Difficulty::ALL.get(index) {
                    self.skirmish.difficulty = level;
                }
            }
            "browse" if matches!(self.page, Page::Skirmish | Page::HostMap) => i.browse_map = true,
            "start" if self.page == Page::Skirmish && self.skirmish.error.is_none() => i.skirmish = true,
            a if matches!(self.page, Page::Skirmish | Page::HostMap) && a.starts_with("map") => {
                if let Ok(n) = a[3..].parse() { self.skirmish.select(n); }
            }
            "menu" | "back" => self.page = Page::Pause,
            "resume" => self.resume(),
            "workshop" if self.title => i.editor = true,
            "settings" => self.page = Page::Settings,
            "battle" => self.page = Page::Battle,
            "network" => self.network_menu(if battle.based { 0 } else { battle.units.len() }),
            "host_size" if !self.host_survival => {
                let n = self.host_size.unwrap_or(battle.units.len());
                self.host_size = Some(crate::ARMIES.into_iter().find(|&count| count > n).unwrap_or(0));
            }
            "controls" => self.page = Page::Controls,
            "leave" => self.page = Page::Leave,
            "quit" => self.page = Page::Quit,
            "exit" => i.quit = true,
            "disconnect" => {
                i.cancel = true;
                self.resume();
            }
            "host" => i.host = true,
            "join" => i.join = true,
            "test" => self.page = Page::Benchmark,
            "benchmark" => i.benchmark = true,
            "builder" => i.builder = true,
            "train" => i.train = true,
            a if a.starts_with("recruit") && command.site(battle).is_some_and(|s| s.make == sim::Make::Barracks) => {
                i.recruit = a[7..].parse::<usize>().ok().and_then(|n| sim::Kind::SPECIALISTS.get(n)).copied();
            }
            "undo" => i.undo = true,
            "deselect" => {
                command.escape();
            }
            a if a.starts_with("build") => i.menu = a[5..].parse().ok().filter(|&n| n < crate::panel::MENU.len()),
            a if a.starts_with("armor") && command.site(battle).is_some_and(|s| s.make == sim::Make::VehicleDepot) => {
                i.menu = a[5..].parse().ok().filter(|&n| n < sim::Kind::ARMOR.len());
            }
            a if a.starts_with("weapon") && command.site(battle).is_some_and(|s| s.make == sim::Make::Tower) => {
                i.menu = a[6..].parse().ok().filter(|&n| n < sim::TowerWeapon::ALL.len());
            }
            "new" => {
                i.restart = Some(if battle.based { 0 } else { battle.units.len() });
                self.resume();
            }
            "stats" => i.stats = true,
            "vsync" => i.vsync = true,
            "mute" => i.mute = true,
            "music" => i.mute_music = true,
            "narrator" => i.mute_narrator = true,
            "quieter" => i.volume -= 1,
            "louder" => i.volume += 1,
            "blur" => i.blur = true,
            "full" => i.fullscreen = true,
            "fps" => {
                *fps = match *fps {
                    30 => 60,
                    60 => 120,
                    120 => 144,
                    144 => 240,
                    240 => 300,
                    300 => 0,
                    _ => 30,
                }
            }
            "shot" => {
                i.screenshot = true;
                self.resume();
            }
            "reset" => {
                i.reset = true;
                self.resume();
            }
            "all" => {
                command.escape();
                self.resume();
                i.everyone = true;
            }
            "halt" => {
                self.resume();
                i.halt = true;
            }
            "attack" if battle.selected_builder().is_some() && battle.count() == 1 => {
                self.resume();
                i.work = true;
            }
            "attack" if battle.count() > 0 && battle.picked().iter().all(|&u| battle.truck(u as usize)) => {
                command.escape();
                self.resume();
                i.gather = true;
            }
            "attack" if battle.medics_selected() => {}
            "attack" | "move" if battle.count() > 0 => {
                command.escape();
                let hunt = action == "attack";
                self.assign = false;
                self.target = if self.target == Some(hunt) { None } else { Some(hunt) };
            }
            "save" if battle.count() > 0 => {
                self.target = None;
                self.assign = !self.assign;
            }
            a if a.starts_with("unit") => {
                if let Ok(k) = a[4..].parse() {
                    command.escape();
                    self.resume();
                    selection::Roster::select(battle, k, i.shift);
                }
            }
            a if a.starts_with("group") => {
                if let Ok(n @ 0..9) = a[5..].parse::<usize>() {
                    i.group = Some((n, self.assign || i.hunt));
                    self.resume();
                }
            }
            a if a.starts_with("size") => i.army = a[4..].parse().ok().filter(|&n| n < crate::ARMIES.len()),
            _ => {}
        }
        if !online && (i.army.is_some() || i.benchmark) {
            self.resume();
        }
        if !online && (i.host || i.join) {
            if self.page != Page::Network {
                self.host_size = None;
            }
            self.target = None;
            self.assign = false;
            command.cancel_drag();
        }
        if self.modal(lobby) {
            command.cancel_drag();
            self.assign = false;
            self.target = None;
        }
        if i.halt || battle.count() == 0 {
            self.target = None;
            self.assign = false;
        }
        if let Some(hunt) = self.target {
            if i.send.take().is_some() || i.map_order.take().is_some() {
                self.target = None;
            } else if let Some((at, _)) = i.press.take() {
                i.send = Some(at);
                i.hunt = hunt;
                self.target = None;
            }
        }
        if self.assign
            && let Some((_, save)) = &mut i.group
        {
            *save = true;
            self.assign = false;
        }
    }

    pub fn draw(
        &mut self,
        battle: &Battle,
        command: &Command,
        camera: &Camera,
        lobby: &Lobby,
        armies: usize,
        settings: Settings,
        benchmark: bool,
        notice: &str,
    ) -> Result<(), String> {
        let online = battle.link.is_some();
        let sheet = self.sheet(lobby, online, armies, settings);
        let hud = sheet.is_empty() && !benchmark;
        self.class("hud", if hud { "" } else { "hidden" });
        self.class("veil", if sheet.is_empty() { "hidden" } else { "open" });
        self.html("sheet", &sheet);
        self.dots.clear();
        self.guides.clear();
        self.map = [0.0; 4];
        self.class(
            "toast",
            if notice.is_empty() {
                "hidden"
            } else if battle.based {
                "based"
            } else {
                ""
            },
        );
        self.html("toast", &escape(notice));
        if hud {
            let roster = selection::Roster::read(battle);
            let side = battle.side as usize;
            let (count, chosen, alive) = (roster.count, roster.chosen, roster.alive);
            if let Some(s) = &battle.board.swarm {
                let factor = s.difficulty.multiplier();
                let label = if s.wait > 0 {
                    let seconds = s.wait.div_ceil(sim::TICKS_PER_SECOND);
                    if s.wave == 0 { format!("{factor}x BUGS / {seconds}s") }
                    else { format!("10% RANK UP / {seconds}s") }
                } else {
                    format!("{factor}x BUGS / {}", battle.board.count[1])
                };
                if let Some(link) = &battle.link {
                    self.html("team", &format!("P{} / {label}", link.slot + 1));
                } else {
                    self.html("team", &label);
                }
            } else {
                self.html("team", ["GREEN ARMY", "TAN ARMY"][side]);
            }
            self.draw_selection(battle, command, &roster);
            let crew_selected = battle.selected_builder().is_some();
            let opening = battle.based && battle.board.opening(battle.side);
            let works = battle.based && (command.site(battle).is_some() || (crew_selected && (!opening || battle.board.first_hq(battle.side))));
            let production = command.site(battle).filter(|s| s.ready()).map(|s| s.make);
            self.class("works", if !works {
                "hidden"
            } else if opening && battle.board.first_hq(battle.side) {
                "panel opening"
            } else if chosen[3] > 0 {
                "panel buildings"
            } else if production == Some(sim::Make::VehicleDepot) {
                "panel vehicles"
            } else if production == Some(sim::Make::Barracks) {
                "panel barracks"
            } else {
                "panel"
            });
            let building = works && crew_selected && !opening;
            let free_hq = works && opening && battle.board.first_hq(battle.side);
            self.class("formation", if free_hq { "row opening" }
                else if building { "row building" }
                else if matches!(production, Some(sim::Make::VehicleDepot | sim::Make::Barracks)) { "row training" }
                else if works { "row raised" } else { "row" });
            if battle.based {
                if works {
                    self.draw_works(battle, command);
                }
                self.html("score0", &format!(r#"<div>PLASTIC</div><span>{}</span>"#, battle.board.plastic[side]));
                if let Some(s) = &battle.board.swarm {
                    self.html("score1", &format!(r#"<div>WAVE</div><span>{}</span>"#, s.wave + (s.wait > 0) as u32));
                } else {
                    self.html("score1", &format!(r#"<div>ARMY</div><span>{}/{}</span>"#, battle.board.count[side], sim::CAP));
                }
            } else {
                for k in 0..2 {
                    self.html(
                        ["score0", "score1"][k],
                        &format!(r#"<div class="flag"></div><div>{}</div><span>{}</span>"#, ["GREEN", "TAN"][k], alive[k]),
                    );
                }
            }
            let total = chosen.iter().sum::<usize>();
            let medics = total > 0 && chosen[4..8].iter().sum::<usize>() == total && battle.medics_selected();
            self.html(
                "attack",
                if total == 1 && crew_selected {
                    r#"<img src="icons" rect="112 48 16 16"/>WORK"#
                } else if total > 0 && total == chosen[2] {
                    r#"<img src="icons" rect="96 48 16 16"/>AUTO"#
                } else if medics {
                    r#"<img src="icons" rect="96 48 16 16"/>HEAL"#
                } else {
                    r#"<img src="icons" rect="32 48 16 16"/>ATTACK"#
                },
            );
            self.class("orders", if total == 0 { "row orders disabled" } else { "row orders" });
            self.class("move", if self.target == Some(false) { "key order active" } else { "key order" });
            let no_work =
                total == 1 && crew_selected && !battle.board.sites.iter().any(|s| s.army == battle.side && s.owner == battle.board.player() && s.alive() && !s.ready());
            self.class(
                "attack",
                if no_work || medics {
                    "key order disabled"
                } else if self.target == Some(true) {
                    "key order active"
                } else {
                    "key order"
                },
            );
            self.class(
                "save",
                if total == 0 {
                    "key disabled"
                } else if self.assign {
                    "key active"
                } else {
                    "key"
                },
            );
            let tip = if let Some(reason) = battle.trouble() {
                format!("{reason}   /   Enter to play solo")
            } else if battle.winner() == Some(1 - battle.side) {
                "Defeat   /   Enter for a new battle".into()
            } else if battle.winner() == Some(battle.side) {
                "Victory   /   Enter for a new battle".into()
            } else if let Some(preview) = command.preview() {
                if preview.valid {
                    format!("{} positions   /   Release to move   /   Esc to cancel", preview.slots.len())
                } else {
                    "No room here   /   Adjust formation or press Esc".into()
                }
            } else if self.assign {
                "Choose a squad slot   /   Esc to cancel".into()
            } else if let Some(hunt) = self.target {
                format!("{}   /   Click a target   /   Esc to cancel", if hunt { "Attack" } else { "Move" })
            } else if battle.based
                && let Some(hint) = crate::panel::building_tip(battle, command)
            {
                hint
            } else if opening && battle.board.first_hq(battle.side) {
                if crew_selected { "Right-click to drive   /   V to place your free HQ".into() }
                else { "Select your bulldozer [B] to build a free HQ".into() }
            } else if let Some(s) = &battle.board.swarm && s.wave > 0 && s.wait > sim::TICKS_PER_SECOND * 16 && total == 0 {
                format!("Wave {} cleared   /   +{} plastic each", s.wave, s.wave * 100)
            } else if opening && !crew_selected {
                if battle.board.project[side].is_some() { "Bulldozer building HQ   /   B to select".into() }
                else { "Select your bulldozer [B] to resume HQ construction".into() }
            } else if crew_selected {
                if let Some(n) = battle.board.project[side] {
                    let site = battle.board.sites[n as usize];
                    format!("{}   /   {}%   /   Stop to pause", site.make.plan().name, 100 * site.built / site.make.plan().ticks)
                } else if battle.board.sites.iter().any(|s| s.army == battle.side && s.owner == battle.board.player() && s.alive() && !s.ready()) {
                    "Work resumes construction   /   Right-click a site".into()
                } else {
                    if count[2] == 0 && battle.board.sites.iter().any(|s| s.army == battle.side && s.make == sim::Make::Quarters && s.ready() && s.queue == 0) {
                        "Select HQ and press T to train a dump truck".into()
                    } else {
                        "Choose a building   /   Shift to queue more".into()
                    }
                }
            } else if total > 0 && let Some(n) = chosen[8..].iter().position(|&c| c == total) {
                let kind = sim::Kind::SPECIALISTS[n];
                format!("{}   /   {}", kind.name(), infantry::hint(kind))
            } else if medics {
                format!("Medic   /   Auto-heals infantry   /   {} HP per second within {} cm", sim::MEDIC_HEAL, sim::MEDIC_RANGE / sim::ONE)
            } else if chosen[4..8].iter().sum::<usize>() == total && total > 0 {
                let kind = battle.armor(battle.picked()[0] as usize).unwrap();
                let label = if total == 1 { kind.name() } else { "Armor" };
                format!("{label}   /   Right-click to move   /   Ctrl + right-click to attack")
            } else if chosen[2] > 0 && chosen[2] == total {
                format!("{}/{} loaded   /   Right-click plastic to gather", roster.loaded, count[2])
            } else if battle.based && total == 0 {
                if count[3] == 0 {
                    if battle.board.sites.iter().any(|s| s.army == battle.side && s.make == sim::Make::Quarters && s.ready()) {
                        "HQ is training your bulldozer".into()
                    } else {
                        "Bulldozer lost   /   No operational HQ".into()
                    }
                } else {
                    "Select the bulldozer [B] to build".into()
                }
            } else if total == 0 {
                "Drag to select soldiers or choose a unit card".into()
            } else {
                "Right-drag with Ctrl to draw or Shift for a grid".into()
            };
            self.html("tip", &escape(&tip));
        }
        if !unsafe { pb_render(self.map.as_mut_ptr()) } {
            return Err("RmlUi texture atlas full".into());
        }
        if hud {
            if let Some(preview) = command.preview() {
                self.draw_formation(preview, camera);
            }
            self.radar(battle, camera);
        }
        Ok(())
    }

    fn radar(&mut self, battle: &Battle, camera: &Camera) {
        let [left, top, w, h] = self.map;
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let clip = [left as i32, top as i32, (left + w) as i32, (top + h) as i32];
        let mut rect = |x: f32, y: f32, a: f32, b: f32, colour| {
            for (dx, dy) in [(0., 0.), (a, 0.), (0., b), (a, 0.), (a, b), (0., b)] {
                self.dots.push(Point { position: [left + x + dx, top + y + dy], uv: [0.5 / ATLAS as f32; 2], colour, clip });
            }
        };
        for i in 1..10 {
            rect(i as f32 * w / 10., 0., 1.6, h, [30, 76, 56, 255]);
        }
        for i in 1..6 {
            rect(0., i as f32 * h / 6., w, 1.6, [30, 76, 56, 255]);
        }
        let width = (self.map_size.x() * 2) as f32;
        let depth = (self.map_size.z() * 2) as f32;
        let pos = |at: [i32; 2]| {
            [
                (at[0] as f32 / (sim::ONE * self.map_size.x() * 2) as f32 + 0.5) * w,
                (at[1] as f32 / (sim::ONE * self.map_size.z() * 2) as f32 + 0.5) * h,
            ]
        };
        for pile in battle.board.piles.iter().filter(|p| p.amount > 0) {
            let [x, y] = pos(pile.at);
            let r = if pile.scrap { 1. } else { 3. };
            rect(x - r, y - r, 2. * r, 2. * r, [61, 213, 255, 255]);
        }
        for site in battle.board.sites.iter().filter(|s| s.alive()) {
            let [x, y] = pos(site.at);
            let [hx, hz] = site.make.plan().half;
            let a = (hx as f32 / sim::ONE as f32 * w / width).max(2.);
            let b = (hz as f32 / sim::ONE as f32 * h / depth).max(2.);
            rect(x - a - 1., y - b - 1., 2. * a + 2., 2. * b + 2., [6, 12, 16, 255]);
            rect(x - a, y - b, 2. * a, 2. * b, if site.army == 0 { [93, 228, 65, 255] } else { [255, 142, 40, 255] });
        }
        for (i, u) in battle.units.iter().enumerate() {
            if u.figure == sim::FALLEN {
                continue;
            }
            let [x, z] = battle.place(i);
            let colour = match u.army {
                0 => [104, 249, 67, 255],
                1 => [255, 156, 54, 255],
                _ => [255, 255, 220, 255],
            };
            let r = if battle.soldier(i) { 1. } else { 2. };
            rect((x / width + 0.5) * w - r, (z / depth + 0.5) * h - r, 2. * r, 2. * r, colour);
        }
        let focus = camera.now.focus;
        let (x, y) = ((focus.x / width + 0.5) * w, (focus.z / depth + 0.5) * h);
        let a = (camera.now.distance * 0.45 * w / width).max(4.);
        let b = (camera.now.distance * 0.30 * h / depth).max(3.);
        for d in [-1., 1.] {
            rect(x - a, y + d * b, 2. * a + 1.5, 1.5, [255, 247, 185, 255]);
            rect(x + d * a, y - b, 1.5, 2. * b + 1.5, [255, 247, 185, 255]);
        }
    }

    // Both destinations belong to the current, fence-protected Vulkan frame.
    pub unsafe fn upload(&self, out: *mut u8, atlas: *mut u8, old: u32) -> Result<(u32, u32), String> {
        // Draw formation guides under the HUD, then the radar over its panel.
        let guides = self.guides.len();
        if guides > MAX_POINTS { return Err("Formation geometry buffer full".into()); }
        unsafe { std::ptr::copy_nonoverlapping(self.guides.as_ptr(), out.cast::<Point>(), guides) };
        let n = unsafe { pb_copy(out.cast::<Point>().add(guides).cast(), MAX_POINTS - guides) }.saturating_add(guides);
        if n > MAX_POINTS || self.dots.len() > MAX_POINTS - n {
            return Err("RmlUi geometry buffer full".into());
        }
        unsafe { std::ptr::copy_nonoverlapping(self.dots.as_ptr(), out.cast::<Point>().add(n), self.dots.len()) };
        let rev = unsafe { pb_atlas(old, atlas, (ATLAS * ATLAS * 4) as usize) };
        if rev == 0 {
            return Err("RmlUi atlas size mismatch".into());
        }
        Ok(((n + self.dots.len()) as u32, rev))
    }
}

impl Drop for Ui {
    fn drop(&mut self) {
        unsafe { pb_shutdown() };
        ACTIVE.store(false, std::sync::atomic::Ordering::Release);
    }
}
fn mode(count: usize) -> String {
    if count == 0 { "Base battle".into() } else { format!("{count} soldiers") }
}

// All prices and progress are read from the simulation, including network matches.
impl Ui {
    fn draw_works(&mut self, battle: &Battle, command: &Command) {
        use std::fmt::Write;
        let side = battle.side as usize;
        let plastic = battle.board.plastic[side];
        let mut html = String::new();
        let mut status = String::new();
        let image = |make: sim::Make| {
            if make as usize >= sim::Make::Pillbox as usize {
                let x = (4 + sim::Kind::SPECIALISTS.len() + make as usize - sim::Make::Pillbox as usize) * 48;
                let y = side * 48;
                return format!(r#"<img src="armor" rect="{x} {y} 48 48"/>"#);
            }
            if make == sim::Make::Wall {
                let team = if side == 0 { "green" } else { "tan" };
                return format!(r#"<div class="wall-icon {team}"><div></div><div class="joint"></div><div></div></div>"#);
            }
            let (x, y) = if make == sim::Make::VehicleDepot { (96 + side * 48, 280) } else { (make as usize * 48, 136 + side * 48) };
            format!(r#"<img src="icons" rect="{x} {y} 48 48"/>"#)
        };
        if let Some(site) = command.site(battle).filter(|s| matches!(s.make, sim::Make::Barracks | sim::Make::VehicleDepot) && s.ready()) {
            html = production::choices(site, plastic);
        } else if let Some(site) = command.site(battle).filter(|s| s.make == sim::Make::Tower && s.ready()) {
            html += r#"<div class="row manage">"#;
            for (n, weapon) in sim::TowerWeapon::ALL.into_iter().enumerate() {
                let (name, role) = match weapon {
                    sim::TowerWeapon::Flamethrower => ("FLAMETHROWER", "Cone"),
                    sim::TowerWeapon::MachineGun => ("MACHINE GUN", "Rapid"),
                    sim::TowerWeapon::Sniper => ("SNIPER", "Precise"),
                };
                let key = crate::panel::MENU[n].1;
                let (state, price) = if site.upgrade == Some(weapon) {
                    ("active", format!("FITTING {}%", 100 * (sim::Site::REFIT - site.upgrade_left) / sim::Site::REFIT))
                } else if site.weapon == Some(weapon) && site.upgrade.is_none() {
                    ("active", "EQUIPPED".into())
                } else {
                    let state = if site.can_upgrade(weapon, plastic) { "" } else { "disabled" };
                    (state, format!("{} plastic", weapon.cost()))
                };
                let range = site.tower_range_for(weapon);
                write!(html, r#"<div class="key weapon {state}" action="weapon{n}"><div>{key}  {name}</div><div>{role} / {} cm</div><span>{price}</span></div>"#, range).unwrap();
            }
            html += r#"<div class="key close" action="deselect">BACK</div></div>"#;
        } else if let Some(site) = command.site(battle) {
            let plan = site.make.plan();
            status = if !site.ready() {
                let state = if battle.board.project[side] == command.picked_site() {
                    "Building"
                } else if battle.board.project[side].is_some() {
                    "Queued"
                } else {
                    "Paused"
                };
                format!("{state} {}%", 100 * site.built / plan.ticks)
            } else if let Some(kind) = site.make.trains().filter(|_| site.queue > 0) {
                if battle.board.count[side] >= sim::CAP {
                    "Army full".into()
                } else {
                    format!("Training {}%", 100 * site.progress / kind.ticks())
                }
            } else {
                format!("HP {} / {}", site.health, site.max_health())
            };
            write!(
                html,
                r#"<div class="row manage">{}<div class="site-info"><div>{}</div><span id="progress"></span></div>"#,
                image(site.make),
                plan.name
            )
            .unwrap();
            if let Some(kind) = site.make.trains().filter(|_| site.ready()) {
                let icon = selection::training_portrait(kind, site.army);
                let name = kind.name().to_uppercase();
                let ready = plastic >= kind.cost() && (site.queue as usize) < sim::QUEUE;
                let train = if ready { "" } else { "disabled" };
                let cancel = if site.queue == 0 { "disabled" } else { "" };
                write!(html,r#"<div class="key produce hire {train}" action="train"><div>T {name}</div><div class="row">{icon}<span>{}</span></div></div><div class="key produce {cancel}" action="undo"><div>G CANCEL</div><span>{}/{} queued</span></div>"#,kind.cost(),site.queue,sim::QUEUE).unwrap();
            }
            html += r#"<div class="key close" action="deselect">BACK</div></div>"#;
        } else {
            // Keep the original row anchored at the bottom, including the free HQ opening.
            for (row, buttons) in crate::panel::MENU.chunks(6).enumerate().rev() {
                if row > 0 && battle.board.opening(battle.side) { continue; }
                html += r#"<div class="row construction">"#;
                for (column, &(make, key)) in buttons.iter().enumerate() {
                    let n = row * 6 + column;
                    let Some(cost) = battle.board.build_cost(battle.side, make) else { continue };
                    let plan = make.plan();
                    let name = match make {
                        sim::Make::Quarters => "HQ".into(),
                        sim::Make::VehicleDepot => "VEHICLES".into(),
                        sim::Make::Barricade => "BARRIER".into(),
                        _ => plan.name.to_uppercase(),
                    };
                    let state = if command.placing() == Some(make) {
                        "active"
                    } else if plastic < cost {
                        "disabled"
                    } else {
                        ""
                    };
                    write!(html,r#"<div class="key blueprint {state}" action="build{n}"><div>{key}  {name}</div><div class="row cost">{}<span>{}</span></div></div>"#,image(make), if cost == 0 { "FREE".into() } else { cost.to_string() }).unwrap();
                }
                html += "</div>";
            }
        }
        // Progress can change while a button is held. Update only its text node.
        if self.cache.get(&("works", false)) != Some(&html) {
            self.cache.remove(&("progress", false));
            self.html("works", &html);
        }
        if !status.is_empty() {
            self.html("progress", &status);
        }
    }
}

fn choice(action: &str, label: &str, hint: &str) -> String {
    let style = match action {
        "resume" | "connect" | "new" | "host" | "skirmish" | "start" | "launch" => "primary",
        "exit" | "disconnect" | "quit" => "danger",
        _ => "",
    };
    format!(r#"<div class="choice {style}" action="{action}"><div>{label}</div><span>{hint}</span></div>"#)
}

fn heading(title: &str, note: &str) -> String {
    format!(
        r#"<div class="title"><img src="icons" rect="0 48 16 16"/><span>{title}</span><img class="bolt" src="icons" rect="80 48 8 8"/></div><img class="stripe" src="icons" rect="0 66 192 6"/><div class="subtitle">{note}</div>"#
    )
}

fn match_lobby(game: crate::net::Match, players: usize, address: Option<&str>, ready: bool, map: Option<&crate::net::SharedMap>, progress: Option<usize>) -> String {
    let host = address.is_some();
    let survival = map.is_some_and(|m| m.survival);
    let note = match (host, ready) {
        (true, _) if survival => "Share the address with up to three teammates.",
        (true, false) => "Share the address below with a player on your network.",
        (true, true) => "Your opponent has joined. Start when you're ready.",
        _ => "Connected. Waiting for the host to start the match.",
    };
    let mut page = heading("MATCH LOBBY", note);
    if let Some(addr) = address {
        page += &format!(r#"<div class="field">{}</div>"#, escape(addr));
    }
    let name = map.map_or("Tabletop", |m| m.name.as_str());
    let state = if let Some(n) = progress {
        if n > 0 { format!("Sending map / {n}%") } else { "Checking map...".into() }
    } else if map.is_some_and(|m| m.downloaded) {
        "Received".into()
    } else if host && map.is_some() && !ready {
        "Auto-share".into()
    } else {
        "Local".into()
    };
    page += &format!(r#"<div class="row roster"><div>{}</div><span>{state}</span></div>"#, escape(&name.chars().take(22).collect::<String>()));
    if survival {
        let level = skirmish::difficulty_name(game.difficulty);
        let factor = game.difficulty.multiplier();
        let roster = if host { format!("{players} / 4 PLAYERS") } else { "CONNECTED".into() };
        page += &format!(r#"<div class="row roster"><div>SURVIVAL</div><span>{roster}</span></div>
            <div class="row slot green"><div>SHARED HQ</div><span>DEFEND HQ</span></div>
            <div class="row slot tan"><div>{level}</div><span>{factor}x BUGS</span></div>"#);
    } else {
        let green = if host { "YOU / HOST" } else { "HOST" };
        let tan = if !host { "YOU / GUEST" } else if ready { "CONNECTED" } else { "WAITING..." };
        page += &format!(r#"<div class="row roster"><div>{}</div><span>{} / 2 PLAYERS</span></div>
            <div class="row slot green"><div>GREEN ARMY</div><span>{green}</span></div>
            <div class="row slot tan"><div>TAN ARMY</div><span>{tan}</span></div>"#,
            mode(game.count as usize).to_uppercase(), if ready { 2 } else { 1 });
    }
    if host && ready {
        page += &choice("launch", "START MATCH", "ENTER");
    } else if host {
        page += r#"<div class="choice disabled"><div>START MATCH</div><span>NEED PLAYER</span></div>"#;
    }
    page + &choice("cancel", if host { "CLOSE LOBBY" } else { "LEAVE LOBBY" }, "ESC")
}

impl Ui {
    fn sheet(&self, lobby: &Lobby, online: bool, armies: usize, settings: Settings) -> String {
        let Settings { full, stats, fps, vsync, blur, volume, mute, narrator_muted, music_muted } = settings;
        let cancel = || choice("cancel", "CANCEL", "ESC");
        match lobby {
            Lobby::Host(host, addr) => return match_lobby(host.game(), host.players(), Some(addr), host.ready(), host.map.as_ref(), host.greet.as_ref().map(|g| g.percent())),
            Lobby::Guest(link, game) => return match_lobby(*game, 2, None, true, link.map.as_ref(), None),
            Lobby::Error(e) => return heading("LOBBY CLOSED", &escape(e)) + &choice("cancel", "BACK", "ESC"),
            Lobby::Typing(addr) => {
                return heading("JOIN LOBBY", "Enter a trusted host's address. Missing maps download automatically.")
                    + &format!(r#"<div class="field">{}_</div>"#, escape(addr))
                    + &choice("connect", "CONNECT", "ENTER")
                    + &cancel();
            }
            Lobby::Joining(handshake) => {
                let progress = handshake.percent();
                let note = if progress == 0 { "Connecting and checking the host map...".into() }
                    else if progress < 100 { format!("Receiving map   /   {progress}%") }
                    else { "Checking received map...".into() };
                return heading("JOIN LOBBY", &note) + &cancel();
            }
            Lobby::Idle => {}
        }
        let mut s = match self.page {
            Page::Play => return String::new(),
            Page::Pause => {
                let mut panel = if self.title {
                    format!(
                        r#"<div class="banner"><img src="icons" rect="0 80 192 56"/><div class="logo">PLASTIC<div>BATTALION</div></div></div>
                        <div class="version">{}   /   {}</div>"#,
                        mode(armies),
                        crate::VERSION
                    )
                } else if online {
                    heading("FIELD MENU", "Multiplayer   /   The battle is still live.")
                } else {
                    heading("BATTLE PAUSED", &format!("{}   /   Solo", mode(armies)))
                };
                panel += &if self.title {
                    if armies == 0 { choice("skirmish", "SKIRMISH", "ENTER") } else { choice("resume", "PLAY SOLO", "ENTER") }
                } else {
                    choice("resume", "RESUME", "ESC")
                };
                if !online {
                    panel += &choice("battle", if self.title { "BATTLE MODE" } else { "NEW BATTLE" }, "F5 - F8");
                    panel += &choice("network", "MULTIPLAYER", "F9 / F10");
                }
                panel += &choice("settings", "SETTINGS", "DISPLAY / AUDIO");
                if self.title {
                    panel += &format!(
                        r#"<div class="row manuals">{}{}</div>"#,
                        choice("controls", "FIELD MANUAL", ""),
                        choice("workshop", "WORKSHOP", "")
                    );
                } else {
                    panel += &choice("controls", "FIELD MANUAL", "CONTROLS");
                }
                if !self.title {
                    panel += &choice("reset", "RESET CAMERA", "HOME");
                    panel += &choice("shot", "TAKE SCREENSHOT", "F12");
                }
                if online {
                    panel += &choice("leave", "LEAVE MATCH", "SOLO");
                } else {
                    panel += &choice("test", "BENCHMARK", "F3");
                }
                return panel + &choice("quit", "QUIT GAME", "");
            }
            Page::Settings => {
                let status = |v| if v { "ON" } else { "OFF" };
                let limit = if fps == 0 { "UNLIMITED".into() } else { fps.to_string() };
                heading(
                    "SETTINGS",
                    if online { "Live match   /   Changes apply immediately." } else { "Display settings apply for this session." },
                ) + &choice("vsync", "VERTICAL SYNC", &format!("F2   /   {}", status(vsync)))
                    + &choice("fps", "FRAME LIMIT", &limit)
                    + &choice("blur", "BACKGROUND BLUR", &format!("F4   /   {}", status(blur)))
                    + &choice("full", "FULLSCREEN", &format!("F11   /   {}", status(full)))
                    + &choice("stats", "PERFORMANCE STATS", &format!("F1   /   {}", status(stats)))
                    + &choice("mute", if mute { "UNMUTE ALL" } else { "MUTE ALL" }, &format!("M   /   {volume}%"))
                    + &format!(r#"<div class="row manuals">{}{}</div>"#,
                        choice("narrator", "NARRATOR", &format!("SHIFT+M / {}", status(!narrator_muted))),
                        choice("music", "MENU MUSIC", status(!music_muted)))
                    + &format!(r#"<div class="row manuals">{}{}</div>"#, choice("quieter", "-  QUIETER", ""), choice("louder", "+  LOUDER", ""))
            }
            Page::Skirmish | Page::HostMap => self.skirmish.sheet(self.title, self.page == Page::HostMap),
            Page::Battle => {
                let mut page = heading(
                    "NEW BATTLE",
                    "Start with one bulldozer and place your free HQ, or fight with a fixed army. Starting a battle replaces the current one.",
                );
                page += &choice("skirmish", "SKIRMISH", "CHOOSE MAP");
                if !self.title && armies > 0 {
                    page += &choice("new", "RESTART", &mode(armies).to_uppercase());
                }
                for (i, n) in crate::ARMIES.iter().enumerate() {
                    page += &choice(&format!("size{i}"), &format!("{n} SOLDIERS"), &format!("F{}", 5 + i));
                }
                page
            }
            Page::Network => {
                let name = self.host_map.as_ref().and_then(|p| p.file_stem()).map_or("Tabletop".into(), |s| s.to_string_lossy());
                let mode_row = if self.host_survival {
                    format!(r#"<div class="row roster"><div>SURVIVAL / 4 MAX</div><span>{} / {}x BUGS</span></div>"#,
                        skirmish::difficulty_name(self.host_difficulty), self.host_difficulty.multiplier())
                } else {
                    choice("host_size", "HOST MODE", &mode(self.host_size.unwrap_or(armies)).to_uppercase())
                };
                heading("MULTIPLAYER", &format!("Use version {} on a trusted network. Guests receive missing maps automatically.", crate::VERSION))
                    + &choice("host_map", "HOST MAP", &escape(&name.chars().take(24).collect::<String>()))
                    + &mode_row
                    + &choice("host", "HOST LOBBY", "F9")
                    + &choice("join", "JOIN LOBBY", "F10")
            }
            Page::Controls => {
                let mut page = heading(
                    "FIELD MANUAL",
                    "Use the tactical map to jump the camera. Unit cards select that figure across the battlefield.",
                );
                for (label, key) in [
                    ("Select / box select", "Click / drag"),
                    ("Add / toggle", "Shift + click or drag"),
                    ("Same figure in view", "Double-click"),
                    ("All combat units", "Ctrl + A"),
                    ("Select bulldozer / resume", "B / right-click site"),
                    ("Barracks / depot / tower / HQ / vehicles", "Z / X / C / V / N"),
                    ("Draw a wall with the bulldozer", "L / drag"),
                    ("Tower upgrades / depot vehicles", "Z, X, C / V for medic"),
                    ("Train / cancel one", "T / G   /   Shift for five"),
                    ("Rally / send trucks to plastic", "Right-click"),
                    ("Move / attack enemy", "Right-click"),
                    ("Attack ground", "Ctrl + right-click"),
                    ("Draw formation / square grid", "Ctrl / Shift + right-drag"),
                    ("Stop", "H"),
                    ("Save / recall group", "Ctrl + 1-9 / 1-9"),
                    ("Pan / faster", "WASD or arrows / Shift"),
                    ("Zoom", "Mouse wheel"),
                    ("Turn / tilt", "Q, E / R, F or middle drag"),
                    ("Reset camera", "Home"),
                    ("Big battle / return to bases", "F5 - F8 / Enter"),
                    ("Menu / cancel", "Esc"),
                ] {
                    page += &format!(r#"<div class="row help"><div>{label}</div><span>{key}</span></div>"#);
                }
                page
            }
            Page::Quit => {
                heading("QUIT GAME?", if self.title { "Return to desktop." } else { "This ends the current battle." })
                    + &choice("exit", "QUIT GAME", "")
            }
            Page::Leave => {
                heading("LEAVE MATCH?", "Disconnect and start a new solo battle.") + &choice("disconnect", "LEAVE MATCH", "")
            }
            Page::Benchmark => {
                heading(
                    "RUN BENCHMARK?",
                    "This replaces the battle with four tests, then starts a new solo battle. Results are saved in plastic-battalion-benchmark.txt.",
                ) + &choice("benchmark", "START TEST", "~28 SEC")
            }
        };
        s += &choice("back", "BACK", "ESC");
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    #[ignore = "requires a Vulkan surface"]
    fn survival_profile_preview() {
        use crate::{effects, gpu, renderer, map, window, panel, text};
        let bytes = map::load("art/sugar_siege/Sugar Siege.pbmap").unwrap();
        let (scene,geo) = map::parse(&bytes).unwrap();
        let mut b = Battle::start(0,&scene.obstacles,1,crate::GAME,77,None,scene.setup.as_ref(),sim::Difficulty::Easy);
        for [x,z] in [[23,-23],[-23,-23],[-23,23],[23,23],[32,0],[0,-32],[-32,0],[0,32]] {
            b.order(sim::Order { army:0, units:vec![0], act:sim::Act::Build {
                make:sim::Make::Tower as u8,x:x*sim::ONE,z:z*sim::ONE,
            }});
        }
        for _ in 0..1450 {
            let upgrades: Vec<_> = b.board.sites.iter().enumerate().skip(1).filter(|(_,s)|s.ready()&&s.weapon.is_none()).map(|(n,_)|n).collect();
            for n in upgrades {
                b.order(sim::Order { army:0, units:vec![], act:sim::Act::Upgrade { site:n as u16, weapon:sim::TowerWeapon::Flamethrower }});
            }
            b.skip(1);
            let swarm=b.board.swarm.as_ref().unwrap();
            if b.winner().is_some() { break; }
            if swarm.wave >= 5 && swarm.wait == 0 && swarm.units.iter().enumerate()
                .any(|(i,r)| r.boss && b.units[i].figure != sim::FALLEN)
                && swarm.units.iter().enumerate().any(|(i,r)| r.ranged && b.units[i].figure != sim::FALLEN) { break; }
        }
        b.skip(27);
        let (tower, site) = b.board.sites.iter().enumerate().skip(1).filter(|(_,s)| s.ready()).max_by_key(|(_,s)|s.rank.level).unwrap();
        let [tx,tz] = site.at.map(|x|x as f32 / sim::ONE as f32);
        assert!(site.rank.level >= 1);
        b.order(sim::Order { army:0, units:vec![], act:sim::Act::Upgrade {site:tower as u16, weapon:sim::TowerWeapon::Sniper} });
        b.skip(2);
        assert!(b.board.sites[tower].upgrade.is_some());
        let ranks = &b.board.swarm.as_ref().unwrap().units;
        let boss = ranks.iter().enumerate().find(|(i,r)|r.boss && b.units[*i].figure != sim::FALLEN).unwrap().0;
        let [ax,az] = b.place(boss);
        let win=window::Window::new(1440,900,true).unwrap();
        let size=win.pixels();
        let mut r=renderer::Renderer::new(gpu::Gpu::new(&win,false).unwrap(),false,&geo).unwrap();
        let mut ui=Ui::new(false).unwrap();
        ui.resize(size);
        ui.map_size=b.board.size;
        let mut command=Command::default();
        command.starting_groups(&b);
        let mut fx=effects::Effects::new(&scene.obstacles);
        let mut text=text::Text::new();
        for (x,z,path) in [(ax,az,"target/bug-boss.png"),(tx,tz,"target/tower-refit.png")] {
            let mut pose=crate::battle_home(&scene,0);
            pose.focus=kit::math::vec3(x,0.,z);
            pose.distance=if x==tx {89.} else {77.};
            let mut camera=Camera::new(pose);
            if x==tx {
                let [u,v,_] = camera.project(kit::math::vec3(x, 10., z), size.0 as f32/size.1 as f32).unwrap();
                let mut click=Input { press: Some(([u,v], 1)), release: Some([u,v]), ..Default::default() };
                command.update(&mut click,&mut camera,size,&mut b,&scene.obstacles,0.01);
                assert_eq!(command.picked_site(), Some(tower as u16));
            }
            fx.stand(&b,command.picked_site(),None);
            for j in 0..4 {
                text.clear(2.);
                ui.draw(&b,&command,&camera,&Lobby::Idle,0,Settings::default(),false,"").unwrap();
                panel::show(&mut text,size,&b,&command,&camera);
                r.draw(size,&scene,&b,&fx,&camera,command.marker(),&text,&ui,1.,(j==3).then_some(path)).unwrap();
            }
        }
    }

    // Run the real RmlUi document, layout, hit testing, and command path without a GPU.
    #[test]
    fn menu_and_orders() {
        let mut ui = Ui::new(true).unwrap();
        let mut battle = Battle::new(500, &[], 0, crate::GAME, crate::battle::SEED, None);
        let mut command = Command::default();
        let mut camera = Camera::new(crate::START);
        let lobby = Lobby::Idle;
        let mut fps = crate::pace::DEFAULT_FPS_LIMIT;
        ui.resize((1280, 720));
        let mut tick = |ui: &mut Ui, battle: &mut Battle, mut i: Input| {
            ui.input(&mut i, &lobby, battle, &mut command, &mut camera, &mut fps, false);
            if !ui.modal(&lobby) {
                command.update(&mut i, &mut camera, (1280, 720), battle, &[], 0.01);
            }
            ui.draw(battle, &command, &camera, &lobby, 500, Settings::default(), false, "").unwrap();
            i
        };
        let click = |ui: &mut Ui, x: f32, y: f32| {
            assert!(ui.pointer([x, y], 1));
            assert!(ui.pointer([x, y], 2));
        };
        tick(&mut ui, &mut battle, Input::default());
        assert!(ui.modal(&lobby));
        click(&mut ui, 0.5, 0.41);
        tick(&mut ui, &mut battle, Input::default());
        assert!(!ui.modal(&lobby));
        assert!(!ui.pointer([0.5, 0.5], 0));
        click(&mut ui, 0.032, 0.938);
        tick(&mut ui, &mut battle, Input::default());
        assert!(battle.count() > 0);
        assert!(battle.picked().iter().all(|&n| battle.units[n as usize].figure & 15 == 0));
        let rifles = battle.picked();
        click(&mut ui, 0.959, 0.267);
        tick(&mut ui, &mut battle, Input::default());
        click(&mut ui, 0.814, 0.318);
        assert_eq!(tick(&mut ui, &mut battle, Input::default()).group, Some((0, true)));
        click(&mut ui, 0.097, 0.922);
        tick(&mut ui, &mut battle, Input::default());
        assert_ne!(battle.picked(), rifles);
        click(&mut ui, 0.814, 0.318);
        tick(&mut ui, &mut battle, Input::default());
        assert_eq!(battle.picked(), rifles);
        click(&mut ui, 0.256, 0.922);
        tick(&mut ui, &mut battle, Input::default());
        let i = tick(&mut ui, &mut battle, Input { press: Some(([0.5, 0.5], 1)), ..Default::default() });
        assert!(i.hunt && i.send.is_some() && i.press.is_none());
        let i = tick(&mut ui, &mut battle, Input { cancel: true, ..Default::default() });
        assert!(!i.quit && !i.cancel && ui.modal(&lobby));
        click(&mut ui, 0.5, 0.48);
        tick(&mut ui, &mut battle, Input::default());
        assert!(ui.page == Page::Settings);
        click(&mut ui, 0.5, 0.29);
        let i = tick(&mut ui, &mut battle, Input { everyone: true, ..Default::default() });
        assert!(i.vsync && !i.everyone);
        click(&mut ui, 0.5, 0.62);
        let i = tick(&mut ui, &mut battle, Input::default());
        assert!(i.mute && i.ui_click);
        click(&mut ui, 0.42, 0.69);
        let i = tick(&mut ui, &mut battle, Input::default());
        assert!(i.mute_narrator && !i.mute && i.ui_click);
        click(&mut ui, 0.58, 0.69);
        let i = tick(&mut ui, &mut battle, Input::default());
        assert!(i.mute_music && !i.mute && i.ui_click);
        for (x, steps) in [(0.42, -1), (0.58, 1)] {
            click(&mut ui, x, 0.77);
            let i = tick(&mut ui, &mut battle, Input::default());
            assert_eq!(i.volume, steps);
        }
        for _ in 0..2 {
            tick(&mut ui, &mut battle, Input { cancel: true, ..Default::default() });
        }
        assert!(!ui.modal(&lobby));
        assert!(ui.sheet(&lobby, true, 500, Settings::default()).is_empty());
        // Exercise a full, two-row roster, including both recoil and specialist flags.
        let player = battle.units.iter().enumerate().filter(|(_, u)| u.army & 127 == battle.side).map(|(i, _)| i).take(16).collect::<Vec<_>>();
        for (&i, figure) in player.iter().zip([0, 1, 9, 10, 11, 12, 13, 14, 128, 129, 130, 131, 132, 133, 134, 151]) {
            battle.units[i].figure = figure;
        }
        battle.choose(&[], false);
        tick(&mut ui, &mut battle, Input::default());
        click(&mut ui, 0.032, 0.938);
        tick(&mut ui, &mut battle, Input::default());
        assert_eq!(battle.picked(), vec![player[8] as u16]);
        click(&mut ui, 0.442, 0.922);
        tick(&mut ui, &mut battle, Input { shift: true, ..Default::default() });
        assert_eq!(battle.picked(), vec![player[8] as u16, player[15] as u16]);
        ui.page = Page::Pause;
        let menu = ui.sheet(&lobby, true, 500, Settings::default());
        assert!(menu.contains("still live") && menu.contains("LEAVE MATCH") && !menu.contains("BENCHMARK"));

        // Opening or cancelling the selector leaves the current battle untouched.
        let mut solo = Battle::new(0, &[], 0, crate::GAME, crate::battle::SEED, None);
        ui.title = true;
        ui.page = Page::Pause;
        let open = tick(&mut ui, &mut solo, Input { again: true, ..Default::default() });
        assert!(ui.page == Page::Skirmish && !open.skirmish && !open.again);
        assert_eq!(ui.skirmish.path(), None);
        assert!(!ui.skirmish.sheet(true, false).contains("difficulty0"));
        ui.skirmish.browse("missing-map-for-ui-test.pbmap".into());
        let bad = tick(&mut ui, &mut solo, Input { again: true, ..Default::default() });
        assert!(!bad.skirmish && ui.skirmish.error.is_some());
        tick(&mut ui, &mut solo, Input { cancel: true, ..Default::default() });
        assert!(ui.page == Page::Pause && ui.title);
        tick(&mut ui, &mut solo, Input { again: true, ..Default::default() });
        let start = tick(&mut ui, &mut solo, Input { again: true, ..Default::default() });
        assert!(start.skirmish && ui.skirmish.error.is_none() && solo.board.sites.is_empty());

        ui.network_menu(0);
        tick(&mut ui, &mut solo, Input::default());
        click(&mut ui, 0.50, 0.445);
        tick(&mut ui, &mut solo, Input::default());
        assert!(ui.page == Page::HostMap);
        let yard = std::env::var_os("PB_TEST_YARD").map(std::path::PathBuf::from);
        if let Some(path) = &yard { ui.skirmish.browse(path.clone()); }
        let apply = tick(&mut ui, &mut solo, Input { again: true, ..Default::default() });
        assert!(ui.page == Page::Network && !apply.skirmish && !apply.host);
        assert_eq!(ui.host_map, yard);
        assert_eq!(ui.skirmish.active, None);

        ui.page = Page::HostMap;
        ui.skirmish.browse("art/sugar_siege/Sugar Siege.pbmap".into());
        let sheet = ui.skirmish.sheet(false, true);
        assert!(sheet.contains("8 bug nests"));
        assert_eq!(ui.skirmish.difficulty, sim::Difficulty::Easy);
        assert_eq!(sheet.matches("class=\"key active\"").count(), 1);
        assert_eq!(sheet.matches("x BUGS").count(), 4);
        // Hit the Hard button in the rendered host selector. Adjust for the
        // number of map navigation rows, which varies with installed maps.
        tick(&mut ui, &mut solo, Input::default());
        let rows = sheet.matches("class=\"choice ").count();
        click(&mut ui, 0.54, 0.5 - (rows as f32 - 4.) / 30.);
        tick(&mut ui, &mut solo, Input::default());
        assert_eq!(ui.skirmish.difficulty, sim::Difficulty::Hard);
        tick(&mut ui, &mut solo, Input { again: true, ..Default::default() });
        let network = ui.sheet(&lobby, false, 0, Settings::default());
        assert!(network.contains("SURVIVAL / 4 MAX") && network.contains("HARD / 4x BUGS"));

        // Exercise the base HUD in the same context (RmlUi has process-wide state).
        ui.resume();
        let scene = crate::scene::Scene::arena();
        let mut battle = Battle::new(0, &scene.obstacles, 0, crate::GAME, crate::battle::SEED, None);
        let mut camera = Camera::new(crate::home_pose(0, crate::scene::HOME));
        let mut command = Command::default();
        let size = (1600, 900);
        ui.resize(size);
        let mut tick = |ui: &mut Ui, battle: &mut Battle, mut i: Input| {
            ui.input(&mut i, &lobby, battle, &mut command, &mut camera, &mut fps, false);
            command.update(&mut i, &mut camera, size, battle, &scene.obstacles, 0.01);
            ui.draw(battle, &command, &camera, &lobby, 0, Settings::default(), false, "").unwrap();
            i
        };
        let select = |at| Input { press: Some((at, 1)), release: Some(at), ..Default::default() };
        tick(&mut ui, &mut battle, Input::default());
        assert_eq!(battle.board.count, [1, 1]);
        assert!(battle.board.sites.is_empty() && battle.selected_builder().is_some());
        click(&mut ui, 0.06, 0.91);
        assert_eq!(tick(&mut ui, &mut battle, Input::default()).menu, Some(3));
        tick(&mut ui, &mut battle, select([0.405, 0.52]));
        battle.skip(52);
        assert!(battle.board.sites[0].ready());
        assert_eq!(battle.selected_builder(), Some(0));
        tick(&mut ui, &mut battle, Input::default());
        click(&mut ui, 0.032, 0.745);
        assert!(tick(&mut ui, &mut battle, Input::default()).builder);
        assert_eq!(battle.board.builder[0], Some(0));
        tick(&mut ui, &mut battle, select([0.39, 0.46]));
        assert!(ui.cache[&("works", false)].contains(r#"<img src="icons" rect="0 232 48 48"/>"#));
        click(&mut ui, 0.158, 0.939);
        assert!(tick(&mut ui, &mut battle, Input::default()).train);
        battle.skip(1);
        tick(&mut ui, &mut battle, Input::default());
        assert_eq!(battle.board.sites[0].queue, 1);
        assert!(ui.pointer([0.26, 0.92], 1));
        battle.skip(1);
        tick(&mut ui, &mut battle, Input::default());
        assert!(ui.pointer([0.26, 0.92], 2));
        assert!(tick(&mut ui, &mut battle, Input::default()).undo);
        battle.skip(1);
        assert_eq!(battle.board.sites[0].queue, 0);
        tick(&mut ui, &mut battle, Input { send: Some([0.5, 0.38]), ..Default::default() });
        battle.skip(1);
        assert!(battle.board.sites[0].rally.is_some());
        click(&mut ui, 0.176, 0.92);
        assert!(tick(&mut ui, &mut battle, Input::default()).train);
        battle.skip(8);
        tick(&mut ui, &mut battle, Input::default());
        click(&mut ui, 0.097, 0.798);
        tick(&mut ui, &mut battle, Input::default());
        assert!(battle.count() > 0 && battle.picked().iter().all(|&u| battle.truck(u as usize)));
        // An order aimed at the tactical map uses world coordinates.
        click(&mut ui, 0.209, 0.922);
        tick(&mut ui, &mut battle, Input::default());
        click(&mut ui, 0.92, 0.16);
        let i = tick(&mut ui, &mut battle, Input::default());
        assert!(i.map_order.is_some() && i.send.is_none() && !i.hunt);
        click(&mut ui, 0.256, 0.922);
        assert!(tick(&mut ui, &mut battle, Input::default()).gather);
        // Construction is inaccessible to trucks, including via keyboard.
        tick(&mut ui, &mut battle, Input { menu: Some(0), ..Default::default() });
        assert_eq!(ui.cache[&("works", true)], "hidden");
        let view = Camera::new(crate::home_pose(0, crate::scene::HOME));
        let [x, z] = battle.place(battle.board.builder[0].unwrap() as usize);
        let [u, v, _] = view.project(kit::math::vec3(x, 2.2, z), 16. / 9.).unwrap();
        tick(&mut ui, &mut battle, select([u, v]));
        assert!(battle.selected_builder().is_some());
        tick(&mut ui, &mut battle, Input { everyone: true, ..Default::default() });
        assert!(battle.selected_builder().is_none());
        click(&mut ui, 0.032, 0.938);
        tick(&mut ui, &mut battle, Input::default());
        assert!(battle.selected_builder().is_some());
        click(&mut ui, 0.06, 0.91);
        tick(&mut ui, &mut battle, Input::default());
        tick(&mut ui, &mut battle, select([0.70, 0.72]));
        battle.skip(3);
        tick(&mut ui, &mut battle, Input { halt: true, ..Default::default() });
        battle.skip(1);
        assert!(battle.board.project[0].is_none());
        tick(&mut ui, &mut battle, Input::default());
        click(&mut ui, 0.256, 0.735);
        assert!(tick(&mut ui, &mut battle, Input::default()).work);
        battle.skip(21);
        let barracks = battle.board.sites.iter().position(|s| s.army == 0 && s.make == sim::Make::Barracks && s.ready()).unwrap();
        let [x, z] = battle.board.sites[barracks].at.map(|v| v as f32 / sim::ONE as f32);
        let [u, v, _] = view.project(kit::math::vec3(x, 4., z), 16. / 9.).unwrap();
        tick(&mut ui, &mut battle, select([u, v]));
        let menu = &ui.cache[&("works", false)];
        assert_eq!(menu.matches(r#"<img src="armor""#).count(), sim::Kind::SPECIALISTS.len());
        assert!(menu.contains(r#"<img src="icons" rect="0 0 48 48"/>"#));
        click(&mut ui, 0.529, 0.902);
        assert_eq!(tick(&mut ui, &mut battle, Input::default()).recruit, Some(sim::Kind::Mortar));
        battle.skip(1);
        assert_eq!(battle.board.sites[barracks].production(), &[sim::Kind::Mortar]);
        battle.skip(8);
        assert!(battle.units.iter().any(|u| u.army & 1 == 0 && u.specialist() == Some(sim::Kind::Mortar)));

        // Dragging previews the full line. Only releasing orders construction.
        let mut battle = Battle::new(0, &scene.obstacles, 0, crate::GAME, crate::battle::SEED, None);
        battle.order(sim::Order { army: 0, units: vec![0], act: sim::Act::Build { make: 0, x: -118 * sim::ONE, z: 36 * sim::ONE } });
        battle.skip(52);
        tick(&mut ui, &mut battle, Input { builder: true, ..Default::default() });
        // All six defenses are directly clickable above the original blueprints.
        for n in 0..6 {
            click(&mut ui, 0.05 + 0.075 * n as f32, 0.85);
            assert_eq!(tick(&mut ui, &mut battle, Input::default()).menu, Some(n + 6));
        }
        click(&mut ui, 0.43, 0.92);
        assert_eq!(tick(&mut ui, &mut battle, Input::default()).menu, Some(5));
        let initial = battle.board.sites.len();
        tick(&mut ui, &mut battle, Input { press: Some(([0.65, 0.36], 1)), ..Default::default() });
        tick(&mut ui, &mut battle, Input { mouse: Some([0.65, 0.64]), ..Default::default() });
        battle.skip(1);
        assert_eq!(initial, battle.board.sites.len());
        tick(&mut ui, &mut battle, Input { release: Some([0.65, 0.64]), ..Default::default() });
        battle.skip(34);
        let segments: Vec<_> = battle.board.sites.iter().filter(|s| s.make == sim::Make::Wall).collect();
        assert!(segments.len() >= 4 && segments.iter().all(|s| s.ready()));
        assert!(battle.selected_builder().is_some());

        // Exercise the tower panel in the same RmlUi context, including real button hit tests.
        let mut battle = Battle::new(0, &scene.obstacles, 0, crate::GAME, crate::battle::SEED, None);
        battle.order(sim::Order { army: 0, units: vec![0], act: sim::Act::Build { make: 0, x: -118 * sim::ONE, z: 36 * sim::ONE } });
        battle.skip(52);
        battle.order(sim::Order { army: 0, units: vec![], act: sim::Act::Train { site: 0 } });
        battle.order(sim::Order {
            army: 0,
            units: vec![battle.board.builder[0].unwrap()],
            act: sim::Act::Build { make: sim::Make::Tower as u8, x: -84 * sim::ONE, z: 36 * sim::ONE },
        });
        battle.skip(55);
        let tower = battle.board.sites.iter().find(|s| s.army == 0 && s.make == sim::Make::Tower).unwrap();
        assert!(tower.ready());
        let view = Camera::new(crate::home_pose(0, crate::scene::HOME));
        let [x, y, _] = view.project(kit::math::vec3(-84., 12., 36.), 16. / 9.).unwrap();
        tick(&mut ui, &mut battle, select([x, y]));
        for (n, weapon) in sim::TowerWeapon::ALL.into_iter().enumerate() {
            click(&mut ui, 0.06 + 0.086 * n as f32, 0.92);
            assert_eq!(tick(&mut ui, &mut battle, Input::default()).menu, Some(n));
            battle.skip(1);
            tick(&mut ui, &mut battle, Input::default());
            assert_eq!(battle.board.sites.iter().find(|s| s.army == 0 && s.make == sim::Make::Tower).unwrap().upgrade, Some(weapon));
            assert!(ui.cache[&("works", false)].contains("FITTING"));
            battle.skip(4);
            tick(&mut ui, &mut battle, Input::default());
            assert_eq!(battle.board.sites.iter().find(|s| s.army == 0 && s.make == sim::Make::Tower).unwrap().weapon, Some(weapon));
        }

        // Keep enemy fire away while testing all four vehicle portraits after production.
        let mut isolated = scene.obstacles.clone();
        isolated.push(sim::Obstacle::Rect { x: 0, z: 0, half_x: 4 * sim::ONE, half_z: 150 * sim::ONE, cos: sim::ONE, sin: 0 });
        let mut battle = Battle::new(0, &isolated, 0, crate::GAME, crate::battle::SEED, None);
        battle.order(sim::Order { army: 0, units: vec![0], act: sim::Act::Build { make: 0, x: -118 * sim::ONE, z: 36 * sim::ONE } });
        battle.skip(52);
        battle.order(sim::Order { army: 0, units: vec![], act: sim::Act::Train { site: 0 } });
        tick(&mut ui, &mut battle, Input { builder: true, ..Default::default() });
        click(&mut ui, 0.36, 0.92);
        assert_eq!(tick(&mut ui, &mut battle, Input::default()).menu, Some(4));
        let [x, y, _] = view.project(kit::math::vec3(-84., 0., 36.), 16. / 9.).unwrap();
        tick(&mut ui, &mut battle, select([x, y]));
        battle.skip(100);
        let depot = battle.board.sites.iter().position(|s| s.army == 0 && s.make == sim::Make::VehicleDepot).unwrap();
        assert!(battle.board.sites[depot].ready());
        let [x, y, _] = view.project(kit::math::vec3(-84., 5., 36.), 16. / 9.).unwrap();
        tick(&mut ui, &mut battle, select([x, y]));
        assert_eq!(ui.cache[&("works", false)].matches(r#"<img src="armor""#).count(), sim::Kind::ARMOR.len());
        for (n, kind) in sim::Kind::ARMOR.into_iter().enumerate() {
            click(&mut ui, 0.052 + n as f32 * 0.078, 0.902);
            assert_eq!(tick(&mut ui, &mut battle, Input::default()).menu, Some(n));
            battle.skip(1);
            tick(&mut ui, &mut battle, Input::default());
            assert_eq!(battle.board.sites[depot].production().last(), Some(&kind));
        }
        battle.skip(52);
        tick(&mut ui, &mut battle, Input { everyone: true, ..Default::default() });
        assert_eq!(battle.count(), 4);
        assert!(battle.picked().into_iter().all(|u| battle.armor(u as usize).is_some()));
        let medic = battle.picked().into_iter().find(|&u| battle.armor(u as usize) == Some(sim::Kind::Medic)).unwrap();
        click(&mut ui, 0.212, 0.922);
        tick(&mut ui, &mut battle, Input::default());
        assert_eq!(battle.count(), 1);
        assert_eq!(battle.armor(battle.picked()[0] as usize), Some(sim::Kind::Tank));
        click(&mut ui, 0.327, 0.922);
        tick(&mut ui, &mut battle, Input::default());
        assert_eq!(battle.picked(), vec![medic]);
        assert!(battle.medics_selected());
    }
}
