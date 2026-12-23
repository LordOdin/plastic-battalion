use super::*;
use glam::{Mat4, Vec3Swizzles};
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sel {
    Obj(usize),
    Block(usize),
    Mark(usize),
    Area(usize),
}
use Sel::*;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab {
    Scene,
    Collision,
    Pins,
    Nav,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool {
    Select,
    Move,
    Rotate,
    Scale,
    Walk,
    Cut,
    Danger,
    Green,
    Tan,
    Pile,
    Probe,
}
#[derive(Clone)]
pub struct Snapshot {
    pub doc: Project,
    pub selected: Option<Sel>,
    pub serial: u64,
}
pub struct Editor {
    pub capture_playtest: Option<PathBuf>,
    pub doc: Project,
    pub file: Option<PathBuf>,
    pub library: Library,
    pub objects: Vec<Object>,
    pub nav: Nav,
    pub selected: Option<Sel>,
    pub tab: Tab,
    pub tool: Tool,
    pub open: HashSet<(usize, String)>,
    pub filter: String,
    pub page: usize,
    pub undo: Vec<Snapshot>,
    pub redo: Vec<Snapshot>,
    serial: u64,
    saved: u64,
    next: u64,
    pub grid: bool,
    pub overlay: bool,
    pub snap: bool,
    pub cells: bool,
    pub triangles: bool,
    pub route: bool,
    pub drawing: Vec<Vec2>,
    pub probe: Vec<Vec2>,
    pub field: Option<(String, String)>,
    pub pending: Option<String>,
    pub status: String,
    pub refresh: bool,
    pub quit: bool,
    pub view: View,
    pub drag: Option<Drag>,
    pub mouse: Vec2,
    pub chunks: Vec<Vec<u8>>,
    pub look: Vec3,
    pub staged: bool,
    pub preview: Option<(usize, usize)>,
    pub patch: Option<usize>,
}
pub fn extension_or(mut p: PathBuf, ext: &str) -> Res<PathBuf> {
    if p.extension().is_none() {
        p.set_extension(ext);
    }
    if extension(&p) != ext {
        return Err(format!("Use a .{ext} filename"));
    }
    Ok(p)
}
impl Editor {
    pub fn new() -> Self {
        Self {
            capture_playtest: None,
            doc: Project::empty(),
            file: None,
            library: Library::default(),
            objects: vec![],
            nav: Nav::default(),
            selected: None,
            tab: Tab::Scene,
            tool: Tool::Select,
            open: HashSet::new(),
            filter: String::new(),
            page: 0,
            undo: vec![],
            redo: vec![],
            serial: 0,
            saved: 0,
            next: 1,
            grid: false,
            overlay: false,
            snap: true,
            cells: false,
            triangles: false,
            route: true,
            drawing: vec![],
            probe: vec![],
            field: None,
            pending: None,
            status: "Ready".into(),
            refresh: true,
            quit: false,
            view: View::new(),
            drag: None,
            mouse: Vec2::ZERO,
            chunks: vec![],
            look: Vec3::ZERO,
            staged: false,
            preview: None,
            patch: None,
        }
    }
    pub fn load(&mut self, file: Option<PathBuf>) -> Res<()> {
        let doc = if let Some(f) = &file { Project::read(f)? } else { Project::empty() };
        let objects = self.library.load(&doc, None)?;
        self.doc = doc;
        self.objects = objects;
        self.file = file;
        self.selected = None;
        self.open.clear();
        self.filter.clear();
        self.page = 0;
        self.undo.clear();
        self.redo.clear();
        self.saved = 0;
        self.serial = 0;
        if !self.objects.is_empty() {
            self.open.insert(self.key(0));
            if self.objects.len() > 1 {
                self.open.insert(self.key(1));
            }
        }
        self.tab = Tab::Scene;
        self.tool = Tool::Select;
        self.drawing.clear();
        self.probe.clear();
        self.refresh = true;
        self.view.home(self.doc.scale);
        self.rebake();
        self.status = format!("{} objects loaded", self.objects.len());
        Ok(())
    }
    pub fn rebake(&mut self) {
        self.nav = Nav::build(&self.doc);
        if self.probe.len() == 2 {
            self.nav.route = self.nav.path(self.probe[0], self.probe[1])
        }
    }
    pub fn rebuild(&mut self) -> Res<()> {
        self.objects = self.library.load(&self.doc, None)?;
        self.refresh = true;
        self.rebake();
        Ok(())
    }
    fn snapshot(&self) -> Snapshot {
        Snapshot { doc: self.doc.clone(), selected: self.selected, serial: self.serial }
    }
    pub fn remember(&mut self) {
        self.undo.push(self.snapshot());
        if self.undo.len() > 80 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.serial = self.next;
        self.next += 1;
    }
    pub fn dirty(&self) -> bool {
        self.serial != self.saved
    }
    pub(super) fn history(&mut self, redo: bool) -> Res<()> {
        let old = self.snapshot();
        let Some(s) = (if redo { self.redo.pop() } else { self.undo.pop() }) else { return Ok(()) };
        if redo {
            self.undo.push(old)
        } else {
            self.redo.push(old)
        }
        self.doc = s.doc;
        self.serial = s.serial;
        self.selected = s.selected;
        self.drag = None;
        self.drawing.clear();
        self.rebuild()
    }
    pub fn choose(&mut self, sel: Option<Sel>) {
        self.selected = sel;
        self.field = None;
        if let Some(Obj(i)) = sel {
            let mut p = self.objects[i].node.parent;
            while let Some(n) = p {
                self.open.insert(self.key(n));
                p = self.objects[n].node.parent;
            }
        }
        if let Some(at) = self.rows().iter().position(|&x| Some(x) == sel) {
            self.page = at / self.per_page()
        }
    }
    pub fn key(&self, i: usize) -> (usize, String) {
        let o = &self.objects[i];
        (o.asset, o.node.id.clone())
    }
    pub fn name(&self, s: Sel) -> &str {
        match s {
            Obj(i) => &self.objects[i].node.edit.name,
            Block(i) => &self.doc.blocks[i].name,
            Mark(i) => &self.doc.markers[i].name,
            Area(i) => &self.doc.areas[i].name,
        }
    }
    pub fn per_page(&self) -> usize {
        ((self.view.size.y - if self.tab == Tab::Nav { 657. } else { 481. }) / 31.).floor().max(3.) as usize
    }
    pub fn rows(&self) -> Vec<Sel> {
        let mut rows = vec![];
        let f = self.filter.to_lowercase();
        match self.tab {
            Tab::Scene => {
                let mut skip = usize::MAX;
                for (i, o) in self.objects.iter().enumerate() {
                    if f.is_empty() && o.depth > skip {
                        continue;
                    }
                    skip = if self.open.contains(&self.key(i)) { usize::MAX } else { o.depth };
                    rows.push(Obj(i))
                }
            }
            Tab::Collision => rows.extend((0..self.doc.blocks.len()).map(Block)),
            Tab::Pins => rows.extend((0..self.doc.markers.len()).map(Mark)),
            Tab::Nav => {
                rows.extend((0..self.doc.areas.len()).map(Area));
                rows.extend((0..self.doc.markers.len()).map(Mark))
            }
        }
        if !f.is_empty() {
            rows.retain(|&s| self.name(s).to_lowercase().contains(&f));
        }
        rows
    }
    pub fn bounds(&self, s: Sel) -> Bounds {
        let mut b = Bounds::default();
        match s {
            Obj(i) => return self.objects[i].bounds,
            Mark(i) => {
                let m = &self.doc.markers[i];
                let v = Vec3::new(m.x, 0., m.z);
                let r = match m.kind.as_str() {
                    "pile" => 5.,
                    "green" | "tan" => SPAWN_RADIUS,
                    _ => 1.,
                };
                b.add(v - Vec3::new(r, 0., r));
                b.add(v + Vec3::new(r, if r == SPAWN_RADIUS { 4. } else { 8. }, r))
            }
            Block(i) => {
                let z = &self.doc.blocks[i];
                let v = Vec3::new(z.x, 0., z.z);
                let d = Vec3::new(z.width * 0.5, 1., z.depth * 0.5);
                b.add(v - d);
                b.add(v + d)
            }
            Area(i) => {
                for p in &self.doc.areas[i].points {
                    b.add(flat(*p))
                }
            }
        }
        b
    }
    pub fn commit(&mut self, i: usize) {
        let o = &self.objects[i];
        self.doc.assets[o.asset].edits.insert(o.node.id.clone(), o.node.edit.clone());
        update(&mut self.objects);
        self.refresh = true;
    }
    pub(super) fn duplicate(&mut self) -> Res<()> {
        let Some(sel) = self.selected else { return Ok(()) };
        if let Mark(i) = sel
            && matches!(self.doc.markers[i].kind.as_str(), "green" | "tan")
        {
            return Err("Each team has one bulldozer spawn".into());
        }
        self.remember();
        let new = match sel {
            Obj(i) => {
                let o = &self.objects[i];
                let asset = &mut self.doc.assets[o.asset];
                let a = o.asset;
                let (a, id) = if o.node.id == "0" {
                    let mut copy = asset.clone();
                    let mut e = o.node.edit.clone();
                    e.p.x += 5.;
                    e.name += " copy";
                    copy.edits.insert("0".into(), e);
                    self.doc.assets.push(copy);
                    (self.doc.assets.len() - 1, "0".into())
                } else {
                    let root = self.objects.iter().find(|x| x.asset == a).unwrap();
                    let mut e = Edit::from_matrix(&format!("{} copy", o.node.edit.name), root.world.inverse() * o.world);
                    e.p.x += 5.;
                    e.paint = o.paint.clone();
                    let id = format!("d{}", asset.copies.len());
                    asset.copies.push(CopyNode { id: id.clone(), from: o.node.id.clone() });
                    asset.edits.insert(id.clone(), e);
                    (a, id)
                };
                self.rebuild()?;
                Obj(self.objects.iter().position(|o| o.asset == a && o.node.id == id).ok_or("Copy unavailable")?)
            }
            Block(i) => {
                let mut b = self.doc.blocks[i].clone();
                b.x += 5.;
                b.name += " copy";
                self.doc.blocks.push(b);
                Block(self.doc.blocks.len() - 1)
            }
            Mark(i) => {
                let mut m = self.doc.markers[i].clone();
                m.x += 12.;
                m.name += " copy";
                self.doc.markers.push(m);
                Mark(self.doc.markers.len() - 1)
            }
            Area(i) => {
                let mut a = self.doc.areas[i].clone();
                for v in &mut a.points {
                    v.x += 5.
                }
                a.name += " copy";
                self.doc.areas.push(a);
                Area(self.doc.areas.len() - 1)
            }
        };
        self.choose(Some(new));
        self.tool = Tool::Move;
        self.rebake();
        Ok(())
    }
    fn remove(&mut self) -> Res<()> {
        let Some(s) = self.selected else { return Ok(()) };
        self.remember();
        self.selected = None;
        match s {
            Obj(i) => {
                let o = &self.objects[i];
                if o.node.parent.is_none() {
                    self.doc.assets.remove(o.asset);
                    self.open.clear();
                    self.rebuild()?
                } else {
                    self.objects[i].node.edit.hidden = true;
                    self.commit(i)
                }
            }
            Block(i) => {
                self.doc.blocks.remove(i);
            }
            Mark(i) => {
                self.doc.markers.remove(i);
            }
            Area(i) => {
                self.doc.areas.remove(i);
            }
        }
        self.page = 0;
        self.rebake();
        Ok(())
    }
    pub fn switch(&mut self, t: Tab) {
        self.tab = t;
        self.filter.clear();
        self.page = 0;
        self.drawing.clear();
        self.tool = Tool::Select;
        self.selected = None;
    }
    pub fn place(&mut self, kind: &str, p: Vec2) {
        self.remember();
        let idx = if matches!(kind, "green" | "tan") { self.doc.markers.iter().position(|m| m.kind == kind) } else { None };
        let name = match kind {
            "green" => "Green bulldozer spawn",
            "tan" => "Tan bulldozer spawn",
            "pile" => "Plastic bricks",
            _ => "Pin",
        };
        let i = idx.unwrap_or_else(|| {
            self.doc.markers.push(Marker { name: name.into(), kind: kind.into(), x: p.x, z: p.y, extra: Default::default() });
            self.doc.markers.len() - 1
        });
        let m = &mut self.doc.markers[i];
        m.x = p.x;
        m.z = p.y;
        self.choose(Some(Mark(i)));
        self.rebake();
        if kind != "pile" {
            self.tool = Tool::Select;
        }
    }
    pub fn finish_area(&mut self) -> Res<()> {
        if !simple(&self.drawing) {
            return Err("Draw at least three corners without crossing edges".into());
        }
        self.remember();
        let (kind, name) = match self.tool {
            Tool::Walk => ("walk", "Walkable"),
            Tool::Cut => ("cut", "Exclusion"),
            _ => ("danger", "Danger"),
        };
        self.doc.areas.push(project::Area {
            name: format!("{name} {}", self.doc.areas.len() + 1),
            kind: kind.into(),
            cost: 40,
            points: std::mem::take(&mut self.drawing),
        });
        self.tool = Tool::Select;
        self.choose(Some(Area(self.doc.areas.len() - 1)));
        self.rebake();
        Ok(())
    }
    pub fn edit_value(&mut self, key: &str, value: &str) -> Res<()> {
        if key == "filter" {
            self.filter = value.into();
            self.page = 0;
            return Ok(());
        }
        if key == "title" {
            self.remember();
            self.doc.name = value.into();
            return Ok(());
        }
        let Some(s) = self.selected else { return Ok(()) };
        let v = if key == "color" {
            color(value)?;
            0.
        } else if key == "name" {
            0.
        } else {
            value
                .trim()
                .parse::<f32>()
                .ok()
                .filter(|x| x.is_finite() && x.abs() <= 10000.)
                .ok_or("Enter a number between -10000 and 10000")?
        };
        if key.starts_with('s') && v.abs() < 0.00001 {
            return Err("Scale cannot be zero".into());
        }
        self.remember();
        let axis = key.chars().last().unwrap_or('0').to_digit(10).unwrap_or(0) as usize;
        match s {
            Obj(i) => {
                let e = &mut self.objects[i].node.edit;
                match key {
                    "name" => e.name = value.into(),
                    "color" => e.paint.get_or_insert_with(Default::default).color = format!("#{}", value.trim_start_matches('#')),
                    "rough" => e.paint.get_or_insert_with(Default::default).rough = v.clamp(0., 1.),
                    "metal" => e.paint.get_or_insert_with(Default::default).metal = v.clamp(0., 1.),
                    _ if key.starts_with('p') => e.p[axis] = v,
                    _ if key.starts_with('r') => e.r[axis] = v.to_radians(),
                    _ => e.s[axis] = v,
                }
                self.commit(i)
            }
            Block(i) => {
                let b = &mut self.doc.blocks[i];
                match key {
                    "name" => b.name = value.into(),
                    "x" => b.x = v,
                    "z" => b.z = v,
                    "angle" => b.angle = v.to_radians(),
                    "width" => {
                        b.width = v.max(0.1);
                        if b.shape == "circle" {
                            b.depth = b.width
                        }
                    }
                    _ => b.depth = v.max(0.1),
                }
            }
            Mark(i) => {
                let m = &mut self.doc.markers[i];
                match key {
                    "name" => m.name = value.into(),
                    "x" => m.x = v,
                    _ => m.z = v,
                }
            }
            Area(i) => {
                let a = &mut self.doc.areas[i];
                match key {
                    "name" => a.name = value.into(),
                    "cost" => a.cost = v.clamp(0., 255.) as u8,
                    _ => {}
                }
            }
        }
        if !matches!(s, Obj(_)) {
            self.rebake()
        }
        Ok(())
    }
    pub fn submit(&mut self) -> Res<()> {
        if let Some((k, v)) = self.field.take()
            && (!v.is_empty() || k == "filter")
        {
            if let Err(e) = self.edit_value(&k, &v) {
                self.status = e.clone();
                return Err(e);
            }
        }
        Ok(())
    }
    pub fn save(&mut self, p: PathBuf) -> Res<()> {
        let p = extension_or(p, "workshop")?;
        self.doc.save(&p)?;
        self.file = Some(p.clone());
        self.saved = self.serial;
        self.status = format!("Saved {}", p.display());
        Ok(())
    }
    pub fn publish(&mut self, dest: PathBuf, mesh: bool, play: bool) -> Res<()> {
        let dest = extension_or(dest, if mesh { "mesh" } else { "pbmap" })?;
        if mesh {
            let Some(Obj(i)) = self.selected else { return Err("Select a model".into()) };
            if self.doc.assets.iter().any(|a| a.file == dest) {
                return Err("Save the mesh to a different file from the imported source".into());
            }
            let mut out = compile(&self.objects, Some(i))?;
            if out.len() != 1 {
                return Err("Select a smaller model (65,535 vertices maximum)".into());
            }
            atomic(&dest, &out.pop().unwrap())?;
        } else {
            if !self.nav.error.is_empty() {
                self.tab = Tab::Nav;
                return Err(self.nav.error.clone());
            }
            self.sync()?;
            atomic(&dest, &self.nav.pack(&self.chunks, sun(&self.objects))?)?;
        }
        if play {
            let mut child = std::process::Command::new(std::env::current_exe().map_err(err)?);
            child.arg("--map").arg(&dest).args(["--crowd", "0"]).current_dir(root());
            // A scripted capture must not leave an interactive match running.
            if let Some(shot) = &self.capture_playtest {
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    child.creation_flags(0x08000000);
                }
                let result =
                    child.arg("--capture").arg(shot).args(["--frames", "8", "--size", "1280x720"]).status().map_err(err)?;
                if !result.success() {
                    return Err(format!("Playtest failed: {result}"));
                }
            } else {
                child.spawn().map_err(err)?;
            }
            self.status = "Playtest started with current edits".into();
        } else {
            self.status = format!("Exported {}", dest.display());
        }
        Ok(())
    }
    // Group the moving subtree at the end of the upload. Subsequent drag events
    // only need to transform and upload that subtree, even in a large yard.
    pub fn preview_drag(&mut self, i: usize) -> Res<()> {
        let depth = self.objects[i].depth;
        let end = (i + 1..self.objects.len()).find(|&j| self.objects[j].depth <= depth).unwrap_or(self.objects.len());
        let moving = compile(&self.objects[i..end], None)?;
        if let Some((id, first)) = self.preview
            && id == i
            && first + moving.len() == self.chunks.len()
        {
            self.chunks.truncate(first);
            self.patch = Some(first);
        } else {
            let mut still = self.objects[..i].to_vec();
            still.extend_from_slice(&self.objects[end..]);
            let fixed = compile(&still, None)?;
            if fixed.len() + moving.len() > renderer::MAX_PROPS {
                return Ok(());
            }
            self.preview = Some((i, fixed.len()));
            self.staged = true;
            self.patch = None;
            self.chunks = fixed;
        }
        self.chunks.extend(moving);
        Ok(())
    }
    pub fn sync(&mut self) -> Res<()> {
        if self.refresh
            && matches!(self.drag, Some(Drag::Transform(_)))
            && let Some(Sel::Obj(i)) = self.selected
        {
            self.refresh = false;
            return self.preview_drag(i);
        }
        if self.refresh {
            self.preview = None;
            self.patch = None;
            self.chunks = compile(&self.objects, None)?;
            self.staged = true;
            self.refresh = false;
        }
        Ok(())
    }
    pub fn action(&mut self, act: &str, win: &window::Window) -> Res<()> {
        if act.is_empty() {
            return Ok(());
        }
        if let Some(key) = act.strip_prefix("edit-") {
            self.submit()?;
            self.field = Some((key.into(), String::new()));
            return Ok(());
        }
        self.submit()?;
        if matches!(act, "quit" | "new" | "open" | "sample") && self.dirty() && self.pending.is_none() {
            self.pending = Some(act.into());
            return Ok(());
        }
        self.pending = None;
        if let Some((prefix, i)) = act.split_once(':')
            && let Ok(i) = i.parse::<usize>()
        {
            match prefix {
                "obj" => self.choose(Some(Obj(i))),
                "block" => self.choose(Some(Block(i))),
                "pin" => self.choose(Some(Mark(i))),
                "area" => self.choose(Some(Area(i))),
                "eye" => {
                    self.remember();
                    let e = &mut self.objects[i].node.edit;
                    e.hidden = !e.hidden;
                    self.commit(i)
                }
                "fold" => {
                    let key = self.key(i);
                    if !self.open.remove(&key) {
                        self.open.insert(key);
                    }
                }
                _ => {}
            }
            return Ok(());
        }
        match act {
            "quit" => self.quit = true,
            "new" => self.load(None)?,
            "sample" => self.load(Some(sample()))?,
            "open" => {
                if let Some(p) = dialog(win, "workshop", false) {
                    self.load(Some(p))?
                }
            }
            "save" | "saveas" => {
                if let Some(p) = self.file.clone().filter(|_| act == "save").or_else(|| dialog(win, "workshop", true)) {
                    self.save(p)?
                }
            }
            "export" | "mesh" => {
                if let Some(p) = dialog(win, if act == "mesh" { "mesh" } else { "pbmap" }, true) {
                    self.publish(p, act == "mesh", false)?
                }
            }
            "play" => self.publish(cache().join("native-preview.pbmap"), false, true)?,
            "import" => {
                if let Some(file) = dialog(win, "blend;glb;gltf;mesh", false) {
                    let mut d = self.doc.clone();
                    d.assets.push(Asset { file, ..Default::default() });
                    let list = self.library.load(&d, None)?;
                    self.remember();
                    self.doc = d;
                    self.objects = list;
                    self.refresh = true;
                    self.switch(Tab::Scene);
                    self.choose(self.objects.iter().position(|o| o.asset + 1 == self.doc.assets.len()).map(Obj));
                    self.focus();
                }
            }
            "reload" => {
                let index = match self.selected {
                    Some(Obj(i)) => self.objects[i].asset,
                    _ => 0,
                };
                self.objects = self.library.load(&self.doc, Some(index))?;
                self.refresh = true;
                self.selected = None;
                self.status = "Source refreshed".into()
            }
            "scene" => self.switch(Tab::Scene),
            "collision" => self.switch(Tab::Collision),
            "pins" => self.switch(Tab::Pins),
            "nav" => self.switch(Tab::Nav),
            "prev" => self.page = self.page.saturating_sub(1),
            "next" => self.page = (self.page + 1).min(self.rows().len().saturating_sub(1) / self.per_page()),
            "undo" => self.history(false)?,
            "redo" => self.history(true)?,
            "duplicate" => self.duplicate()?,
            "delete" => self.remove()?,
            "ground" => {
                if let Some(Obj(i)) = self.selected {
                    let bottom = self.objects[i].bounds.min.y;
                    if bottom.is_finite() {
                        self.remember();
                        self.translate(i, Vec3::NEG_Y * bottom);
                        self.commit(i);
                    }
                }
            }
            "fit" | "box" | "circle" => {
                let (at, size) = if act == "fit"
                    && let Some(Obj(i)) = self.selected
                {
                    let b = self.objects[i].bounds;
                    if !b.min.is_finite() {
                        return Err("Select visible geometry".into());
                    }
                    (b.center().xz(), b.size().xz().max(Vec2::splat(0.1)))
                } else {
                    (self.view.target.xz(), Vec2::splat(10.))
                };
                self.remember();
                let shape = if act == "circle" { "circle" } else { "rect" };
                self.doc.blocks.push(project::Block {
                    name: if act == "fit" {
                        self.selected.map(|s| self.name(s).to_string()).unwrap_or_default()
                    } else {
                        format!("Blocker {}", self.doc.blocks.len() + 1)
                    },
                    shape: shape.into(),
                    x: at.x,
                    z: at.y,
                    width: size.x,
                    depth: size.y,
                    angle: 0.,
                });
                self.switch(Tab::Collision);
                self.choose(Some(Block(self.doc.blocks.len() - 1)));
                self.tool = Tool::Move;
                self.rebake();
            }
            "pin" => {
                self.switch(Tab::Pins);
                self.place("pin", self.view.target.xz());
                self.tool = Tool::Move
            }
            "grid" => self.grid = !self.grid,
            "overlays" => self.overlay = !self.overlay,
            "snap" => self.snap = !self.snap,
            "cells" => self.cells = !self.cells,
            "tri" => self.triangles = !self.triangles,
            "route" => self.route = !self.route,
            "size" => {
                self.remember();
                self.doc.scale = 3 - self.doc.scale;
                self.view.home(self.doc.scale);
                self.rebake()
            }
            "focus" => self.focus(),
            "home" => self.view.home(self.doc.scale),
            "top" => {
                self.view.top = true;
                self.view.fly = false
            }
            "persp" => {
                self.view.top = false;
                self.view.fly = false
            }
            "fly" => {
                self.view.top = false;
                self.view.set_fly(!self.view.fly)
            }
            "finish" => self.finish_area()?,
            "resetpaint" => {
                if let Some(Obj(i)) = self.selected {
                    self.remember();
                    self.objects[i].node.edit.paint = None;
                    self.commit(i)
                }
            }
            "cancel" => {}
            _ => {
                self.tool = match act {
                    "pick" => Tool::Select,
                    "move" => Tool::Move,
                    "rotate" => Tool::Rotate,
                    "scale" => Tool::Scale,
                    "walk" => Tool::Walk,
                    "cut" => Tool::Cut,
                    "danger" => Tool::Danger,
                    "green" => Tool::Green,
                    "tan" => Tool::Tan,
                    "pile" => Tool::Pile,
                    "probe" => {
                        self.probe.clear();
                        self.nav.route.clear();
                        Tool::Probe
                    }
                    _ => return Ok(()),
                };
                self.drawing.clear();
                self.view.set_fly(false);
            }
        }
        Ok(())
    }
    pub fn focus(&mut self) {
        let mut b = Bounds::default();
        if let Some(sel) = self.selected {
            b = self.bounds(sel)
        } else {
            for o in &self.objects {
                if o.depth == 0 && o.bounds.min.is_finite() {
                    b.add(o.bounds.min);
                    b.add(o.bounds.max)
                }
            }
        }
        if b.min.is_finite() {
            self.view.set_fly(false);
            self.view.target = b.center();
            self.view.dist = (b.size().length() * 2.45).max(5.);
        }
    }
    pub fn translate(&mut self, i: usize, delta: Vec3) {
        let inv = self.objects[i].node.parent.map_or(Mat4::IDENTITY, |j| self.objects[j].world.inverse());
        self.objects[i].node.edit.p += inv.transform_vector3(delta)
    }
}
