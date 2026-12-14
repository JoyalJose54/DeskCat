//! NectarLink: read-only phone alerts from its Local automation API, and sending files to the phone.
//!
//! Alerts need, in NectarLink on the PC: Settings > Connection > Local automation API = ON,
//! and its "Notifications and messages" switch = ON. NectarLink then writes
//! %LOCALAPPDATA%\Nectarlink\api-token.json (port + token). Alerts only ever GET.
use crate::logf;
use serde_json::Value;
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug, Clone)]
pub enum PhoneEv {
    Call { name: String, incoming: bool },
    CallEnd { name: String },
    Msg { app: String, who: String, text: String },
    Battery { level: i64 },
    Online(String),
    Offline(String),
}

#[derive(Default)]
pub struct PhoneShared {
    pub events: VecDeque<PhoneEv>,
    pub status: String,
    pub phone_name: String,
    pub phone_battery: Option<i64>,
    pub enabled: bool,
    pub stop: bool,
}

pub fn token_file() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA").unwrap_or_default();
    PathBuf::from(base).join("Nectarlink").join("api-token.json")
}

fn load_cfg() -> Option<(u16, String)> {
    let t = std::fs::read_to_string(token_file()).ok()?;
    let v: Value = serde_json::from_str(&t).ok()?;
    let port = v.get("port")?.as_u64()? as u16;
    let tok = v.get("token")?.as_str()?.to_string();
    if port == 0 || tok.is_empty() { None } else { Some((port, tok)) }
}

/// Minimal HTTP/1.1 client for 127.0.0.1 (handles Content-Length and chunked bodies).
pub fn http(port: u16, token: &str, method: &str, path: &str, body: Option<&str>) -> std::io::Result<(u16, Value)> {
    let addr: SocketAddr = ([127, 0, 0, 1], port).into();
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(3))?;
    s.set_read_timeout(Some(Duration::from_secs(25)))?;
    s.set_write_timeout(Some(Duration::from_secs(5)))?;
    let b = body.unwrap_or("");
    let mut req = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {token}\r\n\
                           Accept: application/json\r\nConnection: close\r\n");
    if body.is_some() {
        req += &format!("Content-Type: application/json\r\nContent-Length: {}\r\n", b.len());
    }
    req += "\r\n";
    req += b;
    s.write_all(req.as_bytes())?;
    let mut raw = vec![];
    s.read_to_end(&mut raw)?;
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidData, "bad http"))?;
    let head = String::from_utf8_lossy(&raw[..split]).to_string();
    let mut bodyb = raw[split + 4..].to_vec();
    let code: u16 = head.split_whitespace().nth(1).and_then(|c| c.parse().ok()).unwrap_or(0);
    if head.to_lowercase().contains("transfer-encoding: chunked") {
        let mut out = vec![];
        let mut i = 0;
        while i < bodyb.len() {
            let Some(nl) = bodyb[i..].windows(2).position(|w| w == b"\r\n") else { break };
            let size_s = String::from_utf8_lossy(&bodyb[i..i + nl]).to_string();
            let size = usize::from_str_radix(size_s.split(';').next().unwrap_or("0").trim(), 16).unwrap_or(0);
            i += nl + 2;
            if size == 0 || i + size > bodyb.len() { break; }
            out.extend_from_slice(&bodyb[i..i + size]);
            i += size + 2;
        }
        bodyb = out;
    }
    let v = serde_json::from_slice(&bodyb).unwrap_or(Value::Null);
    Ok((code, v))
}

const CALL_HINTS: &[&str] = &["dialer", "incallui", "telecom", "contacts", ".phone", "call"];
const SKIP_APPS: &[&str] = &["com.android.systemui", "android", "com.google.android.gms", "com.android.vending",
                             "com.google.android.apps.wellbeing", "com.android.providers.downloads"];

fn is_summary(title: &str, app_name: &str, text: &str) -> bool {
    if !title.eq_ignore_ascii_case(app_name) { return false; }
    // "3 new messages", "2 messages", "5 notifications"
    let t = text.to_lowercase();
    let mut it = t.split_whitespace();
    let n = it.next().map(|w| w.chars().all(|c| c.is_ascii_digit())).unwrap_or(false);
    n && (t.contains("message") || t.contains("notification") || t.contains("chat"))
}

