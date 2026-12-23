//! Positional mixer adapted from upstream main be5ab9a0.
mod announcer;

use crate::battle::Battle;
use crate::camera::Camera;
use kit::math::Vec3;
use sdl3_sys::everything::*;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

const RATE: i32 = 48000;
const VOICES: usize = 44;
const LOOPS: usize = 3;
const BLOCK: usize = 512;
const NEAR: f32 = 62.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Noise {
    Shot,
    Chip,
    Clatter,
    Break,
    Boom,
    Splat,
    Throw,
    Rocket,
    Crash,
    Click,
    Done,
    Ready,
    Won,
    Lost,
    Crack,
    Cannon,
    Thump,
}

const KINDS: usize = 17;
const SETS: [(usize, usize, usize, f32); KINDS] = [
    (0, 3, 8, 0.15),
    (3, 2, 3, 0.07),
    (5, 4, 6, 0.11),
    (9, 3, 5, 0.24),
    (12, 3, 5, 0.62),
    (15, 3, 3, 0.16),
    (18, 1, 3, 0.26),
    (19, 1, 3, 0.34),
    (20, 1, 2, 0.9),
    (21, 1, 2, 0.5),
    (22, 1, 1, 0.5),
    (23, 1, 2, 0.4),
    (24, 1, 1, 0.6),
    (25, 1, 1, 0.6),
    (26, 1, 3, 0.4),
    (27, 1, 4, 0.55),
    (28, 1, 3, 0.4),
];

const CLIPS: [&[u8]; 32] = [
    include_bytes!("../assets/sounds/shot_1.wav"),
    include_bytes!("../assets/sounds/shot_2.wav"),
    include_bytes!("../assets/sounds/shot_3.wav"),
    include_bytes!("../assets/sounds/chip_1.wav"),
    include_bytes!("../assets/sounds/chip_2.wav"),
    include_bytes!("../assets/sounds/clatter_1.wav"),
    include_bytes!("../assets/sounds/clatter_2.wav"),
    include_bytes!("../assets/sounds/clatter_3.wav"),
    include_bytes!("../assets/sounds/clatter_4.wav"),
    include_bytes!("../assets/sounds/break_1.wav"),
    include_bytes!("../assets/sounds/break_2.wav"),
    include_bytes!("../assets/sounds/break_3.wav"),
    include_bytes!("../assets/sounds/boom_1.wav"),
    include_bytes!("../assets/sounds/boom_2.wav"),
    include_bytes!("../assets/sounds/boom_3.wav"),
    include_bytes!("../assets/sounds/splat_1.wav"),
    include_bytes!("../assets/sounds/splat_2.wav"),
    include_bytes!("../assets/sounds/splat_3.wav"),
    include_bytes!("../assets/sounds/throw.wav"),
    include_bytes!("../assets/sounds/rocket.wav"),
    include_bytes!("../assets/sounds/crash.wav"),
    include_bytes!("../assets/sounds/click.wav"),
    include_bytes!("../assets/sounds/done.wav"),
    include_bytes!("../assets/sounds/ready.wav"),
    include_bytes!("../assets/sounds/won.wav"),
    include_bytes!("../assets/sounds/lost.wav"),
    include_bytes!("../assets/sounds/crack.wav"),
    include_bytes!("../assets/sounds/cannon.wav"),
    include_bytes!("../assets/sounds/thump.wav"),
    include_bytes!("../assets/sounds/suck.wav"),
    include_bytes!("../assets/sounds/squirt.wav"),
    include_bytes!("../assets/sounds/burn.wav"),
];

struct Voice {
    kind: usize,
    clip: usize,
    at: f32,
    rate: f32,
    sides: [f32; 2],
    dull: f32,
    low: f32,
}

#[derive(Clone, Copy, Default)]
struct Turning {
    at: usize,
    now: [f32; 2],
    goal: [f32; 2],
}

use kit::tape::Reel;
const MARCH: &[u8] = include_bytes!("../assets/sounds/march.tape");

#[derive(Default)]
struct Tune {
    at: usize,
    reels: [Reel; 2],
    now: f32,
    goal: f32,
}

impl Tune {
    fn fill(&mut self, out: &mut [f32]) {
        if self.goal == 0.0 && self.now < 0.001 {
            *self = Tune::default();
            return;
        }
        for frame in out.chunks_exact_mut(2) {
            self.now += (self.goal - self.now) * 0.00005;
            for (side, x) in frame.iter_mut().enumerate() {
                *x += self.reels[side].read(MARCH[self.at] >> (side * 4) & 15) * self.now;
            }
            self.at += 1;
            if self.at == MARCH.len() {
                (self.at, self.reels) = (0, Default::default());
            }
        }
    }
}

