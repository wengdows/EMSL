use crate::core::java;
use crate::state::server::{ControlMsg, ServerConfig, ServerInstance, ServerProcess, ServerStatus};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

/// 服务器事件（由后台线程发到主线程）
#[derive(Debug)]
pub enum ServerMsg {
    Log(String),
    Exited(Option<i32>),
}

#[derive(Debug)]
pub enum StartError {
    EulaNotAgreed,
    JavaMissing,
    IoError(String),
}

impl std::fmt::Display for StartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StartError::EulaNotAgreed => write!(f, "EULA not agreed"),
            StartError::JavaMissing => write!(f, "Java not found"),
            StartError::IoError(s) => write!(f, "{}", s),
        }
    }
}

// ---------- EULA ----------

pub fn eula_path(dir: &Path) -> std::path::PathBuf {
    dir.join("eula.txt")
}

pub fn is_eula_agreed(dir: &Path) -> bool {
    if let Ok(txt) = std::fs::read_to_string(eula_path(dir)) {
        for line in txt.lines() {
            let t = line.trim().to_ascii_lowercase();
            if t.starts_with("eula") {
                if let Some(eq) = t.find('=') {
                    return t[eq + 1..].trim() == "true";
                }
            }
        }
    }
    false
}

pub fn write_eula(dir: &Path, agree: bool) -> std::io::Result<()> {
    let _ = std::fs::create_dir_all(dir);
    let content = format!(
        "#By changing the setting below to TRUE you are indicating your agreement to our EULA (https://aka.ms/MinecraftEULA).\n#{}\neula={}\n",
        chrono_now(),
        if agree { "true" } else { "false" }
    );
    std::fs::write(eula_path(dir), content)
}

fn chrono_now() -> String {
    // 不引入 chrono：用标准库粗略时间戳
    let d = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|x| x.as_secs())
        .unwrap_or(0);
    format!("unix_ts={}", d)
}

// ---------- 启动 / 停止 ----------

pub fn try_start(
    instance: &mut ServerInstance,
    tx: &mpsc::Sender<(String, ServerMsg)>,
) -> Result<(), StartError> {
    let cfg = &instance.config;

    if !is_eula_agreed(&cfg.server_dir) {
        return Err(StartError::EulaNotAgreed);
    }
    if !cfg.java_path.is_file() {
        return Err(StartError::JavaMissing);
    }
    let _ = std::fs::create_dir_all(&cfg.server_dir);
    let _ = std::fs::create_dir_all(cfg.server_dir.join("logs"));

    let min = format!("{}M", cfg.min_mem_mb);
    let max = format!("{}M", cfg.max_mem_mb);

    let mut cmd = Command::new(&cfg.java_path);
    cmd.current_dir(&cfg.server_dir)
        .arg(format!("-Xms{}", min))
        .arg(format!("-Xmx{}", max));

    if !cfg.extra_args.trim().is_empty() {
        for tok in cfg.extra_args.split_whitespace() {
            cmd.arg(tok);
        }
    }
    cmd.arg("-jar").arg(&cfg.jar_path);
    if !cfg.use_gui {
        cmd.arg("nogui");
    }
    cmd.stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::piped());

    let mut child = cmd.spawn().map_err(|e| StartError::IoError(e.to_string()))?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let stdin = child.stdin.take();

    let id = cfg.id.clone();
    if let Some(out) = stdout {
        spawn_reader(id.clone(), tx.clone(), out);
    }
    if let Some(err) = stderr {
        spawn_reader(id.clone(), tx.clone(), err);
    }

    let (ctrl_tx, ctrl_rx) = mpsc::channel::<ControlMsg>();
    let tx_exit = tx.clone();
    let id_exit = cfg.id.clone();
    std::thread::spawn(move || {
        let mut stdin = stdin;
        loop {
            match ctrl_rx.recv_timeout(Duration::from_millis(300)) {
                Ok(ControlMsg::Write(s)) => {
                    if let Some(w) = stdin.as_mut() {
                        let _ = w.write_all(s.as_bytes());
                        let _ = w.flush();
                    }
                }
                Ok(ControlMsg::Kill) => {
                    let _ = child.kill();
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {}
            }
            match child.try_wait() {
                Ok(Some(status)) => {
                    let _ = tx_exit.send((id_exit.clone(), ServerMsg::Exited(status.code())));
                    break;
                }
                _ => {}
            }
        }
    });

    instance.process = Some(ServerProcess { tx_ctrl: ctrl_tx });
    instance.status = ServerStatus::Starting;
    instance.exit_code = None;
    instance.user_initiated_stop = false;
    instance.push_log(format!("[EMSL] 开始启动 {}", cfg.name));
    Ok(())
}

fn spawn_reader<R: std::io::Read + Send + 'static>(
    id: String,
    tx: mpsc::Sender<(String, ServerMsg)>,
    pipe: R,
) {
    std::thread::spawn(move || {
        use std::io::BufRead;
        let mut reader = std::io::BufReader::new(pipe);
        let mut buf = String::new();
        loop {
            buf.clear();
            match reader.read_line(&mut buf) {
                Ok(0) => break,
                Ok(_) => {
                    let line = buf.trim_end_matches('\n').trim_end_matches('\r').to_string();
                    let _ = tx.send((id.clone(), ServerMsg::Log(line)));
                }
                Err(_) => break,
            }
        }
    });
}

pub fn stop(instance: &mut ServerInstance) {
    instance.user_initiated_stop = true;
    instance.status = ServerStatus::Stopping;
    if let Some(p) = instance.process.as_ref() {
        let _ = p.tx_ctrl.send(ControlMsg::Write("stop\n".into()));
    }
}

pub fn force_kill(instance: &mut ServerInstance) {
    instance.user_initiated_stop = true;
    instance.status = ServerStatus::Stopping;
    if let Some(p) = instance.process.as_ref() {
        let _ = p.tx_ctrl.send(ControlMsg::Kill);
    }
}

pub fn restart(instance: &mut ServerInstance) {
    instance.pending_restart = true;
    force_kill(instance);
}

pub fn send_command(instance: &mut ServerInstance, cmd: &str) {
    if let Some(p) = instance.process.as_ref() {
        let line = if cmd.starts_with('/') {
            format!("{}\n", &cmd[1..])
        } else {
            format!("{}\n", cmd)
        };
        let _ = p.tx_ctrl.send(ControlMsg::Write(line));
    }
}

/// 检测日志行以推断服务器是否启动完成
pub fn detect_started(line: &str) -> bool {
    line.contains("Done (") || line.contains(": Done (")
}

/// 由配置构建默认参数（用于编辑参数弹窗回填 / 新建）
pub fn build_config_from_form(
    form: &crate::state::server::NewServerForm,
    id: String,
) -> Option<ServerConfig> {
    let jar_path = form.jar_path.clone()?;
    let java_path = form.java_path.clone()?;
    let java_version = form.java_version.unwrap_or(
        java::probe_version(&java_path).unwrap_or(
            form.required_java.unwrap_or(21),
        ),
    );
    let name = if form.name.trim().is_empty() {
        format!("Server-{}", &id[..6.min(id.len())])
    } else {
        form.name.trim().to_string()
    };
    let server_dir = ServerConfig::default_dir(&name);
    Some(ServerConfig {
        id,
        name,
        core: form.core,
        core_version: form.core_version.clone(),
        jar_path,
        java_path,
        java_version,
        min_mem_mb: form.min_mem_mb,
        max_mem_mb: form.max_mem_mb,
        extra_args: form.extra_args.clone(),
        use_gui: form.use_gui,
        server_dir,
    })
}