fn pick_phone(js: &Value) -> Option<Value> {
    let devs = js.get("devices")?.as_array()?.clone();
    let phones: Vec<Value> = devs.iter().filter(|d| matches!(d.get("platform").and_then(|p| p.as_str()), Some("android") | Some("ios"))).cloned().collect();
    let list = if phones.is_empty() { devs } else { phones };
    list.iter().find(|d| d.get("online").and_then(|o| o.as_bool()).unwrap_or(false)).cloned()
        .or_else(|| list.first().cloned())
}

pub fn start_watcher(sh: Arc<Mutex<PhoneShared>>) {
    std::thread::spawn(move || watcher(sh));
}

fn set_status(sh: &Arc<Mutex<PhoneShared>>, st: &str) {
    let mut g = sh.lock().unwrap();
    if g.status != st {
        logf!("phone alerts: {st}");
        g.status = st.to_string();
    }
}

fn watcher(sh: Arc<Mutex<PhoneShared>>) {
    let mut seen: HashMap<String, i64> = HashMap::new();
    let mut calls: HashMap<String, String> = HashMap::new();
    let started_ms = (crate::now_unix() * 1000.0) as i64;
    let mut primed = false;
    let mut next_dev = 0.0;
    let mut batt_warned = false;
    let mut last_online: Option<bool> = None;
    let mut cfg: Option<(u16, String)> = None;
    let sleep = |s: f64| std::thread::sleep(Duration::from_secs_f64(s));
    loop {
        {
            let g = sh.lock().unwrap();
            if g.stop { return; }
            if !g.enabled { drop(g); sleep(3.0); continue; }
        }
        if cfg.is_none() {
            cfg = load_cfg();
            if cfg.is_none() { set_status(&sh, "no_api"); sleep(10.0); continue; }
        }
        let (port, tok) = cfg.clone().unwrap();
        let now = crate::now_unix();
        let res: std::io::Result<()> = (|| {
            if now > next_dev {
                next_dev = now + 20.0;
                let (code, js) = http(port, &tok, "GET", "/v1/devices", None)?;
                if code == 401 { cfg = None; return Ok(()); }
                if code == 200 {
                    if !js.get("privateMessages").and_then(|v| v.as_bool()).unwrap_or(false) {
                        set_status(&sh, "no_private");
                    }
                    if let Some(p) = pick_phone(&js) {
                        let name = p.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        let online = p.get("online").and_then(|v| v.as_bool()).unwrap_or(false);
                        let lvl = p.pointer("/battery/level").and_then(|v| v.as_i64());
                        let chg = p.pointer("/battery/charging").and_then(|v| v.as_bool()).unwrap_or(false);
                        let mut g = sh.lock().unwrap();
                        g.phone_name = name.clone();
                        g.phone_battery = lvl;
                        if primed {
                            if let Some(prev) = last_online {
                                if prev != online {
                                    g.events.push_back(if online { PhoneEv::Online(name.clone()) } else { PhoneEv::Offline(name.clone()) });
                                }
                            }
                            if let Some(l) = lvl {
                                if l <= 15 && !chg && !batt_warned { batt_warned = true; g.events.push_back(PhoneEv::Battery { level: l }); }
                            }
                        }
                        if let Some(l) = lvl { if l > 20 || chg { batt_warned = false; } }
                        last_online = Some(online);
                    }
                }
            }
            let (code, js) = http(port, &tok, "GET", "/v1/notifications?limit=30", None)?;
            if code == 401 { cfg = None; std::thread::sleep(Duration::from_secs(5)); return Ok(()); }
            if code == 403 { set_status(&sh, "no_private"); std::thread::sleep(Duration::from_secs(10)); return Ok(()); }
            if code != 200 { set_status(&sh, "error"); std::thread::sleep(Duration::from_secs(10)); return Ok(()); }
            set_status(&sh, "ok");
            let mut live_calls = HashSet::new();
            let list = js.get("notifications").and_then(|v| v.as_array()).cloned().unwrap_or_default();
            let mut new_events = vec![];
            for n in list.iter().rev() {
                let s = |k: &str| n.get(k).and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                let key = { let k = s("key"); if k.is_empty() { s("id") } else { k } };
                let ts = n.get("timestampMs").and_then(|v| v.as_i64())
                    .unwrap_or_else(|| n.get("timestamp").and_then(|v| v.as_i64()).unwrap_or(0) * 1000);
                let app = s("app").to_lowercase();
                let app_name = { let a = s("appName"); if a.is_empty() { app.clone() } else { a } };
                let title = s("title");
                let text = s("text");
                let blob = format!("{} {} {}", app, text, s("sub")).to_lowercase();
                let ongoing = n.get("ongoing").and_then(|v| v.as_bool()).unwrap_or(false);
                let silent = n.get("silent").and_then(|v| v.as_bool()).unwrap_or(false);
                if ongoing {
                    if CALL_HINTS.iter().any(|h| blob.contains(h)) {
                        live_calls.insert(key.clone());
                        if !calls.contains_key(&key) {
                            let who = if title.is_empty() { "Someone".to_string() } else { title.clone() };
                            calls.insert(key.clone(), who.clone());
                            if primed {
                                let incoming = blob.contains("incoming") || blob.contains("ringing");
                                new_events.push(PhoneEv::Call { name: who, incoming });
                            }
                        }
                    }
                    continue;
                }
                if silent || app.contains("nectarlink")
                    || SKIP_APPS.iter().any(|a| app == *a || app.starts_with(&format!("{a}."))) {
                    continue;
                }
                if seen.get(&key) == Some(&ts) { continue; }
                seen.insert(key.clone(), ts);
                if !primed || ts < started_ms - 60_000 { continue; }
                if is_summary(&title, &app_name, &text) { continue; }
                new_events.push(PhoneEv::Msg { app: app_name, who: title, text });
            }
            let ended: Vec<String> = calls.keys().filter(|k| !live_calls.contains(*k)).cloned().collect();
            for k in ended {
                if let Some(who) = calls.remove(&k) {
                    if primed { new_events.push(PhoneEv::CallEnd { name: who }); }
                }
            }
            if seen.len() > 500 { seen.clear(); }
            sh.lock().unwrap().events.extend(new_events);
            primed = true;
            Ok(())
        })();
        match res {
            Ok(()) => sleep(3.0),
            Err(_) => {
                set_status(&sh, "app_closed");
                cfg = None; // NectarLink may come back on another port
                sleep(10.0);
            }
        }
    }
}

