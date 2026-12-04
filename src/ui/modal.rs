use crate::core::update::UpdateState;
use crate::core::{server_manager, util};
use crate::state::app_state::AppState;
use crate::state::i18n::{core_name, Lang};
use crate::state::modal::Modal;
use crate::state::server::{CoreKind, CoreType};
use egui::{Color32, Layout, RichText};

/// 渲染弹窗遮罩栈：仅当栈非空时绘制全屏淡化层 + 栈顶弹窗。
pub fn show(ctx: &egui::Context, state: &mut AppState) {
    if state.modal_stack.is_empty() {
        return;
    }
    let screen = ctx.screen_rect();

    // 背景淡化/灰化遮罩（拦截背景点击）
    egui::Area::new(egui::Id::new("emsl_modal_dim"))
        .fixed_pos(screen.min)
        .order(egui::Order::Foreground)
        .interactable(true)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter().rect_filled(
                rect,
                egui::Rounding::same(0.0),
                Color32::from_black_alpha(170),
            );
        });

    // 仅渲染栈顶弹窗；关闭后下一帧自动露出下层弹窗（逐级关闭）
    let modal = match state.top_modal().cloned() {
        Some(m) => m,
        None => return,
    };
    let mut open = true;
    let title = state.t(modal.title_key());
    egui::Window::new(title)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .collapsible(false)
        .resizable(false)
        .order(egui::Order::Foreground)
        .open(&mut open)
        .show(ctx, |ui| {
            render(ui, state, &modal);
        });
    if !open {
        state.pop_modal();
    }
}

fn render(ui: &mut egui::Ui, state: &mut AppState, modal: &Modal) {
    match modal {
        Modal::About => render_about(ui, state),
        Modal::Settings => render_settings(ui, state),
        Modal::EulaInfo => render_eula_info(ui, state),
        Modal::EulaNotAgreed { server_id } => render_eula_not_agreed(ui, state, server_id),
        Modal::AbnormalExit { server_id, code } => {
            render_abnormal(ui, state, server_id, *code)
        }
        Modal::GuiTip => {
            ui.label(state.t("modal.gui_tip"));
        }
        Modal::JavaDownloadConfirm { ver } => render_java_confirm(ui, state, *ver),
        Modal::JavaDownload { ver } => render_java_download(ui, state, *ver),
        Modal::JarDownload => render_jar_download(ui, state),
        Modal::EditParams { server_id } => render_edit_params(ui, state, server_id),
        Modal::SelectJava => render_select_java(ui, state),
        Modal::ImportJar => render_import_jar(ui, state),
        Modal::Manage => render_manage(ui, state),
    }
}

fn link_row(ui: &mut egui::Ui, label: &str, url: &str) {
    ui.horizontal(|ui| {
        if ui.link(label).clicked() {
            util::open_url(url);
        }
        ui.label(RichText::new(url).weak().small());
    });
}

fn render_about(ui: &mut egui::Ui, state: &mut AppState) {
    ui.label(state.t("modal.author"));
    ui.separator();
    ui.label(RichText::new(state.t("modal.links")).strong());
    link_row(ui, "Bilibili", "https://space.bilibili.com/3546718595451750");
    link_row(ui, "GitHub", "https://github.com/wengdows/EMSL");
    ui.separator();

    ui.label(RichText::new(state.t("modal.update")).strong());
    ui.label(format!(
        "{}: {}",
        state.t("modal.cur_ver"),
        state.t("version")
    ));

    // 更新状态（从 GitHub Releases 获取）
    let st = state.update.state.clone();
    match st {
        UpdateState::Idle => {
            let label = state.t("modal.check_update");
            if ui.button(label).clicked() {
                state.update.check();
            }
        }
        UpdateState::Checking => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(state.t("modal.checking"));
            });
        }
        UpdateState::UpToDate { latest } => {
            ui.colored_label(Color32::LIGHT_GREEN, state.t("modal.up_to_date"));
            ui.label(format!(
                "{}: {}",
                state.t("modal.latest_ver"),
                latest
            ));
            let label = state.t("modal.check_update");
            if ui.button(label).clicked() {
                state.update.check();
            }
        }
        UpdateState::Available { latest, url } => {
            ui.colored_label(
                Color32::from_rgb(240u8, 190u8, 60u8),
                state.tf("modal.new_version", &[&latest]),
            );
            let link = url.clone();
            let label = state.t("modal.go_download");
            if ui.button(label).clicked() {
                util::open_url(&link);
            }
        }
        UpdateState::Failed(e) => {
            ui.colored_label(Color32::LIGHT_RED, state.tf("modal.update_failed", &[&e]));
            let label = state.t("modal.check_update");
            if ui.button(label).clicked() {
                state.update.check();
            }
        }
    }
}

