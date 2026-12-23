//! Local battle commentary. The simulation and network never depend on playback.
use super::{Battle, RATE};
use sim::{Event, Make, SITE};

// Later entries take precedence when several things happen in one burst.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Call {
    Enemy,
    Built,
    Complete,
    Attack,
    Killed,
    Headquarters,
    Double,
    Base,
    Destroyed,
    Triple,
    Overkill,
    Victory,
    Defeat,
}
use Call::*;

const LINES: [(&str, &[u8], f32); Defeat as usize + 1] = [
    ("Enemy unit destroyed", include_bytes!("../../assets/sounds/announcer/enemy_unit_destroyed.wav"), 12.0),
    ("Unit built", include_bytes!("../../assets/sounds/announcer/unit_built.wav"), 4.0),
    ("Construction complete", include_bytes!("../../assets/sounds/announcer/construction_complete.wav"), 4.0),
    ("Unit under attack", include_bytes!("../../assets/sounds/announcer/unit_under_attack.wav"), 15.0),
    ("Unit killed", include_bytes!("../../assets/sounds/announcer/unit_killed.wav"), 8.0),
    ("Headquarters online", include_bytes!("../../assets/sounds/announcer/headquarters_online.wav"), 4.0),
    ("Double kill!", include_bytes!("../../assets/sounds/announcer/double_kill.wav"), 6.0),
    ("Base under attack", include_bytes!("../../assets/sounds/announcer/base_under_attack.wav"), 12.0),
    ("Building destroyed", include_bytes!("../../assets/sounds/announcer/building_destroyed.wav"), 5.0),
    ("Triple kill!", include_bytes!("../../assets/sounds/announcer/triple_kill.wav"), 6.0),
    ("Overkill!", include_bytes!("../../assets/sounds/announcer/overkill.wav"), 8.0),
    ("Victory!", include_bytes!("../../assets/sounds/announcer/victory.wav"), 0.0),
    ("Defeat", include_bytes!("../../assets/sounds/announcer/defeat.wav"), 0.0),
];

#[derive(Default)]
pub(super) struct Cues {
    pub done: bool,
    pub ready: bool,
    pub won: Option<bool>,
}

#[derive(Default)]
pub(super) struct Announcer {
    health: Vec<u8>,
    sites: Vec<(bool, i32)>,
    initialized: bool,
    ended: bool,
    streak: u8,
    streak_time: f32,
    cooldown: [f32; LINES.len()],
    pending: Option<Call>,
    gap: f32,
    caption: &'static str,
}

impl Announcer {
    fn queue(&mut self, call: Call) {
        if self.cooldown[call as usize] <= 0.0 {
            self.pending = self.pending.max(Some(call));
        }
    }

    pub(super) fn watch(&mut self, battle: &Battle, dt: f32) -> Cues {
        let mut cues = Cues::default();
        self.gap -= dt;
        if self.ended {
            return cues;
        }
        for t in &mut self.cooldown {
            *t -= dt;
        }
        self.streak_time -= dt;
        let ours = |id: u16| {
            if id & SITE != 0 {
                battle.board.sites.get((id & !SITE) as usize).is_some_and(|s| s.army == battle.side)
            } else {
                battle.units.get(id as usize).is_some_and(|u| u.army & 127 == battle.side)
            }
        };
        // Units are appended, including when a loss offsets production on the same tick.
        if self.initialized {
            if battle.units[self.health.len()..].iter().any(|u| u.army & 127 == battle.side) {
                cues.ready = true;
                self.queue(Built);
            }
            if self.health.iter().zip(&battle.health).enumerate().any(|(i, (&old, &hp))| {
                hp > 0 && hp < old && ours(i as u16)
            }) {
                self.queue(Attack);
            }
        }
        self.health.clone_from(&battle.health);
        self.sites.resize(battle.board.sites.len(), (false, 0));
        for (i, site) in battle.board.sites.iter().enumerate() {
            let (ready, hp) = self.sites[i];
            self.sites[i] = (site.ready(), site.health);
            if self.initialized && site.army == battle.side {
                if site.ready() && !ready {
                    cues.done = true;
                    self.queue(if site.make == Make::Quarters { Headquarters } else { Complete });
                }
                if site.make.outpost() && site.alive() && site.health < hp {
                    self.queue(Base);
                }
            }
        }
        self.initialized = true;
        for &event in &battle.events {
            match event {
                Event::Fall { unit, .. } if ours(unit) => self.queue(Killed),
                Event::Fall { by, .. } if ours(by) => {
                    self.streak = if self.streak_time <= 0.0 { 1 } else { self.streak.saturating_add(1) };
                    self.streak_time = 4.0;
                    match self.streak {
                        1 => self.queue(Enemy),
                        2 => self.queue(Double),
                        3 => self.queue(Triple),
                        4 => self.queue(Overkill),
                        _ => (),
                    }
                }
                Event::Crash { site, .. } if ours(site | SITE) && battle.board.sites[site as usize].make.outpost() => {
                    self.queue(Destroyed);
                }
                _ => (),
            }
        }
        if let Some(winner) = battle.winner() {
            self.ended = true;
            let won = winner == battle.side;
            cues.won = Some(won);
            self.queue(if won { Victory } else { Defeat });
        }
        cues
    }