struct Mixer {
    tune: Tune,
    clips: Vec<Vec<f32>>,
    voices: Vec<Voice>,
    speech: &'static [u8],
    duck: f32,
    loops: [Turning; LOOPS],
    volume: f32,
    level: f32,
    press: f32,
}

fn clip(data: &[u8]) -> Vec<f32> {
    data[44..]
        .chunks_exact(2)
        .map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0)
        .collect()
}

impl Mixer {
    fn new() -> Mixer {
        Mixer {
            tune: Tune::default(),
            clips: CLIPS.iter().map(|c| clip(c)).collect(),
            voices: Vec::with_capacity(VOICES),
            speech: &[],
            duck: 0.0,
            loops: Default::default(),
            volume: 0.0,
            level: 0.0,
            press: 0.0,
        }
    }

    fn add(&mut self, voice: Voice) {
        let loud = |v: &Voice| v.sides[0] + v.sides[1];
        let quiet = |a: &(usize, f32), b: &(usize, f32)| a.1.total_cmp(&b.1);
        let same = self.voices.iter().filter(|v| v.kind == voice.kind).count();
        let full = same >= SETS[voice.kind].2;
        if full || self.voices.len() >= VOICES {
            let rivals = self.voices.iter().enumerate().filter(|(_, v)| !full || v.kind == voice.kind);
            let left = |v: &Voice| loud(v) * (1.0 - v.at.max(0.0) / self.clips[v.clip].len() as f32);
            let Some((n, least)) = rivals.map(|(n, v)| (n, left(v))).min_by(quiet) else {
                return;
            };
            if least >= loud(&voice) {
                return;
            }
            self.voices.swap_remove(n);
        }
        self.voices.push(voice);
    }

    fn fill(&mut self, out: &mut [f32]) {
        out.fill(0.0);
        for v in &mut self.voices {
            let data = &self.clips[v.clip];
            for frame in out.chunks_exact_mut(2) {
                if v.at >= 0.0 {
                    let i = v.at as usize;
                    if i + 1 >= data.len() {
                        break;
                    }
                    let x = data[i] + (data[i + 1] - data[i]) * (v.at - i as f32);
                    v.low += (x - v.low) * v.dull;
                    frame[0] += v.low * v.sides[0];
                    frame[1] += v.low * v.sides[1];
                }
                v.at += v.rate;
            }
        }
        let clips = &self.clips;
        self.voices.retain(|v| v.at < clips[v.clip].len() as f32 - 1.0);
        for (n, l) in self.loops.iter_mut().enumerate() {
            let data = &self.clips[CLIPS.len() - LOOPS + n];
            for frame in out.chunks_exact_mut(2) {
                for side in 0..2 {
                    l.now[side] += (l.goal[side] - l.now[side]) * 0.0003;
                    frame[side] += data[l.at] * l.now[side];
                }
                l.at = (l.at + 1) % data.len();
            }
        }
        self.tune.fill(out);
        for frame in out.chunks_exact_mut(2) {
            // Keep speech centered, independent of the camera and the effect voice limit.
            if let Some((sample, rest)) = self.speech.split_first_chunk::<2>() {
                self.speech = rest;
                self.duck += (0.65 - self.duck) * 0.002;
                let voice = i16::from_le_bytes(*sample) as f32 / 32768.0;
                for x in &mut *frame {
                    *x = *x * (1.0 - self.duck) + voice;
                }
            } else if self.duck > 0.0001 {
                self.duck *= 0.9998;
                frame[0] *= 1.0 - self.duck;
                frame[1] *= 1.0 - self.duck;
            }
            self.level += (self.volume - self.level) * 0.0006;
            let peak = frame[0].abs().max(frame[1].abs());
            self.press = peak.max(self.press * 0.99993);
            let hold = if self.press > 0.75 { 0.75 / self.press } else { 1.0 };
            for x in frame {
                *x = (*x * hold * self.level).clamp(-1.0, 1.0);
            }
        }
    }
}

type Shared = Arc<Mutex<Mixer>>;

fn hold(mixer: &Mutex<Mixer>) -> MutexGuard<'_, Mixer> {
    mixer.lock().unwrap_or_else(|e| e.into_inner())
}

