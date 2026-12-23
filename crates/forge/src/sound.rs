use std::f32::consts::TAU;

const RATE: f32 = 48000.0;

struct Take {
    data: Vec<f32>,
    random: u32,
}

#[derive(Default)]
struct Filter {
    low: f32,
    band: f32,
}

impl Filter {
    fn run(&mut self, x: f32, cutoff: f32, damp: f32) -> [f32; 3] {
        let f = 2.0 * (std::f32::consts::PI * cutoff.min(RATE / 6.5) / RATE).sin();
        self.low += f * self.band;
        let high = x - self.low - damp * self.band;
        self.band += f * high;
        [self.low, self.band * damp, high]
    }
}

fn fall(t: f32, time: f32) -> f32 {
    if t < 0.0 { 0.0 } else { (-t / time).exp() }
}

impl Take {
    fn new(seconds: f32, seed: u32) -> Take {
        Take { data: vec![0.0; (seconds * RATE) as usize], random: seed.wrapping_mul(0x9E37_79B9) | 1 }
    }

    fn chance(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random as f32 / u32::MAX as f32
    }

    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.chance()
    }

    fn tone(&mut self, start: f32, pitch: impl Fn(f32) -> f32, loud: impl Fn(f32) -> f32) {
        let mut phase = 0.0f32;
        for i in (start * RATE) as usize..self.data.len() {
            let t = i as f32 / RATE - start;
            phase = (phase + pitch(t) / RATE).fract();
            self.data[i] += (phase * TAU).sin() * loud(t);
        }
    }

    fn ring(&mut self, start: f32, pitch: f32, time: f32, loud: f32) {
        self.tone(start, |_| pitch, |t| loud * fall(t, time) * (t * 4000.0).min(1.0));
    }

    fn hiss(&mut self, start: f32, kind: usize, damp: f32, cutoff: impl Fn(f32) -> f32, loud: impl Fn(f32) -> f32) {
        let mut filter = Filter::default();
        for i in (start * RATE) as usize..self.data.len() {
            let t = i as f32 / RATE - start;
            let x = self.chance() * 2.0 - 1.0;
            self.data[i] += filter.run(x, cutoff(t), damp)[kind] * loud(t);
        }
    }

    fn knock(&mut self, start: f32, pitch: f32, loud: f32) {
        for (ratio, time, part) in [(1.0, 0.026, 1.0), (1.73, 0.017, 0.7), (2.61, 0.011, 0.5), (3.94, 0.006, 0.35)] {
            self.ring(start, pitch * ratio, time, loud * part * 0.5);
        }
        self.hiss(start, 2, 1.0, |_| 2500.0, |t| loud * 0.5 * fall(t, 0.0015));
    }

    fn finish(mut self, peak: f32, drive: f32) -> Vec<f32> {
        let most = self.data.iter().fold(1e-6f32, |m, x| m.max(x.abs()));
        let count = self.data.len();
        for (i, x) in self.data.iter_mut().enumerate() {
            let end = ((count - i) as f32 / (RATE * 0.012)).min(1.0);
            *x = (*x / most * drive).tanh() / drive.tanh() * peak * end;
        }
        self.data
    }

    fn turn(self, peak: f32) -> Vec<f32> {
        let over = (RATE * 0.25) as usize;
        let count = self.data.len() - over;
        let mut out = self.data[..count].to_vec();
        for i in 0..over {
            let part = i as f32 / over as f32 * TAU * 0.25;
            out[i] = self.data[i] * part.sin() + self.data[count + i] * part.cos();
        }
        let most = out.iter().fold(1e-6f32, |m, x| m.max(x.abs()));
        out.iter().map(|x| x / most * peak).collect()
    }
}

fn shot(n: u32) -> Vec<f32> {
    let mut s = Take::new(0.26, 11 + n);
    let k = [1.0, 1.12, 0.9][n as usize];
    s.hiss(0.0, 2, 1.2, |_| 1800.0 * k, |t| fall(t, 0.006));
    s.hiss(0.0, 1, 0.7, |t| k * (500.0 + 1900.0 * fall(t, 0.03)), |t| 1.5 * fall(t, 0.045));
    s.tone(0.0, |t| k * (85.0 + 300.0 * fall(t, 0.014)), |t| 0.9 * fall(t, 0.04));
    s.knock(0.055, 1500.0 * k, 0.08);
    s.finish(0.8, 1.8)
}

