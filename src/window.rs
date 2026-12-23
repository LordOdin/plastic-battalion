use ash::vk;
use sdl3_sys::everything::*;
use std::ffi::{CStr, c_char};

#[derive(Default)]
pub struct Input {
    pub quit: bool,
    pub editor: bool,
    pub browse_map: bool,
    pub skirmish: bool,
    pub drag: [f32; 2],
    pub wheel: f32,
    pub pan: [f32; 2],
    pub turn: f32,
    pub fast: bool,
    pub stats: bool,
    pub vsync: bool,
    pub mute: bool,
    pub mute_narrator: bool,
    pub mute_music: bool,
    pub volume: i32,
    pub ui_click: bool,
    pub blur: bool,
    pub screenshot: bool,
    pub fullscreen: bool,
    pub reset: bool,
    pub benchmark: bool,
    pub army: Option<usize>,
    pub restart: Option<usize>,
    pub map_order: Option<[f32; 2]>,
    pub tilt: f32,
    pub mouse: Option<[f32; 2]>,
    pub press: Option<([f32; 2], u8)>,
    pub release: Option<[f32; 2]>,
    pub send: Option<[f32; 2]>,
    pub draw: Option<crate::command::Shape>,
    pub send_up: Option<[f32; 2]>,
    pub lost_focus: bool,
    pub shift: bool,
    pub everyone: bool,
    pub halt: bool,
    pub hunt: bool,
    pub again: bool,
    pub menu: Option<usize>,
    pub train: bool,
    pub recruit: Option<sim::Kind>,
    pub gather: bool,
    pub builder: bool,
    pub work: bool,
    pub undo: bool,
    pub host: bool,
    pub start_match: bool,
    pub join: bool,
    pub cancel: bool,
    pub typed: String,
    pub erase: usize,
    pub group: Option<(usize, bool)>,
}

pub struct Window {
    pub(crate) raw: *mut SDL_Window,
    pub full: bool,
}

fn error() -> String {
    unsafe { CStr::from_ptr(SDL_GetError()) }.to_string_lossy().into_owned()
}

impl Window {
    pub fn new(width: i32, height: i32, hidden: bool) -> Result<Window, String> {
        unsafe {
            if !SDL_Init(SDL_INIT_VIDEO) {
                return Err(error());
            }
            let mut flags = SDL_WINDOW_VULKAN | SDL_WINDOW_RESIZABLE | SDL_WINDOW_HIGH_PIXEL_DENSITY;
            if hidden {
                flags |= SDL_WINDOW_HIDDEN;
            }
            let raw = SDL_CreateWindow(concat!("Plastic Battalion ", env!("CARGO_PKG_VERSION"), "\0").as_ptr().cast(), width, height, flags);
            if raw.is_null() { Err(format!("Vulkan could not be started. Try updating your graphics driver.\n\n{}", error())) } else { Ok(Window { raw, full: false }) }
        }
    }

    pub fn loader(&self) -> ash::Entry {
        unsafe {
            let get = SDL_Vulkan_GetVkGetInstanceProcAddr();
            ash::Entry::from_static_fn(ash::StaticFn { get_instance_proc_addr: std::mem::transmute::<_, vk::PFN_vkGetInstanceProcAddr>(get) })
        }
    }

    pub fn extensions(&self) -> Vec<*const c_char> {
        unsafe {
            let mut count = 0;
            let list = SDL_Vulkan_GetInstanceExtensions(&mut count);
            if list.is_null() { Vec::new() } else { std::slice::from_raw_parts(list, count as usize).to_vec() }
        }
    }

    pub fn surface(&self, instance: vk::Instance) -> Result<vk::SurfaceKHR, String> {
        unsafe {
            let mut surface = vk::SurfaceKHR::null();
            if SDL_Vulkan_CreateSurface(self.raw, instance, std::ptr::null(), &mut surface) { Ok(surface) } else { Err(error()) }
        }
    }

