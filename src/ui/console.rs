use crate::core::{server_manager, util};
use crate::state::app_state::AppState;
use crate::state::modal::Modal;
use crate::state::server::ServerStatus;
use crate::ui;
use egui::{Layout, RichText};
use std::path::PathBuf;

struct ConsoleView {
    id: String,
    name: String,
    status: ServerStatus,
    exit_code: Option<i32>,
    eula_agreed: bool,
    log: Vec<String>,
    log_path: PathBuf,
    server_dir: PathBuf,
    running: bool,
}

pub fn show(ui: &mut egui::Ui, state: &mut AppState) {
    let view = state.active_index().map(|idx| {
        let s = &state.servers[idx];
        ConsoleView {
            id: s.config.id.clone(),
            name: s.config.name.clone(),
            status: s.status,
            exit_code: s.exit_code,
            eula_agreed: server_manager::is_eula_agreed(&s.config.server_dir),
            log: s.log.iter().cloned().collect(),
            log_path: s.config.log_path(),
            server_dir: s.config.server_dir.clone(),
            running: s.status.is_running(),
        }
    });

    ui.vertical(|ui| {
        let Some(v) = view else {
            ui.centered_and_justified(|ui| {
                ui.label(state.t("console.no_server"));
            });
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                ui::version_row(state, ui);
            });
            return;
        };

        // 顶部信息
        ui.horizontal(|ui| {
            ui.heading(&v.name);
            ui.colored_label(ui::status_color(&v.status), state.t(v.status.i18n_key()));
            if let Some(c) = v.exit_code {
                ui.label(format!("exit={}", c));
            }
        });
        ui.separator();

        // 控制按钮
        ui.horizontal(|ui| {
            if ui
                .add_enabled(v.running, egui::Button::new(state.t("console.stop")))
                .clicked()
            {
                state.stop_server(&v.id);
            }
            if ui
                .add_enabled(v.running, egui::Button::new(state.t("console.force")))
                .clicked()
            {
                state.force_kill_server(&v.id);
            }
            if ui
                .add_enabled(!v.running, egui::Button::new(state.t("console.restart")))
                .clicked()
            {
                state.restart_server(&v.id);
            }
        });

        // 日志区
        ui.horizontal(|ui| {
            ui.label(RichText::new("LOG").strong());
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button(state.t("console.open_log")).clicked() {
                    util::open_path(&v.log_path);
                }
                if ui.small_button(state.t("console.clear")).clicked() {
                    state.clear_log(&v.id);
                }
                if ui.small_button(state.t("console.copy")).clicked() {
                    let text = v.log.join("\n");
                    ui.output_mut(|o| o.copied_text = text);
                }
            });
        });
        let log_h = (ui.available_height() - 110.0).max(80.0);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .max_height(log_h)
            .show(ui, |ui| {
                if v.log.is_empty() {
                    ui.label(state.t("log.empty"));
                }
                for line in &v.log {
                    ui.label(RichText::new(line).monospace().size(12.0));
                }
            });

        // 指令输入
        ui.horizontal(|ui| {
            let edit_w = (ui.available_width() - 70.0).max(120.0);
            let hint = state.t("console.cmd_ph");
            let resp = ui.add_sized(
                [edit_w, 24.0],
                egui::TextEdit::singleline(&mut state.cmd_input).hint_text(&hint),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let send_clicked = ui.button(state.t("console.send")).clicked();
            if (enter || send_clicked) && !state.cmd_input.trim().is_empty() {
                let cmd = std::mem::take(&mut state.cmd_input);
                state.send_to_server(&v.id, &cmd);
            }
        });
        ui.separator();

        // 底部操作
        ui.horizontal(|ui| {
            if ui.button(state.t("console.open_folder")).clicked() {
                util::open_path(&v.server_dir);
            }
            if ui.button(state.t("console.edit_params")).clicked() {
                state.begin_edit(&v.id);
            }
        });

        // EULA 快捷操作
        ui.horizontal(|ui| {
            ui.label(state.t("console.eula"));
            if ui.link("《EULA》").clicked() {
                state.push_modal(Modal::EulaInfo);
            }
            ui.label(if v.eula_agreed {
                state.t("console.agreed")
            } else {
                state.t("console.not_agreed")
            });
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(state.t("console.agree")).clicked() {
                    let _ = server_manager::write_eula(&v.server_dir, true);
                }
                if ui.button(state.t("console.refuse")).clicked() {
                    let _ = server_manager::write_eula(&v.server_dir, false);
                }
            });
        });

        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui::version_row(state, ui);
        });
    });
}
