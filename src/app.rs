use crate::state::app_state::AppState;

pub struct EmslApp {
    state: AppState,
}

impl EmslApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_style(&cc.egui_ctx);
        Self {
            state: AppState::new(),
        }
    }
}

/// 全局圆角与视觉风格
fn setup_style(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();

    let widget_rounding = egui::Rounding::same(8.0);
    style.visuals.window_rounding = egui::Rounding::same(12.0);
    style.visuals.menu_rounding = egui::Rounding::same(8.0);
    style.visuals.widgets.noninteractive.rounding = widget_rounding;
    style.visuals.widgets.inactive.rounding = widget_rounding;
    style.visuals.widgets.hovered.rounding = widget_rounding;
    style.visuals.widgets.active.rounding = widget_rounding;
    style.visuals.widgets.open.rounding = widget_rounding;

    // 更舒适的内外边距
    style.spacing.item_spacing = egui::vec2(7.0, 6.0);
    style.spacing.button_padding = egui::vec2(9.0, 4.0);

    ctx.set_style(style);
}

impl eframe::App for EmslApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // 每帧维护
        self.state.refresh_system();
        self.state.drain_server_events();
        self.state.download.poll();
        self.state.apply_download_result();
        self.state.update.poll();

        // 支持拖拽 JAR 到窗口直接导入
        let dropped: Vec<egui::DroppedFile> =
            ctx.input(|i| i.raw.dropped_files.clone());
        for f in dropped {
            if let Some(p) = f.path {
                let is_jar = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|s| s.eq_ignore_ascii_case("jar"))
                    .unwrap_or(false);
                if is_jar {
                    self.state.import_jar_path(p);
                }
            }
        }

        // 四大区域布局：左右 SidePanel + 中央双列
        crate::ui::left_panel::show(ctx, &mut self.state);
        crate::ui::right_panel::show(ctx, &mut self.state);
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.columns(2, |cols| {
                crate::ui::server_list::show(&mut cols[0], &mut self.state);
                crate::ui::console::show(&mut cols[1], &mut self.state);
            });
        });

        // 弹窗遮罩栈（最上层）
        crate::ui::modal::show(ctx, &mut self.state);

        // 有活动时持续重绘，保证日志/进度条实时刷新
        if self.state.needs_repaint() {
            ctx.request_repaint();
        }
    }
}
