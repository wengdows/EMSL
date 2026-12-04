use crate::config::{self, AppConfig};
use crate::core::download::{DownloadKind, DownloadState};
use crate::core::server_manager::{self, StartError, ServerMsg};
use crate::core::system::SystemInfo;
use crate::core::update::UpdateChecker;
use crate::state::i18n::{tr, trf, Lang};
use crate::state::modal::Modal;
use crate::state::server::{CoreType, NewServerForm, ServerInstance, ServerStatus};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;

pub struct AppState {
    pub config: AppConfig,
    pub lang: Lang,
    pub servers: Vec<ServerInstance>,
    pub active_id: Option<String>,
    pub modal_stack: Vec<Modal>,
    pub form: NewServerForm,
    pub system: SystemInfo,
    pub download: DownloadState,
    pub update: UpdateChecker,
    pub server_tx: mpsc::Sender<(String, ServerMsg)>,
    pub server_rx: mpsc::Receiver<(String, ServerMsg)>,
    pub jar_pick_core: CoreType,
    pub jar_pick_version: String,
    pub import_path: String,
    pub manual_java: String,
    pub edit_form: Option<NewServerForm>,
    pub cmd_input: String,
    pub import_error: bool,
}

impl AppState {
    pub fn new() -> Self {
        let config = config::load();
        let lang = config.language;
        let (server_tx, server_rx) = mpsc::channel();
        let mut servers: Vec<ServerInstance> = config
            .servers
            .iter()
            .cloned()
            .map(ServerInstance::new)
            .collect();
        // 按名称排序，保证稳定
        servers.sort_by(|a, b| a.config.name.cmp(&b.config.name));
        let active_id = config
            .selected_server
            .clone()
            .filter(|id| servers.iter().any(|s| &s.config.id == id))
            .or_else(|| servers.first().map(|s| s.config.id.clone()));

        let mut form = NewServerForm::default();
        form.min_mem_mb = config.default_min_mb;
        form.max_mem_mb = config.default_max_mb;
        // 启动时扫描一次本地 Java
        form.detected_javas = crate::core::java::scan_local();

        Self {
            config,
            lang,
            servers,
            active_id,
            modal_stack: Vec::new(),
            form,
            system: SystemInfo::default(),
            download: DownloadState::default(),
            update: UpdateChecker::default(),
            server_tx,
            server_rx,
            jar_pick_core: CoreType::Paper,
            jar_pick_version: String::new(),
            import_path: String::new(),
            manual_java: String::new(),
            edit_form: None,
            cmd_input: String::new(),
            import_error: false,
        }
    }

    // ---------- 文案 ----------
    pub fn t(&self, key: &str) -> String {
        tr(key, self.lang).to_string()
    }
    pub fn tf(&self, key: &str, args: &[&str]) -> String {
        trf(key, self.lang, args)
    }

    // ---------- 弹窗栈 ----------
    pub fn push_modal(&mut self, m: Modal) {
        self.modal_stack.push(m);
    }
    pub fn pop_modal(&mut self) {
        self.modal_stack.pop();
    }
    pub fn top_modal(&self) -> Option<&Modal> {
        self.modal_stack.last()
    }

    // ---------- 服务器查找 ----------
    pub fn find_index(&self, id: &str) -> Option<usize> {
        self.servers.iter().position(|s| s.config.id == id)
    }
    pub fn active_index(&self) -> Option<usize> {
        self.active_id.as_ref().and_then(|id| self.find_index(id))
    }

    // ---------- 每帧维护 ----------
    pub fn refresh_system(&mut self) {
        self.system.refresh(500);
    }

    pub fn drain_server_events(&mut self) {
        while let Ok((id, msg)) = self.server_rx.try_recv() {
            let Some(idx) = self.find_index(&id) else { continue };
            let inst = &mut self.servers[idx];
            match msg {
                ServerMsg::Log(line) => {
                    if server_manager::detect_started(&line)
                        && inst.status == ServerStatus::Starting
                    {
                        inst.status = ServerStatus::Running;
                    }
                    inst.push_log(line);
                }
                ServerMsg::Exited(code) => {
                    inst.process = None;
                    inst.exit_code = code;
                    let was_user = inst.user_initiated_stop;
                    let pending = inst.pending_restart;
                    if pending {
                        inst.pending_restart = false;
                        inst.user_initiated_stop = false;
                        inst.status = ServerStatus::Stopped;
                        // 重新启动（会再次检查 EULA）
                        self.start_server(&id);
                    } else if was_user {
                        inst.status = ServerStatus::Stopped;
                        inst.user_initiated_stop = false;
                    } else if code != Some(0) {
                        inst.status = ServerStatus::Crashed;
                        self.push_modal(Modal::AbnormalExit {
                            server_id: id.clone(),
                            code: code.unwrap_or(-1),
                        });
                    } else {
                        inst.status = ServerStatus::Stopped;
                    }
                }
            }
        }
    }

