use sdl3_sys::everything::{SDL_DelayPrecise, SDL_GetTicksNS};

pub const DEFAULT_FPS_LIMIT: u32 = 0;

pub struct Pace {
    interval: u64,
    next: u64,
}

impl Pace {
    pub fn new(max_fps: u32) -> Pace {
        Pace { interval: 1_000_000_000u64.checked_div(max_fps as u64).unwrap_or(0), next: 0 }
    }

    pub fn wait(&mut self) {
        if self.interval == 0 {
            return;
        }
        let now = unsafe { SDL_GetTicksNS() };
        if now < self.next {
            unsafe { SDL_DelayPrecise(self.next - now) };
        }
        self.next = (self.next + self.interval).max(now);
    }
}
