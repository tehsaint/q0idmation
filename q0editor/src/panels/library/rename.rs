use super::*;
use crate::ui::name_edit::{self, NameCell};
use egui::{Context, Id};
use LibraryNameTarget::{Folder, Item, NewFolder};

/// Text vectors keep their editable source in this slot. A rig is project
/// metadata, not a library drawing.
fn editable_asset(project: &ProjectV2, id: u16) -> Option<&Asset> {
    let asset = project.assets.iter().find(|asset| asset.id() == id)?;
    if matches!(asset, Asset::Rig(_))
        || project
            .asset_names
            .get(&id)
            .is_some_and(|name| crate::text_tool::decode_source(name).is_some())
    {
        return None;
    }
    Some(asset)
}

pub(crate) fn asset_default_name(project: &ProjectV2, id: u16) -> Option<String> {
    let kind = match editable_asset(project, id)? {
        Asset::Vector(_) => "Vector",
        Asset::Raster(_) => "Raster",
        Asset::Bitmap(_) => "Bitmap",
        Asset::Model(_) => "Model",
        Asset::Q0v(media) if crate::audio::q0v_is_audio_only_bytes(&media.bytes) => "Audio",
        Asset::Q0v(_) => "Video",
        Asset::Rig(_) => return None,
    };
    Some(format!("{kind} {id}"))
}

pub(super) fn can_rename_item(app: &EditorApp, item: LibraryItem) -> bool {
    let project = &app.state.project;
    match item {
        LibraryItem::Q0rg(id) => project.q0rgs.iter().any(|q| q.q0rg_id == id),
        LibraryItem::Asset(id) => editable_asset(project, id).is_some(),
    }
}

fn field_id(tab: Option<u64>, target: &LibraryNameTarget) -> Id {
    Id::new(("library_name", tab, target))
}

pub(super) fn begin(app: &mut EditorApp, ctx: &Context, target: LibraryNameTarget) {
    let project = &app.state.project;
    let Some(draft) = (match &target {
        Item(LibraryItem::Q0rg(id)) => project
            .q0rgs
            .iter()
            .find(|q| q.q0rg_id == *id)
            .map(|q| q.name.clone()),
        Item(LibraryItem::Asset(id)) => asset_default_name(project, *id)
            .map(|default| project.asset_names.get(id).cloned().unwrap_or(default)),
        Folder(path) => path.rsplit('/').next().map(str::to_owned),
        NewFolder(_) => Some(String::new()),
    }) else {
        return;
    };
    let id = field_id(app.active_project_tab_id(), &target);
    name_edit::start(ctx, id, &draft);
    app.session.library_rename = Some(LibraryRename {
        target,
        draft,
        focus_requested: true,
    });
}

pub(super) fn tree_index(
    edit: &LibraryRename,
    tab: Option<u64>,
    rows: &[LibraryRow],
    tree: &[TreeRow],
) -> Option<usize> {
    tree.iter().position(|row| match (&edit.target, row) {
        (Item(item), TreeRow::Item { index, .. }) => {
            Some(rows[*index].tab_id) == tab && rows[*index].key == key_for_item(*item)
        }
        (
            Folder(path),
            TreeRow::Folder {
                tab_id,
                path: Some(candidate),
                ..
            },
        ) => Some(*tab_id) == tab && path == candidate,
        _ => false,
    })
}

pub(super) fn panel_field(
    ui: &mut Ui,
    tab: Option<u64>,
    edit: &mut LibraryRename,
) -> Option<Finish> {
    let id = field_id(tab, &edit.target);
    ui.horizontal(|ui| {
        ui.label(if matches!(edit.target, NewFolder(_)) {
            "New folder"
        } else {
            "Name"
        });
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width().max(30.0), 24.0), Sense::hover());
        editor(ui, id, rect, edit)
    })
    .inner
}

