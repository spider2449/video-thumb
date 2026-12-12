mod context_menu;
pub(crate) mod icons;
mod main_window;
mod screenshot_dialog;
mod settings_dialog;
mod tag_manager;
pub(crate) mod theme;

pub use context_menu::ContextMenu;
pub use main_window::MainWindow;
pub use screenshot_dialog::ScreenshotDialog;
pub use settings_dialog::SettingsDialog;
pub use tag_manager::TagManager;

#[cfg(test)]
mod popup_audit;

/// Records where a popup-opening widget sits so the popup layout test can click it.
/// Compiles to nothing outside tests.
pub(crate) fn audit_mark(ctx: &eframe::egui::Context, name: &'static str, rect: eframe::egui::Rect) {
    #[cfg(test)]
    ctx.data_mut(|data| data.insert_temp(eframe::egui::Id::new(("popup_audit", name)), rect));
    #[cfg(not(test))]
    let _ = (ctx, name, rect);
}