pub fn status_text(sh: &PhoneShared) -> String {
    match sh.status.as_str() {
        "ok" => {
            let mut s = "Connected".to_string();
            if !sh.phone_name.is_empty() { s += &format!(" to {}", sh.phone_name); }
            if let Some(b) = sh.phone_battery { s += &format!(" (phone {b}%)"); }
            s
        }
        "no_api" => "Needs setup: turn on NectarLink's Local automation API".into(),
        "no_private" => "Needs setup: turn on 'Notifications and messages'".into(),
        "app_closed" => "NectarLink isn't running".into(),
        "error" => "Something went wrong (see log)".into(),
        _ => "Starting...".into(),
    }
}

// ------------------------------------------------------------------ sending files
/// Hand files to NectarLink. Returns (ok, message for the bubble).
/// 1) Explorer "Send to" shortcut NectarLink makes per device (nectarlink-desktop.exe --send-to <id>),
/// 2) the Local automation API (POST /v1/send), 3) nectarlink-desktop.exe --share.
pub fn send_files(files: &[String], device: &str) -> (bool, String) {
    let devs = crate::plat::nectarlink_sendto_devices();
    logf!("nectarlink devices: {:?}", devs.iter().map(|d| &d.0).collect::<Vec<_>>());
    let pick = if devs.is_empty() { None } else {
        devs.iter().find(|d| !device.is_empty() && d.0.eq_ignore_ascii_case(device)).or(devs.first()).cloned()
    };
    let quoted: Vec<String> = files.iter().map(|f| format!("\"{f}\"")).collect();
    if let Some((name, exe, args)) = pick {
        let cmd_args = format!("{} {}", args, quoted.join(" "));
        return match crate::plat::launch(&exe, &cmd_args) {
            Ok(()) => (true, format!("Sent to {name}!\nIf it's not connected, NectarLink sends it when it is.")),
            Err(e) => (false, format!("NectarLink didn't start ({e})")),
        };
    }
    if let Some((port, tok)) = load_cfg() {
        let mut body = serde_json::json!({ "paths": files });
        if !device.is_empty() { body["device"] = Value::String(device.to_string()); }
        match http(port, &tok, "POST", "/v1/send", Some(&body.to_string())) {
            Ok((200, _)) => return (true, "Sent to your phone!\nIf it's not connected, NectarLink sends it when it is.".into()),
            Ok((code, js)) => logf!("api send failed: {code} {js}"),
            Err(e) => logf!("api send error: {e}"),
        }
    }
    if let Some(exe) = crate::plat::nectarlink_exe() {
        if crate::plat::launch(&exe, &format!("--share {}", quoted.join(" "))).is_ok() {
            return (true, "Gave it to NectarLink - pick your phone there".into());
        }
    }
    (false, "I can't find NectarLink :(\nIs it installed?".into())
}