    /// 是否需要持续重绘（有服务器运行 / 下载中 / 有弹窗动画）
    pub fn needs_repaint(&self) -> bool {
        self.servers.iter().any(|s| s.status.is_running())
            || self.download.is_active()
            || !self.modal_stack.is_empty()
    }

    // ---------- 开服（含 EULA 拦截） ----------
    pub fn start_server(&mut self, id: &str) -> bool {
        let Some(idx) = self.find_index(id) else {
            return false;
        };
        if self.servers[idx].status.is_running() {
            return true;
        }
        let tx = self.server_tx.clone();
        let result = server_manager::try_start(&mut self.servers[idx], &tx);
        match result {
            Ok(()) => {
                self.active_id = Some(id.to_string());
                self.config.selected_server = Some(id.to_string());
                config::save(&self.config);
                true
            }
            Err(StartError::EulaNotAgreed) => {
                self.push_modal(Modal::EulaNotAgreed {
                    server_id: id.to_string(),
                });
                false
            }
            Err(_) => {
                // 其它错误：写入日志提示
                if let Some(inst) = self.servers.get_mut(idx) {
                    inst.push_log("[EMSL] 启动失败：请检查 JAVA 路径与 JAR 是否存在".into());
                }
                false
            }
        }
    }

    // ---------- 进程控制快捷方法 ----------
    pub fn stop_server(&mut self, id: &str) {
        if let Some(idx) = self.find_index(id) {
            server_manager::stop(&mut self.servers[idx]);
        }
    }
    pub fn force_kill_server(&mut self, id: &str) {
        if let Some(idx) = self.find_index(id) {
            server_manager::force_kill(&mut self.servers[idx]);
        }
    }
    pub fn restart_server(&mut self, id: &str) {
        if let Some(idx) = self.find_index(id) {
            server_manager::restart(&mut self.servers[idx]);
        }
    }
    pub fn send_to_server(&mut self, id: &str, cmd: &str) {
        if let Some(idx) = self.find_index(id) {
            server_manager::send_command(&mut self.servers[idx], cmd);
        }
    }
    pub fn clear_log(&mut self, id: &str) {
        if let Some(idx) = self.find_index(id) {
            self.servers[idx].log.clear();
        }
    }
    pub fn server_name(&self, id: &str) -> String {
        self.find_index(id)
            .map(|i| self.servers[i].config.name.clone())
            .unwrap_or_default()
    }

    /// 导入 JAR：自动识别核心与版本，写入新建表单。
    pub fn import_jar_path(&mut self, path: std::path::PathBuf) -> bool {
        if let Some((core, ver)) = crate::core::jar::detect_from_filename(&path) {
            self.form.jar_path = Some(path);
            self.form.core = core;
            self.form.core_version = ver;
            self.update_required_java();
            true
        } else {
            false
        }
    }

    // ---------- 新建服务器 ----------
    pub fn add_server_from_form(&mut self, and_start: bool) -> Option<String> {
        let id = gen_id();
        let cfg = server_manager::build_config_from_form(&self.form, id.clone())?;
        let id = cfg.id.clone();
        let name = cfg.name.clone();
        self.servers.push(ServerInstance::new(cfg));
        self.sync_config();
        self.active_id = Some(id.clone());
        self.config.selected_server = Some(id.clone());
        config::save(&self.config);
        // 清空表单（保留检测到的 Java 缓存）
        let javas = self.form.detected_javas.clone();
        let (mn, mx) = (self.config.default_min_mb, self.config.default_max_mb);
        self.form.reset();
        self.form.detected_javas = javas;
        self.form.min_mem_mb = mn;
        self.form.max_mem_mb = mx;
        self.form.name = format!("{}2", name);
        if and_start {
            self.start_server(&id);
        }
        Some(id)
    }

