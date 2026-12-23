use super::*;
use glam::{EulerRot, Mat4, Quat};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, process::Command, sync::Arc};

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Project {
    pub version: u32,
    pub name: String,
    pub assets: Vec<Asset>,
    pub blocks: Vec<Block>,
    pub markers: Vec<Marker>,
    pub areas: Vec<Area>,
    #[serde(rename = "mapScale", default = "one")]
    pub scale: usize,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}
fn one() -> usize {
    1
}
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Asset {
    pub file: PathBuf,
    #[serde(default)]
    pub edits: HashMap<String, Edit>,
    #[serde(default)]
    pub copies: Vec<CopyNode>,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct CopyNode {
    pub id: String,
    pub from: String,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Edit {
    pub name: String,
    pub p: Vec3,
    pub r: Vec3,
    pub s: Vec3,
    #[serde(default)]
    pub hidden: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paint: Option<Paint>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Paint {
    pub color: String,
    pub rough: f32,
    pub metal: f32,
}
impl Default for Paint {
    fn default() -> Self {
        Self { color: "#ffffff".into(), rough: 0.55, metal: 0. }
    }
}
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Block {
    #[serde(default)]
    pub name: String,
    pub shape: String,
    pub x: f32,
    pub z: f32,
    pub width: f32,
    pub depth: f32,
    #[serde(default)]
    pub angle: f32,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Marker {
    pub name: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    pub x: f32,
    pub z: f32,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Area {
    #[serde(default)]
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub points: Vec<Vec2>,
    #[serde(default = "cost")]
    pub cost: u8,
}
fn cost() -> u8 {
    40
}

impl Project {
    pub fn empty() -> Self {
        Self { version: 1, name: "Untitled".into(), scale: 1, ..Default::default() }
    }
    pub fn read(path: &Path) -> Res<Self> {
        let mut d: Self = serde_json::from_slice(&fs::read(path).map_err(err)?).map_err(err)?;
        if d.version != 1 || !(1..=2).contains(&d.scale) {
            return Err("Unknown Workshop version or map scale".into());
        }
        // Migrate only the old default labels. Keep custom marker names.
        for m in &mut d.markers {
            match (m.kind.as_str(), m.name.as_str()) {
                ("green", "Green HQ" | "Green truck spawn") => m.name = "Green bulldozer spawn".into(),
                ("tan", "Tan HQ" | "Tan truck spawn") => m.name = "Tan bulldozer spawn".into(),
                _ => {}
            }
        }
        for a in &mut d.assets {
            a.file = std::path::absolute(path.parent().unwrap_or(Path::new(".")).join(&a.file)).map_err(err)?;
        }
        Ok(d)
    }
    pub fn save(&self, path: &Path) -> Res<()> {
        let mut d = self.clone();
        let dir = std::path::absolute(path.parent().unwrap_or(Path::new("."))).map_err(err)?;
        for a in &mut d.assets {
            if let Some(rel) = pathdiff::diff_paths(&a.file, &dir) {
                a.file = PathBuf::from(rel.to_string_lossy().replace('\\', "/"));
            }
        }
        atomic(path, &serde_json::to_vec_pretty(&d).map_err(err)?)
    }
}
pub fn atomic(path: &Path, bytes: &[u8]) -> Res<()> {
    use std::io::Write;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut out = fs::File::create_new(&tmp).map_err(err)?;
    let res = out.write_all(bytes).and_then(|_| out.sync_all());
    drop(out);
    let res = res.and_then(|_| fs::rename(&tmp, path));
    if res.is_err() {
        let _ = fs::remove_file(tmp);
    }
    res.map_err(err)
}
impl Edit {
    pub fn from_matrix(name: &str, m: Mat4) -> Self {
        let (s, q, p) = m.to_scale_rotation_translation();
        let r = Vec3::from(q.to_euler(EulerRot::XYZ));
        Self { name: name.into(), p, r, s, hidden: false, paint: None }
    }
    pub fn transform(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.s, Quat::from_euler(EulerRot::XYZ, self.r.x, self.r.y, self.r.z), self.p)
    }
}
#[derive(Clone, Copy)]
pub struct Vertex {
    pub p: Vec3,
    pub n: Vec3,
    pub rgb: Vec3,
}
pub struct Geo {
    pub v: Vec<Vertex>,
    pub ix: Vec<u32>,
    pub tint: Vec3,
    pub rough: f32,
    pub metal: f32,
    pub double: bool,
    pub bounds: Bounds,
}
#[derive(Clone, Copy)]
pub struct Bounds {
    pub min: Vec3,
    pub max: Vec3,
}
impl Default for Bounds {
    fn default() -> Self {
        Self { min: Vec3::splat(f32::INFINITY), max: Vec3::splat(f32::NEG_INFINITY) }
    }
}
impl Bounds {
    pub fn add(&mut self, p: Vec3) {
        self.min = self.min.min(p);
        self.max = self.max.max(p)
    }
    pub fn center(self) -> Vec3 {
        (self.min + self.max) * 0.5
    }
    pub fn size(self) -> Vec3 {
        self.max - self.min
    }
    pub fn corners(self) -> [Vec3; 8] {
        std::array::from_fn(|i| {
            Vec3::new(
                if i & 1 == 0 { self.min.x } else { self.max.x },
                if i & 2 == 0 { self.min.y } else { self.max.y },
                if i & 4 == 0 { self.min.z } else { self.max.z },
            )
        })
    }
}
#[derive(Clone)]
pub struct Node {
    pub id: String,
    pub parent: Option<usize>,
    pub edit: Edit,
    pub geo: Option<Arc<Geo>>,
    pub sun: Option<Vec3>,
    pub layer: bool,
}
#[derive(Clone)]
pub struct Object {
    pub asset: usize,
    pub node: Node,
    pub world: Mat4,
    pub hidden: bool,
    pub paint: Option<Paint>,
    pub bounds: Bounds,
    pub tris: usize,
    pub depth: usize,
}
#[derive(Default)]
pub struct Library(pub HashMap<PathBuf, Vec<Node>>);
impl Library {
    pub fn load(&mut self, doc: &Project, refresh: Option<usize>) -> Res<Vec<Object>> {
        let mut list: Vec<Object> = vec![];
        for (index, asset) in doc.assets.iter().enumerate() {
            if !self.0.contains_key(&asset.file) || Some(index) == refresh {
                let nodes = import(&asset.file, Some(index) == refresh).map_err(|e| format!("{} - {e}", asset.file.display()))?;
                self.0.insert(asset.file.clone(), nodes);
            }
            let start = list.len();
            let mut nodes = self.0[&asset.file].clone();
            for copy in &asset.copies {
                let Some(root) = nodes.iter().position(|n| n.id == copy.from) else { continue };
                if root == 0 {
                    continue;
                }
                let at = nodes.len();
                for k in root..at {
                    let mut n = nodes[k].clone();
                    if k != root && !n.id.starts_with(&(copy.from.clone() + ".")) {
                        break;
                    }
                    n.parent = if k == root { Some(0) } else { n.parent.map(|j| at + j - root) };
                    if let Some(e) = asset.edits.get(&n.id) {
                        n.edit = e.clone()
                    }
                    n.id = copy.id.clone() + &n.id[copy.from.len()..];
                    nodes.push(n);
                }
            }
            for mut node in nodes {
                if let Some(e) = asset.edits.get(&node.id) {
                    node.edit = e.clone()
                }
                node.parent = node.parent.map(|i| i + start);
                list.push(Object {
                    asset: index,
                    node,
                    world: Mat4::IDENTITY,
                    hidden: false,
                    paint: None,
                    bounds: Bounds::default(),
                    tris: 0,
                    depth: 0,
                });
            }
        }
        update(&mut list);
        Ok(list)
    }
}
pub fn update(list: &mut [Object]) {
    for i in 0..list.len() {
        let (prev, rest) = list.split_at_mut(i);
        let o = &mut rest[0];
        let parent = o.node.parent.map(|p| &prev[p]);
        o.depth = parent.map_or(0, |p| p.depth + 1);
        o.world = parent.map_or(Mat4::IDENTITY, |p| p.world) * o.node.edit.transform();
        o.hidden = o.node.edit.hidden || parent.is_some_and(|p| p.hidden);
        o.paint = o.node.edit.paint.clone().or_else(|| parent.and_then(|p| p.paint.clone()));
        o.bounds = Bounds::default();
        o.tris = 0;
        if let Some(g) = &o.node.geo {
            for p in g.bounds.corners() {
                o.bounds.add(o.world.transform_point3(p));
            }
            o.tris = g.ix.len() / 3;
        }
    }
    for i in (0..list.len()).rev() {
        let (a, b) = list.split_at_mut(i);
        let o = &b[0];
        if let Some(j) = o.node.parent
            && o.bounds.min.is_finite()
        {
            let p = &mut a[j];
            p.bounds.add(o.bounds.min);
            p.bounds.add(o.bounds.max);
            if !o.hidden {
                p.tris += o.tris
            }
        }
    }
}

fn blender() -> PathBuf {
    if let Some(p) = std::env::var_os("BLENDER_EXE") {
        return p.into();
    }
    let mut paths = Vec::new();
    for (base, folder) in [("USERPROFILE", "Downloads"), ("ProgramFiles", "Blender Foundation")] {
        if let Some(path) = std::env::var_os(base)
            && let Ok(items) = fs::read_dir(PathBuf::from(path).join(folder))
        {
            for d in items.flatten() {
                if d.file_name().to_string_lossy().to_lowercase().starts_with("blender") && d.path().join("blender.exe").exists()
                {
                    paths.push(d.path().join("blender.exe"))
                }
            }
        }
    }
    paths.sort_by_key(|p| p.parent().unwrap().file_name().unwrap().to_owned());
    paths.pop().unwrap_or("blender".into())
}
pub fn cache() -> PathBuf {
    root().join("editor/cache")
}
fn convert(path: &Path, force: bool) -> Res<(PathBuf, f32)> {
    use std::hash::{Hash, Hasher};
    let script = root().join("editor/convert.py");
    let mut key = std::hash::DefaultHasher::new();
    for p in [path, script.as_path()] {
        let m = p.metadata().map_err(err)?;
        p.hash(&mut key);
        m.len().hash(&mut key);
        m.modified().ok().hash(&mut key);
    }
    let out = cache().join(format!("native-{:016x}.glb", key.finish()));
    let meta = out.with_extension("json");
    let blend = extension(path) == "blend";
    if force || !blend || !out.exists() || !meta.exists() {
        let mut c = Command::new(blender());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x08000000);
        }
        c.args(["--background", "--factory-startup", "--disable-autoexec"]);
        if blend {
            c.arg(path);
        }
        c.args(["--python-exit-code", "1", "--python"]).arg(script).arg("--").arg(&out);
        if !blend {
            c.arg(path);
        }
        let output = c.output().map_err(|e| format!("Set BLENDER_EXE to import this source ({e})"))?;
        if !output.status.success() {
            return Err(format!(
                "Blender import failed {}",
                String::from_utf8_lossy(&output.stderr).chars().take(220).collect::<String>()
            ));
        }
    }
    let v: serde_json::Value = serde_json::from_slice(&fs::read(meta).map_err(err)?).map_err(err)?;
    Ok((out, v["scale"].as_f64().unwrap_or(100.) as f32))
}
fn label(name: &str) -> String {
    let mut id = String::new();
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) { id.push(b as char) } else { id += &format!("%{b:02X}") }
    }
    id
}
fn clean(s: &str) -> String {
    s.replace('_', " ").split_whitespace().collect::<Vec<_>>().join(" ")
}
fn child(out: &mut Vec<Node>, p: usize, name: &str, m: Mat4, g: Option<Arc<Geo>>) -> usize {
    let name = clean(name);
    let name = if name.is_empty() { "Mesh" } else { &name };
    let path = format!("{}.{}~", out[p].id, label(name));
    let count = out.iter().skip(p + 1).filter(|n| n.parent == Some(p) && n.id.starts_with(&path)).count();
    let i = out.len();
    out.push(Node {
        id: format!("{path}{count}"),
        parent: Some(p),
        edit: Edit::from_matrix(name, m),
        geo: g,
        layer: false,
        sun: None,
    });
    i
}
fn import(path: &Path, force: bool) -> Res<Vec<Node>> {
    let ext = extension(path);
    let (file, scale) = match ext.as_str() {
        "blend" | "gltf" => convert(path, force)?,
        "glb" => (path.into(), 100.),
        "mesh" => (path.into(), 1.),
        _ => return Err("Expected BLEND, GLB, GLTF or MESH".into()),
    };
    let mut out = vec![
        Node {
            id: "0".into(),
            parent: None,
            edit: Edit::from_matrix(&path.file_stem().unwrap_or_default().to_string_lossy(), Mat4::IDENTITY),
            geo: None,
            sun: None,
            layer: false,
        },
        Node {
            id: "0.0".into(),
            parent: Some(0),
            edit: Edit::from_matrix("Source geometry", Mat4::from_scale(Vec3::splat(scale))),
            geo: None,
            sun: None,
            layer: false,
        },
    ];
    let data = fs::read(file).map_err(err)?;
    if ext == "mesh" {
        let g = native(&data)?;
        child(&mut out, 1, "Mesh", Mat4::IDENTITY, Some(Arc::new(g)));
    } else {
        let glb = gltf::Gltf::from_slice(&data).map_err(err)?;
        let blob = glb.blob.as_deref().ok_or("GLB requires embedded geometry")?;
        let scene = glb.default_scene().or_else(|| glb.scenes().next()).ok_or("No glTF scene")?;
        out[1].sun = extras(scene.extras()).get("pb_sun").and_then(|v| serde_json::from_value(v.clone()).ok());
        let mut shared = HashMap::new();
        for n in scene.nodes() {
            walk(&mut out, 1, n, blob, &mut shared)?;
        }
    }
    Ok(out)
}
fn extras(e: &gltf::json::Extras) -> serde_json::Value {
    e.as_ref().and_then(|s| serde_json::from_str(s.get()).ok()).unwrap_or_default()
}
fn walk(
    out: &mut Vec<Node>,
    parent: usize,
    n: gltf::Node,
    blob: &[u8],
    shared: &mut HashMap<(usize, usize), Arc<Geo>>,
) -> Res<()> {
    if n.skin().is_some() {
        return Err("Apply skins before import".into());
    }
    let idx = child(out, parent, n.name().unwrap_or("Mesh"), Mat4::from_cols_array_2d(&n.transform().matrix()), None);
    let extra = extras(n.extras());
    out[idx].layer = extra.get("layer").is_some();
    if let Some(mesh) = n.mesh() {
        for pr in mesh.primitives() {
            if pr.mode() != gltf::mesh::Mode::Triangles {
                return Err("Triangulate geometry before import".into());
            }
            let key = (mesh.index(), pr.index());
            if let std::collections::hash_map::Entry::Vacant(e) = shared.entry(key) {
                let reader = pr.reader(|b| (b.index() == 0).then_some(blob));
                let mut bounds = Bounds::default();
                let mut v: Vec<_> = reader
                    .read_positions()
                    .ok_or("Missing positions")?
                    .map(|a| {
                        let p = Vec3::from(a);
                        bounds.add(p);
                        Vertex { p, n: Vec3::ZERO, rgb: Vec3::ONE }
                    })
                    .collect();
                let ix: Vec<u32> =
                    reader.read_indices().map_or_else(|| (0..v.len() as u32).collect(), |r| r.into_u32().collect());
                if v.is_empty() || ix.len() % 3 != 0 || ix.iter().any(|&i| i as usize >= v.len()) {
                    return Err("Invalid triangle indices".into());
                }
                if let Some(norm) = reader.read_normals() {
                    for (a, b) in v.iter_mut().zip(norm) {
                        a.n = b.into();
                    }
                } else {
                    for t in ix.chunks_exact(3) {
                        let [a, b, c] = [t[0] as usize, t[1] as usize, t[2] as usize];
                        let normal = (v[b].p - v[a].p).cross(v[c].p - v[a].p);
                        for j in [a, b, c] {
                            v[j].n += normal
                        }
                    }
                }
                if let Some(col) = reader.read_colors(0) {
                    for (a, b) in v.iter_mut().zip(col.into_rgb_f32()) {
                        a.rgb = b.into();
                    }
                }
                let mat = pr.material();
                let pbr = mat.pbr_metallic_roughness();
                let c = pbr.base_color_factor();
                e.insert(Arc::new(Geo {
                    v,
                    ix,
                    tint: Vec3::new(c[0], c[1], c[2]),
                    rough: pbr.roughness_factor(),
                    metal: pbr.metallic_factor(),
                    double: mat.double_sided(),
                    bounds,
                }));
            }
            let geo = shared[&key].clone();
            if mesh.primitives().len() == 1 {
                out[idx].geo = Some(geo);
            } else {
                let name = mesh.name().unwrap_or("Mesh");
                let suffix = if pr.index() == 0 { String::new() } else { format!("_{}", pr.index()) };
                child(out, idx, &format!("{name}{suffix}"), Mat4::IDENTITY, Some(geo));
            }
        }
    }
    for c in n.children() {
        walk(out, idx, c, blob, shared)?;
    }
    Ok(())
}
fn native(data: &[u8]) -> Res<Geo> {
    let bad = "Invalid PSH1 mesh";
    if data.len() < 32 || &data[..4] != b"PSH1" {
        return Err(bad.into());
    }
    let u = |a: usize| u32::from_le_bytes(data[a..a + 4].try_into().unwrap());
    let f = |a| f32::from_bits(u(a));
    let (count, n, k) = (u(4) as usize, u(24) as usize, u(28) as usize);
    let base = 24 + count * 8;
    let end = base + n * 20;
    if count == 0 || n > 65535 || n < 3 || k % 3 != 0 || end + 2 * k > data.len() {
        return Err(bad.into());
    }
    let mut bounds = Bounds::default();
    let v = (0..n)
        .map(|i| {
            let b = base + i * 20;
            let sn = |j: usize| i16::from_le_bytes([data[b + j], data[b + j + 1]]) as f32 / 32767.;
            let p = Vec3::new(f(8), f(12), f(16)) + Vec3::new(sn(0), sn(2), sn(4)) * f(20);
            bounds.add(p);
            let (mut x, mut z) = (sn(8), sn(10));
            let y = 1. - x.abs() - z.abs();
            if y < 0. {
                x += y * x.signum();
                z += y * z.signum();
            }
            let c = |j: usize| (data[b + j] as f32 / 255.).powf(2.2);
            Vertex { p, n: Vec3::new(x, y, z), rgb: Vec3::new(c(12), c(13), c(14)) }
        })
        .collect();
    let ix: Vec<_> = data[end..end + k * 2].chunks_exact(2).map(|a| u16::from_le_bytes([a[0], a[1]]) as u32).collect();
    if ix.iter().any(|&i| i as usize >= n) {
        return Err(bad.into());
    }
    Ok(Geo {
        v,
        ix,
        tint: Vec3::ONE,
        rough: data[base + 16] as f32 / 255.,
        metal: data[base + 17] as f32 / 255.,
        double: false,
        bounds,
    })
}
