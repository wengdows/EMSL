use crate::core::util;
use crate::state::i18n::Lang;
use crate::state::server::{CoreType, ServerConfig};
use std::path::PathBuf;

pub fn config_dir() -> PathBuf {
    let home = util::home_dir().unwrap_or_else(|| PathBuf::from("."));
    home.join(".emsl")
}

fn config_file() -> PathBuf {
    config_dir().join("config")
}

#[derive(Clone)]
pub struct AppConfig {
    pub language: Lang,
    pub selected_server: Option<String>,
    pub default_min_mb: u32,
    pub default_max_mb: u32,
    pub servers: Vec<ServerConfig>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            language: Lang::Zh,
            selected_server: None,
            default_min_mb: 2048,
            default_max_mb: 8192,
            servers: Vec::new(),
        }
    }
}

pub fn load() -> AppConfig {
    let mut cfg = AppConfig::default();
    let Ok(txt) = std::fs::read_to_string(config_file()) else {
        return cfg;
    };
    let mut cur: Option<ServerConfig> = None;
    for raw in txt.lines() {
        let line = raw.trim_end_matches('\r');
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("[server:") {
            if let Some(s) = cur.take() {
                cfg.servers.push(s);
            }
            let id = rest.trim_end_matches(']').to_string();
            cur = Some(empty_server(id));
            continue;
        }
        if trimmed.starts_with('[') {
            continue;
        }
        let Some(eq) = trimmed.find('=') else { continue };
        let key = trimmed[..eq].trim();
        let val = trimmed[eq + 1..].trim().to_string();
        match key {
            "language" => cfg.language = Lang::from_str(&val),
            "selected" => cfg.selected_server = if val.is_empty() { None } else { Some(val) },
            "default_min" => cfg.default_min_mb = val.parse().unwrap_or(2048),
            "default_max" => cfg.default_max_mb = val.parse().unwrap_or(8192),
            _ => {
                if let Some(s) = cur.as_mut() {
                    apply_server_field(s, key, &val);
                }
            }
        }
    }
    if let Some(s) = cur.take() {
        cfg.servers.push(s);
    }
    cfg
}

fn empty_server(id: String) -> ServerConfig {
    ServerConfig {
        id,
        name: String::new(),
        core: CoreType::Vanilla,
        core_version: String::new(),
        jar_path: PathBuf::new(),
        java_path: PathBuf::new(),
        java_version: 21,
        min_mem_mb: 2048,
        max_mem_mb: 8192,
        extra_args: String::new(),
        use_gui: false,
        server_dir: PathBuf::new(),
    }
}

fn apply_server_field(s: &mut ServerConfig, key: &str, val: &str) {
    match key {
        "name" => s.name = val.to_string(),
        "core" => s.core = CoreType::parse(val),
        "core_version" => s.core_version = val.to_string(),
        "jar_path" => s.jar_path = PathBuf::from(val),
        "java_path" => s.java_path = PathBuf::from(val),
        "java_version" => s.java_version = val.parse().unwrap_or(21),
        "min_mem" => s.min_mem_mb = val.parse().unwrap_or(2048),
        "max_mem" => s.max_mem_mb = val.parse().unwrap_or(8192),
        "extra_args" => s.extra_args = val.to_string(),
        "use_gui" => s.use_gui = val == "true",
        "server_dir" => s.server_dir = PathBuf::from(val),
        _ => {}
    }
}

pub fn save(cfg: &AppConfig) {
    let _ = std::fs::create_dir_all(config_dir());
    let mut out = String::new();
    out.push_str(&format!("language = {}\n", cfg.language.as_str()));
    out.push_str(&format!(
        "selected = {}\n",
        cfg.selected_server.clone().unwrap_or_default()
    ));
    out.push_str(&format!("default_min = {}\n", cfg.default_min_mb));
    out.push_str(&format!("default_max = {}\n", cfg.default_max_mb));
    for s in &cfg.servers {
        out.push_str(&format!("[server:{}]\n", s.id));
        out.push_str(&format!("name = {}\n", s.name));
        out.push_str(&format!("core = {}\n", s.core.as_str()));
        out.push_str(&format!("core_version = {}\n", s.core_version));
        out.push_str(&format!("jar_path = {}\n", s.jar_path.display()));
        out.push_str(&format!("java_path = {}\n", s.java_path.display()));
        out.push_str(&format!("java_version = {}\n", s.java_version));
        out.push_str(&format!("min_mem = {}\n", s.min_mem_mb));
        out.push_str(&format!("max_mem = {}\n", s.max_mem_mb));
        out.push_str(&format!("extra_args = {}\n", s.extra_args));
        out.push_str(&format!("use_gui = {}\n", s.use_gui));
        out.push_str(&format!("server_dir = {}\n", s.server_dir.display()));
    }
    let _ = std::fs::write(config_file(), out);
}