fn chip(n: u32) -> Vec<f32> {
    let mut s = Take::new(0.09, 31 + n);
    s.knock(0.0, [2300.0, 2900.0][n as usize], 1.0);
    s.finish(0.6, 1.0)
}

fn clatter(n: u32) -> Vec<f32> {
    let mut s = Take::new(0.24, 41 + n);
    let pitch = [1180.0, 1540.0, 1950.0, 860.0][n as usize];
    let gap = s.between(0.045, 0.07);
    s.knock(0.0, pitch, 1.0);
    s.knock(gap, pitch * 1.06, 0.42);
    s.knock(gap * 1.7, pitch * 0.97, 0.2);
    s.finish(0.7, 1.0)
}

fn broken(n: u32) -> Vec<f32> {
    let mut s = Take::new(0.42, 51 + n);
    s.hiss(0.0, 2, 1.0, |_| 1500.0, |t| 1.2 * fall(t, 0.005));
    s.hiss(0.0, 1, 0.5, |t| 700.0 + 900.0 * fall(t, 0.02), |t| fall(t, 0.03));
    for i in 0..7 {
        let (at, pitch) = (s.between(0.0, 0.02) + i as f32 * 0.032, s.between(900.0, 2400.0));
        s.knock(at, pitch, 0.75 * fall(at, 0.16));
    }
    s.finish(0.8, 1.4)
}

fn throw() -> Vec<f32> {
    let mut s = Take::new(0.42, 61);
    s.ring(0.0, 4900.0, 0.05, 0.12);
    s.ring(0.004, 7150.0, 0.04, 0.08);
    let swell = |t: f32| (-((t - 0.17) / 0.07).powi(2)).exp();
    s.hiss(0.0, 1, 0.45, move |t| 420.0 + 1100.0 * swell(t), move |t| 1.2 * swell(t));
    s.finish(0.5, 1.0)
}

fn rocket() -> Vec<f32> {
    let mut s = Take::new(0.95, 71);
    s.tone(0.0, |t| 60.0 + 190.0 * fall(t, 0.03), |t| 1.1 * fall(t, 0.08));
    s.hiss(0.0, 1, 0.6, |t| 700.0 + 2600.0 * (t * 2.2).min(1.0), |t| 1.3 * (t * 90.0).min(1.0) * fall(t, 0.26));
    s.hiss(0.0, 2, 1.0, |_| 3000.0, |t| 0.35 * fall(t, 0.18));
    s.finish(0.8, 1.6)
}

fn boom(n: u32) -> Vec<f32> {
    let mut s = Take::new(1.7, 81 + n);
    let k = [1.0, 0.88, 1.13][n as usize];
    s.tone(0.0, |t| k * (36.0 + 105.0 * fall(t, 0.09)), |t| 1.5 * (t * 300.0).min(1.0) * fall(t, 0.3));
    s.hiss(0.0, 0, 0.9, |t| k * (170.0 + 4200.0 * fall(t, 0.1)), |t| 1.9 * fall(t, 0.27));
    s.hiss(0.0, 2, 1.0, |_| 1200.0, |t| 0.8 * fall(t, 0.012));
    for _ in 0..22 {
        let (at, pitch, loud) = (s.between(0.16, 1.35), s.between(900.0, 2600.0), s.between(0.05, 0.17));
        s.knock(at, pitch, loud * fall(at, 0.8));
    }
    s.finish(0.95, 2.4)
}

fn crack() -> Vec<f32> {
    let mut s = Take::new(0.6, 101);
    s.hiss(0.0, 2, 1.2, |_| 2600.0, |t| 1.4 * fall(t, 0.008));
    s.hiss(0.0, 1, 0.6, |t| 400.0 + 2800.0 * fall(t, 0.05), |t| 1.4 * fall(t, 0.09));
    s.tone(0.0, |t| 70.0 + 420.0 * fall(t, 0.012), |t| 1.1 * fall(t, 0.05));
    s.hiss(0.05, 0, 0.7, |t| 300.0 + 900.0 * fall(t, 0.15), |t| 0.35 * fall(t, 0.16));
    s.knock(0.2, 1300.0, 0.1);
    s.knock(0.27, 1700.0, 0.08);
    s.finish(0.9, 2.0)
}