pub(super) fn row(
    ui: &mut Ui,
    tab: Option<u64>,
    edit: &mut LibraryRename,
    entry: &TreeRow,
    rows: &[LibraryRow],
    showing_all: bool,
    libraries: &[ProjectLibrarySummary],
) -> Option<Finish> {
    let (depth, icon) = match entry {
        TreeRow::Item { depth, index } => (*depth, rows[*index].icon),
        TreeRow::Folder { depth, .. } => (*depth, LibraryIcon::Folder(false)),
        TreeRow::Graphics(_) => return Some(Finish::Cancel),
    };
    let id = field_id(tab, &edit.target);
    let accent = crate::ui::accent(ui);
    let column = ui.available_width();
    let finish = ui
        .horizontal(|ui| {
            let indent = depth as f32 * 14.0 + ui.spacing().button_padding.x;
            ui.add_space(indent);
            let height = ui.spacing().interact_size.y;
            // Keep the measured grid column while typing. A long draft
            // scrolls inside its cell instead of pushing every other column.
            let width = (column - indent).max(68.0);
            let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
            let icon_rect = Rect::from_center_size(
                rect.left_center() + vec2(LIBRARY_ICON_SIZE * 0.5, 0.0),
                vec2(LIBRARY_ICON_SIZE, LIBRARY_ICON_SIZE),
            );
            draw_library_icon(
                ui.painter(),
                icon_rect,
                icon,
                ui.visuals().text_color(),
                accent,
            );
            let field = Rect::from_min_max(
                pos2(icon_rect.right() + LIBRARY_ICON_GAP, rect.top()),
                rect.max,
            );
            editor(ui, id, field, edit)
        })
        .inner;
    match entry {
        TreeRow::Item { index, .. } => item_columns(ui, &rows[*index], showing_all),
        TreeRow::Folder { tab_id, .. } => folder_columns(ui, *tab_id, showing_all, libraries),
        TreeRow::Graphics(_) => {}
    }
    finish
}

fn editor(ui: &mut Ui, id: Id, rect: Rect, edit: &mut LibraryRename) -> Option<Finish> {
    if std::mem::take(&mut edit.focus_requested) {
        ui.scroll_to_rect(rect, None);
    }
    let cell = NameCell {
        id,
        rect,
        font: TextStyle::Button.resolve(ui.style()),
        ink: ui.visuals().text_color(),
        accent: crate::ui::accent(ui),
        progress: name_edit::opening(ui.ctx(), id),
    };
    cell.show(ui, Some(&mut edit.draft))
}

