use super::{MAX_SPARKS, Spark, Vec3, vec3};
use sim::{Kind, ONE, TICKS_PER_SECOND};

#[derive(Default)]
pub(super) struct Ordnance {
    shells: Vec<Flight>,
    blasts: Vec<(Vec3, f32, f32)>,
}

struct Flight {
    gun: Kind,
    army: usize,
    from: Vec3,
    to: Vec3,
    duration: f32,
    age: f32,
}

fn point([x, z]: [i32; 2]) -> Vec3 {
    vec3(x as f32 / ONE as f32, 0.55, z as f32 / ONE as f32)
}

impl Flight {
    fn at(&self, t: f32) -> Vec3 {
        let way = self.to - self.from;
        let rise = match self.gun {
            Kind::Grenadier => 5. + way.length() * 0.36,
            Kind::Mortar => 16. + way.length() * 0.45,
            _ => way.length() * 0.21,
        };
        self.from + way * t + Vec3::UP * (rise * 4. * t * (1. - t))
    }
}

impl Ordnance {
    pub fn models(&self, fixtures: &mut Vec<super::Instance>) {
        for s in &self.shells {
            let t = s.age / s.duration;
            let way = (s.at(t + 0.02) - s.at(t - 0.02)).normalize();
            let (kind, scale, rotation) = if s.gun == Kind::Grenadier {
                let axis = vec3(way.z, 0.4, -way.x).normalize();
                (crate::scene::GRENADE, 0.62, super::Quat::axis_angle(axis, s.age * 13.))
            } else {
                (crate::scene::BOMB, 0.85, super::melting::toward(way))
            };
            fixtures.push(super::Instance {
                position: s.at(t),
                rotation,
                kind,
                scale,
                tint: super::TINTS[s.army] * 1.3,
            });
        }
    }

    pub fn fire(&mut self, from: Vec3, at: [i32; 2], ticks: u32, army: usize, gun: Kind) {
        self.shells.push(Flight {
            gun,
            army,
            from,
            to: point(at),
            duration: ticks as f32 / TICKS_PER_SECOND as f32,
            age: 0.,
        });
    }

    pub fn impact(&mut self, at: [i32; 2], radius: i32) {
        self.shockwave(at, radius as f32 / ONE as f32);
    }

    pub fn shockwave(&mut self, at: [i32; 2], radius: f32) {
        self.blasts.push((point(at), 0., radius));
    }

    pub fn draw(&mut self, dt: f32, sparks: &mut Vec<Spark>) {
        let mut glow = |a, b, width, color, strength| {
            if sparks.len() < MAX_SPARKS {
                sparks.push(Spark {
                    a,
                    b,
                    width,
                    strength,
                    color,
                    spare: 0.,
                });
            }
        };
        self.shells.retain_mut(|s| {
            s.age += dt;
            let t = s.age / s.duration;
            if t >= 1. {
                return false;
            }
            glow(s.at((t - 0.06).max(0.)), s.at(t), 0.38, vec3(16., 6., 1.), 1.);
            true
        });
        self.blasts.retain_mut(|(at, age, reach)| {
            *age += dt.min(0.05);
            let t = *age;
            let rim = (t / 0.43).min(1.);
            let radius = *reach * (1. - (1. - rim).powi(3));
            let radial = |angle: f32| vec3(angle.cos(), 0., angle.sin());
            if rim < 1. {
                // A short, hot core and a pressure wave that reaches the damage boundary.
                let core = (1. - t / 0.27).max(0.);
                if core > 0. {
                    glow(
                        *at,
                        *at + Vec3::UP * (2. + 9. * t),
                        1.6 + radius * 0.31,
                        vec3(18., 5.5, 0.65),
                        core * core,
                    );
                }
                let ring = |n| *at + radial(n as f32 * std::f32::consts::TAU / 32.) * radius;
                for n in 0..32 {
                    glow(
                        ring(n),
                        ring(n + 1),
                        0.22 + 0.55 * (1. - rim),
                        vec3(4., 1.25, 0.13),
                        1. - rim,
                    );
                }
            }
            // Stagger the ballistic arcs so the sparks rain down at different times.
            for n in 0..22 {
                let v = radial(n as f32 * 2.39996) * (8. + (n * 17 % 21) as f32)
                    + Vec3::UP * (12. + (n * 13 % 28) as f32);
                let arc = |u: f32| *at + v * u - Vec3::UP * (54. * u * u);
                let tip = arc(t);
                if tip.y > 0. {
                    glow(
                        arc((t - 0.045).max(0.)),
                        tip,
                        0.17,
                        vec3(10., 2.8, 0.25),
                        1. - t / 0.8,
                    );
                }
            }
            t < 0.8
        });
    }
}

#[cfg(test)]
#[test]
fn blast_expands_and_fades_without_exceeding_the_spark_buffer() {
    let mut fx = Ordnance::default();
    let mut sparks = Vec::new();
    fx.impact([0, 0], sim::BLAST_RADIUS);
    fx.draw(0.03, &mut sparks);
    assert!(sparks.len() > 32);
    let radius = |s: &Spark| s.a.x.hypot(s.a.z);
    let first = radius(&sparks[1]);
    for _ in 0..4 {
        sparks.clear();
        fx.draw(0.05, &mut sparks);
    }
    assert!(radius(&sparks[1]) > first && radius(&sparks[1]) < sim::BLAST_RADIUS as f32 / ONE as f32);
    for _ in 0..100 {
        fx.impact([0, 0], sim::BLAST_RADIUS);
    }
    fx.draw(0.02, &mut sparks);
    assert_eq!(sparks.len(), MAX_SPARKS);
    for _ in 0..18 {
        sparks.clear();
        fx.draw(0.05, &mut sparks);
    }
    assert!(sparks.is_empty() && fx.blasts.is_empty());
}
