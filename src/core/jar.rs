use crate::core::util::run_capture;
use crate::state::server::CoreType;
use std::path::PathBuf;

/// 从文件名推断核心类型与版本号（无需解压，纯字符串解析）。
pub fn detect_from_filename(path: &std::path::Path) -> Option<(CoreType, String)> {
    let name = path.file_name()?.to_string_lossy().to_ascii_lowercase();
    if !name.ends_with(".jar") {
        return None;
    }
    let stem = name.trim_end_matches(".jar");

    let core = if stem.contains("paper") {
        CoreType::Paper
    } else if stem.contains("forge") {
        CoreType::Forge
    } else if stem.contains("neoforge") {
        CoreType::NeoForge
    } else if stem.contains("fabric") {
        CoreType::Fabric
    } else {
        CoreType::Vanilla
    };

    // 提取版本号：第一个形如 x.y 或 x.y.z 的数字串
    let version = extract_version(&stem).unwrap_or_default();
    if version.is_empty() {
        return None;
    }
    Some((core, version))
}

fn extract_version(s: &str) -> Option<String> {
    let bytes: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len()
                && (bytes[i].is_ascii_digit() || bytes[i] == '.')
            {
                i += 1;
            }
            let cand: String = bytes[start..i].iter().collect();
            let parts: Vec<&str> = cand.trim_matches('.').split('.').collect();
            if parts.len() >= 2 && parts.iter().all(|p| !p.is_empty()) {
                return Some(cand.trim_matches('.').to_string());
            }
        } else {
            i += 1;
        }
    }
    None
}

pub enum JarDownloadSource {
    /// 直链，可直接下载并显示进度
    Direct(String),
    /// 无稳定直链，引导用户到官方页面
    Browser(String),
}

/// 解析出最终的 JAR 下载来源（可能需要请求元数据 API）。
pub fn resolve_download(core: CoreType, version: &str) -> JarDownloadSource {
    match core {
        CoreType::Vanilla => vanilla_jar_url(version)
            .map(JarDownloadSource::Direct)
            .unwrap_or_else(|| JarDownloadSource::Browser(vanilla_browser_url(version))),
        CoreType::Paper => paper_jar_url(version)
            .map(JarDownloadSource::Direct)
            .unwrap_or_else(|| JarDownloadSource::Browser(paper_browser_url(version))),
        CoreType::Fabric => fabric_jar_url(version)
            .map(JarDownloadSource::Direct)
            .unwrap_or_else(|| JarDownloadSource::Browser(fabric_browser_url(version))),
        CoreType::Forge => JarDownloadSource::Browser(forge_browser_url(version)),
        CoreType::NeoForge => JarDownloadSource::Browser(neoforge_browser_url(version)),
    }
}

pub fn jar_dest_path(core: CoreType, version: &str) -> PathBuf {
    let file = format!("{}-{}.jar", core.as_str(), version);
    crate::config::config_dir().join("downloads").join(file)
}

// ---------- 元数据解析（极简 JSON 字段提取，不依赖 serde） ----------

fn curl(url: &str) -> Option<String> {
    run_capture("curl", &["-sL", url])
}

fn json_string_after_from(haystack: &str, key: &str, from: usize) -> Option<String> {
    let needle = format!("\"{}\"", key);
    let idx = haystack[from..].find(&needle)? + from;
    let rest = &haystack[idx + needle.len()..];
    let colon = rest.find(':')?;
    let after = &rest[colon + 1..];
    let q = after.find('"')?;
    let s = &after[q + 1..];
    let end = s.find('"')?;
    Some(s[..end].to_string())
}

fn json_string_after(haystack: &str, key: &str) -> Option<String> {
    json_string_after_from(haystack, key, 0)
}

fn json_ints_after_key(haystack: &str, key: &str) -> Vec<u64> {
    let needle = format!("\"{}\":", key);
    let mut out = Vec::new();
    let mut start = 0;
    while let Some(rel) = haystack[start..].find(&needle) {
        let pos = start + rel + needle.len();
        let rest = &haystack[pos..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(n) = digits.parse::<u64>() {
            out.push(n);
        }
        start = pos;
    }
    out
}

// ---------- Vanilla ----------
fn vanilla_jar_url(version: &str) -> Option<String> {
    let manifest = curl("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json")?;
    let id_needle = format!("\"id\":\"{}\"", version);
    let id_idx = manifest.find(&id_needle)?;
    let meta_url = json_string_after_from(&manifest, "url", id_idx)?;
    let meta = curl(&meta_url)?;
    let downloads_idx = meta.find("\"downloads\"")?;
    let server_idx = meta[downloads_idx..].find("\"server\"")? + downloads_idx;
    json_string_after_from(&meta, "url", server_idx)
}
fn vanilla_browser_url(version: &str) -> String {
    format!("https://www.minecraft.net/download/server/{}", version)
}

// ---------- Paper ----------
fn paper_jar_url(version: &str) -> Option<String> {
    let api = format!(
        "https://api.papermc.io/v2/projects/paper/versions/{}/builds",
        version
    );
    let txt = curl(&api)?;
    let builds = json_ints_after_key(&txt, "build");
    let latest = builds.into_iter().max()?;
    Some(format!(
        "https://api.papermc.io/v2/projects/paper/versions/{}/builds/{}/downloads/paper-{}-{}.jar",
        version, latest, version, latest
    ))
}
fn paper_browser_url(version: &str) -> String {
    format!("https://papermc.io/downloads/paper/{}", version)
}

// ---------- Fabric ----------
fn fabric_jar_url(version: &str) -> Option<String> {
    let loaders = curl("https://meta.fabricmc.net/v2/versions/loader")?;
    let loader = json_string_after(&loaders, "version")?;
    let installers = curl("https://meta.fabricmc.net/v2/versions/installer")?;
    let installer = json_string_after(&installers, "version")?;
    Some(format!(
        "https://meta.fabricmc.net/v2/versions/loader/{}/{}/{}/server/jar",
        version, loader, installer
    ))
}
fn fabric_browser_url(version: &str) -> String {
    format!("https://fabricmc.net/use/server/{}", version)
}

// ---------- Forge / NeoForge（引导到浏览器） ----------
fn forge_browser_url(version: &str) -> String {
    format!("https://files.minecraftforge.net/net/minecraftforge/forge/index_{}.html", version)
}
fn neoforge_browser_url(version: &str) -> String {
    format!("https://neoforged.net/download/neoform/{}", version)
}
