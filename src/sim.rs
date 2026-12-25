//! Linux stand-in for win.rs, used only to test the cat's logic and drawing off Windows.
//! Same API; windows are kept in memory so a test harness can composite "screenshots".
#![allow(dead_code)]
use crate::gfx::Img;
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }

#[derive(Debug, Clone)]
pub enum Ev {
    LDown(usize, i32, i32),
    LUp(usize, i32, i32),
    RClick(usize, i32, i32),
    CaptureLost(usize),
    Files(Vec<String>),
    TrayClick,
    TrayMenu(i32, i32),
    TrayReset,
    Hotkey,
}

thread_local! { static EVENTS: RefCell<VecDeque<Ev>> = RefCell::new(VecDeque::new()); }
pub fn push(e: Ev) { EVENTS.with(|q| q.borrow_mut().push_back(e)); }
pub fn pop() -> Option<Ev> { EVENTS.with(|q| q.borrow_mut().pop_front()) }

pub struct SimWin { pub img: Img, pub x: i32, pub y: i32, pub visible: bool, pub order: u64 }

pub struct Sim {
    pub windows: HashMap<isize, SimWin>,
    pub cursor: (i32, i32),
    pub idle: f32,
    pub area: (i32, i32, i32, i32),
    pub fg: isize,
    pub fake_windows: HashMap<isize, ((i32, i32, i32, i32), String)>,
    pub menu_items: Vec<String>,
    pub menu_choice: u32,
    pub sounds: Vec<usize>,
    pub launched: Vec<String>,
    pub sendto: Vec<(String, String, String)>,
    pub keys: Vec<i32>,
    pub run_key: Option<String>,
    pub next_handle: isize,
    pub order: u64,
    pub hidden: bool,
    pub fullscreen: bool,
    pub tray: Option<String>,
    pub proc_name: String,
}

pub static SIM: Mutex<Option<Sim>> = Mutex::new(None);

pub fn sim<R>(f: impl FnOnce(&mut Sim) -> R) -> R {
    let mut g = SIM.lock().unwrap();
    if g.is_none() {
        *g = Some(Sim {
            windows: HashMap::new(), cursor: (640, 300), idle: 0.0, area: (0, 0, 1280, 760), fg: 0,
            fake_windows: HashMap::new(), menu_items: vec![], menu_choice: 0, sounds: vec![], launched: vec![],
            sendto: vec![], keys: vec![], run_key: None, next_handle: 100, order: 0,
            hidden: false, fullscreen: false, tray: None, proc_name: String::new(),
        });
    }
    f(g.as_mut().unwrap())
}

pub fn register_class() {}

pub struct LWin { hd: isize, pub w: i32, pub h: i32, pub x: i32, pub y: i32, pub visible: bool }

impl LWin {
    pub fn new(_id: usize, w: i32, h: i32, _clickthrough: bool) -> LWin {
        let hd = sim(|s| { s.next_handle += 1; s.next_handle });
        LWin { hd, w, h, x: -2000, y: -2000, visible: false }
    }
    pub fn handle(&self) -> isize { self.hd }
    pub fn present(&mut self, img: &Img, x: i32, y: i32) {
        self.x = x; self.y = y; self.visible = true; self.w = img.w; self.h = img.h;
        let h = self.hd;
        sim(|s| {
            let order = s.windows.get(&h).map(|w| w.order).unwrap_or_else(|| { s.order += 1; s.order });
            let vis = !s.hidden;
            s.windows.insert(h, SimWin { img: img.clone(), x, y, visible: vis, order });
        });
    }
    pub fn move_to(&mut self, x: i32, y: i32) {
        self.x = x; self.y = y;
        let h = self.hd;
        sim(|s| if let Some(w) = s.windows.get_mut(&h) { w.x = x; w.y = y; });
    }
    pub fn topmost(&self) {
        let h = self.hd;
        sim(|s| { s.order += 1; let o = s.order; if let Some(w) = s.windows.get_mut(&h) { w.order = o; } });
    }
    pub fn accept_files(&self) {}
}
impl Drop for LWin {
    fn drop(&mut self) { let h = self.hd; sim(|s| { s.windows.remove(&h); }); }
}