    pub fn pixels(&self) -> (u32, u32) {
        let (mut w, mut h) = (0, 0);
        unsafe {
            if (SDL_GetWindowFlags(self.raw) & SDL_WINDOW_MINIMIZED).0 != 0 {
                return (0, 0);
            }
            SDL_GetWindowSizeInPixels(self.raw, &mut w, &mut h);
        }
        (w.max(0) as u32, h.max(0) as u32)
    }

    pub fn toggle_fullscreen(&mut self) {
        self.full = !self.full;
        unsafe { SDL_SetWindowFullscreen(self.raw, self.full) };
    }

    pub fn rest(&self) {
        unsafe { SDL_Delay(30) };
    }

    unsafe fn typing(key: &SDL_KeyboardEvent, typed: &mut String) {
        if key.scancode == SDL_SCANCODE_V && (key.r#mod & SDL_KMOD_CTRL).0 != 0 {
            unsafe {
                let text = SDL_GetClipboardText();
                if !text.is_null() {
                    typed.extend(CStr::from_ptr(text).to_string_lossy().chars().take(60).filter(|c| c.is_ascii_graphic()));
                    SDL_free(text.cast());
                }
            }
            return;
        }
        let pad = [
            SDL_SCANCODE_KP_0, SDL_SCANCODE_KP_1, SDL_SCANCODE_KP_2, SDL_SCANCODE_KP_3, SDL_SCANCODE_KP_4,
            SDL_SCANCODE_KP_5, SDL_SCANCODE_KP_6, SDL_SCANCODE_KP_7, SDL_SCANCODE_KP_8, SDL_SCANCODE_KP_9,
        ];
        if let Some(n) = pad.iter().position(|p| *p == key.scancode) {
            typed.push((b'0' + n as u8) as char);
        } else if key.scancode == SDL_SCANCODE_KP_PERIOD {
            typed.push('.');
        } else if let Some(c) = char::from_u32(key.key.0).filter(|c| c.is_ascii_digit() || *c == '.') {
            typed.push(c);
        }
    }

    pub fn pretend(&self, act: &str, x: f32, y: f32) {
        unsafe {
            let (mut w, mut h) = (1, 1);
            SDL_GetWindowSize(self.raw, &mut w, &mut h);
            let (x, y) = (x * w as f32, y * h as f32);
            let mut event = SDL_Event::default();
            let mut button = |kind: SDL_EventType, which: i32, clicks: u8| {
                event.button.r#type = kind;
                event.button.button = which as u8;
                event.button.clicks = clicks;
                event.button.x = x;
                event.button.y = y;
            };
            match act {
                "press" => button(SDL_EVENT_MOUSE_BUTTON_DOWN, SDL_BUTTON_LEFT as i32, 1),
                "double" => button(SDL_EVENT_MOUSE_BUTTON_DOWN, SDL_BUTTON_LEFT as i32, 2),
                "release" => button(SDL_EVENT_MOUSE_BUTTON_UP, SDL_BUTTON_LEFT as i32, 1),
                "send" => button(SDL_EVENT_MOUSE_BUTTON_DOWN, SDL_BUTTON_RIGHT as i32, 1),
                "send_up" => button(SDL_EVENT_MOUSE_BUTTON_UP, SDL_BUTTON_RIGHT as i32, 1),
                "move" => {
                    event.motion.r#type = SDL_EVENT_MOUSE_MOTION;
                    event.motion.x = x;
                    event.motion.y = y;
                }
                "shift" => return SDL_SetModState(SDL_KMOD_LSHIFT),
                "ctrl" => return SDL_SetModState(SDL_KMOD_LCTRL),
                "plain" => return SDL_SetModState(SDL_KMOD_NONE),
                _ => {
                    let (code, held) = match act.split_once('+') {
                        Some((_, key)) => (key, SDL_KMOD_LCTRL),
                        None => (act, SDL_KMOD_NONE),
                    };
                    let name = std::ffi::CString::new(code).unwrap_or_default();
                    event.key.r#type = SDL_EVENT_KEY_DOWN;
                    event.key.scancode = SDL_GetScancodeFromName(name.as_ptr());
                    event.key.key = SDL_GetKeyFromScancode(event.key.scancode, SDL_KMOD_NONE, false);
                    event.key.r#mod = held;
                }
            }
            SDL_PushEvent(&mut event);
        }
    }