fn render_settings(ui: &mut egui::Ui, state: &mut AppState) {
    ui.label(RichText::new(state.t("language")).strong());
    ui.horizontal(|ui| {
        for l in [Lang::Zh, Lang::En] {
            if ui.selectable_label(state.lang == l, l.label()).clicked() {
                state.set_language(l);
            }
        }
    });
}

fn render_eula_info(ui: &mut egui::Ui, state: &mut AppState) {
    ui.label(RichText::new(state.t("modal.eula_info")).strong());
    ui.label(state.t("modal.eula_body"));
    if ui.button(state.t("modal.read_eula")).clicked() {
        util::open_url("https://aka.ms/MinecraftEULA");
    }
}

/// ②未同意 EULA 错误窗：同意 → 写 eula.txt → 逐级关闭 → 继续开服
fn render_eula_not_agreed(ui: &mut egui::Ui, state: &mut AppState, id: &str) {
    ui.colored_label(
        Color32::LIGHT_RED,
        RichText::new(state.t("modal.eula_na")).strong(),
    );
    ui.horizontal(|ui| {
        if ui.button(state.t("console.refuse")).clicked() {
            state.pop_modal();
        }
        if ui.button(state.t("console.agree")).clicked() {
            if let Some(idx) = state.find_index(id) {
                let dir = state.servers[idx].config.server_dir.clone();
                let _ = server_manager::write_eula(&dir, true);
            }
            state.pop_modal();
            state.start_server(id);
        }
    });
    ui.separator();
    ui.horizontal(|ui| {
        // 联动阅读：push 到栈顶，关闭后自动退回本窗
        if ui.link(state.t("modal.about_eula")).clicked() {
            state.push_modal(Modal::EulaInfo);
        }
        if ui.link(state.t("modal.read_eula")).clicked() {
            util::open_url("https://aka.ms/MinecraftEULA");
        }
    });
}

fn render_abnormal(ui: &mut egui::Ui, state: &mut AppState, id: &str, code: i32) {
    let name = state.server_name(id);
    ui.colored_label(
        Color32::LIGHT_RED,
        state.tf("modal.abnormal", &[&name, &code.to_string()]),
    );
    ui.horizontal(|ui| {
        if ui.button(state.t("modal.open_log2")).clicked() {
            if let Some(idx) = state.find_index(id) {
                let p = state.servers[idx].config.log_path();
                util::open_path(&p);
            }
        }
        if ui.button(state.t("modal.exit_restart")).clicked() {
            state.restart_server(id);
            state.pop_modal();
        }
    });
}

fn render_java_confirm(ui: &mut egui::Ui, state: &mut AppState, ver: u32) {
    ui.label(state.tf("modal.java_confirm", &[&ver.to_string()]));
    ui.horizontal(|ui| {
        if ui.button(state.t("yes")).clicked() {
            state.pop_modal();
            state.download.start_java(ver);
            state.push_modal(Modal::JavaDownload { ver });
        }
        if ui.button(state.t("no")).clicked() {
            state.pop_modal();
        }
    });
}

fn download_progress_ui(ui: &mut egui::Ui, state: &mut AppState) {
    if let Some(e) = &state.download.error {
        ui.colored_label(Color32::LIGHT_RED, state.tf("modal.dl_fail", &[e]));
    } else if state.download.done {
        ui.colored_label(Color32::LIGHT_GREEN, state.t("modal.dl_done"));
    } else {
        let p = state.download.progress.clamp(0.0, 1.0);
        ui.add(egui::ProgressBar::new(p).show_percentage());
        if state.download.phase == "extract" {
            ui.label(state.t("modal.extract_java"));
        }
    }
}

