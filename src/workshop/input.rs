use super::*;
use sdl3_sys::everything::*;
use std::ffi::{CStr, CString, c_char, c_void};
use std::sync::mpsc::{self, Sender};

// SDL may invoke this callback on another thread. Only transfer an owned path.
unsafe extern "C" fn chosen(data: *mut c_void, files: *const *const c_char, _: i32) {
    unsafe {
        let tx = Box::from_raw(data as *mut Sender<Option<PathBuf>>);
        let p = if files.is_null() || (*files).is_null() {
            None
        } else {
            Some(PathBuf::from(CStr::from_ptr(*files).to_string_lossy().into_owned()))
        };
        let _ = tx.send(p);
    }
}
pub fn dialog(win: &window::Window, ext: &str, save: bool) -> Option<PathBuf> {
    let (tx, rx) = mpsc::channel::<Option<PathBuf>>();
    let data = Box::into_raw(Box::new(tx)) as *mut c_void;
    let title = CString::new(format!("Workshop / {ext}")).unwrap();
    let pattern = CString::new(ext).unwrap();
    let filter = SDL_DialogFileFilter { name: title.as_ptr(), pattern: pattern.as_ptr() };
    unsafe {
        if save {
            SDL_ShowSaveFileDialog(Some(chosen), data, win.raw, &filter, 1, std::ptr::null())
        } else {
            SDL_ShowOpenFileDialog(Some(chosen), data, win.raw, &filter, 1, std::ptr::null(), false)
        }
        loop {
            SDL_PumpEvents();
            match rx.recv_timeout(std::time::Duration::from_millis(10)) {
                Ok(p) => return p,
                Err(mpsc::RecvTimeoutError::Disconnected) => return None,
                _ => {}
            }
        }
    }
}
impl Editor {
    fn hotkey(&mut self, key: SDL_Scancode, mods: SDL_Keymod, win: &window::Window) -> Res<()> {
        let ctrl = (mods & SDL_KMOD_CTRL).0 != 0;
        let shift = (mods & SDL_KMOD_SHIFT).0 != 0;
        if self.drag.is_some() {
            if key == SDL_SCANCODE_ESCAPE {
                self.up()
            }
            return Ok(());
        }
        if self.pending.is_some() {
            if key == SDL_SCANCODE_ESCAPE {
                self.pending = None
            }
            return Ok(());
        }
        if let Some((_, v)) = &mut self.field {
            match key {
                SDL_SCANCODE_ESCAPE => self.field = None,
                SDL_SCANCODE_RETURN | SDL_SCANCODE_KP_ENTER => self.submit()?,
                SDL_SCANCODE_BACKSPACE => {
                    v.pop();
                }
                SDL_SCANCODE_A if ctrl => v.clear(),
                SDL_SCANCODE_V if ctrl => unsafe {
                    let t = SDL_GetClipboardText();
                    if !t.is_null() {
                        v.extend(CStr::from_ptr(t).to_string_lossy().chars().filter(|c| !c.is_control()).take(120));
                        SDL_free(t.cast());
                    }
                },
                _ => {}
            }
            return Ok(());
        }
        if self.view.fly
            && matches!(key, SDL_SCANCODE_W | SDL_SCANCODE_E | SDL_SCANCODE_Q | SDL_SCANCODE_S | SDL_SCANCODE_D | SDL_SCANCODE_A)
        {
            return Ok(());
        }
        let cmd = match key {
            SDL_SCANCODE_ESCAPE => {
                self.view.set_fly(false);
                self.drag = None;
                self.drawing.clear();
                self.tool = Tool::Select;
                self.selected = None;
                self.probe.clear();
                self.rebake();
                return Ok(());
            }
            SDL_SCANCODE_RETURN if !self.drawing.is_empty() => return self.finish_area(),
            SDL_SCANCODE_BACKSPACE if !self.drawing.is_empty() => {
                self.drawing.pop();
                return Ok(());
            }
            SDL_SCANCODE_Z if ctrl => "undo",
            SDL_SCANCODE_Y if ctrl => "redo",
            SDL_SCANCODE_D if ctrl => "duplicate",
            SDL_SCANCODE_S if ctrl && shift => "saveas",
            SDL_SCANCODE_S if ctrl => "save",
            SDL_SCANCODE_O if ctrl => "open",
            SDL_SCANCODE_N if ctrl => "new",
            SDL_SCANCODE_Q => "pick",
            SDL_SCANCODE_W => "move",
            SDL_SCANCODE_E => "rotate",
            SDL_SCANCODE_R => "scale",
            SDL_SCANCODE_2 | SDL_SCANCODE_T => "top",
            SDL_SCANCODE_3 => "persp",
            SDL_SCANCODE_F if shift => "fly",
            SDL_SCANCODE_F => "focus",
            SDL_SCANCODE_C => "overlays",
            SDL_SCANCODE_HOME => "home",
            SDL_SCANCODE_DELETE => "delete",
            SDL_SCANCODE_F5 => "play",
            _ => return Ok(()),
        };
        self.action(cmd, win)
    }
    pub fn events(&mut self, win: &mut window::Window, ui: &mut ui::Ui, dt: f32) -> Res<()> {
        unsafe {
            let (mut w, mut h) = (1, 1);
            SDL_GetWindowSize(win.raw, &mut w, &mut h);
            let dims = Vec2::new(w.max(1) as f32, h.max(1) as f32);
            let at = |x: f32, y: f32| Vec2::new(x, y) / dims;
            let mut event = SDL_Event::default();
            while SDL_PollEvent(&mut event) {
                match SDL_EventType(event.r#type) {
                    SDL_EVENT_QUIT => {
                        self.up();
                        if self.pending.is_none() {
                            self.action("quit", win)?
                        }
                    }
                    SDL_EVENT_WINDOW_FOCUS_LOST => self.up(),
                    SDL_EVENT_TEXT_INPUT => {
                        if let Some((_, v)) = &mut self.field
                            && !event.text.text.is_null()
                        {
                            v.extend(
                                CStr::from_ptr(event.text.text)
                                    .to_string_lossy()
                                    .chars()
                                    .filter(|c| !c.is_control())
                                    .take(140usize.saturating_sub(v.len())),
                            );
                        }
                    }
                    SDL_EVENT_KEY_DOWN => {
                        if !event.key.repeat || event.key.scancode == SDL_SCANCODE_BACKSPACE {
                            if event.key.scancode == SDL_SCANCODE_F11 {
                                win.toggle_fullscreen()
                            } else {
                                self.hotkey(event.key.scancode, event.key.r#mod, win)?
                            }
                        }
                    }
                    SDL_EVENT_MOUSE_MOTION => {
                        let p = at(event.motion.x, event.motion.y);
                        ui.pointer(p.to_array(), 0);
                        self.motion(p * self.view.size);
                    }
                    SDL_EVENT_MOUSE_WHEEL if self.pending.is_none() => {
                        if self.mouse.x < 274. {
                            self.action(if event.wheel.y > 0. { "prev" } else { "next" }, win)?
                        } else if self.mouse.x < self.view.size.x - 274. {
                            let before = self.view.ground(self.mouse);
                            self.view.dist = (self.view.dist * (-event.wheel.y * 0.13).exp()).clamp(1.5, 4000.);
                            if self.view.top
                                && let Some((a, b)) = before.zip(self.view.ground(self.mouse))
                            {
                                self.view.target += flat(a - b)
                            }
                        }
                    }
                    SDL_EVENT_MOUSE_BUTTON_DOWN | SDL_EVENT_MOUSE_BUTTON_UP => {
                        let b = event.button.button;
                        let down = SDL_EventType(event.r#type) == SDL_EVENT_MOUSE_BUTTON_DOWN;
                        let p = at(event.button.x, event.button.y);
                        self.mouse = p * self.view.size;
                        let hit = ui.pointer(
                            p.to_array(),
                            if b != 1 {
                                0
                            } else if down {
                                1
                            } else {
                                2
                            },
                        );
                        if !down {
                            if self.drag.is_some() {
                                self.up()
                            }
                            let act = ui.editor_action();
                            if self.pending.is_none() || act == "cancel" || self.pending.as_deref() == Some(&act) {
                                self.action(&act, win)?
                            }
                        } else if !hit && self.pending.is_none() {
                            self.submit()?;
                            self.down(b, event.button.clicks > 1, (SDL_GetModState() & SDL_KMOD_ALT).0 != 0)?;
                        }
                    }
                    _ => {}
                }
            }
            if self.field.is_some() != SDL_TextInputActive(win.raw) {
                if self.field.is_some() {
                    SDL_StartTextInput(win.raw);
                } else {
                    SDL_StopTextInput(win.raw);
                }
            }
            if self.view.fly && self.field.is_none() && self.pending.is_none() {
                let keys = SDL_GetKeyboardState(std::ptr::null_mut());
                let k = |code: SDL_Scancode| *keys.add(code.0 as usize) as u8 as f32;
                let v = self.view.right() * (k(SDL_SCANCODE_D) - k(SDL_SCANCODE_A))
                    + self.view.forward() * (k(SDL_SCANCODE_W) - k(SDL_SCANCODE_S))
                    + Vec3::Y * (k(SDL_SCANCODE_E) - k(SDL_SCANCODE_Q));
                self.view.target += v * dt * if (SDL_GetModState() & SDL_KMOD_SHIFT).0 != 0 { 250. } else { 50. };
            }
        }
        Ok(())
    }
}
