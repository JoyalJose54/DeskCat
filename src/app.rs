//! The cat: state, physics, behaviour ("brain"), toys, alerts and drawing.
//! A straight port of the Python Desk Cat, so he behaves the same.
use crate::assets::{snd, Sprites, OUTFITS};
use crate::gfx::{Col, Font, Img};
use crate::logf;
use crate::media::Media;
use crate::pcmon::PcMon;
use crate::phone::{self, PhoneEv, PhoneShared};
use crate::plat::{self, Ev, LWin, Menu};
use crate::settings::{Settings, Stats, StudyDay};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const GRAV: f32 = 0.75;
const FRAME: f64 = 0.033;
const T_MIN: i32 = 120;

// window ids (what a click landed on)
const W_CAT: usize = 1;
const W_FISH: usize = 2;
const W_YARN: usize = 3;
const W_BOX: usize = 4;
const W_MOUSE: usize = 5;
const W_LASER: usize = 6;

fn anim_speed(st: &str) -> u64 {
    match st {
        "walk" => 4, "run" | "deliver" => 3, "sit" => 12, "happy" => 10, "loaf" => 16, "sleep" => 22, "jump" => 1,
        "stretch" => 1, "hang" => 5, "eat" => 7, "dance" => 8, "swat" => 6, "sulk" => 30, "inbox" => 12, _ => 10,
    }
}
fn anim_name(st: &str) -> &'static str {
    match st {
        "walk" => "walk", "run" | "deliver" => "run", "happy" => "happy", "loaf" => "loaf", "sleep" => "sleep",
        "jump" => "jump", "stretch" => "stretch", "hang" => "hang", "eat" => "eat", "dance" => "dance", "swat" => "swat",
        "sulk" => "sulk", _ => "sit",
    }
}

// ------------------------------------------------------------------ small random helper
struct Rng(u64);
impl Rng {
    fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    fn u(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.f() }
    fn ud(&mut self, a: f64, b: f64) -> f64 { a + (b - a) * self.f() as f64 }
    fn pick<'a>(&mut self, v: &[&'a str]) -> &'a str { v[((self.f() * v.len() as f32) as usize).min(v.len() - 1)] }
    fn sign(&mut self) -> i32 { if self.f() < 0.5 { -1 } else { 1 } }
}

// ------------------------------------------------------------------ helper structs
struct Particle { x: f32, y: f32, vx: f32, vy: f32, life: i32 }
struct Note { x: f32, y: f32, vx: f32, life: i32 }
struct Zz { x: f32, y: f32, age: i32, ch: &'static str }
struct Bubble { lines: Vec<String>, until: f64 }

#[derive(PartialEq, Clone, Copy)]
enum DPhase { Out, Away, Back }
struct Deliver { files: Vec<String>, phase: DPhase, edge: i32, until: f64, home: f32, result: Arc<Mutex<Option<(bool, String)>>> }

struct Study { focus_phase: bool, end: f64, focus: i32, brk: i32, n: i32, distractions: i32, phase_start: f64 }

#[derive(Clone, Copy)]
enum Then { SitOrLoaf, Glare(i32) }
struct Goto { x: f32, then: Then }

struct Fish { x: f32, y: f32, vy: f32, win: LWin }
struct Laser { win: LWin, x: f32, y: f32, until: f64, started: f64, pounces: i32, next_jump: f64 }
struct Toy { win: LWin, x: f32, y: f32, vx: f32, vy: f32, rot: f32, drag: Option<Vec<(f64, i32, i32)>>, off: (f32, f32), shown: i32 }
#[derive(PartialEq, Clone, Copy)]
enum MMode { Walk, Sniff, Flee, Away }
struct MousePal { win: LWin, x: f32, dir: i32, mode: MMode, until: f64, frame: u32, away_until: f64, shown: (usize, i32) }
struct CallAlert { name: String, incoming: bool, until: f64, next: f64 }
#[derive(Clone, Copy, PartialEq)]
enum Carry { Envelope, Phone }

// ------------------------------------------------------------------ menu command ids
mod cmd {
    pub const FEED: u32 = 10;
    pub const PLAY: u32 = 12;
    pub const STUDY_DEFAULT: u32 = 20;
    pub const STUDY_50: u32 = 21;
    pub const STUDY_25: u32 = 22;
    pub const STUDY_STOP: u32 = 23;
    pub const STUDY_SKIP: u32 = 24;
    pub const LASER: u32 = 30;
    pub const YARN: u32 = 31;
    pub const BOX: u32 = 32;
    pub const MOUSE: u32 = 33;
    pub const OUTFIT0: u32 = 40; // + index into OUTFITS
    pub const PH_TOGGLE: u32 = 60;
    pub const PH_TEXT: u32 = 61;
    pub const PH_HELP: u32 = 62;
    pub const PH_TEST: u32 = 63;
    pub const NL_DEV0: u32 = 70; // + device index
    pub const NL_REFRESH: u32 = 90;
    pub const NL_PICK: u32 = 91;
    pub const T_SOUNDS: u32 = 100;
    pub const T_MISCHIEF: u32 = 101;
    pub const T_DANCE: u32 = 102;
    pub const T_PCMOOD: u32 = 103;
    pub const T_FULLSCREEN: u32 = 106;
    pub const T_LAZY: u32 = 107;
    pub const HIDE: u32 = 125;
    pub const DANCE_SPOTIFY: u32 = 104;
    pub const DANCE_ANY: u32 = 105;
    pub const SIZE2: u32 = 110;
    pub const SIZE3: u32 = 111;
    pub const SIZE4: u32 = 112;
    pub const STARTUP: u32 = 130;
    pub const SETTINGS: u32 = 131;
    pub const LOG: u32 = 132;
    pub const QUIT: u32 = 140;
}

pub struct App {
    pub s: Settings,
    rng: Rng,
    now: f64,
    sp: Sprites,
    font: Font,
    ui: f32, // DPI scale (1.0 at 100%)
    win: LWin,
    canvas: Img,
    cw: i32,
    ch: i32,
    // body
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    dir: i32,
    state: &'static str,
    until: f64,
    frame: u64,
    tick_n: u64,
    // needs
    full: f32,
    happy: f32,
    study_today: StudyDay,
    last_save: f64,
    // interaction
    play: bool,
    dragging: bool,
    drag_off: (f32, f32),
    pressed: Option<(i32, i32)>,
    last_click: f64,
    last_mouse: (i32, i32),
    mouse_still_since: f64,
    next_meow: f64,
    next_hungry_meow: f64,
    perch: Option<(isize, (i32, i32, i32, i32))>,
    perch_target: Option<(isize, (i32, i32, i32, i32))>,
    fish: Option<Fish>,
    deliver: Option<Deliver>,
    swat_cool: f64,
    cursor_push: Option<(f32, f32, i32)>,
    next_mischief: f64,
    goto: Option<Goto>,
    // effects
    particles: Vec<Particle>,
    notes: Vec<Note>,
    zs: Vec<Zz>,
    bubble: Option<Bubble>,
    carry: Option<(Carry, f64)>,
    // music
    media: Media,
    music: bool,
    song: String,
    song_changed: Option<String>,
    last_heard: f64,
    next_music_check: f64,
    // pc mood
    pc: PcMon,
    next_pc: f64,
    mood_cd: HashMap<&'static str, f64>,
    prev_ac: Option<bool>,
    sleepy: bool,
    // study
    study: Option<Study>,
    next_distract_check: f64,
    glare_cd: f64,
    // phone
    phone: Arc<Mutex<PhoneShared>>,
    call_alert: Option<CallAlert>,
    msg_buffer: Vec<(String, String, String)>,
    msg_flush_at: f64,
    alert_backlog: Vec<(String, String, String)>,
    nl_devices: Arc<Mutex<Vec<(String, String, String)>>>,
    // toys
    laser: Option<Laser>,
    yarn: Option<Toy>,
    yarn_play_until: f64,
    yarn_rest_until: f64,
    box_: Option<Toy>,
    box_rest_until: f64,
    mouse: Option<MousePal>,
    chase_until: f64,
    chase_rest_until: f64,
    lbutton_prev: bool,
    // hiding
    hidden: bool,       // hidden by you (menu / tray / hotkey)
    auto_hidden: bool,  // hidden because something is full screen
    fs_override: bool,  // you brought him back during this full-screen app, so stay out
    fs_seen: isize,
    fs_video: bool,
    next_fs_check: f64,
    hotkey_ok: bool,
    pub quit: bool,
}

impl App {
    pub fn new(now: f64) -> App {
        let s = Settings::load();
        let st = Stats::load();
        let outfit = current_outfit(&s.outfit);
        let sp = Sprites::load(&outfit, s.size);
        let font = Font::load();
        let ui = plat::dpi() as f32 / 96.0;
        let win = LWin::new(W_CAT, 10, 10, false);
        win.accept_files();
        // needs keep going while the app is closed (max 12 h counted)
        let away = (now - st.t).clamp(0.0, 12.0 * 3600.0) as f32;
        let full_decay = 100.0 / (s.hunger_hours.max(0.5) * 3600.0);
        let today = today_str();
        let study_today = if st.study.date == today { st.study.clone() } else { StudyDay { date: today, sessions: 0, minutes: 0 } };
        let (l, t, r, _b) = plat::work_area();
        let seed = (now * 1000.0) as u64 ^ 0x9E37_79B9_7F4A_7C15;
        let mut rng = Rng(seed | 1);
        let x = rng.u(l as f32 + 150.0, (r as f32 - 150.0).max(l as f32 + 151.0));
        let phone = Arc::new(Mutex::new(PhoneShared { enabled: s.phone_alerts, status: "starting".into(), ..Default::default() }));
        phone::start_watcher(phone.clone());
        let nl_devices = Arc::new(Mutex::new(vec![]));
        refresh_nl_devices(nl_devices.clone());
        let mut app = App {
            s,
            full: (st.full - away * full_decay).max(0.0),
            happy: (st.happy - away * 100.0 / (10.0 * 3600.0)).max(0.0),
            study_today,
            last_save: now,
            rng,
            now,
            sp,
            font,
            ui,
            win,
            canvas: Img::new(1, 1),
            cw: 0,
            ch: 0,
            x,
            y: t as f32 + 40.0,
            vx: 0.0,
            vy: 0.0,
            dir: 1,
            state: "jump",
            until: now + 5.0,
            frame: 0,
            tick_n: 0,
            play: false,
            dragging: false,
            drag_off: (0.0, 0.0),
            pressed: None,
            last_click: 0.0,
            last_mouse: (0, 0),
            mouse_still_since: now,
            next_meow: now + 120.0,
            next_hungry_meow: 0.0,
            perch: None,
            perch_target: None,
            fish: None,
            deliver: None,
            swat_cool: now + 30.0,
            cursor_push: None,
            next_mischief: now + 100.0,
            goto: None,
            particles: vec![],
            notes: vec![],
            zs: vec![],
            bubble: None,
            carry: None,
            media: Media::start(),
            music: false,
            song: String::new(),
            song_changed: None,
            last_heard: 0.0,
            next_music_check: 0.0,
            pc: PcMon::default(),
            next_pc: 0.0,
            mood_cd: HashMap::new(),
            prev_ac: None,
            sleepy: false,
            study: None,
            next_distract_check: 0.0,
            glare_cd: 0.0,
            phone,
            call_alert: None,
            msg_buffer: vec![],
            msg_flush_at: 0.0,
            alert_backlog: vec![],
            nl_devices,
            laser: None,
            yarn: None,
            yarn_play_until: 0.0,
            yarn_rest_until: 0.0,
            box_: None,
            box_rest_until: 0.0,
            mouse: None,
            chase_until: 0.0,
            chase_rest_until: now + 20.0,
            lbutton_prev: false,
            hidden: false,
            auto_hidden: false,
            fs_override: false,
            fs_seen: 0,
            fs_video: false,
            next_fs_check: now + 3.0,
            hotkey_ok: false,
            quit: false,
        };
        let h = app.win.handle();
        let tray = plat::tray_add(h, &app.tray_text());
        app.hotkey_ok = plat::hotkey_register(h);
        logf!("tray icon: {tray}, hide hotkey Ctrl+Alt+Shift+H: {}", app.hotkey_ok);
        app.dir = app.rng.sign();
        let (_, mo, _, h, _, _) = plat::local_time();
        let _ = mo;
        if (5..12).contains(&h) {
            let m = app.rng.pick(&["Good morning! Mrrp!", "Morning! Breakfast?"]).to_string();
            app.say(&m, 3.0);
        } else {
            app.say("Mrrp! I'm here!", 2.5);
        }
        logf!("Desk Cat (Rust) started; outfit={} size={}", outfit, app.s.size);
        app
    }