pub(super) fn finish(app: &mut EditorApp, ctx: &Context, edit: LibraryRename, finish: Finish) {
    let id = field_id(app.active_project_tab_id(), &edit.target);
    ctx.memory_mut(|memory| memory.surrender_focus(id));
    ctx.request_repaint();
    let name = edit.draft.trim();
    if finish == Finish::Cancel || name.is_empty() {
        return;
    }
    if let Item(item) = edit.target {
        app.queue(Action::RenameLibraryItem(item, name.to_owned()));
        return;
    }
    if name.contains(['/', '\\']) || matches!(name, "." | "..") {
        app.session.status = "invalid library folder name".into();
        return;
    }
    let parent = match &edit.target {
        Folder(path) => path.rsplit_once('/').map(|(parent, _)| parent),
        NewFolder(parent) => parent.as_deref(),
        Item(_) => unreachable!(),
    };
    let path = parent.map_or_else(|| name.to_owned(), |parent| format!("{parent}/{name}"));
    if let Folder(old) = edit.target {
        if old != path {
            app.queue(Action::RenameLibraryFolder(old, path));
        }
    } else {
        app.queue(Action::CreateLibraryFolder(path));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key};

    fn key(key: Key) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }
    }

    fn draw(app: &mut EditorApp, ctx: &Context, events: Vec<Event>) -> egui::FullOutput {
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(384.0, 760.0))),
                events,
                ..Default::default()
            },
            |ctx| {
                crate::panels::menu::handle_global_shortcuts(app, ctx);
                egui::CentralPanel::default().show(ctx, |ui| render(app, ui));
            },
        );
        app.flush_pending_actions();
        out
    }

    #[test]
    fn rename_f2_edits_only_the_active_tabs_row_even_with_matching_ids() {
        let mut app = EditorApp::default();
        let ctx = Context::default();
        crate::theme::install(&ctx);
        app.settings.theme.apply(&ctx);
        let mut project = crate::state::default_project();
        let mut symbol = project.q0rgs[0].clone();
        symbol.q0rg_id = 2;
        symbol.name = "дальний план".to_owned();
        project.q0rgs.push(symbol);
        let first = app.open_unsaved_project(project.clone()).unwrap();
        project.q0rgs[1].name = "передний план".to_owned();
        let second = app.open_unsaved_project(project).unwrap();
        draw(&mut app, &ctx, vec![]);
        app.library_source = Some(LibrarySource::All);
        let selection = LibrarySelection {
            tab_id: second,
            item: LibraryItem::Q0rg(2),
        };
        app.library_selection = Some(selection);
        app.library_multi_selection = vec![selection];
        app.session.selection = Selection::Q0rg(2);
        draw(&mut app, &ctx, vec![]);
        let before = draw(&mut app, &ctx, vec![]);
        let row_y = before
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(t) if t.galley.text() == "передний план" => {
                    Some(t.visual_bounding_rect().center().y)
                }
                _ => None,
            })
            .last()
            .unwrap();
        let out = draw(&mut app, &ctx, vec![key(Key::F2)]);
        let rect = out.platform_output.ime.unwrap().rect;
        assert!(rect.y_range().contains(row_y), "{rect:?} vs {row_y}");
        draw(
            &mut app,
            &ctx,
            vec![Event::Text("горы".into()), key(Key::Enter)],
        );
        assert!(app.session.library_rename.is_none());
        assert_eq!(
            app.project_for_document_tab(first).unwrap().q0rgs[1].name,
            "дальний план"
        );
        assert_eq!(
            app.project_for_document_tab(second).unwrap().q0rgs[1].name,
            "горы"
        );
        app.handle(&ctx, Action::Undo);
        assert_eq!(app.state.project.q0rgs[1].name, "передний план");
    }

    #[test]
    fn rename_selects_only_the_folder_leaf_and_keeps_descendants() {
        let mut app = EditorApp::default();
        let ctx = Context::default();
        let tab = app
            .open_unsaved_project(crate::state::default_project())
            .unwrap();
        app.handle(&ctx, Action::CreateLibraryFolder("art/лица/eyes".into()));
        draw(&mut app, &ctx, vec![]);
        app.library_folder_filter = "art/лица".into();
        app.library_collapsed_folders
            .insert((tab, "art/лица".into()));
        begin(&mut app, &ctx, Folder("art/лица".into()));
        draw(&mut app, &ctx, vec![Event::Text("heads".into())]);
        assert_eq!(app.session.library_rename.as_ref().unwrap().draft, "heads");
        draw(&mut app, &ctx, vec![key(Key::Enter)]);
        assert!(app
            .state
            .project
            .runtime
            .library_folders
            .iter()
            .any(|path| path == "art/heads/eyes"));
        assert!(app
            .library_collapsed_folders
            .contains(&(tab, "art/heads".into())));
        assert_eq!(app.library_folder_filter, "art/heads");
        begin(&mut app, &ctx, Folder("art/heads".into()));
        draw(&mut app, &ctx, vec![Event::Text("test".into())]);
        draw(&mut app, &ctx, vec![key(Key::Escape)]);
        assert!(app.session.library_rename.is_none());
        assert_eq!(app.library_folder_filter, "art/heads");
    }

    #[test]
    fn rename_cannot_destroy_a_text_vectors_source() {
        let mut app = EditorApp::default();
        app.state
            .project
            .assets
            .push(Asset::Vector(q0s_format::v2::VectorAsset {
                asset_id: 45,
                paths: vec![],
                fill: None,
                stroke: None,
            }));
        let source = crate::text_tool::encode_source("текст", 24.);
        app.state.project.asset_names.insert(45, source.clone());
        assert!(!can_rename_item(&app, LibraryItem::Asset(45)));
        app.handle(
            &Context::default(),
            Action::RenameLibraryItem(LibraryItem::Asset(45), "image".into()),
        );
        assert_eq!(app.state.project.asset_names[&45], source);
    }
}
