//! What's playing: Windows' per-app volume meters (is sound REALLY coming out?) and the
//! media controls (song title). Runs on its own thread; no PowerShell needed.
use std::sync::{Arc, Mutex};

#[derive(Default, Clone, Debug)]
pub struct MediaState {
    pub meters_ok: bool,
    pub smtc_ok: bool,
    pub smtc_playing: bool,
    pub app: String,
    pub title: String,
    pub levels: Vec<(String, f32)>, // loudest peak per process over the last ~1.5 s
    pub updated: f64,
}

#[derive(Clone)]
pub struct Media { pub st: Arc<Mutex<MediaState>> }

impl Media {
    pub fn start() -> Media {
        let st = Arc::new(Mutex::new(MediaState::default()));
        let s2 = st.clone();
        std::thread::spawn(move || imp::run(s2));
        Media { st }
    }
    pub fn snapshot(&self) -> MediaState { self.st.lock().unwrap().clone() }
}

impl MediaState {
    pub fn alive(&self) -> bool { crate::now_unix() - self.updated < 8.0 }
    /// Loudest current peak from Spotify (or any app). None if the meters aren't available.
    pub fn loudness(&self, spotify_only: bool) -> Option<f32> {
        if !self.alive() || !self.meters_ok { return None; }
        Some(self.levels.iter().filter(|(n, _)| !spotify_only || n.contains("spotify"))
            .map(|(_, v)| *v).fold(0.0, f32::max))
    }
}

#[cfg(windows)]
mod imp {
    use super::MediaState;
    use crate::logf;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};
    use windows::core::Interface;
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager as Mgr,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as PS,
    };
    use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::*;

    fn read_meters(names: &mut HashMap<u32, String>) -> windows::core::Result<Vec<(String, f32)>> {
        unsafe {
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let dev = en.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let mgr: IAudioSessionManager2 = dev.Activate(CLSCTX_ALL, None)?;
            let se = mgr.GetSessionEnumerator()?;
            let n = se.GetCount()?;
            let me = std::process::id();
            let mut out = vec![];
            for i in 0..n {
                let Ok(c) = se.GetSession(i) else { continue };
                let Ok(c2) = c.cast::<IAudioSessionControl2>() else { continue };
                let pid = c2.GetProcessId().unwrap_or(0);
                if pid == 0 || pid == me { continue; }
                let Ok(m) = c.cast::<IAudioMeterInformation>() else { continue };
                let peak = m.GetPeakValue().unwrap_or(0.0);
                let name = names.entry(pid).or_insert_with(|| {
                    let n = crate::plat::process_name(pid);
                    if n.is_empty() { format!("pid{pid}") } else { n }
                }).clone();
                out.push((name, peak));
            }
            Ok(out)
        }
    }

    fn query_smtc(mgr: &Mgr) -> windows::core::Result<(bool, String, String)> {
        let sessions = mgr.GetSessions()?;
        let mut best: Option<(String, windows::Media::Control::GlobalSystemMediaTransportControlsSession)> = None;
        for s in sessions {
            if s.GetPlaybackInfo()?.PlaybackStatus()? == PS::Playing {
                let id = s.SourceAppUserModelId()?.to_string();
                let spot = id.to_lowercase().contains("spotify");
                if best.is_none() || spot { best = Some((id, s)); }
            }
        }
        if let Some((id, s)) = best {
            let title = s.TryGetMediaPropertiesAsync().and_then(|op| op.get()).and_then(|p| p.Title())
                .map(|h| h.to_string()).unwrap_or_default();
            return Ok((true, id, title));
        }
        Ok((false, String::new(), String::new()))
    }

    pub fn run(st: Arc<Mutex<MediaState>>) {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let mut names = HashMap::new();
        let mut mgr: Option<Mgr> = None;
        let mut next_mgr_try = Instant::now();
        let mut peaks: HashMap<String, f32> = HashMap::new();
        let mut meters_ok = false;
        let mut logged = (false, false);
        let mut i = 0u32;
        loop {
            match read_meters(&mut names) {
                Ok(v) => {
                    meters_ok = true;
                    for (n, p) in v { let e = peaks.entry(n).or_insert(0.0); if p > *e { *e = p; } }
                }
                Err(e) => { if !logged.0 { logf!("volume meters unavailable: {e}"); logged.0 = true; } meters_ok = false; }
            }
            i += 1;
            if i % 6 == 0 {
                if mgr.is_none() && Instant::now() >= next_mgr_try {
                    match Mgr::RequestAsync().and_then(|op| op.get()) {
                        Ok(m) => { mgr = Some(m); logf!("media controls ready"); }
                        Err(e) => {
                            if !logged.1 { logf!("media controls unavailable: {e}"); logged.1 = true; }
                            next_mgr_try = Instant::now() + Duration::from_secs(30);
                        }
                    }
                }
                let (smtc_ok, playing, app, title) = match &mgr {
                    Some(m) => match query_smtc(m) {
                        Ok((p, a, t)) => (true, p, a, t),
                        Err(_) => { mgr = None; (false, false, String::new(), String::new()) }
                    },
                    None => (false, false, String::new(), String::new()),
                };
                {
                    let mut g = st.lock().unwrap();
                    g.meters_ok = meters_ok;
                    g.smtc_ok = smtc_ok;
                    g.smtc_playing = playing;
                    g.app = app;
                    g.title = title;
                    g.levels = peaks.drain().collect();
                    g.updated = crate::now_unix();
                }
                if i % 240 == 0 { names.clear(); }
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::MediaState;
    use std::sync::{Arc, Mutex};
    /// Simulation: the test harness writes into the shared state directly.
    pub fn run(_st: Arc<Mutex<MediaState>>) {}
}