pub fn pump(timeout_ms: u32) -> bool { std::thread::sleep(std::time::Duration::from_millis(timeout_ms as u64)); true }
pub fn work_area() -> (i32, i32, i32, i32) { sim(|s| s.area) }
pub fn cursor() -> (i32, i32) { sim(|s| s.cursor) }
pub fn set_cursor(x: i32, y: i32) { sim(|s| s.cursor = (x, y)) }
pub fn idle_seconds() -> f32 { sim(|s| s.idle) }
pub fn key_down(vk: i32) -> bool { sim(|s| s.keys.contains(&vk)) }
pub fn dpi() -> u32 { 96 }
pub fn local_time() -> (u16, u16, u16, u16, u16, u16) {
    // UTC is fine for tests; month is what matters (outfit "auto")
    let secs = crate::now_unix() as i64;
    let days = secs / 86400;
    let (mut y, mut d) = (1970i64, days);
    loop { let yl = if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 366 } else { 365 }; if d < yl { break; } d -= yl; y += 1; }
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let ml = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut m = 0; while d >= ml[m] { d -= ml[m]; m += 1; }
    let s = secs % 86400;
    (y as u16, (m + 1) as u16, (d + 1) as u16, (s / 3600) as u16, ((s / 60) % 60) as u16, (s % 60) as u16)
}
pub fn foreground() -> isize { sim(|s| s.fg) }
pub fn window_usable(h: isize) -> bool { sim(|s| s.fake_windows.contains_key(&h)) }
pub fn window_rect(h: isize) -> Option<(i32, i32, i32, i32)> { sim(|s| s.fake_windows.get(&h).map(|w| w.0)) }
pub fn window_title(h: isize) -> String { sim(|s| s.fake_windows.get(&h).map(|w| w.1.clone()).unwrap_or_default()) }
pub fn window_pid(_h: isize) -> u32 { 4242 }
pub fn process_name(_pid: u32) -> String { sim(|s| s.proc_name.clone()) }
pub fn my_pid() -> u32 { std::process::id() }
pub fn play(bytes: &'static [u8]) { sim(|s| s.sounds.push(bytes.len())) }
pub fn stop_sound() {}
pub fn open_path(_p: &str) {}
pub fn pick_files(_owner: isize) -> Vec<String> { vec![] }

pub struct Menu { items: Vec<String> }
impl Menu {
    pub fn new() -> Menu { Menu { items: vec![] } }
    pub fn item(&mut self, id: u32, text: &str, checked: bool, enabled: bool) {
        self.items.push(format!("{}{}{} [{}]", if checked { "(x) " } else { "" }, text, if enabled { "" } else { " (disabled)" }, id));
    }
    pub fn sep(&mut self) { self.items.push("-----".into()); }
    pub fn sub(&mut self, text: &str, m: Menu) {
        self.items.push(format!("{} >", text));
        for i in m.items { self.items.push(format!("    {}", i)); }
    }
    pub fn track(self, _owner: isize, _x: i32, _y: i32) -> u32 {
        sim(|s| { s.menu_items = self.items; std::mem::take(&mut s.menu_choice) })
    }
}

pub fn run_key_get(_name: &str) -> Option<String> { sim(|s| s.run_key.clone()) }
pub fn run_key_set(_name: &str, value: Option<&str>) -> bool { sim(|s| s.run_key = value.map(|v| v.to_string())); true }
pub fn already_running() -> bool { false }
pub fn message_box(_text: &str) {}
pub fn nectarlink_sendto_devices() -> Vec<(String, String, String)> { sim(|s| s.sendto.clone()) }
pub fn nectarlink_exe() -> Option<String> { None }
pub fn launch(exe: &str, args: &str) -> Result<(), String> { sim(|s| s.launched.push(format!("{exe} {args}"))); Ok(()) }

pub fn set_all_hidden(hide: bool) { sim(|s| { s.hidden = hide; for w in s.windows.values_mut() { w.visible = !hide; } }) }
pub fn tray_add(_owner: isize, tip: &str) -> bool { sim(|s| s.tray = Some(tip.to_string())); true }
pub fn tray_tip(_owner: isize, tip: &str) { sim(|s| s.tray = Some(tip.to_string())) }
pub fn tray_remove(_owner: isize) { sim(|s| s.tray = None) }
pub fn hotkey_register(_owner: isize) -> bool { true }
pub fn fullscreen_window() -> isize { sim(|s| if s.fullscreen { s.fg } else { 0 }) }