    pub fn remove_server(&mut self, id: &str) {
        if let Some(idx) = self.find_index(id) {
            server_manager::force_kill(&mut self.servers[idx]);
            self.servers.remove(idx);
            self.sync_config();
            if self.config.selected_server.as_deref() == Some(id) {
                self.config.selected_server = None;
                self.active_id = self.servers.first().map(|s| s.config.id.clone());
            }
            config::save(&self.config);
        }
    }

    /// 把内存中的 servers 配置回写到 config
    pub fn sync_config(&mut self) {
        self.config.servers = self.servers.iter().map(|s| s.config.clone()).collect();
    }

    /// 应用下载结果到表单（仅一次，take 后不再重复）。
    /// 不调用 reset：保留 done 状态供弹窗显示“下载完成”，由用户关闭弹窗时 reset。
    pub fn apply_download_result(&mut self) {
        if !self.download.done {
            return;
        }
        let kind = self.download.active.clone();
        let Some(result) = self.download.result.take() else {
            return;
        };
        match (kind, Some(result)) {
            (Some(DownloadKind::Java(ver)), Some(r)) => {
                if let Some(p) = r.java_path {
                    self.form.java_path = Some(p);
                    self.form.java_version = r.java_ver.or(Some(ver));
                }
            }
            (Some(DownloadKind::Jar { core, version }), Some(r)) => {
                if let Some(p) = r.jar_path {
                    self.form.jar_path = Some(p);
                    self.form.core = core;
                    self.form.core_version = version;
                    self.update_required_java();
                }
            }
            _ => {}
        }
    }

    pub fn update_required_java(&mut self) {
        if self.form.core_version.is_empty() {
            self.form.required_java = None;
            return;
        }
        let req = crate::core::java::required_java_for(self.form.core, &self.form.core_version);
        self.form.required_java = Some(req);
        // 若已选 Java 不匹配，尝试自动匹配本地
        if self.form.java_version != Some(req) {
            if let Some(j) = self
                .form
                .detected_javas
                .iter()
                .find(|j| j.version == req)
            {
                self.form.java_path = Some(j.path.clone());
                self.form.java_version = Some(j.version);
            }
        }
    }

    /// 从表单克隆出一份用于“编辑参数”弹窗的缓冲
    pub fn begin_edit(&mut self, id: &str) {
        let Some(idx) = self.find_index(id) else { return };
        let s = &self.servers[idx].config;
        let mut f = NewServerForm::default();
        f.name = s.name.clone();
        f.core = s.core;
        f.core_version = s.core_version.clone();
        f.jar_path = Some(s.jar_path.clone());
        f.java_path = Some(s.java_path.clone());
        f.java_version = Some(s.java_version);
        f.min_mem_mb = s.min_mem_mb;
        f.max_mem_mb = s.max_mem_mb;
        f.extra_args = s.extra_args.clone();
        f.use_gui = s.use_gui;
        f.detected_javas = self.form.detected_javas.clone();
        self.edit_form = Some(f);
        self.push_modal(Modal::EditParams {
            server_id: id.to_string(),
        });
    }

    pub fn commit_edit(&mut self, id: &str) {
        let Some(form) = self.edit_form.take() else { return };
        let Some(idx) = self.find_index(id) else { return };
        let s = &mut self.servers[idx].config;
        if !form.name.trim().is_empty() {
            s.name = form.name.trim().to_string();
        }
        if let Some(p) = form.jar_path {
            s.jar_path = p;
        }
        s.core = form.core;
        s.core_version = form.core_version;
        if let Some(p) = form.java_path {
            s.java_path = p;
        }
        if let Some(v) = form.java_version {
            s.java_version = v;
        }
        s.min_mem_mb = form.min_mem_mb;
        s.max_mem_mb = form.max_mem_mb;
        s.extra_args = form.extra_args;
        s.use_gui = form.use_gui;
        self.sync_config();
        config::save(&self.config);
    }

    pub fn set_language(&mut self, lang: Lang) {
        self.lang = lang;
        self.config.language = lang;
        config::save(&self.config);
    }
}

fn gen_id() -> String {
    static CNT: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let c = CNT.fetch_add(1, Ordering::Relaxed);
    format!("{:x}{:x}", nanos, c)
}
