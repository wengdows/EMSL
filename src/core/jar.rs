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

    let core = detect_core(stem)?;

    // 代理端（BungeeCord）文件名通常不含版本号，兜底为 latest
    if core == CoreType::BungeeCord {
        let version = extract_version(stem).unwrap_or_else(|| "latest".to_string());
        return Some((core, version));
    }

    let version = extract_version(stem)?;
    Some((core, version))
}

fn detect_core(stem: &str) -> Option<CoreType> {
    // 顺序很重要：neoforge 需先于 forge，purpur 先于 paper 等
    let core = if stem.contains("neoforge") {
        CoreType::NeoForge
    } else if stem.contains("forge") {
        CoreType::Forge
    } else if stem.contains("purpur") {
        CoreType::Purpur
    } else if stem.contains("folia") {
        CoreType::Folia
    } else if stem.contains("paper") {
        CoreType::Paper
    } else if stem.contains("quilt") {
        CoreType::Quilt
    } else if stem.contains("fabric") {
        CoreType::Fabric
    } else if stem.contains("mohist") {
        CoreType::Mohist
    } else if stem.contains("arclight") {
        CoreType::Arclight
    } else if stem.contains("spigot") {
        CoreType::Spigot
    } else if stem.contains("bukkit") {
        CoreType::Bukkit
    } else if stem.contains("velocity") {
        CoreType::Velocity
    } else if stem.contains("waterfall") {
        CoreType::Waterfall
    } else if stem.contains("bungeecord") {
        CoreType::BungeeCord
    } else if stem.contains("server") || stem.contains("minecraft") {
        CoreType::Vanilla
    } else {
        return None;
    };
    Some(core)
}

fn extract_version(s: &str) -> Option<String> {
    let bytes: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == '.') {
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
        CoreType::Paper => papermc_jar_url("paper", version)
            .map(JarDownloadSource::Direct)
            .unwrap_or_else(|| JarDownloadSource::Browser(papermc_browser_url("paper", version))),
        CoreType::Folia => papermc_jar_url("folia", version)
            .map(JarDownloadSource::Direct)
            .unwrap_or_else(|| JarDownloadSource::Browser(papermc_browser_url("folia", version))),
        CoreType::Velocity => papermc_jar_url("velocity", version)
            .map(JarDownloadSource::Direct)
            .unwrap_or_else(|| {
                JarDownloadSource::Browser(papermc_browser_url("velocity", version))
            }),
        CoreType::Waterfall => papermc_jar_url("waterfall", version)
            .map(JarDownloadSource::Direct)
            .unwrap_or_else(|| {
                JarDownloadSource::Browser(papermc_browser_url("waterfall", version))
            }),
        CoreType::Purpur => JarDownloadSource::Direct(format!(
            "https://api.purpurmc.org/v2/purpur/{}/latest/download",
            version
        )),
        CoreType::Fabric => fabric_jar_url(version)
            .map(JarDownloadSource::Direct)
            .unwrap_or_else(|| JarDownloadSource::Browser(fabric_browser_url(version))),
        CoreType::Quilt => {
            JarDownloadSource::Browser("https://quiltmc.org/en/install/server/".into())
        }
        CoreType::BungeeCord => JarDownloadSource::Direct(
            "https://ci.md-5.net/job/BungeeCord/lastSuccessfulBuild/artifact/bootstrap/target/BungeeCord.jar"
                .into(),
        ),
        CoreType::Forge => JarDownloadSource::Browser(forge_browser_url(version)),
        CoreType::NeoForge => JarDownloadSource::Browser("https://neoforged.net/".into()),
        CoreType::Mohist => JarDownloadSource::Browser("https://mohistmc.com/download".into()),
        CoreType::Arclight => {
            JarDownloadSource::Browser("https://github.com/IzzelAliz/Arclight/releases".into())
        }
        CoreType::Spigot => {
            JarDownloadSource::Browser("https://www.spigotmc.org/wiki/buildtools/".into())
        }
        CoreType::Bukkit => {
            JarDownloadSource::Browser("https://dev.bukkit.org/projects/bukkit/files".into())
        }
    }
}

pub fn jar_dest_path(core: CoreType, version: &str) -> PathBuf {
    crate::config::config_dir()
        .join("downloads")
        .join(core.jar_file_name(version))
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

// ---------- PaperMC 系（Paper / Folia / Velocity / Waterfall） ----------
// 新版 Fill API：返回按时间倒序的构建数组，首项即最新构建。
fn papermc_jar_url(project: &str, version: &str) -> Option<String> {
    let api = format!(
        "https://fill.papermc.io/v3/projects/{}/versions/{}/builds",
        project, version
    );
    let txt = curl(&api)?;
    if txt.contains("\"ok\":false") || txt.contains("\"error\"") || !txt.trim_start().starts_with('[')
    {
        return None;
    }
    // 优先取 downloads 中的 server:default 直链
    if let Some(idx) = txt.find("\"server:default\"") {
        if let Some(url) = json_string_after_from(&txt, "url", idx) {
            return Some(url);
        }
    }
    // 兜底：数组首个 download 对象里的 url
    let idx = txt.find("\"downloads\"")?;
    json_string_after_from(&txt, "url", idx)
}
fn papermc_browser_url(project: &str, version: &str) -> String {
    if version.is_empty() {
        format!("https://papermc.io/downloads/{}", project)
    } else {
        format!("https://papermc.io/downloads/{}?version={}", project, version)
    }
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

// ---------- Forge（引导到浏览器） ----------
fn forge_browser_url(version: &str) -> String {
    format!(
        "https://files.minecraftforge.net/net/minecraftforge/forge/index_{}.html",
        version
    )
}
