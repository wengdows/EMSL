use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone)]
pub struct JavaInstall {
    pub version: u32,
    pub path: PathBuf,
}

impl JavaInstall {
    pub fn display(&self) -> String {
        format!("JAVA {}  ({})", self.version, self.path.display())
    }
}

/// 根据核心与版本推断所需的 Java 主版本号。
/// 规则（近似）：>=1.21.6 或 Paper 26.x → Java 25；>=1.20.5 → 21；>=1.17 → 17；否则 8。
pub fn required_java_for(core: crate::state::server::CoreType, version: &str) -> u32 {
    use crate::state::server::CoreType;
    // 代理端统一使用 Java 17
    if matches!(
        core,
        CoreType::Velocity | CoreType::Waterfall | CoreType::BungeeCord
    ) {
        return 17;
    }
    // Paper 新主版本号（如 26.2）直接要求 Java 25
    if matches!(core, CoreType::Paper) {
        if let Some(first) = version.split('.').next() {
            if let Ok(major) = first.parse::<u32>() {
                if major >= 26 {
                    return 25;
                }
            }
        }
    }
    let nums: Vec<u32> = version
        .split('.')
        .filter_map(|x| x.parse().ok())
        .collect();
    let major = nums.get(0).copied().unwrap_or(0);
    let minor = nums.get(1).copied().unwrap_or(0);
    let patch = nums.get(2).copied().unwrap_or(0);

    if major > 1 {
        // 形如 26.2（非 1.x）
        return if major >= 26 { 25 } else { 21 };
    }
    if minor >= 21 {
        return if patch >= 6 { 25 } else { 21 };
    }
    if minor >= 20 && patch >= 5 {
        return 21;
    }
    if minor >= 17 {
        return 17;
    }
    8
}

/// 扫描系统中已安装的 Java（仅标准库实现）。
pub fn scan_local() -> Vec<JavaInstall> {
    let mut found: Vec<JavaInstall> = Vec::new();
    let mut seen: Vec<PathBuf> = Vec::new();

    // 1) PATH 中的 java
    if let Some(paths) = search_dirs_from_path() {
        for dir in paths {
            for candidate in java_candidates_in(&dir) {
                push_if_new(&mut found, &mut seen, candidate);
            }
        }
    }

    // 2) 常见安装目录
    let common: Vec<PathBuf> = common_java_dirs();
    for dir in common {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for entry in rd.flatten() {
                let sub = entry.path();
                for candidate in java_candidates_in(&sub) {
                    push_if_new(&mut found, &mut seen, candidate);
                }
            }
        }
    }

    found.sort_by_key(|j| std::cmp::Reverse(j.version));
    found
}

fn push_if_new(found: &mut Vec<JavaInstall>, seen: &mut Vec<PathBuf>, p: PathBuf) {
    let canonical = p.canonicalize().unwrap_or_else(|_| p.clone());
    if seen.contains(&canonical) {
        return;
    }
    if let Some(ver) = probe_version(&p) {
        seen.push(canonical);
        found.push(JavaInstall {
            version: ver,
            path: p,
        });
    }
}

fn java_candidates_in(dir: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    let bin = dir.join("bin");
    let candidates = [
        dir.join("java"),
        dir.join("java.exe"),
        bin.join("java"),
        bin.join("java.exe"),
    ];
    for c in candidates {
        if c.is_file() {
            v.push(c);
        }
    }
    v
}

fn search_dirs_from_path() -> Option<Vec<PathBuf>> {
    let var = std::env::var_os("PATH")?;
    Some(
        std::env::split_paths(&var)
            .filter(|p| p.is_dir())
            .collect(),
    )
}

fn common_java_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    #[cfg(target_os = "windows")]
    {
        v.push(PathBuf::from("C:\\Program Files\\Java"));
        v.push(PathBuf::from("C:\\Program Files\\Eclipse Adoptium"));
        v.push(PathBuf::from("C:\\Program Files\\Microsoft"));
        v.push(PathBuf::from("C:\\Program Files\\Zulu"));
        v.push(PathBuf::from("C:\\Program Files\\Amazon Corretto"));
        if let Ok(p) = std::env::var("ProgramFiles") {
            v.push(PathBuf::from(p).join("Java"));
        }
    }
    #[cfg(target_os = "linux")]
    {
        v.push(PathBuf::from("/usr/lib/jvm"));
        v.push(PathBuf::from("/usr/java"));
        v.push(PathBuf::from("/opt/java"));
        v.push(PathBuf::from("/usr/local/java"));
    }
    #[cfg(target_os = "macos")]
    {
        v.push(PathBuf::from("/Library/Java/JavaVirtualMachines"));
    }
    v
}

/// 运行 `java -version` 解析主版本号。
pub fn probe_version(java: &Path) -> Option<u32> {
    let out = Command::new(java).arg("-version").output().ok()?;
    let combined = [out.stderr.as_slice(), out.stdout.as_slice()].concat();
    let s = String::from_utf8_lossy(&combined);
    // 形如：openjdk version "25.0.1"  或  java version "1.8.0_381"
    for line in s.lines() {
        let line = line.trim();
        if line.contains("version") {
            if let Some(start) = line.find('"') {
                let rest = &line[start + 1..];
                if let Some(end) = rest.find('"') {
                    let ver = &rest[..end];
                    if let Some(major) = parse_major(ver) {
                        return Some(major);
                    }
                }
            }
        }
    }
    None
}

fn parse_major(ver: &str) -> Option<u32> {
    let parts: Vec<&str> = ver.split('.').collect();
    if parts.first() == Some(&"1") && parts.len() >= 2 {
        parts[1].parse().ok()
    } else {
        parts.first().and_then(|x| x.parse().ok())
    }
}

/// 构造 Adoptium JDK 下载直链（HTTPS，由系统 curl/wget/powershell 执行）。
pub fn java_download_url(ver: u32) -> String {
    let (os, arch, ext) = platform_parts();
    format!(
        "https://api.adoptium.net/v3/binary/latest/{}/ga/{}/{}/jdk/hotspot/normal/eclipse?project=jdk-ext",
        ver, os, arch
    )
    .replace("jdk-ext", "jdk")
    .to_string()
        + &format!("&ext={}", ext)
}

/// 下载后保存到的临时归档路径。
pub fn java_archive_path(ver: u32) -> PathBuf {
    let (_, _, ext) = platform_parts();
    crate::config::config_dir()
        .join("downloads")
        .join(format!("java-{}.{}", ver, ext))
}

/// 解压后 JAVA 可执行文件的搜索根目录。
pub fn java_extract_dir() -> PathBuf {
    crate::config::config_dir().join("jdks")
}

fn platform_parts() -> (&'static str, &'static str, &'static str) {
    let arch = if cfg!(target_arch = "x86_64") {
        "x64"
    } else if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else {
        "x64"
    };
    #[cfg(target_os = "windows")]
    {
        ("windows", arch, "zip")
    }
    #[cfg(target_os = "linux")]
    {
        ("linux", arch, "tar.gz")
    }
    #[cfg(target_os = "macos")]
    {
        ("mac", arch, "tar.gz")
    }
}
