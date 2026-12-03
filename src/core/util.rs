use std::path::{Path, PathBuf};
use std::process::{Child, Command};

pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

/// 用系统默认浏览器打开 URL（纯标准库）。
pub fn open_url(url: &str) {
    #[cfg(target_os = "windows")]
    let _ = Command::new("cmd")
        .args(["/c", "start", "", url])
        .spawn();
    #[cfg(target_os = "macos")]
    let _ = Command::new("open").arg(url).spawn();
    #[cfg(target_os = "linux")]
    let _ = Command::new("xdg-open").arg(url).spawn();
}

/// 在文件管理器中打开目录。
pub fn open_path(p: &Path) {
    #[cfg(target_os = "windows")]
    let _ = Command::new("explorer").arg(p).spawn();
    #[cfg(target_os = "macos")]
    let _ = Command::new("open").arg(p).spawn();
    #[cfg(target_os = "linux")]
    let _ = Command::new("xdg-open").arg(p).spawn();
}

/// 运行命令并捕获 stdout（trim）。
pub fn run_capture(cmd: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(cmd).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn downloader_cmd() -> Option<(&'static str, Vec<&'static str>)> {
    // 优先 curl，其次 wget
    if which("curl") {
        Some(("curl", vec![]))
    } else if which("wget") {
        Some(("wget", vec![]))
    } else {
        None
    }
}

fn which(name: &str) -> bool {
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let p = dir.join(name);
            if p.is_file() {
                return true;
            }
            #[cfg(target_os = "windows")]
            {
                if dir.join(format!("{}.exe", name)).is_file() {
                    return true;
                }
            }
        }
    }
    false
}

/// 通过 HEAD 请求获取资源大小（用于进度条）。
pub fn content_length(url: &str) -> Option<u64> {
    if let Some((cmd, _)) = downloader_cmd() {
        let mut args: Vec<&str> = vec![];
        if cmd == "curl" {
            args = vec!["-sIL", url];
        } else {
            args = vec!["--method", "HEAD", url];
        }
        if let Some(txt) = run_capture(cmd, &args) {
            let mut last: Option<u64> = None;
            for line in txt.lines() {
                if let Some(rest) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    if let Ok(n) = rest.trim().parse::<u64>() {
                        last = Some(n);
                    }
                }
            }
            return last;
        }
    }
    None
}

/// 启动下载子进程（curl -L -o dest url）。返回 Child 以便轮询。
pub fn spawn_download(url: &str, dest: &Path) -> Option<Child> {
    if let Some((cmd, _)) = downloader_cmd() {
        let dest_s = dest.to_string_lossy().to_string();
        let mut c = if cmd == "curl" {
            let mut c = Command::new("curl");
            c.args(["-L", "-s", "-o", &dest_s, url]);
            c
        } else {
            let mut c = Command::new("wget");
            c.args(["-q", "-O", &dest_s, url]);
            c
        };
        return c.spawn().ok();
    }
    None
}

/// 解压归档到目标目录（系统 tar / Expand-Archive）。
pub fn extract_archive(archive: &Path, dest_dir: &Path) -> Result<(), String> {
    let _ = std::fs::create_dir_all(dest_dir);
    let name = archive.to_string_lossy();
    #[cfg(target_os = "windows")]
    {
        if name.ends_with(".zip") {
            let ps = format!(
                "Expand-Archive -Path '{}' -DestinationPath '{}' -Force",
                archive.display(),
                dest_dir.display()
            );
            let out = Command::new("powershell")
                .args(["-NoProfile", "-Command", &ps])
                .output()
                .map_err(|e| e.to_string())?;
            if !out.status.success() {
                return Err(String::from_utf8_lossy(&out.stderr).to_string());
            }
            return Ok(());
        }
        // tar 可用（Win10 1803+）
        let out = Command::new("tar")
            .args(["-xf", &name, "-C", &dest_dir.to_string_lossy()])
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).to_string());
        }
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let out = Command::new("tar")
            .args(["-xf", &name, "-C", &dest_dir.to_string_lossy()])
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).to_string());
        }
        Ok(())
    }
}

/// 在目录树下查找 bin/<name> 可执行文件。
pub fn find_executable(root: &Path, name: &str) -> Option<PathBuf> {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let bin = dir.join("bin");
        for candidate in [bin.join(name), bin.join(format!("{}.exe", name))] {
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for entry in rd.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    stack.push(p);
                }
            }
        }
    }
    None
}
