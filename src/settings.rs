//! Settings, stats and the log file. Same files and keys as the Python version
//! (%APPDATA%\DeskCat\settings.json / stats.json / log.txt), so everything carries over.
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

pub fn data_dir() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    let d = PathBuf::from(base).join("DeskCat");
    let _ = fs::create_dir_all(&d);
    d
}
pub fn settings_path() -> PathBuf { data_dir().join("settings.json") }
pub fn stats_path() -> PathBuf { data_dir().join("stats.json") }
pub fn log_path() -> PathBuf { data_dir().join("log.txt") }

static LOG_LOCK: Mutex<()> = Mutex::new(());

pub fn log(msg: impl AsRef<str>) {
    let _g = LOG_LOCK.lock();
    let p = log_path();
    if fs::metadata(&p).map(|m| m.len() > 512 * 1024).unwrap_or(false) {
        let _ = fs::remove_file(&p);
    }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&p) {
        let t = crate::plat::local_time();
        let _ = writeln!(f, "{:04}-{:02}-{:02} {:02}:{:02}:{:02} [rust] {}", t.0, t.1, t.2, t.3, t.4, t.5, msg.as_ref());
    }
}

#[macro_export]
macro_rules! logf { ($($a:tt)*) => { $crate::settings::log(format!($($a)*)) } }

fn d_meows() -> Vec<String> {
    ["Meow!", "Mrrp?", "Purrr...", "Meow meow", "*stares at you*", "Mrrrow!", "Pet me"].iter().map(|s| s.to_string()).collect()
}
fn d_video_apps() -> Vec<String> {
    ["vlc", "mpc-hc", "mpc-be", "potplayer", "mpv", "wmplayer", "video.ui", "microsoft.media.player", "kmplayer",
     "gom", "smplayer", "kodi", "plex", "stremio", "jellyfin", "zevixpro", "netflix", "primevideo", "mx player",
     "bsplayer", "realplayer", "quicktime", "media player", "films & tv", "movies & tv"]
        .iter().map(|s| s.to_string()).collect()
}
fn d_video_sites() -> Vec<String> {
    ["youtube", "netflix", "prime video", "hotstar", "jiocinema", "disney+", "twitch", "vimeo", "hulu", "zee5",
     "sonyliv", "crunchyroll", "dailymotion", "mx player", "aha", "sun nxt", "apple tv", "max", "peacock",
     ".mp4", ".mkv", ".avi", ".webm", ".mov"].iter().map(|s| s.to_string()).collect()
}
fn d_distractions() -> Vec<String> {
    ["youtube", "instagram", "netflix", "reddit", "facebook", "hotstar", "prime video", "jiocinema", "twitch",
     "snapchat", "/ x", "9gag"].iter().map(|s| s.to_string()).collect()
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    pub name: String,
    pub size: i32,
    pub floor_offset: i32,
    pub walk_speed: f32,
    pub run_speed: f32,
    pub sleep_after: f32,
    pub sounds: bool,
    pub mischief: bool,
    pub dance: bool,
    pub hunger_hours: f32,
    pub nectarlink_device: String,
    pub pc_mood: bool,
    pub hide_in_fullscreen: bool,
    pub lazy: bool,
    pub video_apps: Vec<String>,
    pub video_sites: Vec<String>,
    pub dance_to: String,
    pub focus_minutes: i32,
    pub break_minutes: i32,
    pub distractions: Vec<String>,
    pub outfit: String,
    pub phone_alerts: bool,
    pub alert_show_text: bool,
    pub alert_ignore_apps: Vec<String>,
    pub meows: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            name: "Kitty".into(), size: 3, floor_offset: 0, walk_speed: 1.4, run_speed: 5.5, sleep_after: 90.0,
            sounds: true, mischief: true, dance: true, hunger_hours: 5.0, nectarlink_device: String::new(),
            pc_mood: true, hide_in_fullscreen: true, lazy: false, video_apps: d_video_apps(), video_sites: d_video_sites(), dance_to: "spotify".into(), focus_minutes: 25, break_minutes: 5,
            distractions: d_distractions(), outfit: "auto".into(), phone_alerts: true, alert_show_text: true,
            alert_ignore_apps: vec![], meows: d_meows(),
        }
    }
}

impl Settings {
    pub fn load() -> Settings {
        let p = settings_path();
        match fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str::<Settings>(&t).ok()) {
            Some(mut s) => {
                if s.meows.is_empty() { s.meows = d_meows(); }
                if ![2, 3, 4].contains(&s.size) { s.size = 3; }
                s.focus_minutes = s.focus_minutes.clamp(1, 240);
                s.break_minutes = s.break_minutes.clamp(1, 120);
                // keep any keys we don't know about (the Python version's extra keys), and add ours
                s.save();
                s
            }
            None => {
                let s = Settings::default();
                s.save();
                s
            }
        }
    }
    pub fn save(&self) {
        // merge into the existing JSON so unknown keys survive
        let p = settings_path();
        let mut base: serde_json::Value = fs::read_to_string(&p).ok()
            .and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(serde_json::json!({}));
        if let (Some(obj), Ok(serde_json::Value::Object(mine))) = (base.as_object_mut(), serde_json::to_value(self)) {
            for (k, v) in mine { obj.insert(k, v); }
        }
        if let Ok(t) = serde_json::to_string_pretty(&base) { let _ = fs::write(p, t); }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct StudyDay { pub date: String, pub sessions: i32, pub minutes: i32 }

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Stats { pub full: f32, pub happy: f32, pub t: f64, pub study: StudyDay }

impl Default for Stats {
    fn default() -> Self { Stats { full: 80.0, happy: 70.0, t: crate::now_unix(), study: StudyDay::default() } }
}

impl Stats {
    pub fn load() -> Stats {
        fs::read_to_string(stats_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }
    pub fn save(&self) {
        if let Ok(t) = serde_json::to_string_pretty(self) { let _ = fs::write(stats_path(), t); }
    }
}
