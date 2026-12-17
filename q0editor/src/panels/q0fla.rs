use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use egui::{Context, RichText};

use crate::app::{Action, EditorApp};
use crate::ui::{FitToScreen, Icon};

#[derive(Default)]
pub(crate) enum Export {
    #[default]
    Idle,
    Writing(PathBuf, mpsc::Receiver<Result<q0fla::ExportReport, String>>),
    Saved(PathBuf, q0fla::ExportReport),
    Failed(String),
}

impl Export {
    pub(crate) fn running(&self) -> bool {
        matches!(self, Self::Writing(..))
    }
}

pub(crate) fn export_blocked(app: &EditorApp) -> Option<&'static str> {
    if app.fla_export.running() {
        Some("An FLA export is already running")
    } else if !app.has_active_project() || app.active_document_is_q0lang() {
        Some("Open a project to export it")
    } else if !app.online.may_keep_copy(app.active_project_tab_id()) {
        Some(crate::online::Online::NO_COPIES)
    } else {
        None
    }
}

pub(crate) fn start_export(app: &mut EditorApp, ctx: &Context, path: PathBuf) {
    if let Some(reason) = export_blocked(app) {
        app.session.status = reason.into();
        return;
    }
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("fla"))
    {
        let message = "Choose a filename ending in .fla".to_string();
        app.session.status = message.clone();
        app.fla_export = Export::Failed(message);
        return;
    }
    let project = app.state.project.clone();
    let target = path.clone();
    let (tx, rx) = mpsc::channel();
    let worker = std::thread::Builder::new()
        .name("q0editor-fla-export".into())
        .spawn(move || {
            let result = (|| -> std::io::Result<_> {
                let lean = crate::graphics::lean_for_save(&project);
                let stem = target
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("movie");
                let (bytes, report) =
                    q0fla::export_fla_named(lean.as_ref().unwrap_or(&project), stem)?;
                crate::file_io::write_bytes_atomic(&target, &bytes)?;
                Ok(report)
            })();
            let _ = tx.send(result.map_err(|e| e.to_string()));
        });
    match worker {
        Ok(_) => {
            app.session.status = format!("Exporting {}вЂ¦", path.display());
            app.fla_export = Export::Writing(path, rx);
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        Err(error) => {
            app.session.status = format!("Could not start FLA export вЂ” {error}");
            app.fla_export = Export::Failed(app.session.status.clone());
        }
    }
}

pub(crate) fn poll_export(app: &mut EditorApp, ctx: &Context) {
    let Export::Writing(path, rx) = &app.fla_export else {
        return;
    };
    let result = match rx.try_recv() {
        Ok(r) => r,
        Err(mpsc::TryRecvError::Empty) => {
            ctx.request_repaint_after(Duration::from_millis(80));
            return;
        }
        Err(mpsc::TryRecvError::Disconnected) => Err("Export worker stopped unexpectedly".into()),
    };
    app.fla_export = match result {
        Ok(report) => {
            crate::platform::file_written(path);
            app.session.status = format!("Exported {}", path.display());
            if !report.warnings.is_empty() {
                app.session
                    .status
                    .push_str(" В· see q0fla for export warnings");
            }
            Export::Saved(path.clone(), report)
        }
        Err(error) => {
            app.session.status = format!("FLA export failed вЂ” {error}");
            Export::Failed(error)
        }
    }
}

pub fn render(app: &mut EditorApp, ctx: &Context) {
    if !app.q0fla_open {
        return;
    }
    let mut open = app.q0fla_open;
    crate::dialog::Dialog::new("q0fla")
        .open(&mut open)
        .resizable(false)
        .default_width(414.0)
        .fit_to_screen(ctx)
        .show(ctx, |ui| render_contents(app, ui));
    app.q0fla_open = open;
}

