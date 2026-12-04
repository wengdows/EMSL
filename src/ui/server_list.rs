use crate::state::app_state::AppState;
use crate::state::i18n::core_name;
use crate::state::modal::Modal;
use crate::ui;
use egui::{Color32, Layout, RichText};

pub fn show(ui: &mut egui::Ui, state: &mut AppState) {
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            ui.heading(state.t("list.title"));
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(state.t("list.manage")).clicked() {
                    state.push_modal(Modal::Manage);
                }
                if ui.button(state.t("list.new")).clicked() {
                    state.form.name.clear();
                }
            });
        });
        ui.separator();

        if state.servers.is_empty() {
            ui.label(state.t("list.empty"));
            return;
        }

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let count = state.servers.len();
                for i in 0..count {
                    let id = state.servers[i].config.id.clone();
                    let name = state.servers[i].config.name.clone();
                    let core = state.servers[i].config.core;
                    let ver = state.servers[i].config.core_version.clone();
                    let status = state.servers[i].status;
                    let active = state.active_id.as_deref() == Some(&id);
                    let bg = if active {
                        ui.visuals().selection.bg_fill
                    } else {
                        Color32::TRANSPARENT
                    };
                    let frame = egui::Frame::group(ui.style())
                        .fill(bg)
                        .rounding(egui::Rounding::same(10.0))
                        .inner_margin(egui::Margin::same(8.0));
                    let resp = frame
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.colored_label(
                                    ui::status_color(&status),
                                    state.t(status.i18n_key()),
                                );
                                ui.label(RichText::new(&name).strong());
                                ui.label(format!("{} {}", core_name(core, state.lang), ver));
                                ui.with_layout(
                                    Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if status.is_running() {
                                            if ui.small_button("■").clicked() {
                                                state.stop_server(&id);
                                            }
                                        } else if ui.small_button("▶").clicked() {
                                            state.start_server(&id);
                                        }
                                    },
                                );
                            });
                        })
                        .response;
                    if resp.clicked() {
                        state.active_id = Some(id);
                    }
                    ui.add_space(4.0);
                }
            });
    });
}
