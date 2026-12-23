use super::{choice, escape, heading};
use crate::{map, scene};
use std::fmt::Write;
use std::path::{Path, PathBuf};

const PER_PAGE: usize = 4;

#[derive(Default)]
pub struct Skirmish {
    pub active: Option<PathBuf>,
    pub error: Option<String>,
    maps: Vec<PathBuf>,
    selected: usize,
    preview: String,
    pub survival: bool,
    pub difficulty: sim::Difficulty,
}

pub(super) fn difficulty_name(level: sim::Difficulty) -> &'static str {
    use sim::Difficulty::*;
    match level {
        Easy => "EASY",
        Medium => "MEDIUM",
        Hard => "HARD",
        Impossible => "IMPOSSIBLE",
    }
}

impl Skirmish {
    pub fn open(&mut self, path: Option<PathBuf>) {
        self.maps = map::discover();
        if let Some(path) = path {
            self.browse(path);
        } else {
            self.select(0);
        }
    }

    pub fn browse(&mut self, path: PathBuf) {
        let index = self.maps.iter().position(|p| *p == path).unwrap_or_else(|| {
            self.maps.push(path);
            self.maps.len() - 1
        });
        self.select(index + 1);
    }

    // Index zero is the built-in tabletop.
    pub fn path(&self) -> Option<&Path> {
        self.selected.checked_sub(1).map(|n| self.maps[n].as_path())
    }

    fn name(&self, index: usize) -> String {
        if index == 0 { return "Tabletop".into(); }
        let name = self.maps[index - 1].file_stem().unwrap_or_default().to_string_lossy();
        escape(&name.chars().take(32).collect::<String>())
    }

    pub fn select(&mut self, index: usize) {
        if index > self.maps.len() { return; }
        self.selected = index;
        self.error = None;
        self.survival = false;
        self.preview = match self.path() {
            None => preview(&scene::Scene::arena()),
            Some(path) => match map::load(path).and_then(|data| map::parse(&data).map(|(scene, _)| scene)) {
                Ok(scene) => {
                    self.survival = scene.setup.as_ref().is_some_and(|s| s.survival.is_some());
                    preview(&scene)
                }
                Err(e) => {
                    self.error = Some(e);
                    String::new()
                }
            },
        };
    }

    pub fn sheet(&self, title: bool, hosting: bool) -> String {
        let note = if self.survival { "Difficulty changes the number of bugs per wave." }
            else if hosting { "Guests automatically receive the selected map if needed." }
            else if title { "Choose a battlefield for a solo match." }
            else { "Starting a skirmish replaces the current battle." };
        let mut page = heading(if hosting { "HOST MAP" } else { "SKIRMISH" }, note);
        if let Some(e) = &self.error {
            write!(page, r#"<div class="maperror">{}<br/>{}</div>"#, self.name(self.selected), escape(&e.chars().take(110).collect::<String>())).unwrap();
        } else {
            page += &self.preview;
        }
        if self.survival {
            page += r#"<div class="row difficulty">"#;
            for level in sim::Difficulty::ALL {
                let active = if level == self.difficulty { "active" } else { "" };
                write!(page, r#"<div class="key {active}" action="difficulty{}"><div>{}</div><span>{}x BUGS</span></div>"#,
                    level as u8, difficulty_name(level), level.multiplier()).unwrap();
            }
            page += "</div>";
        }
        let first = self.selected / PER_PAGE * PER_PAGE;
        for n in first..(first + PER_PAGE).min(self.maps.len() + 1) {
            let (class, hint) = if n == self.selected { ("selected", "SELECTED") }
                else if n == 0 { ("", "BUILT-IN") } else { ("", "WORKSHOP") };
            write!(page, r#"<div class="choice mapname {class}" action="map{n}"><div>{}</div><span>{hint}</span></div>"#, self.name(n)).unwrap();
        }
        if self.maps.len() >= PER_PAGE {
            let next = if first + PER_PAGE > self.maps.len() { 0 } else { first + PER_PAGE };
            page += &choice(&format!("map{next}"), "MORE MAPS", &format!("{} / {}", 1 + first / PER_PAGE, 1 + self.maps.len() / PER_PAGE));
        }
        page += &choice("browse", "BROWSE MAPS", ".pbmap");
        if self.error.is_none() {
            page += &choice("start", if hosting { "USE MAP" } else { "START SKIRMISH" }, "ENTER");
        }
        page
    }
}

// Rasterize the collision layout once per selection. Each horizontal run is one rectangle.
fn preview(scene: &scene::Scene) -> String {
    let setup = scene.setup.as_ref();
    let size = setup.map(|s| s.size).unwrap_or_default();
    let homes = setup.map_or([scene::HOME, scene::HOME.map(|v| -v)], |s| s.homes);
    let piles = setup.map_or_else(scene::heaps, |s| s.piles.clone());
    let mut html = String::from(r#"<div class="row briefing"><div class="terrain">"#);
    let mut rect = |x, y, w, h, colour: &str| {
        write!(html, r#"<div style="position:absolute;left:{x}px;top:{y}px;width:{w}px;height:{h}px;background-color:#{colour};"></div>"#).unwrap();
    };
    let unit = 5 * size.scale() * sim::ONE;
    for y in 0..36 {
        let mut start = 0;
        for x in 0..=60 {
            let blocked = x < 60 && scene.obstacles.iter().any(|o|
                o.covers((x - 30) * unit + unit / 2, (y - 18) * unit + unit / 2, unit / 4));
            if !blocked {
                if start < x { rect(start * 4, y * 4, (x - start) * 4, 4, "556c56"); }
                start = x + 1;
            }
        }
    }
    for i in 1..10 { rect(24 * i, 0, 1, 144, "395747"); }
    for i in 1..6 { rect(0, 24 * i, 240, 1, "395747"); }
    let mut mark = |[x, z]: [i32; 2], r, colour| {
        let (x, y) = (120 + x * 4 / unit, 72 + z * 4 / unit);
        rect(x - r - 1, y - r - 1, 2 * r + 2, 2 * r + 2, "091916");
        rect(x - r, y - r, 2 * r, 2 * r, colour);
    };
    for &at in &piles { mark(at, 3, "42dcff"); }
    if let Some(arena) = setup.and_then(|s| s.survival) {
        for at in arena.pads { mark(at, 3, "94f64d"); }
        for at in arena.nests { mark(at, 4, "ff704c"); }
        write!(html, r#"</div><div class="legend">SURVIVAL<div class="green">1-4 / Shared HQ</div><div class="tan">8 bug nests</div><div class="resources">Endless waves</div></div></div>"#).unwrap();
        return html;
    }
    mark(homes[0], 5, "94f64d");
    mark(homes[1], 5, "ff983c");
    write!(html, r#"</div><div class="legend">{} x {} cm<div class="green">Green / You</div><div class="tan">Tan / Computer</div><div class="resources">{} brick piles</div></div></div>"#,
        size.x() * 2, size.z() * 2, piles.len()).unwrap();
    html
}