    // ================================================================ helpers
    fn fw(&self) -> f32 { self.sp.fw as f32 }
    fn fh(&self) -> f32 { self.sp.fh as f32 }
    fn ground(&self) -> f32 { plat::work_area().3 as f32 - self.s.floor_offset as f32 }
    fn surface(&self) -> f32 { match self.perch { Some((_, r)) => r.1 as f32, None => self.ground() } }
    fn grounded(&self) -> bool { self.vy == 0.0 && (self.y - self.surface()).abs() < 1.0 }
    fn focusing(&self) -> bool { self.study.as_ref().map(|s| s.focus_phase).unwrap_or(false) }

    fn set_state(&mut self, st: &'static str, dur: Option<f64>) {
        if st != self.state { self.frame = 0; }
        self.state = st;
        let d = match dur { Some(d) => d, None => self.rng.ud(3.0, 8.0) };
        self.until = self.now + d;
        if st != "sleep" { self.zs.clear(); }
    }

    fn sound(&self, s: &'static [u8]) { if self.s.sounds { plat::play(s); } }

    fn say(&mut self, text: &str, secs: f64) {
        let maxw = 260.0 * self.ui;
        let px = self.text_px();
        let lines = self.font.wrap(text, px, maxw);
        self.bubble = Some(Bubble { lines, until: self.now + secs });
    }
    fn say_auto(&mut self, text: &str) { let s = (1.2 + text.len() as f64 * 0.07).max(3.0); self.say(text, s); }
    fn text_px(&self) -> f32 { 10.0 * self.ui * 96.0 / 72.0 }

    fn meow(&mut self) {
        let m = self.s.meows.clone();
        let t = m[(self.rng.f() * m.len() as f32) as usize % m.len()].clone();
        self.say_auto(&t);
        let s = [snd::MEOW1, snd::MEOW2, snd::MRRP][(self.rng.f() * 3.0) as usize % 3];
        self.sound(s);
    }

    fn hearts(&mut self, n: usize) {
        for _ in 0..n {
            let x = self.cw as f32 / 2.0 + self.rng.u(-25.0, 25.0);
            let y = self.ch as f32 - self.fh() * 0.75 + self.rng.u(-8.0, 8.0);
            let p = Particle { x, y, vx: self.rng.u(-0.8, 0.8), vy: self.rng.u(-2.6, -1.4), life: 28 + (self.rng.f() * 17.0) as i32 };
            self.particles.push(p);
        }
    }

    fn cool(&mut self, key: &'static str, secs: f64) -> bool {
        if self.now > *self.mood_cd.get(key).unwrap_or(&0.0) { self.mood_cd.insert(key, self.now + secs); true } else { false }
    }

    fn save_stats(&self) {
        Stats { full: self.full, happy: self.happy, t: self.now, study: self.study_today.clone() }.save();
    }

    fn reload_sprites(&mut self) {
        let outfit = current_outfit(&self.s.outfit);
        self.sp = Sprites::load(&outfit, self.s.size);
        // re-create the toy windows' images at the new size on next draw
        if let Some(y) = &mut self.yarn { y.shown = -1; }
        if let Some(b) = &mut self.box_ { b.shown = -1; }
        if let Some(m) = &mut self.mouse { m.shown = (99, 0); }
        if let Some(f) = &mut self.fish { f.win.present(&self.sp.fish, f.win.x, f.win.y); }
    }

    // ================================================================ input
    pub fn handle(&mut self, ev: Ev, now: f64) {
        self.now = now;
        match ev {
            Ev::LDown(id, x, y) => match id {
                W_CAT => { self.pressed = Some((x, y)); self.drag_off = (x as f32 - self.x, y as f32 - self.y); }
                W_YARN => if let Some(t) = &mut self.yarn { t.drag = Some(vec![(now, x, y)]); t.off = (x as f32 - t.x, y as f32 - t.y); },
                W_BOX => if let Some(t) = &mut self.box_ { t.drag = Some(vec![(now, x, y)]); t.off = (x as f32 - t.x, y as f32 - t.y); },
                W_MOUSE => self.scare_mouse(),
                _ => {}
            },
            Ev::LUp(id, _, _) | Ev::CaptureLost(id) => match id {
                W_CAT => self.release_cat(),
                W_YARN | W_BOX => self.release_toy(id),
                _ => {}
            },
            Ev::RClick(_, x, y) => self.menu(x, y),
            Ev::Files(f) => { logf!("dropped: {:?}", f); self.on_files(f); }
            Ev::TrayClick | Ev::Hotkey => self.toggle_hidden(),
            Ev::TrayMenu(x, y) => self.menu(x, y),
            Ev::TrayReset => { plat::tray_add(self.win.handle(), &self.tray_text()); }
        }
    }

    fn release_cat(&mut self) {
        if self.dragging {
            self.dragging = false;
            self.vy = 0.1;
            self.set_state("jump", Some(10.0));
        } else if self.pressed.is_some() {
            if self.now - self.last_click < 0.35 { self.jump(None, 14.0); } else { self.pet(); }
            self.last_click = self.now;
        }
        self.pressed = None;
    }

    fn release_toy(&mut self, id: usize) {
        let now = self.now;
        let t = if id == W_YARN { self.yarn.as_mut() } else { self.box_.as_mut() };
        let Some(t) = t else { return };
        let Some(h) = t.drag.take() else { return };
        if id == W_YARN && h.len() >= 2 && h[h.len() - 1].0 - h[0].0 > 0.01 {
            let dt = ((h[h.len() - 1].0 - h[0].0) / FRAME) as f32;
            t.vx = ((h[h.len() - 1].1 - h[0].1) as f32 / dt).clamp(-30.0, 30.0);
            t.vy = ((h[h.len() - 1].2 - h[0].2) as f32 / dt).clamp(-30.0, 30.0);
        }
        if id == W_YARN { self.yarn_play_until = now + 20.0; self.yarn_rest_until = 0.0; }
    }

    fn pet(&mut self) {
        if self.deliver.is_some() { return; }
        if self.laser.is_some() { self.stop_laser(); return; }
        if self.call_alert.is_some() { self.call_alert = None; self.say("Okay okay, you saw it.", 2.0); return; }
        self.hearts(5);
        self.happy = (self.happy + 8.0).min(100.0);
        self.sound(snd::PURR);
        if self.state == "sulk" {
            self.say("...fine. Purrr", 2.5);
        } else {
            let t = self.rng.pick(&["Purrr~", "Prrrrr", "Mrrp! <3", "*headbutts you*", "Purrr purrr"]);
            self.say_auto(t);
        }
        if self.grounded() { self.set_state("happy", Some(2.5)); }
    }

    fn jump(&mut self, vx: Option<f32>, power: f32) {
        if !self.grounded() || self.dragging { return; }
        self.vy = -power;
        self.vx = vx.unwrap_or(self.dir as f32 * 3.0);
        self.perch = None;
        self.set_state("jump", Some(10.0));
    }

    fn jump_onto_window(&mut self, h: isize, rect: (i32, i32, i32, i32)) {
        let (l, t, r, _) = rect;
        let tx = self.x.max(l as f32 + self.fw() * 0.5).min(r as f32 - self.fw() * 0.5);
        let dy = self.y - t as f32;
        let apex = dy + 50.0;
        let vy = -(2.0 * GRAV * apex).sqrt();
        let t_up = -vy / GRAV;
        let t_down = (2.0 * 50.0 / GRAV).sqrt();
        self.vx = (tx - self.x) / (t_up + t_down);
        self.vy = vy;
        self.dir = if self.vx >= 0.0 { 1 } else { -1 };
        self.perch = None;
        self.perch_target = Some((h, rect));
        self.set_state("jump", Some(10.0));
    }

    fn choose(&mut self) {
        let r = self.rng.f();
        if !self.s.lazy {
            // always on the move: mostly walking, sometimes a run, the odd hop or meow
            if r < 0.70 { self.dir = self.rng.sign(); let d = self.rng.ud(4.0, 12.0); self.set_state("walk", Some(d)); }
            else if r < 0.92 { self.dir = self.rng.sign(); let d = self.rng.ud(1.5, 4.0); self.set_state("run", Some(d)); }
            else if r < 0.97 { self.jump(None, 12.0); }
            else { self.meow(); let d = self.rng.ud(3.0, 8.0); self.set_state("walk", Some(d)); }
            return;
        }
        if r < 0.33 { self.dir = self.rng.sign(); let d = self.rng.ud(3.0, 9.0); self.set_state("walk", Some(d)); }
        else if r < 0.43 { self.dir = self.rng.sign(); let d = self.rng.ud(1.2, 3.0); self.set_state("run", Some(d)); }
        else if r < 0.63 { let d = self.rng.ud(4.0, 10.0); self.set_state("sit", Some(d)); }
        else if r < 0.78 { let d = self.rng.ud(6.0, 14.0); self.set_state("loaf", Some(d)); }
        else if r < 0.85 { self.set_state("stretch", Some(1.6)); }
        else if r < 0.93 { self.jump(None, 12.0); }
        else { self.meow(); }
    }

    // ================================================================ files -> phone
    fn on_files(&mut self, files: Vec<String>) {
        if files.is_empty() { return; }
        if let Some(d) = &mut self.deliver { d.files.extend(files); self.say("More? Okay!", 1.5); return; }
        self.dragging = false;
        self.perch = None;
        let (l, _, r, _) = plat::work_area();
        let edge = if self.x - (l as f32) < (r as f32) - self.x { -1 } else { 1 };
        let n = files.len();
        let what = if n == 1 { "it".to_string() } else { format!("{n} files") };
        self.say(&format!("Got {what}! Delivering to your phone..."), 2.5);
        self.sound(snd::MRRP);
        self.deliver = Some(Deliver { files, phase: DPhase::Out, edge, until: 0.0, home: 0.0, result: Arc::new(Mutex::new(None)) });
        self.dir = edge;
        self.vy = if self.y < self.ground() { 0.01 } else { 0.0 };
        self.set_state("deliver", Some(99.0));
    }

    fn step_deliver(&mut self, l: f32, r: f32) {
        let g = self.ground();
        if self.y < g || self.vy < 0.0 {
            self.vy += GRAV;
            self.y = (self.y + self.vy).min(g);
            if self.y >= g { self.vy = 0.0; }
            return;
        }
        let sp = self.s.run_speed * 1.3;
        let fw = self.fw();
        let now = self.now;
        let mut finish: Option<(bool, String)> = None;
        let d = self.deliver.as_mut().unwrap();
        match d.phase {
            DPhase::Out => {
                self.dir = d.edge;
                self.x += self.dir as f32 * sp;
                if (d.edge < 0 && self.x < l - fw) || (d.edge > 0 && self.x > r + fw) {
                    d.phase = DPhase::Away;
                    d.until = now + 2.0;
                    let files = d.files.clone();
                    let dev = self.s.nectarlink_device.clone();
                    let res = d.result.clone();
                    std::thread::spawn(move || {
                        let out = phone::send_files(&files, &dev);
                        logf!("send: {} {}", out.0, out.1.replace('\n', " "));
                        *res.lock().unwrap() = Some(out);
                    });
                }
            }
            DPhase::Away => {
                let done = d.result.lock().unwrap().is_some();
                if !done && now > d.until + 12.0 {
                    *d.result.lock().unwrap() = Some((false, "NectarLink didn't answer... try again?".into()));
                }
                if now > d.until && d.result.lock().unwrap().is_some() {
                    d.phase = DPhase::Back;
                    self.dir = -d.edge;
                    d.home = if d.edge < 0 { l + fw * 1.5 } else { r - fw * 1.5 };
                }
            }
            DPhase::Back => {
                self.x += self.dir as f32 * sp;
                if (self.dir > 0 && self.x >= d.home) || (self.dir < 0 && self.x <= d.home) {
                    finish = d.result.lock().unwrap().clone();
                }
            }
        }
        if let Some((ok, msg)) = finish {
            self.deliver = None;
            if ok {
                self.hearts(3);
                self.happy = (self.happy + 5.0).min(100.0);
                self.set_state("happy", Some(3.0));
                self.sound(snd::MRRP);
            } else {
                self.set_state("sit", Some(4.0));
                self.sound(snd::MEOW2);
            }
            self.say(&msg, 5.0);
        }
    }

    // ================================================================ fish
    fn drop_fish(&mut self) {
        let (l, t, r, _) = plat::work_area();
        let mx = plat::cursor().0 as f32;
        let fx = mx.max(l as f32 + 40.0).min(r as f32 - 40.0);
        if self.fish.is_none() {
            let mut w = LWin::new(W_FISH, self.sp.fish.w, self.sp.fish.h, false);
            w.present(&self.sp.fish, -2000, -2000);
            self.fish = Some(Fish { x: fx, y: t as f32 + 40.0, vy: 0.0, win: w });
        } else if let Some(f) = &mut self.fish {
            f.x = fx; f.y = t as f32 + 40.0; f.vy = 0.0;
        }
        self.say("!!! FISH !!!", 1.5);
        self.sound(snd::MEOW1);
    }

    fn update_fish(&mut self) {
        let g = self.ground();
        if let Some(f) = &mut self.fish {
            if f.y < g { f.vy += 0.6; f.y = (f.y + f.vy).min(g); }
            let (w, h) = (self.sp.fish.w, self.sp.fish.h);
            f.win.move_to((f.x - w as f32 / 2.0) as i32, (f.y - h as f32) as i32);
        }
    }

    // ================================================================ main tick
    pub fn tick(&mut self, now: f64) {
        self.now = now;
        self.tick_n += 1;
        let dt = FRAME as f32;
        let (l, t, r, _b) = plat::work_area();
        let (l, r) = (l as f32, r as f32);
        let _ = t;
        let (mx, my) = plat::cursor();
        if (mx - self.last_mouse.0).abs() + (my - self.last_mouse.1).abs() > 2 { self.mouse_still_since = now; }
        self.last_mouse = (mx, my);
        self.phone.lock().unwrap().enabled = self.s.phone_alerts;

        // ---- needs
        let full_decay = 100.0 / (self.s.hunger_hours.max(0.5) * 3600.0);
        self.full = (self.full - dt * full_decay).max(0.0);
        let hap_decay = 100.0 / (10.0 * 3600.0) * if self.full < 20.0 { 2.0 } else { 1.0 };
        self.happy = (self.happy - dt * hap_decay).max(0.0);
        if self.play { self.happy = (self.happy + dt * 0.08).min(100.0); }
        if self.state == "dance" { self.happy = (self.happy + dt * 0.03).min(100.0); }
        if now - self.last_save > 30.0 { self.save_stats(); self.last_save = now; }

        // ---- hidden (by you, or while a movie / game is full screen)
        if now > self.next_fs_check {
            self.next_fs_check = now + 1.0;
            self.check_fullscreen();
        }
        if self.is_hidden() {
            // nobody can see him: no alerts piling up, no sounds, no mischief
            self.phone.lock().unwrap().events.clear();
            self.msg_buffer.clear();
            self.call_alert = None;
            return;
        }

        // ---- music / study / pc mood
        if now > self.next_music_check { self.next_music_check = now + 2.0; self.check_music(); }
        self.step_study();
        if now > self.next_pc {
            self.next_pc = now + 2.0;
            self.pc.sample();
            if self.s.pc_mood { self.pc_mood(); }
        }

        // ---- dragging the cat
        if let Some((px, py)) = self.pressed {
            if !self.dragging && self.deliver.is_none() && ((mx - px).abs() + (my - py).abs()) > 6 {
                self.dragging = true;
                self.perch = None;
                let t = self.rng.pick(&["Mrrow?!", "Put me down!", "Hiss!"]);
                self.say(t, 1.6);
                let hs = if self.rng.f() < 0.3 { snd::HISS } else { snd::MEOW2 };
                self.sound(hs);
            }
            if self.dragging {
                self.vx = 0.0;
                self.vy = 0.0;
                self.x = mx as f32 - self.drag_off.0;
                self.y = my as f32 - self.drag_off.1 + self.fh() * 0.35;
                self.set_state("hang", Some(99.0));
            }
        }

        self.update_fish();
        self.update_cursor_push();
        self.step_phone();
        self.step_toys(l, r);

        if self.deliver.is_some() {
            self.step_deliver(l, r);
        } else if !self.dragging {
            self.step_physics();
            if self.grounded() { self.step_brain(mx, my, l, r); }
            if now > self.next_meow && self.state != "sleep" && self.state != "sulk" && !self.focusing() {
                self.meow();
                self.next_meow = now + self.rng.ud(90.0, 240.0);
            }
        }
        self.render();
    }

    // ================================================================ music
    fn check_music(&mut self) {
        if !self.s.dance { self.music = false; return; }
        let spotify_only = self.s.dance_to != "any";
        let m = self.media.snapshot();
        let level = m.loudness(spotify_only);
        let (heard, src) = match level {
            Some(lv) => (lv > 0.01, "volume meter"),
            None => (m.alive() && m.smtc_playing && (!spotify_only || m.app.to_lowercase().contains("spotify")), "media controls"),
        };
        if heard { self.last_heard = self.now; }
        let playing = self.now - self.last_heard < 3.0;
        let mut title = String::new();
        if playing && m.alive() && m.smtc_playing && (!spotify_only || m.app.to_lowercase().contains("spotify")) {
            title = m.title.clone();
        }
        if playing != self.music { logf!("music: {playing} {src} level={level:?} {} {}", m.app, title); }
        if playing && !title.is_empty() && title != self.song && self.music { self.song_changed = Some(title.clone()); }
        self.music = playing;
        if !title.is_empty() { self.song = title; } else if !playing { self.song.clear(); }
    }

    // ================================================================ study timer
    fn start_study(&mut self, focus: i32, brk: i32) {
        self.study = Some(Study { focus_phase: true, end: self.now + focus as f64 * 60.0, focus, brk, n: 0, distractions: 0,
                                  phase_start: self.now });
        self.play = false;
        if self.state == "sleep" { self.set_state("stretch", Some(1.5)); }
        self.say(&format!("{focus} minutes of focus. I'll guard you!"), 3.0);
        self.sound(snd::MRRP);
    }

    fn stop_study(&mut self, quiet: bool) {
        let Some(st) = self.study.take() else { return };
        if st.focus_phase { self.study_today.minutes += ((self.now - st.phase_start) / 60.0) as i32; }
        if !quiet {
            let t = self.study_today.clone();
            self.say(&format!("Timer stopped.\nToday: {} sessions, {}h {}m", t.sessions, t.minutes / 60, t.minutes % 60), 4.0);
        }
    }

    fn step_study(&mut self) {
        let now = self.now;
        let Some(st) = &mut self.study else { return };
        if now >= st.end {
            let was_sleep = self.state == "sleep";
            if st.focus_phase {
                st.n += 1;
                self.study_today.sessions += 1;
                self.study_today.minutes += st.focus;
                st.focus_phase = false;
                st.end = now + st.brk as f64 * 60.0;
                st.phase_start = now;
                let focus = st.focus;
                let extra = if st.distractions > 0 { format!(" ({} distractions...)", st.distractions) } else { String::new() };
                st.distractions = 0;
                self.happy = (self.happy + 6.0).min(100.0);
                self.hearts(5);
                let mut msgs = String::new();
                if !self.alert_backlog.is_empty() {
                    let mut apps: Vec<String> = vec![];
                    for (a, _, _) in &self.alert_backlog { if !apps.contains(a) { apps.push(a.clone()); } }
                    apps.sort();
                    apps.truncate(3);
                    msgs = format!("\nWhile you studied: {} messages ({})", self.alert_backlog.len(), apps.join(", "));
                    self.alert_backlog.clear();
                    self.carry = Some((Carry::Envelope, now + 6.0));
                }
                self.say(&format!("Break time! {focus} min done{extra}\nStretch with me!{msgs}"), 7.0);
                self.sound(snd::MEOW1);
                if (self.grounded() || was_sleep) && self.deliver.is_none() { self.set_state("stretch", Some(1.6)); }
            } else {
                st.focus_phase = true;
                st.end = now + st.focus as f64 * 60.0;
                st.phase_start = now;
                if was_sleep { self.set_state("stretch", Some(1.5)); }
                self.say("Break's over! Back to work, I'm watching you.", 5.0);
                self.sound(snd::MRRP);
            }
            return;
        }
        // distraction patrol
        if st.focus_phase && now > self.next_distract_check {
            self.next_distract_check = now + 2.0;
            let h = plat::foreground();
            let title = if h != 0 { plat::window_title(h).to_lowercase() } else { String::new() };
            let bad = self.s.distractions.iter().find(|k| !k.is_empty() && title.contains(&k.to_lowercase())).cloned();
            if let Some(bad) = bad {
                if now > self.glare_cd && self.deliver.is_none() && !self.dragging {
                    self.glare_cd = now + 25.0;
                    st.distractions += 1;
                    let left = ((st.end - now) / 60.0).max(0.0) as i32;
                    let (l, _, r, _) = plat::work_area();
                    let rect = if plat::window_usable(h) { plat::window_rect(h) } else { None };
                    let tx = rect.map(|rc| (rc.0 + rc.2) as f32 / 2.0).unwrap_or((l + r) as f32 / 2.0);
                    let tx = tx.max(l as f32 + self.fw() * 0.5).min(r as f32 - self.fw() * 0.5);
                    if self.state == "sleep" { self.set_state("stretch", Some(0.5)); }
                    if self.perch.is_some() { self.perch = None; self.vy = 0.1; self.set_state("jump", Some(10.0)); }
                    self.goto = Some(Goto { x: tx, then: Then::Glare(left) });
                    let name = title_case(bad.trim_matches(|c| c == ' ' || c == '/'));
                    self.say(&format!("...{name}?!"), 1.5);
                }
            }
        }
    }

    fn timer_text(&self) -> Option<String> {
        let st = self.study.as_ref()?;
        let left = (st.end - self.now).max(0.0) as i64;
        Some(format!("{} {:02}:{:02}", if st.focus_phase { "Focus" } else { "Break" }, left / 60, left % 60))
    }

    // ================================================================ PC mood
    fn pc_mood(&mut self) {
        let busy = self.deliver.is_some() || self.dragging || self.state == "sleep" || self.state == "eat";
        let (ac, batt) = (self.pc.ac, self.pc.battery);
        if let (Some(a), Some(p)) = (ac, self.prev_ac) {
            if a != p && !self.dragging {
                if a {
                    self.say("Yum, electricity! Thanks for plugging me in", 3.0);
                    self.hearts(3);
                    self.sound(snd::PURR);
                    if self.grounded() && self.deliver.is_none() && self.state != "sleep" { self.set_state("happy", Some(2.5)); }
                } else {
                    self.say(&format!("Hey! Who unplugged me? ({}%)", batt.unwrap_or(0)), 3.0);
                    self.sound(snd::MEOW2);
                }
            }
        }
        self.prev_ac = ac;
        let low = batt.is_some() && ac == Some(false) && batt.unwrap() <= 20;
        self.sleepy = low;
        if low && !busy {
            let b = batt.unwrap();
            if b <= 10 && self.cool("batt10", 180.0) {
                self.say(&format!("Battery {b}%!! PLUG ME IN!"), 4.0);
                self.sound(snd::HUNGRY);
            } else if self.cool("batt20", 600.0) {
                self.say(&format!("Battery {b}%... I'm so sleepy..."), 4.0);
                self.sound(snd::MEOW2);
            }
        }
        if let Some(gb) = self.pc.disk_free_gb {
            if (gb < 5.0 || self.pc.disk_free_pct.unwrap_or(100.0) < 5.0) && !busy && self.cool("disk", 3600.0) {
                self.say(&format!("Hiss! C: drive is almost full\n({gb:.1} GB left)"), 5.0);
                self.sound(snd::HISS);
            }
        }
        if self.focusing() { return; }
        let cpu = self.pc.cpu_avg();
        if self.pc.cpu_hist.len() >= 5 && cpu > 85.0 && !busy && self.cool("cpu", 300.0) {
            let t = self.rng.pick(&["It's SO hot in here!", "My paws are burning!", "Is the PC on fire?"]);
            self.say(&format!("{t}\n(CPU {cpu:.0}%)"), 3.5);
            self.sound(snd::MEOW2);
            if self.grounded() && self.perch.is_none() { self.dir = self.rng.sign(); self.set_state("run", Some(2.5)); }
        }
        if self.pc.ram >= 92 && !busy && self.cool("ram", 600.0) {
            let ram = self.pc.ram;
            self.say(&format!("My head is too full... (RAM {ram}%)\nClose some tabs?"), 4.0);
            if self.grounded() { self.set_state("loaf", Some(6.0)); }
        }
    }

    // ================================================================ phone alerts
    fn step_phone(&mut self) {
        let now = self.now;
        let evs: Vec<PhoneEv> = self.phone.lock().unwrap().events.drain(..).collect();
        for ev in evs {
            logf!("phone event: {:?}", ev);
            match ev {
                PhoneEv::Call { name, incoming } => self.call_alert = Some(CallAlert { name, incoming, until: now + 45.0, next: now }),
                PhoneEv::CallEnd { .. } => if self.call_alert.take().is_some() { self.say("Call ended.", 2.0); },
                PhoneEv::Msg { app, who, text } => {
                    if self.s.alert_ignore_apps.iter().any(|a| a.eq_ignore_ascii_case(&app)) { continue; }
                    if self.focusing() { self.alert_backlog.push((app, who, text)); continue; }
                    self.msg_buffer.push((app, who, text));
                    self.msg_flush_at = now + 1.5;
                }
                PhoneEv::Battery { level } => {
                    self.wake_for_alert();
                    self.say(&format!("Your phone is at {level}%!\nCharge it please!"), 5.0);
                    self.carry = Some((Carry::Phone, now + 5.0));
                    self.sound(snd::MEOW2);
                }
                PhoneEv::Online(n) => {
                    self.say(&format!("{} connected!", if n.is_empty() { "Phone" } else { &n }), 2.5);
                    self.carry = Some((Carry::Phone, now + 3.0));
                }
                PhoneEv::Offline(n) => self.say(&format!("{} disconnected.", if n.is_empty() { "Phone" } else { &n }), 2.5),
            }
        }
        if !self.msg_buffer.is_empty() && now > self.msg_flush_at {
            let msgs = std::mem::take(&mut self.msg_buffer);
            self.wake_for_alert();
            if msgs.len() == 1 {
                let (app, who, text) = &msgs[0];
                if self.s.alert_show_text && !text.is_empty() {
                    let t: String = if text.chars().count() <= 80 { text.clone() } else { text.chars().take(77).collect::<String>() + "..." };
                    self.say(&format!("{app} - {who}:\n{t}"), 6.0);
                } else {
                    self.say(&format!("New {app} message\nfrom {who}"), 4.0);
                }
            } else {
                let mut apps: Vec<&str> = vec![];
                let mut whos: Vec<&str> = vec![];
                for (a, w, _) in &msgs {
                    if !apps.contains(&a.as_str()) { apps.push(a); }
                    if !w.is_empty() && !whos.contains(&w.as_str()) { whos.push(w); }
                }
                apps.truncate(3);
                whos.truncate(3);
                self.say(&format!("{} new messages ({})\nfrom {}", msgs.len(), apps.join(", "), whos.join(", ")), 6.0);
            }
            self.carry = Some((Carry::Envelope, now + 6.0));
            self.sound(snd::MRRP);
            if self.grounded() && ["walk", "sit", "loaf", "stretch"].contains(&self.state) && self.laser.is_none() {
                self.set_state("sit", Some(4.0));
            }
        }
        let mut jump = false;
        if let Some(ca) = &mut self.call_alert {
            if now > ca.until {
                self.call_alert = None;
            } else {
                let incoming = ca.incoming;
                if now > ca.next {
                    ca.next = now + 4.0;
                    let verb = if incoming { "is calling!" } else { "- call in progress" };
                    let msg = format!("PHONE! {} {}", ca.name, verb);
                    self.wake_for_alert();
                    self.say(&msg, 4.0);
                    self.carry = Some((Carry::Phone, now + 4.5));
                    self.sound(snd::HUNGRY);
                }
                jump = incoming && self.tick_n % 25 == 0;
            }
        }
        if jump && self.grounded() && self.deliver.is_none() && !self.dragging { self.jump(Some(0.0), 8.0); }
    }

    fn wake_for_alert(&mut self) {
        if self.state == "sleep" { self.set_state("stretch", Some(1.2)); }
    }

    // ================================================================ laser
    fn start_laser(&mut self) {
        if self.laser.is_some() { return; }
        let (mx, my) = plat::cursor();
        let mut win = LWin::new(W_LASER, self.sp.laser.w, self.sp.laser.h, true);
        win.present(&self.sp.laser, mx, my);
        self.laser = Some(Laser { win, x: mx as f32, y: my as f32, until: self.now + 60.0, started: self.now, pounces: 0, next_jump: 0.0 });
        self.lbutton_prev = true;
        self.play = false;
        if self.perch.is_some() { self.perch = None; self.vy = 0.1; self.set_state("jump", Some(10.0)); }
        self.say("!!! RED DOT !!!", 1.8);
        self.sound(snd::MEOW1);
    }

    fn stop_laser(&mut self) {
        let Some(lz) = self.laser.take() else { return };
        self.happy = (self.happy + 12.0).min(100.0);
        let n = lz.pounces;
        if n > 0 { self.say(&format!("Where did it go?? ({n} pounces!)"), 3.0); } else { self.say("Where did the dot go??", 3.0); }
        if self.grounded() { self.set_state("sit", Some(3.0)); }
    }

    fn update_laser(&mut self) {
        let now = self.now;
        let (mx, my) = plat::cursor();
        let jx = self.rng.u(-1.0, 1.0);
        let jy = self.rng.u(-1.0, 1.0);
        let mut stop = false;
        if let Some(lz) = &mut self.laser {
            lz.x += (mx as f32 - lz.x) * 0.45 + jx;
            lz.y += (my as f32 - lz.y) * 0.45 + jy;
            let (w, h) = (lz.win.w, lz.win.h);
            lz.win.move_to((lz.x - w as f32 / 2.0) as i32, (lz.y - h as f32 / 2.0) as i32);
            stop = now > lz.until;
            let lb = plat::key_down(0x01);
            if lb && !self.lbutton_prev && now - lz.started > 0.7 { stop = true; }
            self.lbutton_prev = lb;
            if plat::key_down(0x1B) { stop = true; }
        }
        if stop { self.stop_laser(); }
    }

    fn brain_laser(&mut self, on_window: bool, l: f32, r: f32) {
        if on_window { self.perch = None; self.vy = 0.1; self.set_state("jump", Some(10.0)); return; }
        let g = self.ground();
        let (lx, ly, next_jump) = { let lz = self.laser.as_ref().unwrap(); (lz.x, lz.y, lz.next_jump) };
        let dx = lx - (self.x + self.dir as f32 * self.fw() * 0.3);
        let high = ly < g - self.fh() * 0.9;
        let reach = if high { 40.0 } else { self.fw() * 0.25 };
        if dx.abs() > reach {
            self.dir = if dx > 0.0 { 1 } else { -1 };
            let want = if dx.abs() > 120.0 { "run" } else { "walk" };
            if self.state != want { self.set_state(want, Some(99.0)); }
            let (lo, hi) = (l + self.fw() * 0.4, r - self.fw() * 0.4);
            self.move_cat(lo, hi);
            return;
        }
        if self.now < next_jump {
            if self.state == "walk" || self.state == "run" { self.set_state("loaf", Some(99.0)); }
            return;
        }
        let nj = self.now + self.rng.ud(0.5, 1.2);
        if let Some(lz) = &mut self.laser { lz.next_jump = nj; lz.pounces += 1; }
        if high {
            let h = (g - ly - self.fh() * 0.4).max(30.0);
            self.jump(Some(0.0), ((2.0 * GRAV * h).sqrt() + 1.0).min(24.0));
        } else {
            let d = self.dir as f32 * 3.0;
            self.jump(Some(d), 7.0);
        }
        if self.rng.f() < 0.25 {
            let t = self.rng.pick(&["*pounce*", "GOT IT! ...no?", "Mrrrrow!", "It's fast!!"]);
            self.say(t, 1.2);
        }
    }

    // ================================================================ toys
    fn toggle_yarn(&mut self) {
        if self.yarn.take().is_some() { return; }
        let (l, t, r, _) = plat::work_area();
        let x = (self.x + self.dir as f32 * 250.0).max(l as f32 + 60.0).min(r as f32 - 60.0);
        let win = LWin::new(W_YARN, self.sp.yarn[0].w, self.sp.yarn[0].h, false);
        self.yarn = Some(Toy { win, x, y: t as f32 + 60.0, vx: 0.0, vy: 0.0, rot: 0.0, drag: None, off: (0.0, 0.0), shown: -1 });
        self.yarn_play_until = self.now + 25.0;
        self.yarn_rest_until = 0.0;
        self.say("Ooh, yarn!", 1.5);
    }

    fn toggle_box(&mut self) {
        if self.box_.is_some() {
            if self.state == "inbox" { self.leave_box(); }
            self.box_ = None;
            return;
        }
        let (l, t, r, _) = plat::work_area();
        let x = (self.x - self.dir as f32 * 220.0).max(l as f32 + 80.0).min(r as f32 - 80.0);
        let win = LWin::new(W_BOX, self.sp.box_.w, self.sp.box_.h, false);
        self.box_ = Some(Toy { win, x, y: t as f32 + 60.0, vx: 0.0, vy: 0.0, rot: 0.0, drag: None, off: (0.0, 0.0), shown: -1 });
        self.box_rest_until = self.now + 2.0;
        self.say("A BOX!", 1.5);
    }

    fn toggle_mouse(&mut self) {
        if self.mouse.take().is_some() { self.say("Bye mousey...", 1.5); return; }
        let (l, _, r, _) = plat::work_area();
        let side = self.rng.sign();
        let win = LWin::new(W_MOUSE, self.sp.mouse[0].0.w, self.sp.mouse[0].0.h, false);
        let x = if side < 0 { l as f32 - 30.0 } else { r as f32 + 30.0 };
        self.mouse = Some(MousePal { win, x, dir: -side, mode: MMode::Walk, until: self.now + 4.0, frame: 0, away_until: 0.0, shown: (99, 0) });
        self.chase_rest_until = self.now + 6.0;
        self.say("A mouse!! *tail twitch*", 2.0);
    }

    fn scare_mouse(&mut self) {
        let now = self.now;
        let d = self.rng.sign();
        if let Some(m) = &mut self.mouse {
            if m.mode != MMode::Away { m.mode = MMode::Flee; m.until = now + 2.5; m.dir = d; }
        }
    }

    fn leave_box(&mut self) {
        if self.state == "inbox" {
            self.box_rest_until = self.now + self.rng.ud(25.0, 60.0);
            self.x += self.dir as f32 * self.fw() * 0.2;
            let d = self.dir as f32 * 3.0;
            self.jump(Some(d), 7.0);
        }
    }

    fn step_toys(&mut self, l: f32, r: f32) {
        let g = self.ground();
        let now = self.now;
        if self.laser.is_some() { self.update_laser(); }
        let (mx, my) = plat::cursor();
        let inbox = self.state == "inbox";
        for which in 0..2 {
            let is_yarn = which == 0;
            let t = if is_yarn { self.yarn.as_mut() } else { self.box_.as_mut() };
            let Some(t) = t else { continue };
            if let Some(h) = &mut t.drag {
                h.push((now, mx, my));
                if h.len() > 6 { h.remove(0); }
                t.x = mx as f32 - t.off.0;
                t.y = my as f32 - t.off.1;
                t.vx = 0.0;
                t.vy = 0.0;
            } else {
                if t.y < g || t.vy < 0.0 {
                    t.vy += 0.8;
                    t.y += t.vy;
                    if t.y >= g {
                        t.y = g;
                        t.vy = if is_yarn && t.vy > 4.0 { -t.vy * 0.45 } else { 0.0 };
                    }
                }
                t.x += t.vx;
                if t.y >= g - 0.5 { t.vx *= if is_yarn { 0.96 } else { 0.7 }; }
                let half = t.win.w as f32 / 2.0;
                if t.x < l + half { t.x = l + half; t.vx = t.vx.abs() * 0.7; }
                if t.x > r - half { t.x = r - half; t.vx = -t.vx.abs() * 0.7; }
                if t.vx.abs() < 0.05 { t.vx = 0.0; }
                if is_yarn { t.rot += t.vx / 6.0; }
            }
            let img = if is_yarn { &self.sp.yarn[(t.rot.floor() as i32).rem_euclid(4) as usize] } else { &self.sp.box_ };
            let key = if is_yarn { (t.rot.floor() as i32).rem_euclid(4) } else { 0 };
            let (px, py) = ((t.x - img.w as f32 / 2.0) as i32, (t.y - img.h as f32) as i32);
            if t.shown != key { t.win.present(img, px, py); t.shown = key; } else { t.win.move_to(px, py); }
        }
        if inbox && self.box_.is_some() { self.x = self.box_.as_ref().unwrap().x; }
        if self.box_.is_some() && inbox && self.tick_n % 6 == 0 { self.box_.as_ref().unwrap().win.topmost(); }

        // mouse friend
        let cat_x = self.x;
        let cat_running = self.state == "run";
        let (r1, r2, r3, r4) = (self.rng.f(), self.rng.f(), self.rng.u(2.0, 6.0), self.rng.u(1.0, 3.0));
        let (r5, r6, r7) = (self.rng.u(2.0, 4.0), self.rng.u(5.0, 12.0), self.rng.u(3.0, 6.0));
        if let Some(m) = &mut self.mouse {
            let cat_d = m.x - cat_x;
            if m.mode == MMode::Away {
                if now > m.away_until {
                    m.mode = MMode::Walk;
                    m.until = now + r7 as f64;
                    m.dir = if m.x < l { 1 } else { -1 };
                }
            } else {
                if cat_d.abs() < 170.0 && cat_running && m.mode != MMode::Flee {
                    m.mode = MMode::Flee;
                    m.until = now + r5 as f64;
                    m.dir = if cat_d > 0.0 { 1 } else { -1 };
                }
                if now > m.until && m.mode != MMode::Flee {
                    m.mode = if r1 < 0.67 { MMode::Walk } else { MMode::Sniff };
                    m.until = now + if m.mode == MMode::Walk { r3 as f64 } else { r4 as f64 };
                    if m.mode == MMode::Walk && r2 < 0.4 { m.dir *= -1; }
                } else if now > m.until && m.mode == MMode::Flee {
                    m.mode = MMode::Sniff;
                    m.until = now + 1.5;
                }
                let sp = match m.mode { MMode::Walk => 1.3, MMode::Flee => 6.2, _ => 0.0 };
                m.x += m.dir as f32 * sp;
                let inside = m.x >= l + 20.0 && m.x <= r - 20.0;
                if !inside && m.mode == MMode::Flee {
                    if m.x < l - 40.0 || m.x > r + 40.0 { m.mode = MMode::Away; m.away_until = now + r6 as f64; }
                } else if !inside && m.mode == MMode::Walk && m.x >= l - 40.0 && m.x <= r + 40.0 {
                    if (m.x < l + 20.0 && m.dir < 0) || (m.x > r - 20.0 && m.dir > 0) { m.dir *= -1; }
                }
            }
            m.frame += 1;
            let k = match m.mode {
                MMode::Sniff => 3,
                MMode::Flee => if (m.frame / 3) % 2 == 1 { 2 } else { ((m.frame / 3) % 2) as usize },
                _ => ((m.frame / 7) % 2) as usize,
            };
            let (ri, li) = &self.sp.mouse[k];
            let img = if m.dir >= 0 { ri } else { li };
            let (px, py) = ((m.x - img.w as f32 / 2.0) as i32, (g - img.h as f32) as i32);
            if m.shown != (k, m.dir) { m.win.present(img, px, py); m.shown = (k, m.dir); } else { m.win.move_to(px, py); }
        }
        let _ = my;
    }

    fn brain_toys(&mut self, st: &'static str, on_window: bool, l: f32, r: f32) -> bool {
        let now = self.now;
        let (lo, hi) = (l + self.fw() * 0.4, r - self.fw() * 0.4);
        if st == "inbox" {
            if self.box_.is_none() || now > self.until {
                if self.box_.is_some() { self.leave_box(); } else { self.set_state("sit", Some(2.0)); }
            }
            return true;
        }
        if on_window { return false; }
        let calm = ["walk", "sit", "loaf", "happy", "stretch", "run"].contains(&st);
        // box: walk over and hop in
        if let Some(b) = &self.box_ {
            if calm && now > self.box_rest_until && b.y >= self.ground() - 1.0 && b.drag.is_none() {
                let dx = b.x - self.x;
                if dx.abs() > 10.0 {
                    self.dir = if dx > 0.0 { 1 } else { -1 };
                    if st != "walk" { self.set_state("walk", Some(99.0)); }
                    self.move_cat(lo, hi);
                    return true;
                }
                self.x = b.x;
                let d = self.rng.ud(20.0, 60.0);
                self.set_state("inbox", Some(d));
                let t = self.rng.pick(&["If I fits, I sits.", "My box.", "*fits perfectly*"]);
                self.say(t, 2.5);
                self.sound(snd::MRRP);
                return true;
            }
        }
        // yarn: play sessions
        if let Some(y) = &self.yarn {
            if calm && now > self.yarn_rest_until && y.y >= self.ground() - 30.0 && y.drag.is_none() {
                if now > self.yarn_play_until {
                    self.yarn_rest_until = now + self.rng.ud(30.0, 70.0);
                    self.yarn_play_until = self.yarn_rest_until + self.rng.ud(15.0, 30.0);
                    self.set_state("loaf", Some(5.0));
                    return true;
                }
                let dx = y.x - (self.x + self.dir as f32 * self.fw() * 0.3);
                if dx.abs() > self.fw() * 0.15 {
                    self.dir = if dx > 0.0 { 1 } else { -1 };
                    let want = if dx.abs() > 150.0 { "run" } else { "walk" };
                    if st != want { self.set_state(want, Some(99.0)); }
                    self.move_cat(lo, hi);
                    return true;
                }
                let (vx, vy) = (self.dir as f32 * self.rng.u(6.0, 13.0), -self.rng.u(2.0, 7.0));
                if let Some(y) = &mut self.yarn { y.vx = vx; y.vy = vy; }
                self.set_state("swat", Some(0.5));
                if self.rng.f() < 0.3 { let t = self.rng.pick(&["*bap*", "*BAP BAP*", "Mine!"]); self.say(t, 1.0); }
                return true;
            }
        }
        // mouse friend: follow it around, sometimes chase
        let mm = self.mouse.as_ref().map(|m| (m.x, m.mode));
        if let Some((mx, mode)) = mm {
            if mode != MMode::Away && calm {
                let dx = mx - self.x;
                if now < self.chase_until {
                    self.dir = if dx > 0.0 { 1 } else { -1 };
                    if st != "run" { self.set_state("run", Some(99.0)); }
                    if dx.abs() < self.fw() * 0.35 {
                        self.chase_until = 0.0;
                        self.chase_rest_until = now + self.rng.ud(25.0, 50.0);
                        self.hearts(3);
                        self.happy = (self.happy + 6.0).min(100.0);
                        let t = self.rng.pick(&["Caught you! ...okay, go.", "*boops the mouse*", "Got you, friend!"]);
                        self.say(t, 2.5);
                        self.sound(snd::MRRP);
                        self.set_state("happy", Some(2.5));
                        self.scare_mouse();
                        return true;
                    }
                    self.move_cat(lo, hi);
                    return true;
                }
                if now > self.chase_rest_until && self.rng.f() < 0.01 && mx > l && mx < r {
                    self.chase_until = now + self.rng.ud(4.0, 8.0);
                    let t = self.rng.pick(&["*wiggles butt*", "Hunting time!", "Mrrrrow!"]);
                    self.say(t, 1.5);
                    return true;
                }
                if dx.abs() > 170.0 {
                    self.dir = if dx > 0.0 { 1 } else { -1 };
                    if st != "walk" { self.set_state("walk", Some(99.0)); }
                    self.move_cat(lo, hi);
                    return true;
                }
                if st == "walk" || st == "run" {
                    let s2 = if self.rng.f() < 0.5 { "sit" } else { "loaf" };
                    let d = self.rng.ud(3.0, 8.0);
                    self.set_state(s2, Some(d));
                }
                if dx.abs() > 40.0 { self.dir = if dx > 0.0 { 1 } else { -1 }; }
                return self.state == "sit" || self.state == "loaf";
            }
        }
        false
    }

    // ================================================================ physics
    fn step_physics(&mut self) {
        if let Some((h, old)) = self.perch {
            let rect = if plat::window_usable(h) { plat::window_rect(h) } else { None };
            match rect {
                Some(rc) if (rc.1 as f32) <= self.ground() - 60.0 => {
                    self.x += (rc.0 - old.0) as f32; // ride along when the window moves
                    self.perch = Some((h, rc));
                    self.y = rc.1 as f32;
                    if self.x < rc.0 as f32 + 15.0 || self.x > rc.2 as f32 - 15.0 {
                        self.perch = None; self.vy = 0.1; self.vx = self.dir as f32 * 2.0;
                        self.set_state("jump", Some(10.0));
                    }
                    return;
                }
                _ => {
                    self.perch = None;
                    self.vy = 0.1;
                    self.set_state("jump", Some(10.0));
                    self.say("Whoa!", 1.2);
                }
            }
        }
        let g = self.ground();
        if self.y < g || self.vy < 0.0 {
            let y0 = self.y;
            self.vy += GRAV;
            self.y += self.vy;
            self.x += self.vx;
            if let Some((h, _)) = self.perch_target {
                if self.vy > 0.0 {
                    let live = if plat::window_usable(h) { plat::window_rect(h) } else { None };
                    if let Some(rc) = live {
                        if y0 <= rc.1 as f32 && rc.1 as f32 <= self.y && rc.0 as f32 + 10.0 <= self.x && self.x <= rc.2 as f32 - 10.0 {
                            self.y = rc.1 as f32;
                            self.vy = 0.0;
                            self.vx = 0.0;
                            self.perch = Some((h, rc));
                            self.perch_target = None;
                            let s2 = if self.rng.f() < 0.5 { "loaf" } else { "sit" };
                            let d = self.rng.ud(10.0, 25.0);
                            self.set_state(s2, Some(d));
                            let t = self.rng.pick(&["My window now.", "Mrrp. Comfy.", "*sits on your work*"]);
                            self.say(t, 2.5);
                            return;
                        }
                    }
                }
            }
            if self.y >= g {
                self.y = g;
                self.vy = 0.0;
                self.vx = 0.0;
                self.perch_target = None;
                if self.state == "jump" || self.state == "hang" {
                    let s2 = if self.rng.f() < 0.6 { "sit" } else { "walk" };
                    let d = self.rng.ud(1.5, 4.0);
                    self.set_state(s2, Some(d));
                }
            }
        } else {
            self.y = g;
        }
    }

    fn move_cat(&mut self, lo: f32, hi: f32) {
        if self.state == "walk" || self.state == "run" {
            let mut sp = if self.state == "run" { self.s.run_speed } else { self.s.walk_speed };
            if self.sleepy && self.goto.is_none() { sp *= 0.5; }
            self.x += self.dir as f32 * sp;
            if self.x < lo { self.x = lo; self.dir = 1; }
            else if self.x > hi { self.x = hi; self.dir = -1; }
            else if !self.play && self.fish.is_none() && self.state == "walk" && self.rng.f() < 0.003 { self.dir *= -1; }
        }
    }

    fn update_cursor_push(&mut self) {
        if let Some((dx, dy, left)) = self.cursor_push {
            let (cx, cy) = plat::cursor();
            plat::set_cursor((cx as f32 + dx / 8.0) as i32, (cy as f32 + dy / 8.0) as i32);
            self.last_mouse = plat::cursor();
            self.cursor_push = if left > 1 { Some((dx, dy, left - 1)) } else { None };
        }
    }

    // ================================================================ brain
    fn step_brain(&mut self, mx: i32, my: i32, l: f32, r: f32) {
        let now = self.now;
        let st = self.state;
        let on_window = self.perch.is_some();
        let (lo, hi) = match self.perch {
            Some((_, rc)) => (rc.0 as f32 + self.fw() * 0.3, rc.2 as f32 - self.fw() * 0.3),
            None => (l + self.fw() * 0.4, r - self.fw() * 0.4),
        };
        let idle = plat::idle_seconds();
        let (mxf, myf) = (mx as f32, my as f32);

        // sleep / wake
        let sleep_after = if self.sleepy { 30.0 } else { self.s.sleep_after };
        if st != "sleep" && idle > sleep_after && self.fish.is_none() && self.goto.is_none() {
            self.set_state("sleep", Some(1e9));
            return;
        }
        if st == "sleep" {
            if idle < 1.0 || self.fish.is_some() {
                self.set_state("stretch", Some(1.6));
                self.say("*yawn*", 2.0);
            }
            return;
        }

        // going somewhere on purpose (e.g. to glare at YouTube)
        if let Some(g) = &self.goto {
            if !on_window {
                let (tx, then) = (g.x, g.then);
                if (tx - self.x).abs() > 8.0 {
                    self.dir = if tx > self.x { 1 } else { -1 };
                    if st != "run" { self.set_state("run", Some(99.0)); }
                    self.move_cat(l + self.fw() * 0.4, r - self.fw() * 0.4);
                    return;
                }
                self.goto = None;
                match then {
                    Then::SitOrLoaf => { let s2 = if self.rng.f() < 0.5 { "loaf" } else { "sit" }; let d = self.rng.ud(20.0, 60.0); self.set_state(s2, Some(d)); }
                    Then::Glare(left) => {
                        self.set_state("sit", Some(6.0));
                        self.dir = if mxf > self.x { 1 } else { -1 };
                        let t = self.rng.pick(&["HEY! Focus!", "Is this studying?? Hmph.", "Back to work!", "I saw that."]);
                        self.say(&format!("{t}\n{left} min left"), 4.0);
                        self.sound(snd::HISS);
                    }
                }
                return;
            }
        }

        // laser pointer game
        if self.laser.is_some() && self.fish.is_none() { self.brain_laser(on_window, l, r); return; }

        // food!
        if let Some(f) = &self.fish {
            if on_window {
                self.perch = None; self.vy = 0.1; self.vx = 0.0;
                self.set_state("jump", Some(10.0));
                return;
            }
            let (fx, fy) = (f.x, f.y);
            let dx = fx - self.x;
            if fy < self.ground() - 2.0 {
                if st != "sit" { self.set_state("sit", Some(99.0)); }
                self.dir = if dx > 0.0 { 1 } else { -1 };
                return;
            } else if st == "eat" {
                if now > self.until {
                    self.fish = None;
                    self.full = (self.full + 45.0).min(100.0);
                    self.happy = (self.happy + 10.0).min(100.0);
                    self.hearts(4);
                    let t = self.rng.pick(&["Nom nom! Thank you!", "Yummy!! Purrr", "*licks lips*"]);
                    self.say(t, 2.5);
                    self.sound(snd::PURR);
                    self.set_state("happy", Some(2.5));
                }
                return;
            } else if dx.abs() > self.fw() * 0.3 {
                self.dir = if dx > 0.0 { 1 } else { -1 };
                if st != "run" { self.set_state("run", Some(99.0)); }
                self.move_cat(lo, hi);
                return;
            } else {
                self.set_state("eat", Some(2.6));
                self.sound(snd::CRUNCH);
                return;
            }
        }

        // sulking when ignored
        if self.happy < 20.0 && !self.s.lazy && self.rng.f() < 0.0012 && !self.focusing() {
            // not lazy: he grumbles but keeps walking (pet him to cheer him up)
            let t = self.rng.pick(&["Hmph. Nobody plays with me.", "Pet me already...", "*grumpy meow*"]);
            self.say(t, 2.5);
        }
        if self.happy < 20.0 && self.s.lazy && !self.play && !["happy", "eat", "stretch", "dance"].contains(&st) {
            let corner = if self.x - l < r - self.x { l + self.fw() * 0.4 } else { r - self.fw() * 0.4 };
            if on_window { self.perch = None; self.vy = 0.1; self.set_state("jump", Some(10.0)); return; }
            if (self.x - corner).abs() > 6.0 {
                self.dir = if corner > self.x { 1 } else { -1 };
                if st != "walk" { self.set_state("walk", Some(99.0)); self.say("Hmph. Nobody plays with me.", 3.0); }
            } else if st != "sulk" {
                self.dir = if corner < (l + r) / 2.0 { -1 } else { 1 }; // face the wall
                self.set_state("sulk", Some(1e9));
            } else if self.rng.f() < 0.0015 {
                let t = self.rng.pick(&["Hmph.", "...", "I'm not talking to you."]);
                self.say(t, 2.0);
            }
            if self.state == "walk" { self.move_cat(lo, hi); }
            return;
        }
        if st == "sulk" { self.set_state("stretch", Some(1.5)); return; }

        // dancing to music
        if self.music && ["sit", "loaf", "walk", "happy", "dance"].contains(&st) && !self.play {
            if st != "dance" {
                self.set_state("dance", Some(99.0));
                if !self.song.is_empty() && self.rng.f() < 0.6 {
                    let s: String = self.song.chars().take(40).collect();
                    self.say(&format!("Ooh, {s}!"), 2.5);
                } else {
                    let t = self.rng.pick(&["Ooh, this song!", "*vibing*", "Meow meow meow~"]);
                    self.say(t, 2.0);
                }
            } else if let Some(sc) = self.song_changed.take() {
                if self.rng.f() < 0.5 {
                    let s: String = sc.chars().take(40).collect();
                    let t = if self.rng.f() < 0.5 { format!("New song! {s}") } else { format!("Ooh, {s}") };
                    self.say(&t, 2.5);
                }
            }
            if self.rng.f() < 0.04 {
                let x = self.cw as f32 / 2.0 + self.rng.u(-20.0, 20.0);
                let y = self.ch as f32 - self.fh() * 0.7;
                let vx = self.rng.u(-0.6, 0.6);
                self.notes.push(Note { x, y, vx, life: 60 });
            }
            return;
        }
        if st == "dance" && !self.music { self.set_state("sit", Some(3.0)); }

        // hungry nag
        if self.full < 25.0 && now > self.next_hungry_meow {
            self.next_hungry_meow = now + self.rng.ud(25.0, 50.0);
            let t = self.rng.pick(&["Feed me!!", "I'm starving...", "Fish? Please?", "MEOW. (food)"]);
            self.say(t, 3.0);
            self.sound(snd::HUNGRY);
            if ["walk", "run", "loaf"].contains(&self.state) { self.set_state("sit", Some(6.0)); }
        }

        // play mode: chase the cursor
        if self.play && !["stretch", "happy", "swat"].contains(&self.state) {
            if on_window { self.perch = None; self.vy = 0.1; self.set_state("jump", Some(10.0)); return; }
            let dx = mxf - self.x;
            if dx.abs() > 30.0 {
                self.dir = if dx > 0.0 { 1 } else { -1 };
                let want = if dx.abs() > 220.0 { "run" } else { "walk" };
                if self.state != want { self.set_state(want, Some(99.0)); }
            } else {
                if self.state == "walk" || self.state == "run" { self.set_state("sit", Some(99.0)); }
                let g = self.ground();
                if g - 260.0 < myf && myf < g - 90.0 && now - self.mouse_still_since > 0.6 && self.rng.f() < 0.04 {
                    self.jump(Some(0.0), (6.0 + (g - myf) / 18.0).min(18.0));
                }
            }
            self.move_cat(lo, hi);
            return;
        }

        // toys and the mouse friend
        if !self.focusing() && self.brain_toys(self.state, on_window, l, r) { return; }

        let st = self.state;
        // mischief: swat the cursor when it rests next to him
        if self.s.mischief && !self.focusing() && ["sit", "loaf", "walk"].contains(&st) && now > self.swat_cool {
            let head_y = self.y - self.fh() * 0.55;
            let near = (mxf - (self.x + self.dir as f32 * self.fw() * 0.35)).abs() < 70.0 && (myf - head_y).abs() < 70.0;
            if near && now - self.mouse_still_since > 1.2 {
                self.dir = if mxf > self.x { 1 } else { -1 };
                self.set_state("swat", Some(0.6));
                self.swat_cool = now + self.rng.ud(20.0, 45.0);
                let t = self.rng.pick(&["*bap*", "Mine!", "*swat*"]);
                self.say(t, 1.2);
                self.sound(snd::MRRP);
                self.cursor_push = Some((self.dir as f32 * 90.0, -25.0, 8));
                return;
            }
        }

        // mischief: jump onto the window you're using
        if self.s.mischief && !on_window && !self.focusing() && now > self.next_mischief && ["sit", "walk", "loaf"].contains(&st) {
            self.next_mischief = now + self.rng.ud(90.0, 240.0);
            let h = plat::foreground();
            if h != 0 && plat::window_usable(h) && plat::window_pid(h) != plat::my_pid() {
                if let Some(rc) = plat::window_rect(h) {
                    if rc.2 - rc.0 > 300 && rc.1 > T_MIN && (rc.1 as f32) < self.ground() - 200.0
                        && (rc.0 as f32) < self.x + 600.0 && (rc.2 as f32) > self.x - 600.0 {
                        self.jump_onto_window(h, rc);
                        return;
                    }
                }
            }
        }

        // on a window: hop down after a while
        if on_window && now > self.until && ["sit", "loaf", "walk"].contains(&st) && self.rng.f() < 0.5 {
            self.perch = None;
            self.vy = -6.0;
            self.vx = self.dir as f32 * 2.5;
            self.set_state("jump", Some(10.0));
            return;
        }

        // focus time: keep you company next to your window, quietly
        if self.focusing() && now > self.until && !["stretch", "swat", "eat"].contains(&st) {
            if on_window { self.perch = None; self.vy = 0.1; self.set_state("jump", Some(10.0)); return; }
            let mut spot = None;
            let h = plat::foreground();
            if h != 0 && plat::window_usable(h) {
                if let Some(rc) = plat::window_rect(h) {
                    spot = Some(if (rc.2 as f32) + self.fw() < r { rc.2 as f32 + self.fw() * 0.45 } else { rc.0 as f32 - self.fw() * 0.45 });
                }
            }
            match spot {
                Some(sx) if (sx - self.x).abs() > 60.0 && self.rng.f() < 0.6 => {
                    let sx = sx.max(l + self.fw() * 0.4).min(r - self.fw() * 0.4);
                    self.goto = Some(Goto { x: sx, then: Then::SitOrLoaf });
                    self.set_state("walk", Some(99.0));
                }
                _ => {
                    let s2 = if self.rng.f() < 0.9 { if self.rng.f() < 0.67 { "loaf" } else { "sit" } } else { "stretch" };
                    let d = self.rng.ud(15.0, 40.0);
                    self.set_state(s2, Some(d));
                }
            }
            return;
        }

        // free roaming
        if now > self.until {
            if st == "stretch" || st == "swat" { let d = self.rng.ud(2.0, 5.0); self.set_state("walk", Some(d)); }
            else if st == "eat" { self.set_state("sit", Some(2.0)); }
            else { self.choose(); }
        }
        if ["sit", "loaf", "happy"].contains(&self.state) && (mxf - self.x).abs() > 40.0 {
            self.dir = if mxf > self.x { 1 } else { -1 };
        }
        self.move_cat(lo, hi);
    }

    // ================================================================ drawing
    fn render(&mut self) {
        let sc = self.sp.sc as f32;
        let (fw, fh) = (self.fw(), self.fh());
        let px = self.text_px();
        let lh = self.font.line_h(px);
        // bubble size decides how much room we need above him
        let bub = self.bubble.as_ref().filter(|b| self.now <= b.until).map(|b| {
            let w = b.lines.iter().map(|l| self.font.width(l, px)).fold(0.0, f32::max);
            (w, b.lines.len() as f32 * lh)
        });
        if self.bubble.as_ref().map(|b| self.now > b.until).unwrap_or(false) { self.bubble = None; }
        let base_top = 130.0 * self.ui.max(1.0);
        let need_top = bub.map(|(_, h)| h + 10.0 + fh * if self.study.is_some() { 0.86 } else { 0.78 } - fh + 24.0).unwrap_or(0.0);
        let top = base_top.max(need_top).ceil();
        let (cw, ch) = ((fw + 160.0 * self.ui.max(1.0)) as i32, (fh + top) as i32);
        if cw != self.cw || ch != self.ch {
            // keep particles anchored to his feet when the canvas grows/shrinks
            let dy = ch as f32 - self.ch as f32;
            let dx = (cw as f32 - self.cw as f32) / 2.0;
            for p in &mut self.particles { p.x += dx; p.y += dy; }
            for n in &mut self.notes { n.x += dx; n.y += dy; }
            for z in &mut self.zs { z.x += dx; z.y += dy; }
            self.cw = cw;
            self.ch = ch;
            self.canvas = Img::new(cw, ch);
        }
        let (w, h) = (cw as f32, ch as f32);
        self.canvas.clear();

        // the cat
        let st = self.state;
        let anim = anim_name(st);
        let n = self.sp.count(anim);
        let idx = if st == "jump" {
            if self.vy < -2.0 || (self.vy > 0.0 && self.y < self.surface() - 3.0) { 1 } else { 2 }
        } else {
            if self.tick_n % anim_speed(st) == 0 { self.frame += 1; }
            (self.frame as usize) % n
        };
        let foot_gap = 4.0 * sc;
        {
            let img = self.sp.frame(anim, idx, self.dir);
            let (ix, iy) = ((w / 2.0 - fw / 2.0) as i32, (h + foot_gap - fh) as i32);
            self.canvas.blit(img, ix, iy);
        }

        // things he carries
        let bob = if (self.tick_n / 8) % 2 == 1 { 2.0 * sc } else { 0.0 };
        if self.deliver.is_some() {
            let b = if self.frame % 2 == 1 { 2.0 * sc } else { 0.0 };
            let img = &self.sp.parcel;
            let (cx, cy) = (w / 2.0 - self.dir as f32 * fw * 0.05, h - fh * 0.42 - b);
            self.canvas.blit(img, (cx - img.w as f32 / 2.0) as i32, (cy - img.h as f32) as i32);
        } else if let Some((c, until)) = self.carry {
            if self.now < until {
                let img = if c == Carry::Envelope { &self.sp.envelope } else { &self.sp.phone };
                let (cx, cy) = (w / 2.0 + self.dir as f32 * fw * 0.42, h - fh * 0.18 - bob);
                self.canvas.blit(img, (cx - img.w as f32 / 2.0) as i32, (cy - img.h as f32) as i32);
            } else {
                self.carry = None;
            }
        }

        // zzz
        if st == "sleep" && self.tick_n % 45 == 0 {
            let ch_ = if self.rng.f() < 0.5 { "z" } else { "Z" };
            self.zs.push(Zz { x: w / 2.0 + self.dir as f32 * fw * 0.25, y: h - fh * 0.45, age: 0, ch: ch_ });
        }
        let zpx = 13.0 * self.ui * 96.0 / 72.0;
        for z in &mut self.zs { z.age += 1; z.x += 0.35 * self.dir as f32; z.y -= 0.7; }
        self.zs.retain(|z| z.age <= 70);
        for z in &self.zs {
            let tw = self.font.width(z.ch, zpx);
            self.font.draw(&mut self.canvas, z.ch, z.x - tw / 2.0, z.y - zpx / 2.0, zpx, Col(0x6b, 0x5b, 0xd6, 255));
        }
        // hearts
        for p in &mut self.particles { p.x += p.vx; p.y += p.vy; p.life -= 1; }
        self.particles.retain(|p| p.life > 0);
        for p in &self.particles {
            let hi = &self.sp.heart;
            self.canvas.blit(hi, (p.x - hi.w as f32 / 2.0) as i32, (p.y - hi.h as f32 / 2.0) as i32);
        }
        // music notes
        for nn in &mut self.notes { nn.y -= 1.1; nn.x += nn.vx + (nn.life as f32 / 6.0).sin() * 0.6; nn.life -= 1; }
        self.notes.retain(|n| n.life > 0);
        for nn in &self.notes {
            let ni = &self.sp.note;
            self.canvas.blit(ni, (nn.x - ni.w as f32 / 2.0) as i32, (nn.y - ni.h as f32 / 2.0) as i32);
        }

        // study timer badge
        if let Some(t) = self.timer_text() {
            let tpx = 9.0 * self.ui * 96.0 / 72.0;
            let tw = self.font.width(&t, tpx);
            let th = self.font.line_h(tpx);
            let cy = h - fh * 0.70;
            let (x0, y0) = (w / 2.0 - tw / 2.0, cy - th / 2.0);
            let focus = self.study.as_ref().map(|s| s.focus_phase).unwrap_or(true);
            let fill = if focus { Col::rgb(0x2f6b3a) } else { Col::rgb(0x8a4b16) };
            self.canvas.round_rect((x0 - 5.0) as i32, (y0 - 2.0) as i32, (x0 + tw + 5.0) as i32, (y0 + th + 2.0) as i32,
                                   3, fill, Col::rgb(0x1e1e1e), 1);
            self.font.draw(&mut self.canvas, &t, x0, y0, tpx, Col::rgb(0xffffff));
        }

        // speech bubble (kept on screen)
        if let (Some(b), Some((tw, th))) = (&self.bubble, bub) {
            let bottom = h - fh * if self.study.is_some() { 0.86 } else { 0.78 };
            let (padx, pady) = (7.0 * self.ui.max(1.0), 5.0 * self.ui.max(1.0));
            let mut x0 = w / 2.0 - tw / 2.0 - padx;
            let mut x1 = w / 2.0 + tw / 2.0 + padx;
            let y1 = bottom + pady;
            let y0 = bottom - th - pady;
            // slide horizontally so it never leaves the screen (or our window)
            let (sl, _, sr, _) = plat::work_area();
            let ox = self.x - w / 2.0;
            let mut shift = 0.0;
            if ox + x0 < sl as f32 + 4.0 { shift = sl as f32 + 4.0 - (ox + x0); }
            else if ox + x1 > sr as f32 - 4.0 { shift = (sr as f32 - 4.0) - (ox + x1); }
            shift = shift.max(-x0).min(w - x1);
            x0 += shift;
            x1 += shift;
            let fill = Col::rgb(0xfff6ea);
            let border = Col::rgb(0x4a2a18);
            let bw = (2.0 * self.ui).round().max(2.0) as i32;
            self.canvas.round_rect(x0 as i32, y0 as i32, x1 as i32, y1 as i32, (6.0 * self.ui) as i32, fill, border, bw);
            let tx = (w / 2.0).max(x0 + 12.0).min(x1 - 12.0);
            let tl = 7.0 * self.ui.max(1.0);
            self.canvas.triangle([(tx - tl, y1 - 1.0), (tx + tl, y1 - 1.0), (tx, y1 + 12.0 * self.ui.max(1.0))], border);
            self.canvas.triangle([(tx - tl + bw as f32 + 0.5, y1 - bw as f32 - 1.0), (tx + tl - bw as f32 - 0.5, y1 - bw as f32 - 1.0),
                                  (tx, y1 + 12.0 * self.ui.max(1.0) - bw as f32 * 1.8)], fill);
            let lines = b.lines.clone();
            let mut ly = y0 + pady;
            for line in &lines {
                let lw = self.font.width(line, px);
                let lx = (x0 + x1) / 2.0 - lw / 2.0;
                self.font.draw(&mut self.canvas, line, lx, ly, px, border);
                ly += lh;
            }
        }

        let (ox, oy) = ((self.x - w / 2.0).round() as i32, (self.y - h).round() as i32);
        self.win.present(&self.canvas, ox, oy);
        if self.tick_n % 60 == 0 {
            self.win.topmost();
            if let Some(f) = &self.fish { f.win.topmost(); }
            if let Some(y) = &self.yarn { y.win.topmost(); }
            if let Some(m) = &self.mouse { m.win.topmost(); }
            if let Some(b) = &self.box_ { b.win.topmost(); }
        }
        if let Some(lz) = &self.laser { if self.tick_n % 20 == 0 { lz.win.topmost(); } }
    }

    // ================================================================ hide / show
    fn is_hidden(&self) -> bool { self.hidden || self.auto_hidden }

    fn tray_text(&self) -> String {
        let n = &self.s.name;
        if self.is_hidden() { format!("Desk Cat: {n} is hiding (click to bring back)") } else { format!("Desk Cat: click to hide {n}") }
    }

    fn apply_hidden(&mut self) {
        let hide = self.is_hidden();
        if hide {
            // put things away that would act on the screen while nobody sees him
            if self.laser.is_some() { self.stop_laser(); }
            self.play = false;
            self.pressed = None;
            if self.dragging { self.dragging = false; self.vy = 0.1; }
            self.cursor_push = None;
            self.bubble = None;
            plat::stop_sound();
        }
        plat::set_all_hidden(hide);
        plat::tray_tip(self.win.handle(), &self.tray_text());
    }

    fn toggle_hidden(&mut self) {
        if self.is_hidden() {
            self.hidden = false;
            if self.auto_hidden { self.auto_hidden = false; self.fs_override = true; }
            self.apply_hidden();
            logf!("shown");
            let t = self.rng.pick(&["I'm back! Mrrp!", "Peekaboo!", "Did you miss me?", "*pops out*"]);
            self.say(t, 2.5);
            self.hearts(3);
        } else {
            self.hidden = true;
            logf!("hidden");
            self.apply_hidden();
        }
    }

    /// Is a video full screen in front? (YouTube & co. in a browser, or a video player app.)
    /// Games and other full-screen apps don't count.
    fn video_fullscreen(&mut self) -> bool {
        let h = plat::fullscreen_window();
        if h == 0 { self.fs_seen = 0; return false; }
        if h == self.fs_seen && self.tick_n % 5 != 0 { return self.fs_video; } // re-check every ~5 s
        let title = plat::window_title(h).to_lowercase();
        let proc = plat::process_name(plat::window_pid(h));
        let stem = proc.trim_end_matches(".exe").to_string();
        let has = |list: &Vec<String>, s: &str| list.iter().any(|k| !k.is_empty() && s.contains(&k.to_lowercase()));
        let browsers = ["chrome", "msedge", "firefox", "brave", "opera", "vivaldi", "arc", "zen", "librewolf", "waterfox"];
        let is_browser = browsers.iter().any(|b| stem == *b || stem.starts_with(b));
        let video = if is_browser {
            // a video site in the tab title, or sound coming out of the browser
            let words = |s: &str| title.split(|c: char| !c.is_alphanumeric() && c != '+' && c != '.').any(|w| w == s);
            let short_ok = self.s.video_sites.iter().filter(|k| k.len() <= 3).any(|k| words(&k.to_lowercase()));
            let long_ok = self.s.video_sites.iter().filter(|k| k.len() > 3).any(|k| title.contains(&k.to_lowercase()));
            let loud = self.media.snapshot().levels.iter().any(|(n, v)| *n == proc && *v > 0.01);
            long_ok || short_ok || loud
        } else {
            has(&self.s.video_apps, &stem) || has(&self.s.video_apps, &title)
                || self.s.video_sites.iter().filter(|k| k.starts_with('.')).any(|k| title.contains(k.as_str()))
        };
        if h != self.fs_seen || video != self.fs_video {
            logf!("full screen: {proc} \"{}\" -> video={video}", title.chars().take(60).collect::<String>());
        }
        self.fs_seen = h;
        self.fs_video = video;
        video
    }

    fn check_fullscreen(&mut self) {
        let fs = self.s.hide_in_fullscreen && self.video_fullscreen();
        if !fs { self.fs_override = false; }
        let want = fs && !self.fs_override;
        if want != self.auto_hidden {
            let was = self.is_hidden();
            self.auto_hidden = want;
            logf!("full-screen app: auto-hide {want}");
            if was != self.is_hidden() { self.apply_hidden(); }
        }
    }

    // ================================================================ menu
    fn menu(&mut self, x: i32, y: i32) {
        let mut m = Menu::new();
        let key = if self.hotkey_ok { "\tCtrl+Alt+Shift+H" } else { "" };
        if self.is_hidden() {
            m.item(cmd::HIDE, &format!("Show {}{key}", self.s.name), false, true);
        } else {
            m.item(cmd::HIDE, &format!("Hide {}{key}", self.s.name), false, true);
        }
        m.sep();
        // study timer
        let mut study = Menu::new();
        if let Some(stt) = &self.study {
            let tt = self.timer_text().unwrap_or_default();
            study.item(cmd::STUDY_STOP, &format!("Stop timer ({tt})"), false, true);
            study.item(cmd::STUDY_SKIP, if stt.focus_phase { "Finish this session now" } else { "Skip break" }, false, true);
        } else {
            let (f, b) = (self.s.focus_minutes, self.s.break_minutes);
            study.item(cmd::STUDY_DEFAULT, &format!("Start {f} min focus / {b} min break"), false, true);
            if (f, b) != (50, 10) { study.item(cmd::STUDY_50, "Start 50 / 10", false, true); }
            if (f, b) != (25, 5) { study.item(cmd::STUDY_25, "Start 25 / 5", false, true); }
        }
        study.sep();
        let t = &self.study_today;
        study.item(0, &format!("Today: {} sessions, {}h {}m", t.sessions, t.minutes / 60, t.minutes % 60), false, false);
        m.sub("Study timer", study);
        // everything about the cat himself lives in one submenu
        let mut cat = Menu::new();
        cat.item(cmd::FEED, "Feed him a fish", false, true);
        cat.item(cmd::PLAY, if self.play { "Stop playing" } else { "Play (chase my mouse)" }, false, true);
        let mut games = Menu::new();
        games.item(cmd::LASER, if self.laser.is_some() { "Stop laser pointer" } else { "Laser pointer (Esc or click him to stop)" }, false, true);
        games.item(cmd::YARN, if self.yarn.is_some() { "Put away the yarn ball" } else { "Yarn ball" }, false, true);
        games.item(cmd::BOX, if self.box_.is_some() { "Put away the box" } else { "Cardboard box" }, false, true);
        games.item(cmd::MOUSE, if self.mouse.is_some() { "Mouse friend: go home" } else { "Mouse friend" }, false, true);
        cat.sub("Games & toys", games);
        let mut outfit = Menu::new();
        for (i, (key, label)) in OUTFITS.iter().enumerate() {
            outfit.item(cmd::OUTFIT0 + i as u32, label, self.s.outfit == *key, true);
        }
        let mut fun = Menu::new();
        fun.item(cmd::T_SOUNDS, "Meow sounds", self.s.sounds, true);
        fun.item(cmd::T_MISCHIEF, "Mischief (windows + cursor)", self.s.mischief, true);
        fun.item(cmd::T_DANCE, "Dance to music", self.s.dance, true);
        fun.item(cmd::T_PCMOOD, "PC mood (CPU, battery...)", self.s.pc_mood, true);
        fun.item(cmd::T_LAZY, "Lazy cat (sits and loafs a lot)", self.s.lazy, true);
        fun.item(cmd::T_FULLSCREEN, "Hide while a video is full screen", self.s.hide_in_fullscreen, true);
        fun.sep();
        fun.item(cmd::DANCE_SPOTIFY, "Dance to: Spotify only", self.s.dance_to != "any", true);
        fun.item(cmd::DANCE_ANY, "Dance to: any music / video", self.s.dance_to == "any", true);
        cat.sub("Fun stuff", fun);
        cat.sub("Outfit", outfit);
        let mut size = Menu::new();
        size.item(cmd::SIZE2, "Small", self.s.size == 2, true);
        size.item(cmd::SIZE3, "Normal", self.s.size == 3, true);
        size.item(cmd::SIZE4, "Big", self.s.size == 4, true);
        cat.sub("Size", size);
        m.sub(&format!("{}'s stuff", self.s.name), cat);
        let mut ph = Menu::new();
        let status = phone::status_text(&self.phone.lock().unwrap());
        ph.item(0, &format!("Status: {status}"), false, false);
        ph.item(cmd::PH_TOGGLE, "Phone alerts on", self.s.phone_alerts, true);
        ph.item(cmd::PH_TEXT, "Show message text", self.s.alert_show_text, true);
        ph.item(cmd::PH_HELP, "How to set up...", false, true);
        ph.item(cmd::PH_TEST, "Test alert", false, true);
        m.sub("Phone alerts (NectarLink)", ph);
        m.sep();
        let mut send = Menu::new();
        let devs = self.nl_devices.lock().unwrap().clone();
        if devs.is_empty() {
            send.item(0, "(no NectarLink device found)", false, false);
        } else {
            let cur = self.s.nectarlink_device.to_lowercase();
            for (i, (name, _, _)) in devs.iter().enumerate().take(15) {
                let sel = cur == name.to_lowercase() || (cur.is_empty() && i == 0);
                send.item(cmd::NL_DEV0 + i as u32, name, sel, true);
            }
        }
        send.sep();
        send.item(cmd::NL_REFRESH, "Look again", false, true);
        send.item(cmd::NL_PICK, "Send a file to the phone...", false, true);
        m.sub("Send files to (NectarLink)", send);
        m.sep();
        m.item(cmd::STARTUP, "Start with Windows", crate::startup_enabled(), true);
        m.item(cmd::SETTINGS, "Settings file...", false, true);
        m.item(cmd::LOG, "Open log (for bugs)...", false, true);
        m.sep();
        m.item(cmd::QUIT, &format!("Bye {} (quit)", self.s.name), false, true);
        let id = m.track(self.win.handle(), x, y);
        self.command(id);
    }

    fn command(&mut self, id: u32) {
        let now = self.now;
        match id {
            0 => {}
            cmd::FEED => self.drop_fish(),
            cmd::PLAY => {
                self.play = !self.play;
                self.say(if self.play { "Mrrp! *wiggles butt*" } else { "Meow." }, 2.0);
                if !self.play && self.grounded() { self.set_state("sit", Some(3.0)); }
            }
            cmd::STUDY_DEFAULT => { let (f, b) = (self.s.focus_minutes, self.s.break_minutes); self.start_study(f, b); }
            cmd::STUDY_50 => self.start_study(50, 10),
            cmd::STUDY_25 => self.start_study(25, 5),
            cmd::STUDY_STOP => self.stop_study(false),
            cmd::STUDY_SKIP => if let Some(s) = &mut self.study { s.end = now; },
            cmd::LASER => if self.laser.is_some() { self.stop_laser() } else { self.start_laser() },
            cmd::YARN => self.toggle_yarn(),
            cmd::BOX => self.toggle_box(),
            cmd::MOUSE => self.toggle_mouse(),
            i if (cmd::OUTFIT0..cmd::OUTFIT0 + OUTFITS.len() as u32).contains(&i) => {
                self.s.outfit = OUTFITS[(i - cmd::OUTFIT0) as usize].0.to_string();
                self.s.save();
                self.reload_sprites();
                self.hearts(3);
                let t = self.rng.pick(&["Do I look cute?", "Fashion!", "*poses*", "Purr, I love it"]);
                self.say(t, 2.5);
            }
            cmd::PH_TOGGLE => { self.s.phone_alerts = !self.s.phone_alerts; self.s.save(); }
            cmd::PH_TEXT => { self.s.alert_show_text = !self.s.alert_show_text; self.s.save(); }
            cmd::PH_HELP => self.say("In NectarLink on this PC:\nSettings > Connection >\nLocal automation API: ON\nand 'Notifications and messages': ON\n(I only read, never send)", 10.0),
            cmd::PH_TEST => self.phone.lock().unwrap().events.push_back(PhoneEv::Msg {
                app: "WhatsApp".into(), who: "Test".into(), text: "This is how a message will look".into() }),
            i if (cmd::NL_DEV0..cmd::NL_DEV0 + 15).contains(&i) => {
                let devs = self.nl_devices.lock().unwrap().clone();
                if let Some((name, _, _)) = devs.get((i - cmd::NL_DEV0) as usize) {
                    self.s.nectarlink_device = name.clone();
                    self.s.save();
                    self.say(&format!("I'll deliver to {name}"), 2.0);
                }
            }
            cmd::NL_REFRESH => refresh_nl_devices(self.nl_devices.clone()),
            cmd::NL_PICK => { let f = plat::pick_files(self.win.handle()); if !f.is_empty() { self.on_files(f); } }
            cmd::T_SOUNDS => { self.s.sounds = !self.s.sounds; self.s.save(); }
            cmd::T_MISCHIEF => { self.s.mischief = !self.s.mischief; self.s.save(); }
            cmd::T_DANCE => { self.s.dance = !self.s.dance; self.s.save(); if !self.s.dance { self.music = false; } }
            cmd::T_PCMOOD => { self.s.pc_mood = !self.s.pc_mood; self.s.save(); }
            cmd::T_FULLSCREEN => {
                self.s.hide_in_fullscreen = !self.s.hide_in_fullscreen;
                self.s.save();
                self.next_fs_check = 0.0;
            }
            cmd::HIDE => self.toggle_hidden(),
            cmd::T_LAZY => {
                self.s.lazy = !self.s.lazy;
                self.s.save();
                if !self.s.lazy && ["sit", "loaf", "sulk"].contains(&self.state) { self.until = self.now; }
                self.say(if self.s.lazy { "Ahh, nap time is back." } else { "Let's go for a walk!" }, 2.0);
            }
            cmd::DANCE_SPOTIFY => { self.s.dance_to = "spotify".into(); self.s.save(); self.next_music_check = 0.0; }
            cmd::DANCE_ANY => { self.s.dance_to = "any".into(); self.s.save(); self.next_music_check = 0.0; }
            cmd::SIZE2 | cmd::SIZE3 | cmd::SIZE4 => {
                self.s.size = (id - cmd::SIZE2 + 2) as i32;
                self.s.save();
                self.reload_sprites();
            }
            cmd::STARTUP => {
                let on = !crate::startup_enabled();
                if crate::set_startup(on) {
                    self.say(if on { "Purr! See you every time you log in" } else { "Okay, I won't start with Windows" }, 2.5);
                } else {
                    self.say("Couldn't change startup :(\n(see the log)", 4.0);
                }
            }
            cmd::SETTINGS => plat::open_path(&crate::settings::settings_path().to_string_lossy()),
            cmd::LOG => plat::open_path(&crate::settings::log_path().to_string_lossy()),
            cmd::QUIT => self.quit = true,
            _ => {}
        }
    }

    pub fn shutdown(&mut self) {
        self.save_stats();
        self.phone.lock().unwrap().stop = true;
        plat::stop_sound();
        plat::tray_remove(self.win.handle());
        logf!("Desk Cat (Rust) quit");
    }

    // ---------------------------------------------------------------- test hooks (simulation only)
    #[cfg(not(windows))]
    pub fn test(&mut self) -> TestHooks<'_> { TestHooks(self) }
}

#[cfg(not(windows))]
pub struct TestHooks<'a>(pub &'a mut App);
#[cfg(not(windows))]
impl<'a> TestHooks<'a> {
    pub fn state(&self) -> &'static str { self.0.state }
    pub fn pos(&self) -> (f32, f32) { (self.0.x, self.0.y) }
    pub fn bubble(&self) -> Option<String> { self.0.bubble.as_ref().map(|b| b.lines.join(" | ")) }
    pub fn set_state(&mut self, s: &'static str, d: f64) { self.0.set_state(s, Some(d)) }
    pub fn set_x(&mut self, x: f32) { self.0.x = x }
    pub fn command(&mut self, id: u32) { self.0.command(id) }
    pub fn menu(&mut self) { self.0.menu(10, 10) }
    pub fn set_happy(&mut self, h: f32) { self.0.happy = h }
    pub fn set_full(&mut self, h: f32) { self.0.full = h }
    pub fn media(&self) -> Media { self.0.media.clone() }
    pub fn pc(&mut self) -> &mut PcMon { &mut self.0.pc }
    pub fn phone(&self) -> Arc<Mutex<PhoneShared>> { self.0.phone.clone() }
    pub fn study_end_in(&mut self, secs: f64) { let n = self.0.now; if let Some(s) = &mut self.0.study { s.end = n + secs; } }
    pub fn info(&self) -> String {
        format!("state={} x={:.0} y={:.0} full={:.0} happy={:.0} music={} perch={} goto={} laser={} deliver={}",
                self.0.state, self.0.x, self.0.y, self.0.full, self.0.happy, self.0.music, self.0.perch.is_some(),
                self.0.goto.is_some(), self.0.laser.is_some(), self.0.deliver.is_some())
    }
    pub fn mouse_mode(&self) -> String { self.0.mouse.as_ref().map(|m| format!("{:?}", m.mode as u8)).unwrap_or_default() }
    pub fn backlog(&self) -> usize { self.0.alert_backlog.len() }
    pub fn set_now(&mut self, now: f64) { self.0.now = now }
    pub fn nl_devices(&self) -> Arc<Mutex<Vec<(String, String, String)>>> { self.0.nl_devices.clone() }
    pub fn study_today(&self) -> (i32, i32) { (self.0.study_today.sessions, self.0.study_today.minutes) }
    pub fn hidden(&self) -> (bool, bool) { (self.0.hidden, self.0.auto_hidden) }
}

// ------------------------------------------------------------------ free helpers
pub fn current_outfit(o: &str) -> String {
    if o == "auto" {
        let (_, m, d, _, _, _) = plat::local_time();
        if m == 12 { return "santa".into(); }
        if m == 1 && d <= 2 { return "party".into(); }
        return "none".into();
    }
    if OUTFITS.iter().any(|(k, _)| *k == o) { o.to_string() } else { "none".into() }
}

fn today_str() -> String {
    let (y, m, d, _, _, _) = plat::local_time();
    format!("{y:04}-{m:02}-{d:02}")
}

fn title_case(s: &str) -> String {
    s.split(' ').map(|w| {
        let mut c = w.chars();
        match c.next() { Some(f) => f.to_uppercase().collect::<String>() + c.as_str(), None => String::new() }
    }).collect::<Vec<_>>().join(" ")
}

fn refresh_nl_devices(store: Arc<Mutex<Vec<(String, String, String)>>>) {
    std::thread::spawn(move || {
        let d = plat::nectarlink_sendto_devices();
        logf!("nectarlink send-to devices: {:?}", d.iter().map(|x| &x.0).collect::<Vec<_>>());
        *store.lock().unwrap() = d;
    });
}