    pub(super) fn due(&self) -> bool {
        // Wait briefly for simultaneous kills to resolve to a single, higher call.
        self.gap <= 0.0 && self.pending.is_some_and(|call| {
            !matches!(call, Enemy | Double | Triple) || self.streak_time <= 3.6
        })
    }

    pub(super) fn start(&mut self) -> &'static [u8] {
        let call = self.pending.take().expect("announcement due");
        let (caption, wav, cooldown) = LINES[call as usize];
        let samples = &wav[44..];
        self.cooldown[call as usize] = cooldown;
        self.gap = samples.len() as f32 / (2 * RATE) as f32 + 0.65;
        self.caption = caption;
        samples
    }

    pub(super) fn caption(&self) -> &'static str {
        if self.gap > 0.2 { self.caption } else { "" }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound::{Mixer, Sound, hold};
    use sim::{Act, Kind, Order};

    fn battle() -> Battle {
        Battle::new(0, &[], 0, crate::GAME, 5, None)
    }

    fn fall(unit: u16, by: u16) -> Event {
        Event::Fall { unit, by, kind: Kind::Soldier, blast: None }
    }

    #[test]
    fn local_damage_loss_and_production_follow_both_player_sides() {
        for side in 0..2 {
            let mut b = battle();
            b.side = side;
            let own = side as usize;
            let mut a = Announcer::default();
            a.watch(&b, 0.0);
            b.health[1 - own] -= 5;
            a.watch(&b, 0.1);
            assert_eq!(a.pending, None);
            b.health[own] -= 5;
            a.watch(&b, 0.1);
            assert_eq!(a.pending, Some(Attack));
            a.start();
            b.health[own] -= 5;
            a.watch(&b, 3.0);
            assert_eq!(a.pending, None);
            b.events.push(fall(side as u16, 1 - side as u16));
            b.units.push(b.units[own]);
            b.health.push(100);
            assert!(a.watch(&b, 0.1).ready);
            assert_eq!(a.pending, Some(Killed));
            a.start();
            b.events.clear();
            b.units.push(b.units[1 - own]);
            b.health.push(100);
            assert!(!a.watch(&b, 2.0).ready);
            assert_eq!(a.pending, None);
            b.units.push(b.units[own]);
            b.health.push(100);
            a.watch(&b, 0.1);
            assert_eq!(a.pending, Some(Built));
        }
    }

    #[test]
    fn rapid_kills_coalesce_then_expire_and_results_win() {
        let mut b = battle();
        b.units.extend([b.units[1]; 3]);
        b.health.extend([100; 3]);
        for (i, call) in [Enemy, Double, Triple, Overkill].into_iter().enumerate() {
            let mut a = Announcer::default();
            b.events = vec![fall(1, 1)]; // Enemy friendly fire.
            a.watch(&b, 0.0);
            assert_eq!(a.pending, None);
            b.events = (1..=i + 1).map(|id| fall(id as u16, 0)).collect();
            a.watch(&b, 0.05);
            assert_eq!(a.pending, Some(call));
            assert_eq!(a.due(), call == Overkill);
            b.events.clear();
            a.watch(&b, 0.45);
            assert!(a.due());
            a.start();
            b.events.push(fall(1, 0));
            a.watch(&b, 13.0);
            assert_eq!(a.pending, Some(Enemy));
            b.board.over = Some((i % 2) as u8);
            assert_eq!(a.watch(&b, 0.1).won, Some(i % 2 == 0));
            assert_eq!(a.pending, Some(if i % 2 == 0 { Victory } else { Defeat }));
            a.start();
            assert!(a.watch(&b, 5.0).won.is_none());
            assert_eq!(a.pending, None);
            b.board.over = None;
        }
    }

    #[test]
    fn construction_and_training_produce_real_cues() {
        let mut b = battle();
        let mut a = Announcer::default();
        let [x, z] = crate::scene::HOME;
        a.watch(&b, 0.0);
        b.order(Order { army: 0, units: vec![0], act: Act::Build { make: Make::Quarters as u8, x, z } });
        b.skip(52);
        assert!(a.watch(&b, 52.0).done);
        assert_eq!(a.pending, Some(Headquarters));
        a.start();
        let hq = b.board.sites.iter().position(|s| s.army == 0).unwrap();
        b.order(Order { army: 0, units: vec![], act: Act::Train { site: hq as u16 } });
        b.skip(Kind::Truck.ticks() as u32 / sim::TICKS_PER_SECOND + 2);
        assert!(a.watch(&b, 5.0).ready);
        assert_eq!(a.pending, Some(Built));
        a.start();
        b.board.sites[hq].health -= 10;
        a.watch(&b, 3.0);
        assert_eq!(a.pending, Some(Base));
        b.events.push(Event::Crash { site: hq as u16, by: 1 });
        a.watch(&b, 0.1);
        assert_eq!(a.pending, Some(Destroyed));
    }

    #[test]
    fn muting_speech_keeps_effects_and_captions_and_survives_restart() {
        let prefs = std::env::temp_dir().join(format!("pb-narrator-test-{}.txt", std::process::id()));
        std::fs::write(&prefs, "60 on\n").unwrap();
        let mut sound = Sound::new(false, None, Some(prefs.clone()));
        assert!(!sound.narrator_muted);
        sound.mixer = Some(std::sync::Arc::new(std::sync::Mutex::new(Mixer::new())));
        let mut b = battle();
        sound.watch(&b, 0.0);
        b.health[0] -= 1;
        sound.watch(&b, 0.1);
        sound.toggle_narrator();
        sound.play(crate::sound::Noise::Click);
        b.events.push(fall(0, 1));
        sound.watch(&b, 3.0);
        assert_eq!(sound.caption(), "Unit killed");
        {
            let mixer = hold(sound.mixer.as_ref().unwrap());
            assert!(mixer.speech.is_empty() && !mixer.voices.is_empty() && mixer.volume > 0.0);
        }
        let saved = Sound::new(false, None, Some(prefs.clone()));
        assert!(saved.narrator_muted && !saved.mute && saved.volume == 60);
        sound.toggle_narrator();
        b.events.clear();
        b.board.over = Some(0);
        sound.watch(&b, 3.0);
        assert!(!hold(sound.mixer.as_ref().unwrap()).speech.is_empty());
        std::fs::remove_file(prefs).unwrap();
    }

    #[test]
    fn recordings_are_centered_and_respect_mute_and_reset() {
        let mut mixer = Mixer::new();
        for (name, wav, _) in LINES {
            assert_eq!(&wav[36..40], b"data");
            assert_eq!(&wav[20..24], &[1, 0, 1, 0]);
            assert_eq!(&wav[24..28], &RATE.to_le_bytes());
            assert_eq!(&wav[34..36], &[16, 0]);
            let mut out = vec![0.0; wav.len() - 44];
            mixer.speech = &wav[44..];
            mixer.fill(&mut out);
            assert!(out.iter().all(|&x| x == 0.0));
            mixer.speech = &wav[44..];
            mixer.volume = 0.8;
            mixer.fill(&mut out);
            assert!(out.chunks_exact(2).all(|pair| pair[0] == pair[1]));
            assert!(out.iter().any(|x| x.abs() > 0.3), "{name}");
            assert!(mixer.speech.is_empty());
            mixer.level = 0.0;
            mixer.volume = 0.0;
        }
        let mut sound = Sound::new(false, None, None);
        sound.mixer = Some(std::sync::Arc::new(std::sync::Mutex::new(mixer)));
        let mut b = battle();
        sound.watch(&b, 0.0);
        b.health[0] -= 1;
        sound.watch(&b, 0.1);
        assert_eq!(sound.caption(), "Unit under attack");
        assert!(!hold(sound.mixer.as_ref().unwrap()).speech.is_empty());
        sound.reset();
        assert!(hold(sound.mixer.as_ref().unwrap()).speech.is_empty());
        assert_eq!(sound.caption(), "");
    }
}
