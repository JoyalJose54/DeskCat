//! Thin Win32 layer: per-pixel-alpha layered windows, an event queue fed by the window procedure,
//! popup menus, file dialog, sounds, registry, and small system queries.
#![allow(clippy::missing_safety_doc)]
use crate::gfx::Img;
use std::cell::RefCell;
use std::collections::VecDeque;
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT, SND_PURGE};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::{GetLocalTime, GetTickCount};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Controls::Dialogs::*;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }

fn from_wide(buf: &[u16]) -> String {
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..n])
}

// ------------------------------------------------------------------ events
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

thread_local! {
    static EVENTS: RefCell<VecDeque<Ev>> = RefCell::new(VecDeque::new());
    /// every live layered window -> whether the app wants it on screen
    static WANTED: RefCell<std::collections::HashMap<isize, bool>> = RefCell::new(std::collections::HashMap::new());
    static HIDDEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
static TASKBAR_CREATED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
const WM_TRAY: u32 = WM_APP + 1;
pub fn push(e: Ev) { EVENTS.with(|q| q.borrow_mut().push_back(e)); }
pub fn pop() -> Option<Ev> { EVENTS.with(|q| q.borrow_mut().pop_front()) }

fn cursor_now() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe { let _ = GetCursorPos(&mut p); }
    (p.x, p.y)
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let id = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as usize;
    match msg {
        WM_LBUTTONDOWN => {
            SetCapture(hwnd);
            let (x, y) = cursor_now();
            push(Ev::LDown(id, x, y));
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = cursor_now();
            push(Ev::LUp(id, x, y));
            let _ = ReleaseCapture();
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            push(Ev::CaptureLost(id));
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            let (x, y) = cursor_now();
            push(Ev::RClick(id, x, y));
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_DROPFILES => {
            let hdrop = HDROP(wp.0 as *mut _);
            let n = DragQueryFileW(hdrop, 0xFFFF_FFFF, None);
            let mut files = vec![];
            for i in 0..n {
                let len = DragQueryFileW(hdrop, i, None) as usize;
                let mut buf = vec![0u16; len + 1];
                DragQueryFileW(hdrop, i, Some(&mut buf));
                files.push(from_wide(&buf));
            }
            DragFinish(hdrop);
            push(Ev::Files(files));
            LRESULT(0)
        }
        WM_TRAY => {
            match (lp.0 as u32) & 0xFFFF {
                WM_LBUTTONUP => push(Ev::TrayClick),
                WM_RBUTTONUP | WM_CONTEXTMENU => { let (x, y) = cursor_now(); push(Ev::TrayMenu(x, y)); }
                _ => {}
            }
            LRESULT(0)
        }
        WM_HOTKEY => { push(Ev::Hotkey); LRESULT(0) }
        WM_CLOSE => LRESULT(0),
        m if m != 0 && m == TASKBAR_CREATED.load(std::sync::atomic::Ordering::Relaxed) => {
            push(Ev::TrayReset); // Explorer restarted: the tray icon must be added again
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

const CLASS: PCWSTR = w!("DeskCatRustWnd");

pub fn register_class() {
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let icon = LoadIconW(hinst, PCWSTR(1 as *const u16)).unwrap_or_default();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_HAND).unwrap_or_default(),
            hIcon: icon,
            hIconSm: icon,
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassExW(&wc);
        TASKBAR_CREATED.store(RegisterWindowMessageW(w!("TaskbarCreated")), std::sync::atomic::Ordering::Relaxed);
    }
}

// ------------------------------------------------------------------ layered window
pub struct LWin {
    pub hwnd: HWND,
    pub w: i32,
    pub h: i32,
    memdc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    pub x: i32,
    pub y: i32,
    pub visible: bool,
}

impl LWin {
    pub fn handle(&self) -> isize { self.hwnd.0 as isize }
    pub fn new(id: usize, w: i32, h: i32, clickthrough: bool) -> LWin {
        unsafe {
            let mut ex = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            if clickthrough { ex |= WS_EX_TRANSPARENT; }
            let hinst = GetModuleHandleW(None).unwrap_or_default();
            let hwnd = CreateWindowExW(ex, CLASS, w!("Desk Cat"), WS_POPUP, -2000, -2000, w, h, None, None, hinst, None)
                .unwrap_or_default();
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, id as isize);
            WANTED.with(|m| m.borrow_mut().insert(hwnd.0 as isize, false));
            let mut lw = LWin { hwnd, w: 0, h: 0, memdc: HDC::default(), bmp: HBITMAP::default(), old: HGDIOBJ::default(),
                                bits: std::ptr::null_mut(), x: -2000, y: -2000, visible: false };
            lw.alloc(w, h);
            lw
        }
    }

    fn alloc(&mut self, w: i32, h: i32) {
        unsafe {
            if !self.memdc.is_invalid() {
                SelectObject(self.memdc, self.old);
                let _ = DeleteObject(self.bmp);
                let _ = DeleteDC(self.memdc);
            }
            let screen = GetDC(None);
            self.memdc = CreateCompatibleDC(screen);
            ReleaseDC(None, screen);
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            self.bmp = CreateDIBSection(self.memdc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0).unwrap_or_default();
            self.old = SelectObject(self.memdc, self.bmp);
            self.bits = bits as *mut u32;
            self.w = w;
            self.h = h;
        }
    }

    /// Show `img` (premultiplied) with its top-left at screen (x, y).
    pub fn present(&mut self, img: &Img, x: i32, y: i32) {
        if img.w != self.w || img.h != self.h { self.alloc(img.w, img.h); }
        if self.bits.is_null() { return; }
        unsafe {
            std::ptr::copy_nonoverlapping(img.px.as_ptr(), self.bits, (img.w * img.h) as usize);
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255,
                                        AlphaFormat: AC_SRC_ALPHA as u8 };
            let pt = POINT { x, y };
            let sz = SIZE { cx: img.w, cy: img.h };
            let src = POINT { x: 0, y: 0 };
            let _ = UpdateLayeredWindow(self.hwnd, None, Some(&pt), Some(&sz), self.memdc, Some(&src), COLORREF(0),
                                        Some(&blend), ULW_ALPHA);
            WANTED.with(|m| m.borrow_mut().insert(self.hwnd.0 as isize, true));
            if !self.visible && !HIDDEN.with(|h| h.get()) {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.visible = true;
            }
        }
        self.x = x;
        self.y = y;
    }

    pub fn move_to(&mut self, x: i32, y: i32) {
        if x == self.x && y == self.y { return; }
        unsafe {
            let _ = SetWindowPos(self.hwnd, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
        self.x = x;
        self.y = y;
    }

    pub fn topmost(&self) {
        unsafe {
            let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    pub fn accept_files(&self) {
        unsafe {
            DragAcceptFiles(self.hwnd, true);
            for m in [WM_DROPFILES, WM_COPYDATA, 0x0049u32] {
                let _ = ChangeWindowMessageFilterEx(self.hwnd, m, MSGFLT_ALLOW, None);
            }
        }
    }
}

impl Drop for LWin {
    fn drop(&mut self) {
        unsafe {
            if !self.memdc.is_invalid() {
                SelectObject(self.memdc, self.old);
                let _ = DeleteObject(self.bmp);
                let _ = DeleteDC(self.memdc);
            }
            let _ = DestroyWindow(self.hwnd);
        }
        WANTED.with(|m| m.borrow_mut().remove(&(self.hwnd.0 as isize)));
    }
}

// ------------------------------------------------------------------ hide / show everything
/// Hide (or bring back) every Desk Cat window at once: the cat, fish, toys, laser dot.
pub fn set_all_hidden(hide: bool) {
    HIDDEN.with(|h| h.set(hide));
    WANTED.with(|m| {
        for (&h, &wanted) in m.borrow().iter() {
            let hwnd = hw(h);
            unsafe {
                if hide { let _ = ShowWindow(hwnd, SW_HIDE); }
                else if wanted { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
            }
        }
    });
}

// ------------------------------------------------------------------ tray icon + hotkey
fn tray_data(owner: isize, tip: &str) -> NOTIFYICONDATAW {
    let mut d = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hw(owner),
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_TRAY,
        ..Default::default()
    };
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        d.hIcon = LoadIconW(hinst, PCWSTR(1 as *const u16)).unwrap_or_default();
    }
    for (i, c) in tip.encode_utf16().take(127).enumerate() { d.szTip[i] = c; }
    d
}
pub fn tray_add(owner: isize, tip: &str) -> bool {
    let d = tray_data(owner, tip);
    unsafe {
        if Shell_NotifyIconW(NIM_ADD, &d).as_bool() { return true; }
        Shell_NotifyIconW(NIM_MODIFY, &d).as_bool()
    }
}
pub fn tray_tip(owner: isize, tip: &str) { let d = tray_data(owner, tip); unsafe { let _ = Shell_NotifyIconW(NIM_MODIFY, &d); } }
pub fn tray_remove(owner: isize) { let d = tray_data(owner, ""); unsafe { let _ = Shell_NotifyIconW(NIM_DELETE, &d); } }

/// Ctrl+Alt+Shift+H anywhere = hide / show the cat.
pub fn hotkey_register(owner: isize) -> bool {
    unsafe { RegisterHotKey(hw(owner), 1, MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT, 'H' as u32).is_ok() }
}

/// The window in front, if it covers its whole monitor (fullscreen video, game, F11 browser). 0 = none.
pub fn fullscreen_window() -> isize {
    if fullscreen_check() { unsafe { GetForegroundWindow().0 as isize } } else { 0 }
}
fn fullscreen_check() -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || !IsWindowVisible(fg).as_bool() { return false; }
        let mut cls = [0u16; 64];
        let n = GetClassNameW(fg, &mut cls) as usize;
        let cls = String::from_utf16_lossy(&cls[..n]);
        if ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd", "DeskCatRustWnd"].contains(&cls.as_str()) {
            return false;
        }
        let mut r = RECT::default();
        if GetWindowRect(fg, &mut r).is_err() { return false; }
        let mon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(mon, &mut mi).as_bool() { return false; }
        let m = mi.rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}

// ------------------------------------------------------------------ message pump
/// Handle pending window messages, then wait up to `timeout_ms` for more. Returns false on WM_QUIT.
pub fn pump(timeout_ms: u32) -> bool {
    unsafe {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            if msg.message == WM_QUIT { return false; }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if timeout_ms > 0 {
            MsgWaitForMultipleObjects(None, false, timeout_ms, QS_ALLINPUT);
        }
    }
    true
}

// ------------------------------------------------------------------ system queries
pub fn work_area() -> (i32, i32, i32, i32) {
    let mut r = RECT::default();
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut r as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    }
    (r.left, r.top, r.right, r.bottom)
}

