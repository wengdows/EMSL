use crate::state::app_state::AppState;
use crate::state::i18n::core_name;
use crate::state::modal::Modal;
use crate::ui;
use egui::{Color32, RichText};

const PRO_FLAGS: &str = "-XX:+UseG1GC -XX:+ParallelRefProcEnabled -XX:MaxGCPauseMillis=200 -XX:+UnlockExperimentalVMOptions -XX:+DisableExplicitGC -XX:+AlwaysPreTouch -XX:G1NewSizePercent=30 -XX:G1MaxNewSizePercent=40 -XX:G1HeapRegionSize=8M -XX:G1ReservePercent=20 -XX:G1HeapWastePercent=5 -XX:G1MixedGCCountTarget=4 -XX:InitiatingHeapOccupancyPercent=15 -XX:G1MixedGCLiveThresholdPercent=90 -XX:G1RSetUpdatingPauseTimePercent=5 -XX:SurvivorRatio=32 -XX:+PerfDisableSharedMem -XX:MaxTenuringThreshold=1";
const OPT_FLAGS: &str = "-XX:+UseG1GC -XX:MaxGCPauseMillis=100";

pub fn show(ctx: &egui::Context, state: &mut AppState) {
    egui::SidePanel::left("left_panel")
        .default_width(300.0)
        .width_range(260.0..=380.0)
        .show(ctx, |ui| {
            ui.vertical(|ui| {
                ui.heading(state.t("app.title"));
                ui.separator();
                ui.label(RichText::new(state.t("left.new_server")).strong());

                ui.horizontal(|ui| {
                    ui.label(state.t("left.name"));
                    ui.text_edit_singleline(&mut state.form.name);
                });

                // 核心 JAR
                ui.horizontal(|ui| {
                    ui.label(state.t("left.core_jar"));
                    let label = match &state.form.jar_path {
                        Some(_) => state.tf(
                            "left.imported",
                            &[
                                core_name(state.form.core, state.lang),
                                &state.form.core_version,
                            ],
                        ),
                        None => state.t("left.jar_none"),
                    };
                    ui.label(label);
                });
                ui.horizontal(|ui| {
                    if ui.button(state.t("left.download")).clicked() {
                        state.jar_pick_core = state.form.core;
                        state.jar_pick_version = state.form.core_version.clone();
                        state.push_modal(Modal::JarDownload);
                    }
                    if ui.button(state.t("left.import")).clicked() {
                        state.import_path.clear();
                        state.push_modal(Modal::ImportJar);
                    }
                });

                // JAVA
                ui.horizontal(|ui| {
                    ui.label(state.t("left.java"));
                    if let Some(req) = state.form.required_java {
                        ui.label(state.tf("left.java_required", &[&req.to_string()]));
                    }
                });
                ui.horizontal(|ui| {
                    let sel = match state.form.java_version {
                        Some(v) => state.tf("left.java_selected", &[&v.to_string()]),
                        None => state.t("left.java_none"),
                    };
                    ui.label(sel);
                });
                ui.horizontal(|ui| {
                    let req = state.form.required_java;
                    if ui.button(state.t("left.download")).clicked() {
                        if let Some(v) = req {
                            state.push_modal(Modal::JavaDownloadConfirm { ver: v });
                        }
                    }
                    if ui.button(state.t("left.select")).clicked() {
                        state.manual_java.clear();
                        state.form.detected_javas = crate::core::java::scan_local();
                        state.push_modal(Modal::SelectJava);
                    }
                });

                // GUI
                ui.horizontal(|ui| {
                    let use_label = state.t("left.use");
                    ui.checkbox(&mut state.form.use_gui, use_label);
                    let explain_label = state.t("left.explain");
                    if ui.button(explain_label).clicked() {
                        state.push_modal(Modal::GuiTip);
                    }
                });

                ui.separator();
                ui.label(RichText::new(state.t("left.other_params")).strong());

                let mut min_gb = state.form.min_mem_mb as f32 / 1024.0;
                let mut max_gb = state.form.max_mem_mb as f32 / 1024.0;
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
                state.form.min_mem_mb = (min_gb * 1024.0) as u32;
                state.form.max_mem_mb = (max_gb * 1024.0) as u32;
                if state.form.min_mem_mb > state.form.max_mem_mb {
                    state.form.max_mem_mb = state.form.min_mem_mb;
                }

                ui.horizontal(|ui| {
                    let presets = [
                        ("none", "left.preset_none"),
                        ("pro", "left.preset_pro"),
                        ("opt", "left.preset_opt"),
                    ];
                    for (k, label_key) in presets {
                        let selected = state.form.preset == k;
                        if ui.selectable_label(selected, state.t(label_key)).clicked() {
                            state.form.preset = k.to_string();
                            state.form.extra_args = match k {
                                "pro" => PRO_FLAGS.to_string(),
                                "opt" => OPT_FLAGS.to_string(),
                                _ => String::new(),
                            };
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(state.t("left.extra_args"));
                    ui.text_edit_singleline(&mut state.form.extra_args);
                });

                ui.separator();
                ui.label(RichText::new(state.t("left.sys_suggest")).strong());
                let txt = state.tf(
                    "left.sys_text",
                    &[
                        &state.system.os_name,
                        &state.system.total_mem_gb.to_string(),
                        &(state.system.rec_min_mb / 1024).to_string(),
                        &(state.system.rec_max_mb / 1024).to_string(),
                    ],
                );
                ui.label(RichText::new(txt).color(Color32::LIGHT_GRAY));
            });

            // 底部操作
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                ui::version_row(state, ui);
                ui.horizontal(|ui| {
                    if ui.button(state.t("left.add_list")).clicked() {
                        state.add_server_from_form(false);
                    }
                    if ui.button(state.t("left.add_start")).clicked() {
                        state.add_server_from_form(true);
                    }
                });
            });
        });
}