fn render_java_download(ui: &mut egui::Ui, state: &mut AppState, ver: u32) {
    ui.label(state.tf("modal.dling_java", &[&ver.to_string()]));
    download_progress_ui(ui, state);
    if ui.button(state.t("close")).clicked() {
        state.download.reset();
        state.pop_modal();
    }
}

fn render_jar_download(ui: &mut egui::Ui, state: &mut AppState) {
    let server_label = state.t("modal.core_server");
    let proxy_label = state.t("modal.core_proxy");

    // 服务端核心
    ui.label(RichText::new(server_label).strong());
    ui.horizontal_wrapped(|ui| {
        for c in CoreType::all() {
            if c.kind() != CoreKind::Server {
                continue;
            }
            if core_pick(ui, state, c) {
                state.jar_pick_core = c;
            }
        }
    });
    ui.add_space(4.0);

    // 代理端核心
    ui.label(RichText::new(proxy_label).strong());
    ui.horizontal_wrapped(|ui| {
        for c in CoreType::all() {
            if c.kind() != CoreKind::Proxy {
                continue;
            }
            if core_pick(ui, state, c) {
                state.jar_pick_core = c;
                if c == CoreType::BungeeCord && state.jar_pick_version.trim().is_empty() {
                    state.jar_pick_version = "latest".to_string();
                }
            }
        }
    });

    // 下载方式提示
    if state.jar_pick_core.auto_download() {
        ui.colored_label(Color32::LIGHT_GREEN, state.t("modal.core_auto"));
    } else {
        ui.colored_label(
            Color32::from_rgb(240u8, 190u8, 60u8),
            state.t("modal.core_browser"),
        );
    }
    if state.jar_pick_core == CoreType::BungeeCord {
        ui.label(RichText::new(state.t("modal.core_ver_hint")).weak().small());
    }

    ui.horizontal(|ui| {
        ui.label(state.t("modal.version"));
        ui.text_edit_singleline(&mut state.jar_pick_version);
    });
    if state.download.done
        && state.download.error.is_none()
        && !state.jar_pick_core.auto_download()
    {
        ui.colored_label(Color32::LIGHT_GREEN, state.t("modal.browser_opened"));
    } else {
        download_progress_ui(ui, state);
    }
    ui.horizontal(|ui| {
        if ui.button(state.t("cancel")).clicked() {
            state.download.reset();
            state.pop_modal();
        }
        let can = !state.jar_pick_version.trim().is_empty() && !state.download.is_active();
        if ui
            .add_enabled(can, egui::Button::new(state.t("left.download")))
            .clicked()
        {
            state.download.start_jar(
                state.jar_pick_core,
                state.jar_pick_version.trim().to_string(),
            );
        }
    });
}

fn core_pick(ui: &mut egui::Ui, state: &AppState, c: CoreType) -> bool {
    ui.selectable_label(state.jar_pick_core == c, core_name(c, state.lang))
        .clicked()
}

fn render_select_java(ui: &mut egui::Ui, state: &mut AppState) {
    ui.label(RichText::new(state.t("modal.detected")).strong());
    let javas = state.form.detected_javas.clone();
    if javas.is_empty() {
        ui.label(state.t("left.java_none"));
    }
    for j in javas {
        if ui.selectable_label(false, j.display()).clicked() {
            state.form.java_path = Some(j.path.clone());
            state.form.java_version = Some(j.version);
            state.pop_modal();
        }
    }
    ui.separator();
    ui.label(state.t("modal.manual"));
    ui.horizontal(|ui| {
        ui.text_edit_singleline(&mut state.manual_java);
        if ui.button(state.t("ok")).clicked() {
            let p = std::path::PathBuf::from(state.manual_java.trim());
            if let Some(v) = crate::core::java::probe_version(&p) {
                state.form.java_path = Some(p);
                state.form.java_version = Some(v);
                state.pop_modal();
            } else {
                state.import_error = true;
            }
        }
    });
    if state.import_error {
        ui.colored_label(Color32::LIGHT_RED, state.t("modal.jar_bad"));
    }
    if ui.button(state.t("cancel")).clicked() {
        state.import_error = false;
        state.pop_modal();
    }
}

