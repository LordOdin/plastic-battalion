use super::*;
use state::{Sel::*, Tab, Tool::*};
fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
fn btn(k: &str, s: &str, c: &str) -> String {
    format!(r#"<div action="{k}" class="{c}">{s}</div>"#)
}
fn key(k: &str, s: &str) -> String {
    btn(k, s, "key")
}
fn toggle(k: &str, s: &str, on: bool) -> String {
    btn(k, s, if on { "on" } else { "key" })
}
fn cap(s: &str) -> String {
    format!(r#"<div class="cap">{s}</div>"#)
}
fn note(s: &str) -> String {
    format!(r#"<div class="info">{s}</div>"#)
}
fn row(body: String) -> String {
    format!(r#"<div class="row">{body}</div>"#)
}
fn fmt(v: f32) -> String {
    format!("{:.3}", v).trim_end_matches('0').trim_end_matches('.').to_string()
}
const FILL: &str = r#"<div class="fill"></div>"#;
const RULE: &str = r#"<div class="rule"><img src="icons" rect="0 66 192 6"/></div>"#;
impl Editor {
    fn field_html(&self, k: &str, value: &str) -> String {
        let label = if let Some((key, v)) = &self.field
            && key == k
        {
            format!("{}_", esc(v))
        } else {
            esc(value)
        };
        btn(&format!("edit-{k}"), &label, "field")
    }
    fn vector(&self, key: &str, v: Vec3) -> String {
        row((0..3).map(|i| self.field_html(&format!("{key}{i}"), &fmt(v[i]))).collect())
    }
    fn toolbar(&self) -> String {
        let mut top = String::from(
            r#"<div class="panel bar"><div class="brand"><img src="icons" rect="0 48 16 16"/><div>WORKSHOP</div></div>"#,
        );
        for (k, s) in [
            ("new", "NEW"),
            ("open", "OPEN"),
            ("save", "SAVE"),
            ("saveas", "SAVE AS"),
            ("import", "IMPORT"),
            ("reload", "REFRESH"),
            ("sample", "SAMPLE"),
        ] {
            top += &key(k, s)
        }
        top += FILL;
        top += &key("export", "EXPORT MAP");
        top += &btn("play", "PLAYTEST", "hot");
        top += r#"</div><div class="panel bar tools">"#;
        top += &key("undo", "UNDO");
        top += &key("redo", "REDO");
        for (k, s, t) in [
            ("pick", "Q  SELECT", Select),
            ("move", "W  MOVE", Move),
            ("rotate", "E  ROTATE", Rotate),
            ("scale", "R  SCALE", Scale),
        ] {
            top += &toggle(k, s, self.tool == t && !self.view.fly)
        }
        top += &toggle("snap", "SNAP", self.snap);
        top += FILL;
        for (k, s, on) in [
            ("grid", "GRID", self.grid),
            ("overlays", "COLLISION", self.overlay),
            ("top", "2D", self.view.top),
            ("persp", "3D", !self.view.top && !self.view.fly),
            ("fly", "FLY", self.view.fly),
        ] {
            top += &toggle(k, s, on)
        }
        top += &key("focus", "F  FRAME");
        top += &key("home", "HOME");
        top += "</div>";
        top
    }
    pub fn panels(&self) -> String {
        let mut s = self.toolbar();
        s += r#"<div class="panel left">"#;
        s += &cap(if self.dirty() { "PROJECT  *" } else { "PROJECT" });
        s += &self.field_html("title", &self.doc.name);
        s += &row(toggle("scene", "SCENE", self.tab == Tab::Scene)
            + &toggle("collision", "BLOCKS", self.tab == Tab::Collision)
            + &toggle("pins", "PINS", self.tab == Tab::Pins));
        s += &row(toggle("nav", "NAVIGATION + SPAWNS", self.tab == Tab::Nav));
        if self.tab == Tab::Nav {
            for items in [
                [("walk", "WALK", Walk), ("cut", "CUT", Cut), ("danger", "DANGER", Danger)],
                [("green", "GREEN", Green), ("tan", "TAN", Tan), ("pile", "BRICKS", Pile)],
            ] {
                s += &row(items.into_iter().map(|(k, l, t)| toggle(k, l, self.tool == t)).collect())
            }
            s += &row(toggle("cells", "GRID", self.cells)
                + &toggle("tri", "MESH", self.triangles)
                + &toggle("route", "ROUTE", self.route));
            s += &row(toggle("probe", "TEST ROUTE", self.tool == Probe) + &key("finish", "FINISH"));
        }
        s += &self.field_html("filter", if self.filter.is_empty() { "Filter objects..." } else { &self.filter });
        let rows = self.rows();
        let n = self.per_page();
        let pages = rows.len().div_ceil(n).max(1);
        let page = self.page.min(pages - 1);
        s += r#"<div class="list">"#;
        for &sel in rows.iter().skip(page * n).take(n) {
            let class = if self.selected == Some(sel) { "chosen" } else { "item" };
            s += r#"<div class="pair">"#;
            let label = esc(self.name(sel));
            if let Obj(i) = sel {
                let o = &self.objects[i];
                let branch = self.objects.get(i + 1).is_some_and(|v| v.node.parent == Some(i));
                let sign = if !branch {
                    "."
                } else if self.open.contains(&self.key(i)) {
                    "-"
                } else {
                    "+"
                };
                s += &btn(&format!("fold:{i}"), sign, "item tiny");
                s += &btn(&format!("obj:{i}"), &format!("{}{label}", "· ".repeat(o.depth.min(4))), class);
                s += &btn(&format!("eye:{i}"), if o.hidden { "-" } else { "O" }, "item tiny");
            } else {
                let k = match sel {
                    Block(i) => format!("block:{i}"),
                    Mark(i) => format!("pin:{i}"),
                    Area(i) => format!("area:{i}"),
                    _ => unreachable!(),
                };
                s += &btn(&k, &label, class);
            }
            s += "</div>";
        }
        s += "</div>";
        s += r#"<div class="bottom">"#;
        s += &row(key("prev", "&lt;") + &note(&format!("{} / {}", page + 1, pages)) + &key("next", "&gt;"));
        s += &row(key("box", "+ BOX") + &key("circle", "CIRCLE") + &key("pin", "PIN"));
        s += r#"</div></div><div class="panel right">"#;
        s += &cap("INSPECTOR");
        if let Some(sel) = self.selected {
            s += &self.field_html("name", self.name(sel));
            s += RULE;
            match sel {
                Obj(i) => {
                    let o = &self.objects[i];
                    let e = &o.node.edit;
                    s += &note("Position   /   X   Y   Z");
                    s += &self.vector("p", e.p);
                    s += &note("Rotation   /   degrees");
                    s += &self.vector("r", e.r * 180. / std::f32::consts::PI);
                    s += &note("Scale");
                    s += &self.vector("s", e.s);
                    s += &row(key("ground", "GROUND") + &key("fit", "FIT BLOCK"));
                    let b = o.bounds.size();
                    if b.is_finite() {
                        s += &note(&format!("{:.1} x {:.1} x {:.1} cm", b.x, b.y, b.z))
                    }
                    s += &note(&format!("{} triangles", o.tris));
                    s += &cap("MATERIAL");
                    let paint = e.paint.clone().unwrap_or_default();
                    s += &row(self.field_html("color", &paint.color) + &key("resetpaint", "RESET"));
                    s += &note("Roughness   /   Metallic");
                    s += &row(self.field_html("rough", &fmt(paint.rough)) + &self.field_html("metal", &fmt(paint.metal)));
                    s += &row(key("mesh", "EXPORT MESH"));
                }
                Block(i) => {
                    let b = &self.doc.blocks[i];
                    s += &note("Position   /   X   Z");
                    s += &row(self.field_html("x", &fmt(b.x)) + &self.field_html("z", &fmt(b.z)));
                    if b.shape == "circle" {
                        s += &cap("DIAMETER");
                        s += &self.field_html("width", &fmt(b.width))
                    } else {
                        s += &note("Width   /   Depth");
                        s += &row(self.field_html("width", &fmt(b.width)) + &self.field_html("depth", &fmt(b.depth)));
                        s += &note("Rotation   /   degrees");
                        s += &self.field_html("angle", &fmt(b.angle.to_degrees()))
                    }
                }
                Mark(i) => {
                    let m = &self.doc.markers[i];
                    s += &cap(&esc(&m.kind.to_uppercase()));
                    s += &note("Position   /   X   Z");
                    s += &row(self.field_html("x", &fmt(m.x)) + &self.field_html("z", &fmt(m.z)))
                }
                Area(i) => {
                    let a = &self.doc.areas[i];
                    s += &cap(&format!("{}  /  {} PTS", esc(&a.kind.to_uppercase()), a.points.len()));
                    if a.kind == "danger" {
                        s += &note("Travel penalty");
                        s += &self.field_html("cost", &a.cost.to_string())
                    }
                    s += &note(
                        "Drag a corner to move it. Double-click an edge to add a corner. Right-click a corner to remove it.",
                    )
                }
            }
            s += &row(key("duplicate", "DUPLICATE") + &btn("delete", "REMOVE", "warn"));
        } else {
            s += RULE;
            if self.tab == Tab::Nav {
                s += &note("Walk adds traversable ground. Cut blocks passage. Danger increases route cost.");
                s += &cap("DRAW");
                s += &note("Click corners. Press Enter to close. Backspace undoes a point. Esc cancels.");
                s += &cap("SPAWNS");
                s += &note("Green and Tan place one starting bulldozer each. The player chooses the HQ site during play. Drag markers to move them.");
                s += &cap("CLEARANCE");
                s += &note("Green is open. Yellow is narrow. Red is blocked. Blue marks danger.");
            } else {
                s += &note("Click the scene or expand a source with +. Alt-click picks an individual mesh.");
                s += &cap("CAMERA");
                s += &note("Drag to orbit. Right-drag to pan. Scroll to zoom. F frames your selection.");
                s += &cap("FLIGHT");
                s += &note("Shift + F to fly. Drag to look. WASD moves. Q and E change altitude.");
                s += &cap("EDIT");
                s += &note("Pick a tool and drag a handle. Click a field to replace its value. Enter applies it.");
            }
        }
        s += r#"<div class="bottom">"#;
        s += RULE;
        s += &row(key("size", &format!("{} x {} CM   /   {}X", self.nav.size.x * 2., self.nav.size.y * 2., self.doc.scale)));
        s += &note(&format!("{} / 512 blocks    {} / 64 piles", self.nav.blocks.len(), self.nav.piles.len()));
        s += &note(&format!("{} chunks    {} steps", self.chunks.len(), self.nav.route.len()));
        if !self.nav.error.is_empty() {
            s += &format!(r#"<div class="info alert">{}</div>"#, esc(&self.nav.error))
        }
        s += r#"</div></div><div class="panel foot">"#;
        let status = if self.field.is_some() { "Enter to apply     Esc to cancel" } else { &self.status };
        s += &format!("<div>{}</div>", esc(&status.chars().take(92).collect::<String>()));
        s += FILL;
        let pos = self.view.ground(self.mouse).map_or(String::new(), |p| format!("X {:.1}    Z {:.1}", p.x, p.y));
        s += &format!(
            r#"<div class="stat">{}    /    {}    /    {} OBJECTS</div></div>"#,
            pos,
            if self.view.top {
                "TOP"
            } else if self.view.fly {
                "FLY"
            } else {
                "PERSPECTIVE"
            },
            self.objects.len()
        );
        if let Some(act) = &self.pending {
            s += r#"<div class="panel modal">"#;
            s += &cap("DISCARD UNSAVED CHANGES?");
            s += RULE;
            s += &row(key("cancel", "KEEP EDITING") + &btn(act, "DISCARD", "warn"));
            s += "</div>"
        }
        s
    }
}