pub fn cursor() -> (i32, i32) { cursor_now() }

pub fn set_cursor(x: i32, y: i32) { unsafe { let _ = SetCursorPos(x, y); } }

pub fn idle_seconds() -> f32 {
    unsafe {
        let mut li = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        if !GetLastInputInfo(&mut li).as_bool() { return 0.0; }
        GetTickCount().wrapping_sub(li.dwTime) as f32 / 1000.0
    }
}

pub fn key_down(vk: i32) -> bool { unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 } }

pub fn dpi() -> u32 { unsafe { GetDpiForSystem().max(96) } }

pub fn local_time() -> (u16, u16, u16, u16, u16, u16) {
    let t = unsafe { GetLocalTime() };
    (t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

pub fn foreground() -> isize { unsafe { GetForegroundWindow().0 as isize } }
fn hw(h: isize) -> HWND { HWND(h as *mut std::ffi::c_void) }

pub fn window_usable(h: isize) -> bool {
    let h = hw(h);
    unsafe {
        if h.is_invalid() || !IsWindow(h).as_bool() || !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool()
            || IsZoomed(h).as_bool() { return false; }
        let mut cloaked: u32 = 0;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
        cloaked == 0
    }
}

pub fn window_rect(h: isize) -> Option<(i32, i32, i32, i32)> {
    let h = hw(h);
    unsafe {
        let mut r = RECT::default();
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _,
                                 std::mem::size_of::<RECT>() as u32).is_err() {
            GetWindowRect(h, &mut r).ok()?;
        }
        Some((r.left, r.top, r.right, r.bottom))
    }
}

pub fn window_title(h: isize) -> String {
    let h = hw(h);
    unsafe {
        let mut buf = [0u16; 512];
        let n = GetWindowTextW(h, &mut buf);
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }
}

pub fn window_pid(h: isize) -> u32 {
    let h = hw(h);
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)); }
    pid
}