fn cannon() -> Vec<f32> {
    let mut s = Take::new(0.95, 111);
    s.tone(0.0, |t| 42.0 + 190.0 * fall(t, 0.035), |t| 1.5 * fall(t, 0.16));
    s.hiss(0.0, 0, 0.8, |t| 240.0 + 3600.0 * fall(t, 0.05), |t| 1.6 * fall(t, 0.13));
    s.hiss(0.0, 2, 1.0, |_| 1500.0, |t| fall(t, 0.008));
    s.knock(0.34, 620.0, 0.16);
    s.knock(0.42, 840.0, 0.12);
    s.finish(0.95, 2.2)
}

fn thump() -> Vec<f32> {
    let mut s = Take::new(0.5, 121);
    s.tone(0.0, |t| 95.0 + 170.0 * fall(t, 0.03), |t| 1.3 * fall(t, 0.09));
    s.ring(0.0, 310.0, 0.09, 0.35);
    s.hiss(0.0, 1, 0.5, |t| 500.0 + 900.0 * fall(t, 0.06), |t| 0.8 * fall(t, 0.06));
    s.finish(0.85, 1.5)
}

fn crash() -> Vec<f32> {
    let mut s = Take::new(2.5, 91);
    s.tone(0.0, |t| 32.0 + 70.0 * fall(t, 0.14), |t| 1.2 * fall(t, 0.5));
    s.hiss(0.0, 0, 0.9, |t| 160.0 + 2200.0 * fall(t, 0.3), |t| 1.3 * fall(t, 0.55));
    for _ in 0..90 {
        let spread = s.chance();
        let (at, pitch, loud) = (spread * spread * 2.1, s.between(480.0, 2100.0), s.between(0.15, 0.5));
        s.knock(at, pitch, loud * fall(at, 0.9));
    }
    s.finish(0.95, 2.0)
}

fn suck() -> Vec<f32> {
    let mut s = Take::new(2.25, 101);
    let wave = |t: f32, f: f32| (t * f * TAU).sin();
    s.hiss(0.0, 1, 0.22, move |t| 620.0 + 260.0 * wave(t, 2.7) + 120.0 * wave(t, 7.3), move |t| 0.8 + 0.35 * wave(t, 11.0) * wave(t, 1.3));
    s.hiss(0.0, 1, 0.5, |_| 2400.0, move |t| 0.16 + 0.1 * wave(t, 5.1));
    for _ in 0..46 {
        let (at, low, loud) = (s.between(0.0, 2.2), s.between(170.0, 420.0), s.between(0.2, 0.6));
        s.tone(at, move |t| low * (1.0 + t * 26.0).min(3.0), move |t| loud * (t * 300.0).min(1.0) * fall(t, 0.022));
    }
    s.turn(0.7)
}

fn burn() -> Vec<f32> {
    let mut s = Take::new(2.0, 141);
    s.hiss(0.0, 0, 0.6, |t| 420.0 + 130.0 * (t * 31.0).sin() * (t * 12.6).sin(), |_| 1.0);
    s.hiss(0.0, 1, 0.5, |t| 1500.0 + 260.0 * (t * 22.0).sin(), |t| 0.3 + 0.08 * (t * 44.0).sin());
    s.turn(0.7)
}

fn squirt() -> Vec<f32> {
    let mut s = Take::new(2.25, 111);
    let wave = |t: f32, f: f32| (t * f * TAU).sin();
    s.hiss(0.0, 1, 0.4, move |t| 1300.0 + 500.0 * wave(t, 3.1) + 300.0 * wave(t, 8.9), move |t| 0.6 + 0.4 * wave(t, 15.0) * wave(t, 2.3));
    for _ in 0..52 {
        let (at, high, loud) = (s.between(0.0, 2.2), s.between(360.0, 760.0), s.between(0.25, 0.7));
        s.tone(at, move |t| high * (0.35 + 0.65 * fall(t, 0.02)), move |t| loud * (t * 500.0).min(1.0) * fall(t, 0.026));
    }
    s.turn(0.7)
}

fn splat(n: u32) -> Vec<f32> {
    let mut s = Take::new(0.2, 121 + n);
    let k = [1.0, 1.25, 0.8][n as usize];
    s.hiss(0.0, 0, 0.6, |t| k * (220.0 + 2300.0 * fall(t, 0.022)), |t| fall(t, 0.035));
    s.tone(0.0, |t| k * (95.0 + 260.0 * fall(t, 0.018)), |t| 0.8 * fall(t, 0.035));
    s.tone(0.045, |t| k * (260.0 + 2600.0 * t), |t| 0.3 * fall(t, 0.02));
    s.finish(0.6, 1.2)
}