fn render_import_jar(ui: &mut egui::Ui, state: &mut AppState) {
    ui.label(state.t("modal.import_hint"));
    ui.horizontal(|ui| {
        ui.label(state.t("modal.path"));
        ui.text_edit_singleline(&mut state.import_path);
    });
    ui.horizontal(|ui| {
        if ui.button(state.t("cancel")).clicked() {
            state.import_error = false;
            state.pop_modal();
        }
        if ui.button(state.t("action.confirm")).clicked() {
            let p = std::path::PathBuf::from(state.import_path.trim());
            if state.import_jar_path(p) {
                state.import_error = false;
                state.pop_modal();
            } else {
                state.import_error = true;
            }
        }
    });
    if state.import_error {
        ui.colored_label(Color32::LIGHT_RED, state.t("modal.jar_bad"));
    }
}

fn render_edit_params(ui: &mut egui::Ui, state: &mut AppState, id: &str) {
    // 先把表单值同步到局部变量（避免与 push_modal 的可变借用冲突）
    let (mut name, mut min_gb, mut max_gb, mut extra, mut use_gui, core, ver, java_ver) = {
        let Some(f) = state.edit_form.as_ref() else {
            state.pop_modal();
            return;
        };
        (
            f.name.clone(),
            f.min_mem_mb as f32 / 1024.0,
            f.max_mem_mb as f32 / 1024.0,
            f.extra_args.clone(),
            f.use_gui,
            f.core,
            f.core_version.clone(),
            f.java_version,
        )
    };

    ui.horizontal(|ui| {
        ui.label(state.t("left.name"));
        ui.text_edit_singleline(&mut name);
    });
    ui.label(format!(
        "{} {} | {}",
        core_name(core, state.lang),
        ver,
        java_ver
            .map(|v| format!("JAVA {}", v))
            .unwrap_or_else(|| "JAVA ?".to_string())
    ));
    ui.horizontal(|ui| {
        ui.label(state.t("left.min_mem"));
        ui.add(
            egui::Slider::new(&mut min_gb, 1.0..=32.0)
                .suffix("GB"),
        );
    });
    ui.horizontal(|ui| {
        ui.label(state.t("left.max_mem"));
        ui.add(
            egui::Slider::new(&mut max_gb, 1.0..=32.0)
                .suffix("GB"),
        );
    });
    ui.horizontal(|ui| {
        ui.label(state.t("left.extra_args"));
        ui.text_edit_singleline(&mut extra);
    });
    ui.horizontal(|ui| {
        ui.checkbox(&mut use_gui, state.t("left.use"));
        if ui.button(state.t("left.explain")).clicked() {
            state.push_modal(Modal::GuiTip);
        }
    });

    // 写回表单
    if let Some(f) = state.edit_form.as_mut() {
        f.name = name;
        f.min_mem_mb = (min_gb * 1024.0) as u32;
        f.max_mem_mb = (max_gb * 1024.0) as u32;
        f.extra_args = extra;
        f.use_gui = use_gui;
        if f.min_mem_mb > f.max_mem_mb {
            f.max_mem_mb = f.min_mem_mb;
        }
    }
    ui.separator();
    ui.horizontal(|ui| {
        if ui.button(state.t("cancel")).clicked() {
            state.edit_form = None;
            state.pop_modal();
        }
        if ui.button(state.t("save")).clicked() {
            state.commit_edit(id);
            state.pop_modal();
        }
    });
}

fn render_manage(ui: &mut egui::Ui, state: &mut AppState) {
    let list: Vec<(String, String)> = state
        .servers
        .iter()
        .map(|s| (s.config.id.clone(), s.config.name.clone()))
        .collect();
    if list.is_empty() {
        ui.label(state.t("list.empty"));
    }
    for (id, name) in list {
        ui.horizontal(|ui| {
            ui.label(&name);
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button(state.t("action.delete")).clicked() {
                    state.remove_server(&id);
                }
            });
        });
    }
    ui.separator();
    if ui.button(state.t("close")).clicked() {
        state.pop_modal();
    }
}
