use crate::dialog::Dialog;
use crate::EditorApp;

pub(crate) fn render(app: &mut EditorApp, ctx: &egui::Context) {
    if !app.indev_warning_popup {
        return;
    }

    Dialog::new("WARNING - InDev Build") // title of the thing
        .id(egui::Id::new("q0editor_indev_warning"))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            ui.set_max_width(340.0);
            //header
            ui.vertical_centered(|ui| ui.heading("Hello!")); //header and body, woah!
            ui.horizontal_wrapped(|ui| {
                ui.label("Thank you for checking out q0editor's indev build.");
                ui.label("If you wish to report bugs, do so at the discord or github.");
            });
            //links
            ui.add_space(10.0);
            ui.separator();
            ui.heading("Links to q0idmation community");
            ui.hyperlink_to("q0idmation Discord", "https://discord.gg/qgTxw2ftgP");
            ui.hyperlink_to("q0idmation GitHub", "https://github.com/tehsaint/q0editor");

            //button.
            ui.vertical_centered(|ui| {
                if ui.button("I Understand.").clicked() {
                    app.indev_warning_popup = false;
                    ui.separator();
                }
                app.release_feed.ensure_started(ui.ctx());
                app.release_feed.poll();

                let text = if let Some(c) = &app.release_feed.latest_commit {
                    format!("Latest Commit: {} ({}) | {}", c.sha, c.branch, c.date)
                } else {
                    "Checking latest commit...".into()
                };

                ui.vertical_centered(|ui| {
                    ui.weak(text);
                });
            });
        });
}