unsafe extern "C" fn feed(mixer: *mut std::ffi::c_void, stream: *mut SDL_AudioStream, more: std::ffi::c_int, _: std::ffi::c_int) {
    let mixer = unsafe { &*(mixer as *const Mutex<Mixer>) };
    let mut left = more.max(0) as usize / 8;
    let mut block = [0.0f32; BLOCK * 2];
    while left > 0 {
        let count = left.min(BLOCK);
        hold(mixer).fill(&mut block[..count * 2]);
        unsafe { SDL_PutAudioStreamData(stream, block.as_ptr().cast(), (count * 8) as i32) };
        left -= count;
    }
}

pub struct Sound {
    mixer: Option<Shared>,
    stream: *mut SDL_AudioStream,
    tape: Option<(PathBuf, Vec<f32>)>,
    place: Option<PathBuf>,
    pub volume: i32,
    pub mute: bool,
    pub narrator_muted: bool,
    pub music_muted: bool,
    random: u32,
    announcer: announcer::Announcer,
}

pub fn preferences() -> Option<PathBuf> {
    unsafe {
        let raw = SDL_GetPrefPath(std::ptr::null(), c"Plastic Battalion".as_ptr());
        if raw.is_null() {
            return None;
        }
        let path = PathBuf::from(std::ffi::CStr::from_ptr(raw).to_string_lossy().as_ref());
        SDL_free(raw.cast());
        Some(path.join("audio.txt"))
    }
}

impl Sound {
    pub fn new(on: bool, tape: Option<String>, place: Option<PathBuf>) -> Sound {
        let saved = place.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
        let mut saved = saved.split_whitespace();
        let volume = saved.next().and_then(|v| v.parse().ok()).unwrap_or(80).clamp(0, 100);
        let mute = saved.next() == Some("off");
        let narrator_muted = saved.next() == Some("off");
        let mut sound = Sound {
            mixer: None,
            stream: std::ptr::null_mut(),
            tape: tape.map(|t| (t.into(), Vec::new())),
            place,
            volume,
            mute,
            narrator_muted,
            music_muted: saved.next() == Some("off"),
            random: 0x1234_5677,
            announcer: Default::default(),
        };
        if !on && sound.tape.is_none() {
            return sound;
        }
        let mixer = Arc::new(Mutex::new(Mixer::new()));
        if on && sound.tape.is_none() {
            unsafe {
                let spec = SDL_AudioSpec {
                    format: SDL_AUDIO_F32,
                    channels: 2,
                    freq: RATE,
                };
                if SDL_InitSubSystem(SDL_INIT_AUDIO) {
                    sound.stream =
                        SDL_OpenAudioDeviceStream(SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK, &spec, Some(feed), Arc::as_ptr(&mixer) as *mut _);
                }
                if sound.stream.is_null() {
                    return sound;
                }
                SDL_ResumeAudioStreamDevice(sound.stream);
            }
        }
        sound.mixer = Some(mixer);
        sound.tune();
        sound
    }

    fn tune(&self) {
        if let Some(mixer) = &self.mixer {
            hold(mixer).volume = if self.mute {
                0.0
            } else {
                (self.volume as f32 / 100.0).powi(2) * 1.25
            };
        }
    }

    fn keep(&self) {
        self.tune();
        if let Some(place) = &self.place {
            let status = |muted| if muted { "off" } else { "on" };
            let _ = std::fs::write(place, format!("{} {} {} {}\n", self.volume, status(self.mute), status(self.narrator_muted), status(self.music_muted)));
        }
    }

    pub fn silence(&mut self) {
        self.mute = !self.mute;
        self.keep();
    }

    pub fn toggle_music(&mut self) {
        self.music_muted = !self.music_muted;
        self.keep();
    }

    pub fn accompany(&self, menu: bool) {
        if let Some(mixer) = &self.mixer {
            hold(mixer).tune.goal = if menu && !self.music_muted { 0.32 } else { 0.0 };
        }
    }

    pub fn toggle_narrator(&mut self) {
        self.narrator_muted = !self.narrator_muted;
        if self.narrator_muted && let Some(mixer) = &self.mixer {
            hold(mixer).speech = &[];
        }
        self.keep();
    }

    pub fn change(&mut self, steps: i32) {
        self.volume = (self.volume + steps * 10).clamp(0, 100);
        self.mute = false;
        self.keep();
    }

    pub fn says(&self) -> String {
        if self.mute || self.volume == 0 {
            "Sound: off".into()
        } else {
            format!("Sound: {}%", self.volume)
        }
    }

    fn chance(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random as f32 / u32::MAX as f32
    }

