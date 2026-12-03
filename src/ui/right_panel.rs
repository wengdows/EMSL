use crate::state::app_state::AppState;
use crate::state::i18n::core_name;
use crate::state::modal::Modal;
use crate::state::server::ServerStatus;
use crate::ui;
use egui::RichText;

pub fn show(ctx: &egui::Context, state: &mut AppState) {
    egui::SidePanel::right("right_panel")
        .default_width(240.0)
        .width_range(200.0..=320.0)
        .show(ctx, |ui| {
            ui.vertical(|ui| {
                ui.heading(state.t("right.monitor"));
                ui.separator();

                let infos: Vec<(String, ServerStatus, String, String)> = state
                    .servers
                    .iter()
                    .map(|s| {
                        (
                            s.config.name.clone(),
                            s.status,
                            core_name(s.config.core, state.lang).to_string(),
                            s.config.core_version.clone(),
                        )
                    })
                    .collect();
                for (name, status, core, ver) in infos {
                    ui.horizontal(|ui| {
                        ui.colored_label(
                            ui::status_color(&status),
                            state.t(status.i18n_key()),
                        );
                        ui.label(RichText::new(&name).strong());
                        ui.label(format!("{} {}", core, ver));
                    });
                }

                ui.separator();
                ui.label(RichText::new(state.t("right.perf")).strong());
                let cpu = (state.system.cpu_usage / 100.0).clamp(0.0, 1.0);
                let mem = (state.system.mem_usage / 100.0).clamp(0.0, 1.0);
                ui.horizontal(|ui| {
                    ui.label(state.t("right.cpu"));
                    ui.add(egui::ProgressBar::new(cpu).show_percentage());
                });
                ui.horizontal(|ui| {
                    ui.label(state.t("right.mem"));
                    ui.add(egui::ProgressBar::new(mem).show_percentage());
                });

                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(state.t("list.new")).clicked() {
                        state.form.name.clear();
                    }
                    if ui.button(state.t("list.manage")).clicked() {
                        state.push_modal(Modal::Manage);
                    }
                });
            });
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                ui::version_row(state, ui);
            });
        });
}
