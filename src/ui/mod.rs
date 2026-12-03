pub mod console;
pub mod left_panel;
pub mod modal;
pub mod right_panel;
pub mod server_list;

use crate::state::app_state::AppState;
use crate::state::i18n::tr;
use crate::state::modal::Modal;
use crate::state::server::ServerStatus;
use egui::Color32;

/// 底部的 “V1.0.0 关于” 行（带设置入口）
pub fn version_row(state: &mut AppState, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(tr("version", state.lang)).weak());
        if ui.small_button(tr("about", state.lang)).clicked() {
            state.push_modal(Modal::About);
        }
        if ui.small_button("⚙").clicked() {
            state.push_modal(Modal::Settings);
        }
    });
}

pub fn status_color(s: &ServerStatus) -> Color32 {
    match s {
        ServerStatus::Running => Color32::from_rgb(80, 200, 120),
        ServerStatus::Starting => Color32::from_rgb(240, 190, 60),
        ServerStatus::Stopping => Color32::from_rgb(240, 140, 60),
        ServerStatus::Crashed => Color32::from_rgb(220, 80, 80),
        ServerStatus::Stopped => Color32::from_rgb(150, 150, 150),
    }
}
