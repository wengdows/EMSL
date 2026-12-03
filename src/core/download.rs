use crate::core::{jar, java, util};
use crate::state::server::CoreType;
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

#[derive(Clone)]
pub enum DownloadKind {
    Java(u32),
    Jar { core: CoreType, version: String },
}

#[derive(Clone, Default)]
pub struct DownloadResult {
    pub jar_path: Option<PathBuf>,
    pub java_path: Option<PathBuf>,
    pub java_ver: Option<u32>,
}

pub struct DownloadMsg {
    pub progress: f32,
    pub phase: &'static str,
    pub done: bool,
    pub error: Option<String>,
    pub result: Option<DownloadResult>,
    pub open_url: Option<String>,
}

pub struct DownloadState {
    pub active: Option<DownloadKind>,
    pub progress: f32,
    pub phase: &'static str,
    pub done: bool,
    pub error: Option<String>,
    pub result: Option<DownloadResult>,
    rx: Option<mpsc::Receiver<DownloadMsg>>,
}

impl Default for DownloadState {
    fn default() -> Self {
        Self {
            active: None,
            progress: 0.0,
            phase: "",
            done: false,
            error: None,
            result: None,
            rx: None,
        }
    }
}

impl DownloadState {
    pub fn is_active(&self) -> bool {
        self.active.is_some() && !self.done && self.error.is_none()
    }

    pub fn reset(&mut self) {
        *self = DownloadState::default();
    }

    pub fn start_java(&mut self, ver: u32) {
        self.reset();
        self.active = Some(DownloadKind::Java(ver));
        self.phase = "download";
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        thread::spawn(move || run_java_download(ver, tx));
    }

    pub fn start_jar(&mut self, core: CoreType, version: String) {
        self.reset();
        self.active = Some(DownloadKind::Jar {
            core,
            version: version.clone(),
        });
        self.phase = "resolve";
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        thread::spawn(move || run_jar_download(core, version, tx));
    }

    /// 每帧调用：拉取后台消息，更新进度。
    pub fn poll(&mut self) {
        let Some(rx) = self.rx.as_ref() else { return };
        while let Ok(msg) = rx.try_recv() {
            self.progress = msg.progress;
            self.phase = msg.phase;
            self.done = msg.done;
            if let Some(e) = msg.error {
                self.error = Some(e);
            }
            if let Some(u) = msg.open_url {
                util::open_url(&u);
            }
            if let Some(r) = msg.result {
                self.result = Some(r);
            }
        }
    }
}

fn msg(
    progress: f32,
    phase: &'static str,
    done: bool,
    error: Option<String>,
    result: Option<DownloadResult>,
    open_url: Option<String>,
) -> DownloadMsg {
    DownloadMsg {
        progress,
        phase,
        done,
        error,
        result,
        open_url,
    }
}

fn run_java_download(ver: u32, tx: mpsc::Sender<DownloadMsg>) {
    let url = java::java_download_url(ver);
    let dest = java::java_archive_path(ver);
    if let Some(parent) = dest.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let expected = util::content_length(&url).unwrap_or(0);

    let Some(mut child) = util::spawn_download(&url, &dest) else {
        let _ = tx.send(msg(
            0.0,
            "done",
            true,
            Some("未找到 curl 或 wget".into()),
            None,
            None,
        ));
        return;
    };

    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    let _ = tx.send(msg(
                        0.0,
                        "done",
                        true,
                        Some("下载命令执行失败".into()),
                        None,
                        None,
                    ));
                    return;
                }
                break;
            }
            Ok(None) => {
                let cur = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
                let prog = if expected > 0 {
                    (cur as f32 / expected as f32).min(0.99)
                } else {
                    0.0
                };
                let _ = tx.send(msg(prog, "download", false, None, None, None));
                thread::sleep(Duration::from_millis(250));
            }
            Err(e) => {
                let _ = tx.send(msg(0.0, "done", true, Some(e.to_string()), None, None));
                return;
            }
        }
    }

    let _ = tx.send(msg(1.0, "extract", false, None, None, None));
    let extract_root = java::java_extract_dir().join(format!("jdk{}", ver));
    match util::extract_archive(&dest, &extract_root) {
        Ok(()) => {
            let java_path = util::find_executable(&extract_root, "java");
            let java_ver = java_path.as_ref().and_then(|p| java::probe_version(p));
            let _ = tx.send(msg(
                1.0,
                "done",
                true,
                None,
                Some(DownloadResult {
                    java_path,
                    java_ver,
                    jar_path: None,
                }),
                None,
            ));
        }
        Err(e) => {
            let _ = tx.send(msg(1.0, "done", true, Some(e), None, None));
        }
    }
}

fn run_jar_download(core: CoreType, version: String, tx: mpsc::Sender<DownloadMsg>) {
    let _ = tx.send(msg(0.0, "resolve", false, None, None, None));
    match jar::resolve_download(core, &version) {
        jar::JarDownloadSource::Browser(u) => {
            let _ = tx.send(msg(0.0, "done", true, None, None, Some(u)));
        }
        jar::JarDownloadSource::Direct(url) => {
            let dest = jar::jar_dest_path(core, &version);
            if let Some(parent) = dest.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let expected = util::content_length(&url).unwrap_or(0);
            let Some(mut child) = util::spawn_download(&url, &dest) else {
                let _ = tx.send(msg(
                    0.0,
                    "done",
                    true,
                    Some("未找到 curl 或 wget".into()),
                    None,
                    None,
                ));
                return;
            };
            loop {
                match child.try_wait() {
                    Ok(Some(status)) => {
                        if !status.success() {
                            let _ = tx.send(msg(
                                0.0,
                                "done",
                                true,
                                Some("下载命令执行失败".into()),
                                None,
                                None,
                            ));
                            return;
                        }
                        let _ = tx.send(msg(
                            1.0,
                            "done",
                            true,
                            None,
                            Some(DownloadResult {
                                jar_path: Some(dest),
                                java_path: None,
                                java_ver: None,
                            }),
                            None,
                        ));
                        break;
                    }
                    Ok(None) => {
                        let cur = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
                        let prog = if expected > 0 {
                            (cur as f32 / expected as f32).min(0.99)
                        } else {
                            0.0
                        };
                        let _ = tx.send(msg(prog, "download", false, None, None, None));
                        thread::sleep(Duration::from_millis(250));
                    }
                    Err(e) => {
                        let _ = tx.send(msg(0.0, "done", true, Some(e.to_string()), None, None));
                        return;
                    }
                }
            }
        }
    }
}