    pub fn input(&mut self, ui: &mut crate::ui::Ui) -> Input {
        let mut input = Input::default();
        unsafe {
            let (mut w, mut h) = (1, 1);
            SDL_GetWindowSize(self.raw, &mut w, &mut h);
            let at = |x: f32, y: f32| [x / w.max(1) as f32, y / h.max(1) as f32];
            let mut event = SDL_Event::default();
            while SDL_PollEvent(&mut event) {
                match SDL_EventType(event.r#type) {
                    SDL_EVENT_QUIT => input.quit = true,
                    SDL_EVENT_WINDOW_FOCUS_LOST => input.lost_focus = true,
                    SDL_EVENT_MOUSE_WHEEL => input.wheel += event.wheel.y,
                    SDL_EVENT_MOUSE_MOTION => {
                        input.mouse = Some(at(event.motion.x, event.motion.y));
                        ui.pointer(input.mouse.unwrap(), 0);
                        if (event.motion.state & SDL_BUTTON_MMASK).0 != 0 {
                            input.drag[0] += event.motion.xrel;
                            input.drag[1] += event.motion.yrel;
                        }
                    }
                    SDL_EVENT_MOUSE_BUTTON_DOWN => {
                        let place = at(event.button.x, event.button.y);
                        let left = event.button.button as i32 == SDL_BUTTON_LEFT as i32;
                        if ui.pointer(place, left as i32) {
                            if event.button.button as i32 == SDL_BUTTON_RIGHT as i32 {
                                input.map_order = ui.map_point();
                            }
                            continue;
                        }
                        match event.button.button as i32 {
                            b if b == SDL_BUTTON_LEFT as i32 => input.press = Some((place, event.button.clicks)),
                            b if b == SDL_BUTTON_RIGHT as i32 => {
                                input.send = Some(place);
                                let mods = SDL_GetModState();
                                input.draw = if (mods & SDL_KMOD_SHIFT).0 != 0 {
                                    Some(crate::command::Shape::Square)
                                } else if (mods & SDL_KMOD_CTRL).0 != 0 {
                                    Some(crate::command::Shape::Stroke)
                                } else {
                                    None
                                };
                            }
                            _ => {}
                        }
                    }
                    SDL_EVENT_MOUSE_BUTTON_UP if event.button.button as i32 == SDL_BUTTON_RIGHT as i32 => {
                        input.send_up = Some(at(event.button.x, event.button.y));
                    }
                    SDL_EVENT_MOUSE_BUTTON_UP if event.button.button as i32 == SDL_BUTTON_LEFT as i32 => {
                        let place = at(event.button.x, event.button.y);
                        if !ui.pointer(place, 2) { input.release = Some(place); }
                    }
                    SDL_EVENT_KEY_DOWN if event.key.scancode == SDL_SCANCODE_BACKSPACE => input.erase += 1,
                    SDL_EVENT_KEY_DOWN if !event.key.repeat => {
                        Self::typing(&event.key, &mut input.typed);
                        match event.key.scancode {
                        SDL_SCANCODE_ESCAPE => input.cancel = true,
                        SDL_SCANCODE_F9 => input.host = true,
                        SDL_SCANCODE_F10 => input.join = true,
                        SDL_SCANCODE_F1 => input.stats = true,
                        SDL_SCANCODE_M if (event.key.r#mod & SDL_KMOD_SHIFT).0 != 0 => input.mute_narrator = true,
                        SDL_SCANCODE_M => input.mute = true,
                        SDL_SCANCODE_EQUALS | SDL_SCANCODE_KP_PLUS => input.volume += 1,
                        SDL_SCANCODE_MINUS | SDL_SCANCODE_KP_MINUS => input.volume -= 1,
                        SDL_SCANCODE_F2 => input.vsync = true,
                        SDL_SCANCODE_F3 => input.benchmark = true,
                        SDL_SCANCODE_F4 => input.blur = true,
                        SDL_SCANCODE_F5 => input.army = Some(0),
                        SDL_SCANCODE_F6 => input.army = Some(1),
                        SDL_SCANCODE_F7 => input.army = Some(2),
                        SDL_SCANCODE_F8 => input.army = Some(3),
                        SDL_SCANCODE_RETURN => input.again = true,
                        SDL_SCANCODE_B => input.builder = true,
                        SDL_SCANCODE_Z => input.menu = Some(0),
                        SDL_SCANCODE_X => input.menu = Some(1),
                        SDL_SCANCODE_C => input.menu = Some(2),
                        SDL_SCANCODE_V => input.menu = Some(3),
                        SDL_SCANCODE_N => input.menu = Some(4),
                        SDL_SCANCODE_L => input.menu = Some(5),
                        SDL_SCANCODE_J => input.menu = Some(6),
                        SDL_SCANCODE_K => input.menu = Some(7),
                        SDL_SCANCODE_Y => input.menu = Some(8),
                        SDL_SCANCODE_U => input.menu = Some(9),
                        SDL_SCANCODE_I => input.menu = Some(10),
                        SDL_SCANCODE_O => input.menu = Some(11),
                        SDL_SCANCODE_T => input.train = true,
                        SDL_SCANCODE_G => input.undo = true,
                        SDL_SCANCODE_H => input.halt = true,
                        SDL_SCANCODE_A if (event.key.r#mod & SDL_KMOD_CTRL).0 != 0 => input.everyone = true,
                        code if (SDL_SCANCODE_1.0..=SDL_SCANCODE_9.0).contains(&code.0) => {
                            input.group = Some(((code.0 - SDL_SCANCODE_1.0) as usize, (event.key.r#mod & SDL_KMOD_CTRL).0 != 0));
                        }
                        SDL_SCANCODE_F11 => input.fullscreen = true,
                        SDL_SCANCODE_F12 => input.screenshot = true,
                        SDL_SCANCODE_HOME => input.reset = true,
                        _ => {}
                    }
                    }
                    _ => {}
                }
            }
            let keys = SDL_GetKeyboardState(std::ptr::null_mut());
            let held = |a: SDL_Scancode, b: SDL_Scancode| (*keys.add(a.0 as usize) || *keys.add(b.0 as usize)) as i32 as f32;
            input.pan[0] = held(SDL_SCANCODE_D, SDL_SCANCODE_RIGHT) - held(SDL_SCANCODE_A, SDL_SCANCODE_LEFT);
            input.pan[1] = held(SDL_SCANCODE_W, SDL_SCANCODE_UP) - held(SDL_SCANCODE_S, SDL_SCANCODE_DOWN);
            input.turn = held(SDL_SCANCODE_E, SDL_SCANCODE_E) - held(SDL_SCANCODE_Q, SDL_SCANCODE_Q);
            input.tilt = held(SDL_SCANCODE_R, SDL_SCANCODE_R) - held(SDL_SCANCODE_F, SDL_SCANCODE_F);
            input.shift = (SDL_GetModState() & SDL_KMOD_SHIFT).0 != 0;
            input.fast = input.shift;
            input.hunt = (SDL_GetModState() & SDL_KMOD_CTRL).0 != 0;
            if input.hunt {
                input.pan = [0.0; 2];
            }
        }
        input
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            SDL_DestroyWindow(self.raw);
            SDL_Quit();
        }
    }
}

pub fn alert(message: &str) {
    let text = std::ffi::CString::new(message).unwrap_or_default();
    unsafe { SDL_ShowSimpleMessageBox(SDL_MESSAGEBOX_ERROR, c"Plastic Battalion".as_ptr(), text.as_ptr(), std::ptr::null_mut()) };
}
