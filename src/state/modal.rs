/// 所有弹窗类型。以栈形式管理（modal_stack），实现逐级关闭。
#[derive(Clone)]
pub enum Modal {
    About,
    Settings,
    EulaInfo,
    /// ② 未同意 EULA 错误弹窗
    EulaNotAgreed { server_id: String },
    /// 异常退出错误弹窗
    AbnormalExit { server_id: String, code: i32 },
    /// ④ GUI 说明提示
    GuiTip,
    /// JAVA 下载确认（是/否）
    JavaDownloadConfirm { ver: u32 },
    /// JAVA 下载进度
    JavaDownload { ver: u32 },
    /// JAR 下载（核心网格 + 版本）
    JarDownload,
    /// 编辑参数
    EditParams { server_id: String },
    /// 选择 JAVA
    SelectJava,
    /// 导入 JAR（路径输入）
    ImportJar,
    /// 服务器管理（删除等）
    Manage,
}

impl Modal {
    pub fn title_key(&self) -> &'static str {
        match self {
            Modal::About => "modal.about",
            Modal::Settings => "modal.settings",
            Modal::EulaInfo => "modal.eula_info",
            Modal::EulaNotAgreed { .. } => "modal.error",
            Modal::AbnormalExit { .. } => "modal.error",
            Modal::GuiTip => "modal.tip",
            Modal::JavaDownloadConfirm { .. } => "modal.java_dl",
            Modal::JavaDownload { .. } => "modal.java_dl",
            Modal::JarDownload => "modal.jar_dl",
            Modal::EditParams { .. } => "modal.edit_params",
            Modal::SelectJava => "modal.sel_java",
            Modal::ImportJar => "modal.import_jar",
            Modal::Manage => "modal.manage",
        }
    }
}
