use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc;

/// 核心类别：服务端 / 代理端
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CoreKind {
    Server,
    Proxy,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CoreType {
    Vanilla,
    Paper,
    Purpur,
    Folia,
    Fabric,
    Quilt,
    Forge,
    NeoForge,
    Mohist,
    Arclight,
    Spigot,
    Bukkit,
    Velocity,
    Waterfall,
    BungeeCord,
}

impl CoreType {
    pub fn all() -> [CoreType; 15] {
        [
            CoreType::Vanilla,
            CoreType::Paper,
            CoreType::Purpur,
            CoreType::Folia,
            CoreType::Fabric,
            CoreType::Quilt,
            CoreType::Forge,
            CoreType::NeoForge,
            CoreType::Mohist,
            CoreType::Arclight,
            CoreType::Spigot,
            CoreType::Bukkit,
            CoreType::Velocity,
            CoreType::Waterfall,
            CoreType::BungeeCord,
        ]
    }
    pub fn as_str(self) -> &'static str {
        match self {
            CoreType::Vanilla => "vanilla",
            CoreType::Paper => "paper",
            CoreType::Purpur => "purpur",
            CoreType::Folia => "folia",
            CoreType::Fabric => "fabric",
            CoreType::Quilt => "quilt",
            CoreType::Forge => "forge",
            CoreType::NeoForge => "neoforge",
            CoreType::Mohist => "mohist",
            CoreType::Arclight => "arclight",
            CoreType::Spigot => "spigot",
            CoreType::Bukkit => "bukkit",
            CoreType::Velocity => "velocity",
            CoreType::Waterfall => "waterfall",
            CoreType::BungeeCord => "bungeecord",
        }
    }
    pub fn parse(s: &str) -> CoreType {
        match s.to_ascii_lowercase().as_str() {
            "paper" => CoreType::Paper,
            "purpur" => CoreType::Purpur,
            "folia" => CoreType::Folia,
            "fabric" => CoreType::Fabric,
            "quilt" => CoreType::Quilt,
            "forge" => CoreType::Forge,
            "neoforge" => CoreType::NeoForge,
            "mohist" => CoreType::Mohist,
            "arclight" => CoreType::Arclight,
            "spigot" => CoreType::Spigot,
            "bukkit" => CoreType::Bukkit,
            "velocity" => CoreType::Velocity,
            "waterfall" => CoreType::Waterfall,
            "bungeecord" => CoreType::BungeeCord,
            _ => CoreType::Vanilla,
        }
    }
    pub fn kind(self) -> CoreKind {
        match self {
            CoreType::Velocity | CoreType::Waterfall | CoreType::BungeeCord => CoreKind::Proxy,
            _ => CoreKind::Server,
        }
    }
    /// 是否可在程序内直接下载（有稳定直链）；否则引导到官方页面。
    pub fn auto_download(self) -> bool {
        matches!(
            self,
            CoreType::Vanilla
                | CoreType::Paper
                | CoreType::Purpur
                | CoreType::Folia
                | CoreType::Fabric
                | CoreType::Velocity
                | CoreType::Waterfall
                | CoreType::BungeeCord
        )
    }
    /// 下载后保存的默认文件名
    pub fn jar_file_name(self, version: &str) -> String {
        match self {
            CoreType::BungeeCord => "BungeeCord.jar".to_string(),
            _ => format!("{}-{}.jar", self.as_str(), version),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ServerStatus {
    Stopped,
    Starting,
    Running,
    Stopping,
    Crashed,
}

impl ServerStatus {
    pub fn i18n_key(self) -> &'static str {
        match self {
            ServerStatus::Stopped => "st.stopped",
            ServerStatus::Starting => "st.starting",
            ServerStatus::Running => "st.running",
            ServerStatus::Stopping => "st.stopped",
            ServerStatus::Crashed => "st.crashed",
        }
    }
    pub fn is_running(self) -> bool {
        matches!(
            self,
            ServerStatus::Starting | ServerStatus::Running | ServerStatus::Stopping
        )
    }
}

#[derive(Clone, Debug)]
pub struct ServerConfig {
    pub id: String,
    pub name: String,
    pub core: CoreType,
    pub core_version: String,
    pub jar_path: PathBuf,
    pub java_path: PathBuf,
    pub java_version: u32,
    pub min_mem_mb: u32,
    pub max_mem_mb: u32,
    pub extra_args: String,
    pub use_gui: bool,
    pub server_dir: PathBuf,
}

impl ServerConfig {
    /// 根据核心与版本生成默认服务器目录： ~/.emsl/servers/<name>
    pub fn default_dir(name: &str) -> PathBuf {
        crate::config::config_dir()
            .join("servers")
            .join(sanitize(name))
    }
    pub fn log_path(&self) -> PathBuf {
        self.server_dir.join("logs").join("latest.log")
    }
}

/// 发给子进程管理线程的控制消息
pub enum ControlMsg {
    Write(String),
    Kill,
}

/// 持有向子进程管理线程发送指令的通道
pub struct ServerProcess {
    pub tx_ctrl: mpsc::Sender<ControlMsg>,
}

pub struct ServerInstance {
    pub config: ServerConfig,
    pub status: ServerStatus,
    pub process: Option<ServerProcess>,
    pub log: VecDeque<String>,
    pub exit_code: Option<i32>,
    /// 用户是否主动请求了停止（避免把正常 STOP 误判为崩溃）
    pub user_initiated_stop: bool,
    /// 退出后是否需要自动重启
    pub pending_restart: bool,
}

impl ServerInstance {
    pub fn new(config: ServerConfig) -> Self {
        Self {
            config,
            status: ServerStatus::Stopped,
            process: None,
            log: VecDeque::new(),
            exit_code: None,
            user_initiated_stop: false,
            pending_restart: false,
        }
    }
    pub fn push_log(&mut self, line: String) {
        const MAX: usize = 2000;
        if self.log.len() >= MAX {
            self.log.pop_front();
        }
        self.log.push_back(line);
    }
}

/// 左侧新建表单的临时状态
#[derive(Clone)]
pub struct NewServerForm {
    pub name: String,
    pub core: CoreType,
    pub core_version: String,
    pub jar_path: Option<PathBuf>,
    pub java_path: Option<PathBuf>,
    pub java_version: Option<u32>,
    pub required_java: Option<u32>,
    pub min_mem_mb: u32,
    pub max_mem_mb: u32,
    pub extra_args: String,
    pub preset: String,
    pub use_gui: bool,
    pub detected_javas: Vec<crate::core::java::JavaInstall>,
}

impl Default for NewServerForm {
    fn default() -> Self {
        Self {
            name: String::new(),
            core: CoreType::Paper,
            core_version: String::new(),
            jar_path: None,
            java_path: None,
            java_version: None,
            required_java: None,
            min_mem_mb: 2048,
            max_mem_mb: 8192,
            extra_args: String::new(),
            preset: "none".to_string(),
            use_gui: false,
            detected_javas: Vec::new(),
        }
    }
}

impl NewServerForm {
    pub fn reset(&mut self) {
        *self = NewServerForm::default();
    }
}

fn sanitize(name: &str) -> String {
    let mut s = String::new();
    for ch in name.chars() {
        if ch.is_alphanumeric() || ch == '-' || ch == '_' {
            s.push(ch);
        } else {
            s.push('_');
        }
    }
    if s.is_empty() {
        s.push_str("server");
    }
    s
}