    fn voice(&mut self, noise: Noise, sides: [f32; 2], dull: f32, wild: f32) -> Voice {
        let (first, count, _, loud) = SETS[noise as usize];
        let clip = first + (self.chance() * count as f32) as usize % count;
        let late = if wild > 0.0 && noise != Noise::Clatter {
            self.chance() * 0.05 * RATE as f32
        } else {
            0.0
        };
        Voice {
            kind: noise as usize,
            clip,
            at: -late,
            rate: 1.0 + (self.chance() - 0.5) * wild,
            sides: sides.map(|s| s * loud),
            dull,
            low: 0.0,
        }
    }

    pub fn play(&mut self, noise: Noise) {
        let voice = self.voice(noise, [0.8; 2], 1.0, 0.0);
        if let Some(mixer) = &self.mixer {
            hold(mixer).add(voice);
        }
    }

    pub fn hear(&mut self, noises: &mut Vec<(Noise, Vec3, f32)>, battle: &Battle, camera: &Camera, near: f32, moving: bool) {
        let Some(mixer) = self.mixer.clone() else { return noises.clear() };
        let mut most = [[0.0f32; 4]; KINDS];
        let mut voices: Vec<Voice> = Vec::new();
        for (noise, at, gain) in noises.drain(..) {
            let (sides, far) = place(camera, at);
            let sides = sides.map(|s| s * gain * near);
            let loud = sides[0] + sides[1];
            let row = &mut most[noise as usize];
            if loud < 0.015 || loud <= row[3] {
                continue;
            }
            row[3] = loud;
            row.sort_by(|a, b| b.total_cmp(a));
            let cut = 17000.0 / (1.0 + (far / 70.0).powi(2));
            let dull = 1.0 - (-std::f32::consts::TAU * cut / RATE as f32).exp();
            voices.push(self.voice(noise, sides, dull, 0.22));
        }
        let mut goal = [[0.0f32; 2]; LOOPS];
        if moving {
            let mut add = |n: usize, at: Vec3, gain: f32| {
                let (sides, _) = place(camera, at);
                for side in 0..2 {
                    goal[n][side] = goal[n][side].hypot(sides[side] * gain * near);
                }
            };
            let unit = |id: u16| {
                let [x, z] = battle.place(id as usize);
                kit::math::vec3(x, 2., z)
            };
            for p in &battle.board.pickups {
                let at = unit(p.unit);
                if battle.board.piles[p.pile].scrap {
                    add(0, at, 0.55);
                    add(2, at, 0.4);
                } else {
                    add(0, at, 0.4);
                }
            }
            for d in &battle.board.deliveries {
                add(1, unit(d.unit), 0.6);
            }
            for &id in battle.building.iter().flatten() {
                let [x, z] = battle.board.sites[id as usize].at.map(|x| x as f32 / sim::ONE as f32);
                add(1, kit::math::vec3(x, 2., z), 0.6);
            }
        }
        let mut mixer = hold(&mixer);
        for (l, goal) in mixer.loops.iter_mut().zip(goal) {
            l.goal = goal;
        }
        for v in voices {
            mixer.add(v);
        }
    }

    pub fn reset(&mut self) {
        self.announcer = Default::default();
        if let Some(mixer) = &self.mixer {
            let mut mixer = hold(mixer);
            mixer.voices.clear();
            mixer.speech = &[];
            mixer.duck = 0.0;
            mixer.loops.fill(Turning::default());
        }
    }

    pub fn watch(&mut self, battle: &Battle, dt: f32) {
        let cues = self.announcer.watch(battle, dt);
        if cues.done { self.play(Noise::Done); }
        if cues.ready { self.play(Noise::Ready); }
        if let Some(won) = cues.won {
            self.play(if won { Noise::Won } else { Noise::Lost });
        }
        if self.announcer.due() {
            if !self.narrator_muted && let Some(mixer) = &self.mixer {
                let mut mixer = hold(mixer);
                if mixer.speech.is_empty() {
                    mixer.speech = self.announcer.start();
                }
            } else {
                // Keep caption timing and cooldowns in sync while speech is off.
                self.announcer.start();
            }
        }
    }

    pub fn caption(&self) -> &'static str {
        self.announcer.caption()
    }

    pub fn record(&mut self, dt: f32) {
        if let (Some((_, tape)), Some(mixer)) = (&mut self.tape, &self.mixer) {
            let start = tape.len();
            tape.resize(start + (dt * RATE as f32) as usize * 2, 0.0);
            hold(mixer).fill(&mut tape[start..]);
        }
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        if !self.stream.is_null() {
            unsafe { SDL_DestroyAudioStream(self.stream) };
        }
        if let Some((path, tape)) = &self.tape {
            let bytes: Vec<u8> = tape.iter().flat_map(|x| x.to_le_bytes()).collect();
            let _ = std::fs::write(path, bytes);
        }
    }
}

