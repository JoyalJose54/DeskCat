//! Off-Windows test harness: drives the real App through scenarios on a simulated screen,
//! with a fake NectarLink server, and writes screenshots + a report.
use crate::app::App;
use crate::gfx::{Col, Img};
use crate::plat::{self, sim, Ev};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

const OUT: &str = "/tmp/simshots";

fn shot(name: &str) {
    let (sw, sh) = sim(|s| (s.area.2, s.area.3 + 40));
    let mut screen = Img::new(sw, sh);
    screen.fill_rect(0, 0, sw, sh, Col::rgb(0x3a4a7a));
    screen.fill_rect(0, sh - 40, sw, sh, Col::rgb(0x202020)); // taskbar
    // fake app windows
    let fws: Vec<((i32, i32, i32, i32), String)> = sim(|s| s.fake_windows.values().cloned().collect());
    for ((l, t, r, b), title) in fws {
        screen.fill_rect(l, t, r, b, Col::rgb(0xeeeeee));
        screen.fill_rect(l, t, r, t + 28, Col::rgb(0xc8ccd6));
        let _ = title;
    }
    let mut wins: Vec<(u64, Img, i32, i32)> = sim(|s| s.windows.values().filter(|w| w.visible).map(|w| (w.order, w.img.clone(), w.x, w.y)).collect());
    wins.sort_by_key(|w| w.0);
    for (_, img, x, y) in wins { screen.blit(&img, x, y); }
    let _ = std::fs::create_dir_all(OUT);
    let f = std::fs::File::create(format!("{OUT}/{name}.png")).unwrap();
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), sw as u32, sh as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().unwrap();
    let mut data = Vec::with_capacity((sw * sh * 3) as usize);
    for p in &screen.px { data.push((p >> 16) as u8); data.push((p >> 8) as u8); data.push(*p as u8); }
    w.write_image_data(&data).unwrap();
}

struct T { app: App, now: f64 }
impl T {
    fn ticks(&mut self, n: usize) { for _ in 0..n { self.now += 0.033; self.app.tick(self.now); } }
    fn secs(&mut self, s: f64) { self.ticks((s / 0.033) as usize) }
    fn ev(&mut self, e: Ev) { self.app.handle(e, self.now); }
    fn rep(&mut self, label: &str) {
        let h = self.app.test();
        println!("{label:38} | {} | bubble: {}", h.info(), h.bubble().unwrap_or_default());
    }
    /// run in real time (for the phone watcher thread)
    fn real(&mut self, s: f64) {
        let end = std::time::Instant::now() + std::time::Duration::from_secs_f64(s);
        while std::time::Instant::now() < end {
            std::thread::sleep(std::time::Duration::from_millis(33));
            self.now = crate::now_unix();
            self.app.tick(self.now);
        }
    }
}

// ------------------------------------------------------------------ fake NectarLink
type Notifs = Arc<Mutex<(Vec<serde_json::Value>, i64)>>;
fn fake_nectarlink(port: u16, token: &'static str, st: Notifs) {
    let l = TcpListener::bind(("127.0.0.1", port)).unwrap();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let mut s = s;
            let mut buf = [0u8; 4096];
            let n = s.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let path = req.split_whitespace().nth(1).unwrap_or("").to_string();
            let authed = req.contains(&format!("Bearer {token}"));
            let (code, body) = if !authed { (401, serde_json::json!({"ok": false})) }
                else if path.starts_with("/v1/devices") {
                    let batt = st.lock().unwrap().1;
                    (200, serde_json::json!({"ok": true, "privateMessages": true, "devices": [
                        {"id": "x", "name": "Pixel 8", "platform": "android", "online": true,
                         "battery": {"level": batt, "charging": false}}]}))
                } else if path.starts_with("/v1/notifications") {
                    let mut v = st.lock().unwrap().0.clone();
                    v.reverse();
                    (200, serde_json::json!({"ok": true, "notifications": v}))
                } else { (404, serde_json::json!({"ok": false})) };
            let b = body.to_string();
            // send chunked, like many real servers do
            let resp = format!("HTTP/1.1 {code} OK\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{b}\r\n0\r\n\r\n", b.len());
            let _ = s.write_all(resp.as_bytes());
        }
    });
}