pub fn process_name(pid: u32) -> String {
    unsafe {
        let Ok(hp) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let mut buf = [0u16; 520];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(hp, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(hp);
        if !ok { return String::new(); }
        let full = String::from_utf16_lossy(&buf[..n as usize]);
        full.rsplit('\\').next().unwrap_or("").to_lowercase()
    }
}

pub fn my_pid() -> u32 { std::process::id() }

// ------------------------------------------------------------------ sound
pub fn play(bytes: &'static [u8]) {
    unsafe {
        let _ = PlaySoundW(PCWSTR(bytes.as_ptr() as *const u16), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
    }
}
pub fn stop_sound() { unsafe { let _ = PlaySoundW(PCWSTR::null(), None, SND_PURGE); } }

// ------------------------------------------------------------------ shell
pub fn open_path(p: &str) {
    let wp = wide(p);
    unsafe { ShellExecuteW(None, w!("open"), PCWSTR(wp.as_ptr()), None, None, SW_SHOWNORMAL); }
}

pub fn pick_files(owner: isize) -> Vec<String> {
    let owner = hw(owner);
    unsafe {
        let mut buf = vec![0u16; 32768];
        let filter = wide("All files\0*.*\0");
        let mut ofn = OPENFILENAMEW {
            lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: owner,
            lpstrFilter: PCWSTR(filter.as_ptr()),
            lpstrFile: PWSTR(buf.as_mut_ptr()),
            nMaxFile: buf.len() as u32,
            lpstrTitle: w!("Give the cat something to deliver"),
            Flags: OFN_ALLOWMULTISELECT | OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR,
            ..Default::default()
        };
        if !GetOpenFileNameW(&mut ofn).as_bool() { return vec![]; }
        let parts: Vec<String> = buf.split(|&c| c == 0).take_while(|s| !s.is_empty())
            .map(String::from_utf16_lossy).collect();
        match parts.len() {
            0 => vec![],
            1 => parts,
            _ => parts[1..].iter().map(|f| format!("{}\\{}", parts[0], f)).collect(),
        }
    }
}

// ------------------------------------------------------------------ menus
pub struct Menu { pub h: HMENU }

impl Menu {
    pub fn new() -> Menu { Menu { h: unsafe { CreatePopupMenu().unwrap_or_default() } } }
    pub fn item(&self, id: u32, text: &str, checked: bool, enabled: bool) {
        let t = wide(text);
        let mut f = MF_STRING;
        if checked { f |= MF_CHECKED; }
        if !enabled { f |= MF_GRAYED; }
        unsafe { let _ = AppendMenuW(self.h, f, id as usize, PCWSTR(t.as_ptr())); }
    }
    pub fn sep(&self) { unsafe { let _ = AppendMenuW(self.h, MF_SEPARATOR, 0, None); } }
    pub fn sub(&self, text: &str, m: Menu) {
        let t = wide(text);
        unsafe { let _ = AppendMenuW(self.h, MF_POPUP | MF_STRING, m.h.0 as usize, PCWSTR(t.as_ptr())); }
        std::mem::forget(m); // owned by the parent menu now
    }
    /// Show the menu and return the chosen command id (0 = nothing).
    pub fn track(self, owner: isize, x: i32, y: i32) -> u32 {
        let owner = hw(owner);
        unsafe {
            let _ = SetForegroundWindow(owner);
            let r = TrackPopupMenu(self.h, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, x, y, 0, owner, None);
            let _ = PostMessageW(owner, WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(self.h);
            r.0 as u32
        }
    }
}

// ------------------------------------------------------------------ registry (Start with Windows)
const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");

pub fn run_key_get(name: &str) -> Option<String> {
    unsafe {
        let mut hk = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, 0, KEY_READ, &mut hk).is_err() { return None; }
        let n = wide(name);
        let mut buf = vec![0u16; 2048];
        let mut sz = (buf.len() * 2) as u32;
        let r = RegQueryValueExW(hk, PCWSTR(n.as_ptr()), None, None, Some(buf.as_mut_ptr() as *mut u8), Some(&mut sz));
        let _ = RegCloseKey(hk);
        if r.is_err() { return None; }
        Some(from_wide(&buf))
    }
}

pub fn run_key_set(name: &str, value: Option<&str>) -> bool {
    unsafe {
        let mut hk = HKEY::default();
        if RegCreateKeyExW(HKEY_CURRENT_USER, RUN_KEY, 0, None, REG_OPTION_NON_VOLATILE, KEY_WRITE, None, &mut hk, None).is_err() {
            return false;
        }
        let n = wide(name);
        let ok = match value {
            Some(v) => {
                let wv = wide(v);
                let bytes = std::slice::from_raw_parts(wv.as_ptr() as *const u8, wv.len() * 2);
                RegSetValueExW(hk, PCWSTR(n.as_ptr()), 0, REG_SZ, Some(bytes)).is_ok()
            }
            None => { let _ = RegDeleteValueW(hk, PCWSTR(n.as_ptr())); true }
        };
        let _ = RegCloseKey(hk);
        ok
    }
}

// ------------------------------------------------------------------ single instance
pub fn already_running() -> bool {
    unsafe {
        let h = CreateMutexW(None, true, w!("Local\\DeskCatRustSingleInstance"));
        let exists = GetLastError() == ERROR_ALREADY_EXISTS;
        std::mem::forget(h);
        exists
    }
}

pub fn message_box(text: &str) {
    let t = wide(text);
    unsafe { MessageBoxW(None, PCWSTR(t.as_ptr()), w!("Desk Cat"), MB_OK | MB_ICONINFORMATION); }
}

// ------------------------------------------------------------------ NectarLink helpers
/// Devices from the Explorer "Send to" shortcuts NectarLink creates: (name, exe, arguments).
pub fn nectarlink_sendto_devices() -> Vec<(String, String, String)> {
    use windows::Win32::System::Com::*;
    let mut out = vec![];
    let dir = std::path::PathBuf::from(std::env::var("APPDATA").unwrap_or_default())
        .join("Microsoft").join("Windows").join("SendTo");
    let Ok(rd) = std::fs::read_dir(&dir) else { return out };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        for e in rd.flatten() {
            let path = e.path();
            if path.extension().map(|x| x.to_string_lossy().to_lowercase()) != Some("lnk".into()) { continue; }
            let Ok(link) = CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER) else { continue };
            let Ok(pf) = windows::core::Interface::cast::<IPersistFile>(&link) else { continue };
            let wp = wide(&path.to_string_lossy());
            if pf.Load(PCWSTR(wp.as_ptr()), STGM_READ).is_err() { continue; }
            let mut target = [0u16; 1024];
            let mut args = [0u16; 2048];
            if link.GetPath(&mut target, std::ptr::null_mut(), 0).is_err() { continue; }
            let _ = link.GetArguments(&mut args);
            let (t, a) = (from_wide(&target), from_wide(&args));
            if t.to_lowercase().ends_with("nectarlink-desktop.exe") && a.contains("--send-to") {
                let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                out.push((name, t, a));
            }
        }
    }
    out
}

pub fn nectarlink_exe() -> Option<String> {
    for var in ["ProgramW6432", "ProgramFiles", "LOCALAPPDATA"] {
        if let Ok(root) = std::env::var(var) {
            for sub in ["Nectarlink", "Programs\\Nectarlink"] {
                let p = format!("{root}\\{sub}\\nectarlink-desktop.exe");
                if std::path::Path::new(&p).exists() { return Some(p); }
            }
        }
    }
    None
}

/// Start a program with a raw (already quoted) argument string.
pub fn launch(exe: &str, args: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    std::process::Command::new(exe).raw_arg(args).creation_flags(0x0800_0000).spawn()
        .map(|_| ()).map_err(|e| e.to_string())
}
