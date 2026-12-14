#![cfg_attr(windows, windows_subsystem = "windows")]
mod app;
mod assets;
mod gfx;
mod media;
mod pcmon;
mod phone;
mod settings;

#[cfg(windows)]
#[path = "win.rs"]
mod plat;
#[cfg(not(windows))]
#[path = "sim.rs"]
mod plat;

#[cfg(not(windows))]
mod simtest;

pub fn now_unix() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

// ------------------------------------------------------------------ Start with Windows
const RUN_NAME: &str = "DeskCat";

pub fn startup_enabled() -> bool { plat::run_key_get(RUN_NAME).is_some() }

pub fn set_startup(on: bool) -> bool {
    if on {
        let exe = std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
        let ok = plat::run_key_set(RUN_NAME, Some(&format!("\"{exe}\" --startup")));
        logf!("startup entry -> {exe}: {}", if ok { "ok" } else { "FAILED" });
        ok
    } else {
        plat::run_key_set(RUN_NAME, None)
    }
}

/// The Python version started itself with a shortcut in the Startup folder.
/// Replace it with this app's entry so you don't get two cats at login.
fn migrate_python_startup() {
    let dir = std::path::PathBuf::from(std::env::var("APPDATA").unwrap_or_default())
        .join("Microsoft").join("Windows").join("Start Menu").join("Programs").join("Startup");
    let mut had = false;
    for f in ["DeskCat.lnk", "DeskCat.bat"] {
        let p = dir.join(f);
        if p.exists() {
            had = true;
            match std::fs::remove_file(&p) {
                Ok(()) => logf!("removed old Python startup entry {}", p.display()),
                Err(e) => logf!("couldn't remove {}: {e}", p.display()),
            }
        }
    }
    if had { set_startup(true); }
}

#[cfg(windows)]
fn main() {
    std::panic::set_hook(Box::new(|info| {
        settings::log(format!("CRASH: {info}"));
    }));
    let args: Vec<String> = std::env::args().collect();
    logf!("Desk Cat starting: {:?}", args);
    if plat::already_running() {
        logf!("already running - this copy quits");
        return;
    }
    if args.iter().any(|a| a == "--startup") {
        std::thread::sleep(std::time::Duration::from_secs(12)); // let the desktop finish loading
    }
    migrate_python_startup();
    if startup_enabled() { set_startup(true); } // keep the entry pointing at this exe, wherever it is now
    plat::register_class();
    let mut app = app::App::new(now_unix());
    let frame = 0.033;
    let mut next = now_unix();
    loop {
        let wait = ((next - now_unix()) * 1000.0).clamp(0.0, 33.0) as u32;
        if !plat::pump(wait) { break; }
        while let Some(ev) = plat::pop() { app.handle(ev, now_unix()); }
        if app.quit { break; }
        let now = now_unix();
        if now >= next {
            app.tick(now);
            next += frame;
            if now - next > 0.5 { next = now + frame; }
        }
    }
    app.shutdown();
}

#[cfg(not(windows))]
fn main() {
    let _ = migrate_python_startup;
    simtest::run();
}