fn bars(notes: &[(f32, f32)], seconds: f32, peak: f32) -> Vec<f32> {
    let mut s = Take::new(seconds, 131);
    for &(at, pitch) in notes {
        s.ring(at, pitch, 0.2, 1.0);
        s.ring(at, pitch * 3.93, 0.045, 0.35);
        s.ring(at, pitch * 9.2, 0.012, 0.15);
    }
    s.finish(peak, 1.0)
}

fn click() -> Vec<f32> {
    let mut s = Take::new(0.13, 141);
    for (pitch, time, loud) in [(1840.0, 0.018, 0.5), (2930.0, 0.012, 0.4), (4370.0, 0.009, 0.3), (210.0, 0.02, 0.8)] {
        s.ring(0.0, pitch, time, loud);
        s.ring(0.034, pitch * 1.08, time * 0.7, loud * 0.35);
    }
    s.hiss(0.0, 2, 1.0, |_| 3000.0, |t| 0.4 * fall(t, 0.001));
    s.finish(0.55, 1.0)
}

fn bugle(notes: &[(f32, f32, f32)], seconds: f32) -> Vec<f32> {
    let mut s = Take::new(seconds, 151);
    for &(at, long, pitch) in notes {
        for h in 1..10 {
            let n = h as f32;
            let loud = move |t: f32| {
                let open = (t * 28.0).min(1.0) * if t > long { fall(t - long, 0.05) } else { 1.0 };
                open.powf(1.0 + n * 0.25) / n.powf(0.85) * (0.75 + 0.25 * fall(t, 0.09))
            };
            s.tone(at, move |t| pitch * n * (1.0 - 0.03 * fall(t, 0.012) + 0.004 * (t * 5.5 * TAU).sin() * (t * 3.0).min(1.0)), loud);
        }
    }
    s.finish(0.6, 1.2)
}

fn wave(data: &[f32]) -> Vec<u8> {
    let size = data.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + size as usize);
    out.extend(b"RIFF");
    out.extend((size + 36).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([1u16, 1].iter().flat_map(|v| v.to_le_bytes()));
    out.extend((RATE as u32).to_le_bytes());
    out.extend((RATE as u32 * 2).to_le_bytes());
    out.extend([2u16, 16].iter().flat_map(|v| v.to_le_bytes()));
    out.extend(b"data");
    out.extend(size.to_le_bytes());
    out.extend(data.iter().flat_map(|x| ((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()));
    out
}

pub fn bake() -> Vec<(String, Vec<u8>)> {
    let mut all: Vec<(String, Vec<f32>)> = Vec::new();
    let mut several = |name: &str, count: u32, make: fn(u32) -> Vec<f32>| all.extend((0..count).map(|n| (format!("{name}_{}", n + 1), make(n))));
    several("shot", 3, shot);
    several("chip", 2, chip);
    several("clatter", 4, clatter);
    several("break", 3, broken);
    several("boom", 3, boom);
    several("splat", 3, splat);
    let (c, e, g) = (523.25, 659.26, 783.99);
    let single = [
        ("throw", throw()), ("rocket", rocket()), ("crash", crash()), ("crack", crack()), ("cannon", cannon()), ("thump", thump()), ("suck", suck()), ("squirt", squirt()), ("burn", burn()), ("click", click()),
        ("done", bars(&[(0.0, c), (0.1, e), (0.2, g), (0.32, c * 2.0)], 1.0, 0.55)), ("ready", bars(&[(0.0, g), (0.075, c * 2.0)], 0.5, 0.45)),
        ("won", bugle(&[(0.0, 0.13, g / 2.0), (0.17, 0.13, c), (0.34, 0.13, e), (0.51, 0.3, g), (0.87, 0.13, e), (1.04, 0.75, g)], 2.1)),
        ("lost", bugle(&[(0.0, 0.32, g), (0.4, 0.32, e), (0.8, 0.32, c), (1.2, 1.0, g / 2.0)], 2.6)),
    ];
    all.extend(single.into_iter().map(|(n, d)| (n.to_string(), d)));
    all.into_iter().map(|(n, d)| (n, wave(&d))).collect()
}
