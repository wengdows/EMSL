use crate::core::util;
use std::sync::mpsc;
use std::thread;

/// 更新检查状态
#[derive(Clone, PartialEq, Eq)]
pub enum UpdateState {
    Idle,
    Checking,
    UpToDate { latest: String },
    Available { latest: String, url: String },
    Failed(String),
}

pub struct UpdateChecker {
    pub state: UpdateState,
    pub current: &'static str,
    rx: Option<mpsc::Receiver<Result<(String, String), String>>>,
}

impl Default for UpdateChecker {
    fn default() -> Self {
        Self {
            state: UpdateState::Idle,
            current: env!("CARGO_PKG_VERSION"),
            rx: None,
        }
    }
}

impl UpdateChecker {
    /// 启动一次后台检查（从 GitHub Releases 获取最新版本）。
    pub fn check(&mut self) {
        self.state = UpdateState::Checking;
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        thread::spawn(move || {
            let _ = tx.send(fetch_latest());
        });
    }

    pub fn poll(&mut self) {
        let Some(rx) = self.rx.as_ref() else { return };
        if let Ok(res) = rx.try_recv() {
            self.rx = None;
            match res {
                Ok((tag, url)) => {
                    let latest = tag.trim_start_matches(['v', 'V']).to_string();
                    if is_newer(&latest, self.current) {
                        self.state = UpdateState::Available { latest, url };
                    } else {
                        self.state = UpdateState::UpToDate { latest };
                    }
                }
                Err(e) => self.state = UpdateState::Failed(e),
            }
        }
    }
}

const LATEST_API: &str = "https://api.github.com/repos/wengdows/EMSL/releases/latest";

fn fetch_latest() -> Result<(String, String), String> {
    let txt = util::run_capture(
        "curl",
        &[
            "-sL",
            "-H",
            "User-Agent: EMSL-Launcher",
            "-H",
            "Accept: application/vnd.github+json",
            LATEST_API,
        ],
    )
    .ok_or_else(|| "未找到 curl".to_string())?;

    if txt.trim().is_empty() {
        return Err("网络无响应".to_string());
    }
    if txt.contains("\"message\"") && (txt.contains("Not Found") || txt.contains("rate limit")) {
        return Err("尚未发布版本或接口受限".to_string());
    }

    let tag = json_str(&txt, "tag_name").ok_or_else(|| "解析版本失败".to_string())?;
    let url = json_str(&txt, "html_url").ok_or_else(|| "解析下载地址失败".to_string())?;
    Ok((tag, url))
}

fn json_str(haystack: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\"", key);
    let idx = haystack.find(&needle)?;
    let rest = &haystack[idx + needle.len()..];
    let colon = rest.find(':')?;
    let after = &rest[colon + 1..];
    let q = after.find('"')?;
    let s = &after[q + 1..];
    let end = s.find('"')?;
    Some(s[..end].to_string())
}

fn is_newer(latest: &str, current: &str) -> bool {
    let a = parse_ver(latest);
    let b = parse_ver(current);
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}

fn parse_ver(s: &str) -> Vec<u32> {
    s.split(|c: char| !c.is_ascii_digit())
        .filter_map(|p| p.parse().ok())
        .collect()
}