fn notif(key: &str, app: &str, app_name: &str, title: &str, text: &str, ongoing: bool) -> serde_json::Value {
    serde_json::json!({"key": key, "app": app, "appName": app_name, "title": title, "text": text,
                       "silent": false, "ongoing": ongoing, "timestampMs": (crate::now_unix() * 1000.0) as i64})
}

pub fn run() {
    // isolated data folders
    let base = "/tmp/deskcat-sim";
    let _ = std::fs::remove_dir_all(base);
    std::fs::create_dir_all(format!("{base}/appdata")).unwrap();
    std::fs::create_dir_all(format!("{base}/local/Nectarlink")).unwrap();
    std::env::set_var("APPDATA", format!("{base}/appdata"));
    std::env::set_var("LOCALAPPDATA", format!("{base}/local"));
    let token = "abababababababababababababababababababababababababababababababab";
    std::fs::write(format!("{base}/local/Nectarlink/api-token.json"), format!("{{\"port\":53398,\"token\":\"{token}\"}}")).unwrap();
    let notifs: Notifs = Arc::new(Mutex::new((vec![notif("old1", "com.whatsapp", "WhatsApp", "Old", "old message", false)], 60)));
    fake_nectarlink(53398, token, notifs.clone());
    sim(|s| s.sendto = vec![("Pixel 8".into(), "C:\\Program Files\\Nectarlink\\nectarlink-desktop.exe".into(), "--send-to abc123".into())]);

    let start = crate::now_unix();
    let mut t = T { app: App::new(start), now: start };
    t.secs(4.0);
    t.rep("1 dropped in and landed");
    shot("01_landed");

    // pet + double click
    let (x, y) = t.app.test().pos();
    t.ev(Ev::LDown(1, x as i32, y as i32 - 40)); t.ev(Ev::LUp(1, x as i32, y as i32 - 40));
    t.ticks(10);
    t.rep("2 petted");
    shot("02_petted");

    // feed: fish falls where the mouse is
    sim(|s| s.cursor = (900, 300));
    t.app.test().command(10);
    t.secs(1.0); t.rep("3a fish falling"); shot("03a_fish");
    t.secs(4.0); t.rep("3b running/eating"); shot("03b_eating");
    t.secs(4.0); t.rep("3c after eating");

    // file drop -> delivery run
    t.app.test().set_x(640.0);
    t.ev(Ev::Files(vec!["C:\\Users\\Joyal\\Desktop\\notes.pdf".into()]));
    t.secs(0.6); t.rep("4a delivering"); shot("04a_delivery");
    t.secs(12.0); t.rep("4b back from delivery");
    println!("    launched: {:?}", sim(|s| s.launched.clone()));
    shot("04b_delivered");

    // music: Spotify playing (volume meter), then paused
    {
        let m = t.app.test().media();
        let mut g = m.st.lock().unwrap();
        g.meters_ok = true; g.smtc_ok = true; g.smtc_playing = true; g.app = "Spotify.exe".into();
        g.title = "Blinding Lights".into(); g.levels = vec![("spotify.exe".into(), 0.31)]; g.updated = crate::now_unix() + 1e6;
    }
    t.app.test().set_state("sit", 0.0);
    t.secs(3.0); t.rep("5a spotify playing"); shot("05a_dance");
    {
        let m = t.app.test().media();
        let mut g = m.st.lock().unwrap();
        g.levels = vec![("spotify.exe".into(), 0.0)]; // paused: media controls may still say "playing"
    }
    t.secs(6.0); t.rep("5b spotify paused (meter 0)");
    {
        let m = t.app.test().media();
        let mut g = m.st.lock().unwrap();
        g.levels = vec![("chrome.exe".into(), 0.25)]; g.app = "Chrome".into();
    }
    t.secs(3.0); t.rep("5c youtube, mode spotify-only");
    t.app.test().command(105); // dance to any
    t.secs(3.0); t.rep("5d youtube, mode any");
    t.app.test().command(104);
    { let m = t.app.test().media(); m.st.lock().unwrap().levels.clear(); }
    t.secs(5.0);

    // study timer + distraction + break
    t.app.test().command(22); // 25/5
    t.secs(1.0); t.rep("6a study started"); shot("06a_study");
    sim(|s| { s.fake_windows.insert(7, ((300, 200, 1000, 600), "Funny cats - YouTube - Google Chrome".into())); s.fg = 7; });
    t.secs(8.0); t.rep("6b youtube opened during focus"); shot("06b_glare");
    sim(|s| { s.fake_windows.clear(); s.fg = 0; });
    t.app.test().study_end_in(1.0);
    t.secs(2.0); t.rep("6c focus finished -> break");
    println!("    study today: {:?}", t.app.test().study_today());
    shot("06c_break");
    t.app.test().command(23); // stop
    t.secs(5.0);

    // PC mood
    {
        let mut h = t.app.test();
        let pc = h.pc();
        pc.ac = Some(false); pc.battery = Some(15);
    }
    t.secs(2.5); t.rep("7a unplugged + low battery");
    { let mut h = t.app.test(); let pc = h.pc(); pc.ac = Some(true); pc.battery = Some(15); }
    t.secs(2.5); t.rep("7b charger plugged");
    { let mut h = t.app.test(); let pc = h.pc(); pc.cpu_hist = vec![95.0; 6]; }
    t.app.test().set_state("sit", 5.0);
    t.secs(2.5); t.rep("7c hot CPU");
    { let mut h = t.app.test(); let pc = h.pc(); pc.cpu_hist = vec![10.0; 6]; pc.ram = 95; }
    t.secs(2.5); t.rep("7d RAM full");
    { let mut h = t.app.test(); let pc = h.pc(); pc.ram = 40; pc.ac = None; pc.battery = None; }
    t.secs(5.0);

    // phone alerts (real time: the watcher thread polls every 3 s)
    t.real(5.0); t.rep("8a phone watcher primed");
    println!("    phone status: {}", t.app.test().phone().lock().unwrap().status);
    notifs.lock().unwrap().0.push(notif("w1", "com.whatsapp", "WhatsApp", "Amma", "Did you eat?", false));
    t.real(5.5); t.rep("8b new WhatsApp message"); shot("08b_message");
    notifs.lock().unwrap().0.push(notif("s1", "com.whatsapp", "WhatsApp", "WhatsApp", "3 new messages", false));
    notifs.lock().unwrap().0.push(notif("c1", "com.google.android.dialer", "Phone", "Amma", "Incoming call", true));
    t.real(5.0); t.rep("8c incoming call"); shot("08c_call");
    notifs.lock().unwrap().0.retain(|n| n["key"] != "c1");
    t.real(5.0); t.rep("8d call ended");
    notifs.lock().unwrap().1 = 12;
    t.real(23.0); t.rep("8e phone battery 12% (devices polled every 20 s)");

    // games & toys
    t.now = crate::now_unix();
    t.app.test().command(42); // santa outfit (OUTFITS index 2)
    sim(|s| s.cursor = (640, 300));
    t.app.test().command(30); // laser
    t.secs(4.0); t.rep("9a laser pointer"); shot("09a_laser");
    t.app.test().command(30);
    t.app.test().set_x(300.0); t.app.test().set_state("sit", 0.0);
    t.app.test().command(31); // yarn
    t.secs(5.0); t.rep("9b yarn ball"); shot("09b_yarn");
    t.app.test().command(31);
    t.app.test().set_x(700.0); t.app.test().set_state("sit", 0.0);
    t.app.test().command(45); // crown
    t.app.test().command(32); // box
    t.secs(12.0); t.rep("9c cardboard box"); shot("09c_box");
    t.app.test().command(32);
    t.app.test().command(48); // headphones
    t.app.test().command(33); // mouse friend
    t.secs(10.0); t.rep("9d mouse friend"); shot("09d_mouse");
    t.secs(45.0); t.rep("9e mouse friend later"); shot("09e_mouse2");
    t.app.test().command(33);

    // sulk
    t.app.test().command(41); // outfit none
    t.app.test().set_happy(10.0);
    t.app.test().set_state("sit", 0.0);
    t.secs(12.0); t.rep("10 sulking"); shot("10_sulk");
    t.app.test().set_happy(70.0);

    // hide / show
    let vis = || sim(|s| s.windows.values().filter(|w| w.visible).count());
    t.app.test().command(31); // yarn out too
    t.secs(2.0);
    println!("12 before hide: visible windows={} tray={:?}", vis(), sim(|s| s.tray.clone()));
    t.app.test().command(125); // menu: Hide
    t.secs(3.0);
    println!("12a hidden (menu): visible={} hidden={:?} tray={:?}", vis(), t.app.test().hidden(), sim(|s| s.tray.clone()));
    let snd0 = sim(|s| s.sounds.len());
    t.app.test().phone().lock().unwrap().events.push_back(crate::phone::PhoneEv::Msg { app: "WhatsApp".into(), who: "X".into(), text: "hi".into() });
    t.secs(5.0);
    println!("12b alert while hidden: sounds played={} visible={}", sim(|s| s.sounds.len()) - snd0, vis());
    t.ev(Ev::TrayClick);
    t.ticks(3);
    println!("12c tray click -> visible={} hidden={:?}", vis(), t.app.test().hidden());
    t.rep("12c shown again"); shot("12_back");
    t.ev(Ev::Hotkey); t.ticks(3);
    println!("12d hotkey -> visible={} hidden={:?}", vis(), t.app.test().hidden());
    t.ev(Ev::Hotkey); t.ticks(3);
    println!("12e hotkey -> visible={} hidden={:?}", vis(), t.app.test().hidden());
    // full-screen game: should NOT hide
    sim(|s| { s.fg = 900; s.fake_windows.insert(900, ((0, 0, 1280, 800), "Valorant".into())); s.proc_name = "valorant-win64-shipping.exe".into(); s.fullscreen = true; });
    t.secs(3.0);
    println!("12e2 full-screen GAME -> visible={} hidden={:?} (should stay)", vis(), t.app.test().hidden());
    sim(|s| { s.fake_windows.insert(900, ((0, 0, 1280, 800), "Some Docs - Google Chrome".into())); s.proc_name = "chrome.exe".into(); });
    t.secs(6.0);
    println!("12e3 F11 browser, no video -> visible={} hidden={:?} (should stay)", vis(), t.app.test().hidden());
    sim(|s| s.fullscreen = false); t.secs(2.0);
    sim(|s| { s.fg = 901; s.fake_windows.insert(901, ((0, 0, 1280, 800), "Lofi beats - YouTube - Google Chrome".into())); s.proc_name = "chrome.exe".into(); });
    sim(|s| s.fullscreen = true);
    t.secs(2.0);
    println!("12f movie full screen -> visible={} hidden={:?}", vis(), t.app.test().hidden());
    t.ev(Ev::TrayClick); t.secs(2.0);
    println!("12g tray click during movie -> visible={} hidden={:?} (stays out)", vis(), t.app.test().hidden());
    sim(|s| s.fullscreen = false); t.secs(2.0);
    sim(|s| { s.fg = 902; s.fake_windows.insert(902, ((0, 0, 1280, 800), "movie.mkv - VLC media player".into())); s.proc_name = "vlc.exe".into(); s.fullscreen = true; });
    t.secs(2.0);
    println!("12h next full screen -> visible={} hidden={:?}", vis(), t.app.test().hidden());
    sim(|s| s.fullscreen = false); t.secs(2.0);
    println!("12i movie closed -> visible={} hidden={:?}", vis(), t.app.test().hidden());
    sim(|s| s.fg = 0);
    // restless: count states over two minutes
    t.app.test().set_happy(10.0); t.app.test().set_full(90.0);
    let mut counts: std::collections::HashMap<&str, usize> = Default::default();
    for _ in 0..(120.0 / 0.033) as usize { t.ticks(1); *counts.entry(t.app.test().state()).or_default() += 1; }
    let mut cv: Vec<_> = counts.into_iter().collect(); cv.sort_by(|a, b| b.1.cmp(&a.1));
    println!("13 two minutes, unhappy, not lazy: {:?}", cv.iter().map(|(k, v)| format!("{k} {:.0}%", *v as f32 * 100.0 / 3636.0)).collect::<Vec<_>>());
    t.app.test().set_happy(70.0);
    t.app.test().command(31);

    // menu
    t.app.test().menu();
    println!("---- menu ----");
    for i in sim(|s| s.menu_items.clone()) { println!("  {i}"); }
    t.app.shutdown();
    println!("tray after quit: {:?}", sim(|s| s.tray.clone()));
    println!("settings: {}", std::fs::read_to_string(crate::settings::settings_path()).unwrap().replace('\n', " ").chars().take(300).collect::<String>());
    println!("log tail:");
    let log = std::fs::read_to_string(crate::settings::log_path()).unwrap_or_default();
    for l in log.lines().rev().take(14).collect::<Vec<_>>().into_iter().rev() { println!("  {l}"); }
    let _ = plat::cursor;
}
