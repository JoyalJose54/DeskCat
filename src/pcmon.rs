//! CPU %, RAM %, battery and free disk space.
#[derive(Default, Clone, Debug)]
pub struct PcMon {
    pub cpu_hist: Vec<f32>,
    pub ram: u32,
    pub ac: Option<bool>,     // Some(true) on charger, Some(false) on battery, None = no battery
    pub battery: Option<u32>,
    pub disk_free_gb: Option<f64>,
    pub disk_free_pct: Option<f64>,
    prev: Option<(u64, u64, u64)>,
    next_disk: f64,
}

impl PcMon {
    pub fn cpu_avg(&self) -> f32 {
        if self.cpu_hist.is_empty() { 0.0 } else { self.cpu_hist.iter().sum::<f32>() / self.cpu_hist.len() as f32 }
    }

    pub fn line(&self) -> String {
        let mut parts = vec![format!("CPU {:.0}%", self.cpu_avg()), format!("RAM {}%", self.ram)];
        if let Some(b) = self.battery {
            parts.push(format!("Battery {}%{}", b, if self.ac == Some(true) { " charging" } else { "" }));
        }
        if let Some(g) = self.disk_free_gb { parts.push(format!("C: {:.0} GB free", g)); }
        parts.join("  ")
    }

    #[cfg(windows)]
    pub fn sample(&mut self) {
        use windows::Win32::Foundation::FILETIME;
        use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
        use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        use windows::Win32::System::Threading::GetSystemTimes;
        unsafe {
            let (mut i, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
            if GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)).is_ok() {
                let f = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64;
                let v = (f(i), f(k), f(u));
                if let Some(p) = self.prev {
                    let (di, dk, du) = (v.0.wrapping_sub(p.0), v.1.wrapping_sub(p.1), v.2.wrapping_sub(p.2));
                    let total = dk + du;
                    if total > 0 {
                        let cpu = (100.0 * (total.saturating_sub(di)) as f64 / total as f64) as f32;
                        self.cpu_hist.push(cpu.clamp(0.0, 100.0));
                        if self.cpu_hist.len() > 6 { self.cpu_hist.remove(0); }
                    }
                }
                self.prev = Some(v);
            }
            let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
            if GlobalMemoryStatusEx(&mut m).is_ok() { self.ram = m.dwMemoryLoad; }
            let mut p = SYSTEM_POWER_STATUS::default();
            if GetSystemPowerStatus(&mut p).is_ok() {
                let no_batt = p.BatteryFlag == 128 || p.BatteryFlag == 255;
                self.battery = if no_batt || p.BatteryLifePercent == 255 { None } else { Some(p.BatteryLifePercent as u32) };
                self.ac = if no_batt || p.ACLineStatus == 255 { None } else { Some(p.ACLineStatus == 1) };
            }
            let now = crate::now_unix();
            if now > self.next_disk {
                self.next_disk = now + 300.0;
                let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()) + "\\";
                let w = crate::plat::wide(&drive);
                let (mut free, mut total) = (0u64, 0u64);
                if GetDiskFreeSpaceExW(windows::core::PCWSTR(w.as_ptr()), Some(&mut free), Some(&mut total), None).is_ok() && total > 0 {
                    self.disk_free_gb = Some(free as f64 / 1e9);
                    self.disk_free_pct = Some(100.0 * free as f64 / total as f64);
                }
            }
        }
    }

    #[cfg(not(windows))]
    pub fn sample(&mut self) {}
}
