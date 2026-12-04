#[cfg(target_os = "linux")]
use std::fs;
use std::time::Instant;

/// 系统信息（纯标准库实现，不依赖 sysinfo）。
#[derive(Clone)]
pub struct SystemInfo {
    pub os_name: String,
    pub total_mem_gb: u64,
    pub cpu_usage: f32,
    pub mem_usage: f32,
    pub rec_min_mb: u32,
    pub rec_max_mb: u32,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    cpu_prev: Option<(u64, u64)>, // (idle, total)
    pub last_refresh: Instant,
}

impl Default for SystemInfo {
    fn default() -> Self {
        Self {
            os_name: std::env::consts::OS.to_string(),
            total_mem_gb: 16,
            cpu_usage: 0.0,
            mem_usage: 0.0,
            rec_min_mb: 2048,
            rec_max_mb: 8192,
            cpu_prev: None,
            last_refresh: Instant::now(),
        }
    }
}

impl SystemInfo {
    /// 节流刷新：至少间隔 `min_interval_ms` 才真正读取。
    pub fn refresh(&mut self, min_interval_ms: u64) {
        if self.last_refresh.elapsed().as_millis() < min_interval_ms as u128 {
            return;
        }
        self.last_refresh = Instant::now();
        self.read_os();
        self.read_mem();
        self.read_cpu();
        self.compute_recommendation();
    }

    fn compute_recommendation(&mut self) {
        // 32GB -> rec_max 21GB (2/3), rec_min 3GB (max(2, total/10))
        let total = self.total_mem_gb;
        let max_gb = total * 2 / 3;
        let min_gb = std::cmp::max(2, total / 10);
        self.rec_max_mb = (max_gb * 1024) as u32;
        self.rec_min_mb = (min_gb * 1024) as u32;
    }

    fn read_os(&mut self) {
        #[cfg(target_os = "linux")]
        {
            if let Ok(txt) = fs::read_to_string("/etc/os-release") {
                for line in txt.lines() {
                    if let Some(rest) = line.strip_prefix("PRETTY_NAME=") {
                        self.os_name = rest.trim_matches('"').to_string();
                        return;
                    }
                }
            }
            self.os_name = "Linux".to_string();
        }
        #[cfg(target_os = "windows")]
        {
            if let Ok(out) = std::process::Command::new("wmic")
                .args(["os", "get", "Caption"])
                .output()
            {
                let s = String::from_utf8_lossy(&out.stdout);
                for line in s.lines().skip(1) {
                    let t = line.trim();
                    if !t.is_empty() {
                        self.os_name = t.to_string();
                        return;
                    }
                }
            }
            self.os_name = "Windows".to_string();
        }
        #[cfg(target_os = "macos")]
        {
            if let Ok(out) = std::process::Command::new("sw_vers")
                .args(["-productName"])
                .output()
            {
                let name = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if let Ok(v) = std::process::Command::new("sw_vers")
                    .args(["-productVersion"])
                    .output()
                {
                    let ver = String::from_utf8_lossy(&v.stdout).trim().to_string();
                    self.os_name = format!("{} {}", name, ver);
                    return;
                }
                self.os_name = name;
                return;
            }
            self.os_name = "macOS".to_string();
        }
    }

    fn read_mem(&mut self) {
        #[cfg(target_os = "linux")]
        {
            if let Ok(txt) = fs::read_to_string("/proc/meminfo") {
                let mut total_kb: u64 = 0;
                let mut avail_kb: u64 = 0;
                for line in txt.lines() {
                    let mut it = line.split(':');
                    let k = it.next().unwrap_or("");
                    let v = it.next().unwrap_or("").trim();
                    let num = v
                        .split_whitespace()
                        .next()
                        .and_then(|x| x.parse::<u64>().ok())
                        .unwrap_or(0);
                    match k {
                        "MemTotal" => total_kb = num,
                        "MemAvailable" => avail_kb = num,
                        _ => {}
                    }
                }
                if total_kb > 0 {
                    self.total_mem_gb = total_kb / 1024 / 1024;
                    self.mem_usage = (1.0 - avail_kb as f32 / total_kb as f32) * 100.0;
                }
            }
        }
        #[cfg(target_os = "windows")]
        {
            if let Ok(out) = std::process::Command::new("wmic")
                .args(["OS", "get", "TotalVisibleMemorySize,FreePhysicalMemory"])
                .output()
            {
                let s = String::from_utf8_lossy(&out.stdout);
                if let Some(line) = s.lines().nth(1) {
                    let nums: Vec<u64> = line
                        .split_whitespace()
                        .filter_map(|x| x.parse().ok())
                        .collect();
                    if nums.len() >= 2 {
                        let total_kb = nums[0];
                        let free_kb = nums[1];
                        self.total_mem_gb = total_kb / 1024 / 1024;
                        self.mem_usage = (1.0 - free_kb as f32 / total_kb as f32) * 100.0;
                    }
                }
            }
        }
        #[cfg(target_os = "macos")]
        {
            // 总内存
            if let Ok(out) = std::process::Command::new("sysctl")
                .args(["-n", "hw.memsize"])
                .output()
            {
                let bytes: u64 = String::from_utf8_lossy(&out.stdout)
                    .trim()
                    .parse()
                    .unwrap_or(0);
                if bytes > 0 {
                    self.total_mem_gb = bytes / 1024 / 1024 / 1024;
                }
            }
            // 已用内存：vm_stat 粗略
            self.mem_usage = 0.0;
        }
    }

    fn read_cpu(&mut self) {
        #[cfg(target_os = "linux")]
        {
            if let Ok(txt) = fs::read_to_string("/proc/stat") {
                if let Some(line) = txt.lines().next() {
                    let parts: Vec<u64> = line
                        .split_whitespace()
                        .skip(1)
                        .filter_map(|x| x.parse().ok())
                        .collect();
                    if parts.len() >= 4 {
                        let idle = parts[3] + parts.get(4).copied().unwrap_or(0);
                        let total: u64 = parts.iter().sum();
                        if let Some((p_idle, p_total)) = self.cpu_prev {
                            let d_idle = idle.saturating_sub(p_idle) as f32;
                            let d_total = total.saturating_sub(p_total) as f32;
                            if d_total > 0.0 {
                                self.cpu_usage = (1.0 - d_idle / d_total) * 100.0;
                            }
                        }
                        self.cpu_prev = Some((idle, total));
                    }
                }
            }
        }
        #[cfg(target_os = "windows")]
        {
            if let Ok(out) = std::process::Command::new("wmic")
                .args(["cpu", "get", "LoadPercentage"])
                .output()
            {
                let s = String::from_utf8_lossy(&out.stdout);
                if let Some(line) = s.lines().nth(1) {
                    if let Ok(v) = line.trim().parse::<f32>() {
                        self.cpu_usage = v;
                    }
                }
            }
        }
    }
}
