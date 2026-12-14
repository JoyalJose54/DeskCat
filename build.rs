use std::{env, path::PathBuf, process::Command};
fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/app.manifest");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    // Icon + "Desk Cat" version info + DPI manifest. Needs a GNU windres (mingw-w64 / MSYS2).
    // Without it the app still builds and runs, just with a default icon.
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("gnu") {
        println!("cargo:warning=MSVC toolchain: skipping icon/manifest resources");
        return;
    }
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let res = out.join("app_res.o");
    for tool in ["x86_64-w64-mingw32-windres", "windres"] {
        if let Ok(st) = Command::new(tool).current_dir("assets").args(["app.rc", "-O", "coff", "-o"]).arg(&res).status() {
            if st.success() {
                println!("cargo:rustc-link-arg-bins={}", res.display());
                return;
            }
        }
    }
    println!("cargo:warning=windres not found: building without icon/manifest resources");
}