fn place(camera: &Camera, at: Vec3) -> ([f32; 2], f32) {
    let to = at - camera.eye();
    let far = to.length();
    let right = camera.forward().cross(Vec3::UP).normalize();
    let pan = (to.dot(right) / far.max(1.0) * 1.7).clamp(-0.85, 0.85);
    let turn = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
    let gain = 1.0 / (1.0 + (far / NEAR).powi(2));
    ([turn.cos() * gain, turn.sin() * gain], far)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loudest(mixer: &mut Mixer, blocks: usize) -> f32 {
        let mut out = [0.0; BLOCK * 2];
        (0..blocks).fold(0.0, |most, _| {
            mixer.fill(&mut out);
            out.iter().fold(most, |m, x| m.max(x.abs()))
        })
    }

    fn voice(noise: Noise, loud: f32) -> Voice {
        Voice {
            kind: noise as usize,
            clip: SETS[noise as usize].0,
            at: 0.0,
            rate: 1.0,
            sides: [loud; 2],
            dull: 1.0,
            low: 0.0,
        }
    }

    #[test]
    fn battlefield_audio_follows_the_camera() {
        let camera = Camera::new(crate::START);
        let forward = camera.forward();
        let right = forward.cross(Vec3::UP).normalize();
        let center = camera.eye() + forward * 30.;
        let (left, _) = place(&camera, center - right * 10.);
        let (right, _) = place(&camera, center + right * 10.);
        assert!(left[0] > left[1] && right[1] > right[0]);
        let (near, _) = place(&camera, center);
        let (far, _) = place(&camera, center + forward * 120.);
        assert!(near[0] > far[0] && near[1] > far[1]);
    }

    #[test]
    fn every_sound_has_its_own_files() {
        let mut next = 0;
        for (first, count, most, _) in SETS {
            assert_eq!(first, next);
            assert!(most > 0);
            next += count;
        }
        assert_eq!(next + LOOPS, CLIPS.len());
        for (n, c) in CLIPS.iter().enumerate() {
            assert_eq!(&c[..4], b"RIFF");
            assert_eq!(&c[36..40], b"data");
            let data = clip(c);
            assert!(data.iter().any(|x| x.abs() > 0.3), "{n} is silent");
            let end = data.last().unwrap().abs();
            assert!(n >= CLIPS.len() - LOOPS || end < 0.01, "{n} ends with a click");
        }
    }

    #[test]
    fn a_hundred_blasts_never_clip_and_then_go_quiet() {
        let mut mixer = Mixer::new();
        (mixer.volume, mixer.level) = (1.25, 1.25);
        for i in 0..100 {
            mixer.add(voice([Noise::Boom, Noise::Crash, Noise::Shot, Noise::Break][i % 4], 1.0));
        }
        assert!(mixer.voices.len() <= VOICES);
        assert!(mixer.voices.iter().filter(|v| v.kind == Noise::Boom as usize).count() <= SETS[Noise::Boom as usize].2);
        let loud = loudest(&mut mixer, 40);
        assert!((0.5..0.95).contains(&loud), "{loud}");
        loudest(&mut mixer, 300);
        assert!(mixer.voices.is_empty());
        assert_eq!(loudest(&mut mixer, 5), 0.0);
    }

    #[test]
    fn a_loud_sound_takes_the_place_of_a_quiet_one() {
        let mut mixer = Mixer::new();
        for _ in 0..30 {
            mixer.add(voice(Noise::Boom, 0.1));
        }
        mixer.add(voice(Noise::Boom, 0.9));
        assert!(mixer.voices.iter().any(|v| v.sides[0] == 0.9));
        mixer.add(voice(Noise::Boom, 0.01));
        assert!(mixer.voices.iter().all(|v| v.sides[0] != 0.01));
    }

    #[test]
    fn the_march_goes_round_and_fades_away() {
        let mut mixer = Mixer::new();
        (mixer.volume, mixer.level, mixer.tune.goal) = (1.0, 1.0, 0.32);
        let blocks = MARCH.len() / BLOCK + 20;
        assert!((0.15..0.5).contains(&loudest(&mut mixer, blocks)));
        assert!(mixer.tune.at < 48000 && mixer.tune.at > 0);
        mixer.tune.goal = 0.0;
        loudest(&mut mixer, 300);
        assert_eq!((loudest(&mut mixer, 5), mixer.tune.at), (0.0, 0));
    }

    #[test]
    fn mute_is_silent() {
        let mut mixer = Mixer::new();
        mixer.add(voice(Noise::Crash, 1.0));
        assert_eq!(loudest(&mut mixer, 20), 0.0);
    }
}