fn render_contents(app: &mut EditorApp, ui: &mut egui::Ui) {
    use crate::panels::menu::tool_button;
    let dim = app.settings.theme.text_dim.to_color32();
    crate::ui::section_header(ui, "Import from Animate");
    ui.horizontal_wrapped(|ui| {
        if tool_button(ui, Icon::Import, "Open FLA, XFL or SWF…", false, false)
            .on_hover_text("Open as a new, unsaved q1s project")
            .clicked()
        {
            app.queue(Action::ImportFlaProject);
        }
        if ui
            .button("Convert to .q1s…")
            .on_hover_text("Save a converted copy without opening it")
            .clicked()
        {
            app.queue(Action::ConvertFlaToQ1s);
        }
    });
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(6.0);
    crate::ui::section_header(ui, "Export to Animate");
    let reason = export_blocked(app);
    if let Some(reason) = reason.filter(|_| !app.fla_export.running()) {
        ui.label(RichText::new(reason).small().color(dim));
    } else if !app.fla_export.running() {
        let meta = &app.state.project.meta;
        ui.label(
            RichText::new(format!(
                "{}  ·  {} × {}  ·  {} fps",
                meta.name, meta.stage_width, meta.stage_height, meta.fps
            ))
            .strong(),
        );
        let detail = "Save an editable copy with scenes, layers, symbols and audio. Complex tweens become keyframes. Scripts and live simulations are omitted.";
        ui.label(RichText::new(detail).small().color(dim));
    }
    ui.add_space(4.0);
    let export = ui.add_enabled_ui(reason.is_none(), |ui| {
        tool_button(ui, Icon::Export, "Export to .fla…", false, false)
    });
    if export.inner.clicked() {
        app.queue(Action::ExportFlaProject);
    }
    match &app.fla_export {
        Export::Idle => {}
        Export::Writing(path, _) => {
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                ui.label(format!("Writing {name}…"));
            });
        }
        Export::Failed(error) => {
            ui.colored_label(
                ui.visuals().error_fg_color,
                format!("Export failed — {error}"),
            );
        }
        Export::Saved(path, report) => {
            ui.add_space(4.0);
            ui.label(RichText::new(format!("Saved {}", path.display())).small());
            let summary = format!(
                "Scenes {} · Symbols {} · Images {} · Sounds {} · Baked frames {}",
                report.scenes, report.symbols, report.bitmaps, report.sounds, report.baked_frames
            );
            ui.label(RichText::new(summary).color(dim).small());
            if !report.warnings.is_empty() {
                egui::ScrollArea::vertical()
                    .max_height(110.0)
                    .show(ui, |ui| {
                        for message in &report.warnings {
                            ui.label(
                                RichText::new(message)
                                    .small()
                                    .color(ui.visuals().warn_fg_color),
                            );
                        }
                    });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fla_export_writes_the_snapshot_without_saving_or_replacing_the_open_document() {
        let ctx = Context::default();
        let mut app = EditorApp::default();
        assert!(export_blocked(&app).is_some());
        app.handle(
            &ctx,
            Action::CreateProject(crate::app::NewProjectSpec::default()),
        );
        crate::tools::draw_test_rectangle(&mut app);
        let folder = std::env::temp_dir().join(format!(
            "q0editor-export-fla-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&folder).unwrap();
        let source = folder.join("project.q1s");
        std::fs::write(&source, b"unchanged").unwrap();
        app.state.file_path = Some(source.clone());
        let target = source.with_extension("fla");
        start_export(&mut app, &ctx, source.clone());
        assert!(matches!(app.fla_export, Export::Failed(_)));
        start_export(&mut app, &ctx, target.clone());
        assert!(app.fla_export.running());
        assert!(export_blocked(&app).is_some());
        let old_width = app.state.project.meta.stage_width;
        app.state.project.meta.stage_width += 1;
        let start = std::time::Instant::now();
        while app.fla_export.running() && start.elapsed() < Duration::from_secs(10) {
            poll_export(&mut app, &ctx);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(
            matches!(app.fla_export, Export::Saved(..)),
            "{}",
            app.session.status
        );
        let imported = q0fla::import_fla(&target).unwrap();
        assert_eq!(imported.project.meta.stage_width, old_width);
        assert!(!imported.project.assets.is_empty());
        assert_eq!(app.state.project.meta.stage_width, old_width + 1);
        assert!(app.state.dirty);
        assert_eq!(app.state.file_path.as_ref(), Some(&source));
        assert_eq!(std::fs::read(&source).unwrap(), b"unchanged");
        std::fs::remove_file(source).unwrap();
        std::fs::remove_file(target).unwrap();
        std::fs::remove_dir(folder).unwrap();
    }
}
