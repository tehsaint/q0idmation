//! One screen-space spring for the library label, artwork and its outline.
//! Drop targets and final placement always read the actual pointer.
use egui::epaint::{tessellator::path::rounded_rectangle, TextShape};
use egui::{pos2, vec2, Color32, Context, Id, Pos2, Rect, Shape, Stroke, TextStyle};

use super::{draw_library_icon, truncate_label, LibraryIcon, LIBRARY_ICON_GAP, LIBRARY_ICON_SIZE};
use crate::dock_look::glide;

#[derive(Clone, Copy)]
struct Carry {
    frame: u64,
    anchor: Pos2,
    lean: f32,
    lift: f32,
}

// The library can be rendered before or after the stage, or in a floating
// pane. Both callers must see the very same pose, even on the first frame.
fn carry(ctx: &Context, pointer: Pos2) -> Carry {
    let frame = ctx.frame_nr();
    let rest = Carry {
        frame,
        anchor: pointer,
        lean: 0.,
        lift: 0.,
    };
    let Some(source) = ctx.dragged_id() else {
        return rest;
    };
    let id = source.with("library_carry");
    let last = ctx.data(|d| d.get_temp::<Carry>(id));
    if let Some(pose) = last.filter(|p| p.frame == frame) {
        return pose;
    }

    let fresh = ctx.drag_started_id() == Some(source) || last.is_none_or(|p| p.frame + 1 != frame);
    let x = id.with("x");
    let y = id.with("y");
    if fresh {
        let start = ctx.input(|i| i.pointer.press_origin()).unwrap_or(pointer);
        glide(ctx, x, start.x, 0.);
        glide(ctx, y, start.y, 0.);
        glide(ctx, id.with("lift"), 0., 0.);
        glide(ctx, id.with("lean"), 0., 0.);
    }
    let (left, speed) = glide(ctx, x, pointer.x, 0.08);
    let (top, _) = glide(ctx, y, pointer.y, 0.08);
    // Limit the trail in screen points, independent of stage zoom. A single
    // long flick shouldn't send the artwork flying across the entire canvas.
    let mut anchor = pos2(left, top);
    let lag = anchor - pointer;
    const MAX_TRAIL: f32 = 44.;
    if lag.length_sq() > MAX_TRAIL * MAX_TRAIL {
        anchor = pointer + lag.normalized() * MAX_TRAIL;
        glide(ctx, x, anchor.x, 0.);
        glide(ctx, y, anchor.y, 0.);
    }
    let pose = Carry {
        frame,
        anchor,
        lean: glide(
            ctx,
            id.with("lean"),
            (speed * 0.00015).clamp(-0.085, 0.085),
            0.14,
        )
        .0,
        lift: glide(ctx, id.with("lift"), 1., 0.16).0,
    };
    ctx.data_mut(|d| d.insert_temp(id, pose));
    pose
}

pub(crate) fn preview_position(ctx: &Context, pointer: Pos2) -> Pos2 {
    if ctx.input(|i| i.pointer.primary_down()) {
        carry(ctx, pointer).anchor
    } else {
        pointer
    }
}

pub(super) fn draw_library_drag_preview(
    ctx: &Context,
    icon: LibraryIcon,
    name: &str,
    accent: Color32,
) {
    let Some(pointer) = ctx.pointer_interact_pos() else {
        return;
    };
    let pose = carry(ctx, pointer);
    let style = ctx.style();
    let visuals = &style.visuals;
    let text_color = visuals.widgets.active.fg_stroke.color;
    let font = TextStyle::Button.resolve(&style);
    let label = truncate_label(name, 28);
    let galley = ctx.fonts(|fonts| fonts.layout_no_wrap(label, font, text_color));
    let padding = vec2(8., 5.);
    let size = vec2(
        padding.x * 2. + LIBRARY_ICON_SIZE + LIBRARY_ICON_GAP + galley.size().x,
        padding.y * 2. + galley.size().y.max(LIBRARY_ICON_SIZE),
    );
    let screen = ctx.screen_rect().shrink(10.);
    let aim = pose.anchor + vec2(14., 18. - 5. * pose.lift);
    let origin = aim.clamp(screen.min, (screen.max - size).max(screen.min));
    let rect = Rect::from_min_size(origin, size);
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        Id::new("library_drag_preview"),
    ));
    let (sin, cos) = pose.lean.sin_cos();
    let turn = |p: Pos2| {
        let v = p - rect.center();
        rect.center() + vec2(v.x * cos - v.y * sin, v.x * sin + v.y * cos)
    };
    let card = |r: Rect, color, stroke| {
        let mut points = Vec::new();
        rounded_rectangle(&mut points, r, visuals.window_rounding);
        painter.add(Shape::convex_polygon(
            points.into_iter().map(turn).collect(),
            color,
            stroke,
        ));
    };
    for (grow, alpha) in [(4., 18.), (1.5, 40.)] {
        let shadow = rect.expand(grow).translate(vec2(0., 2. + 2. * pose.lift));
        card(
            shadow,
            Color32::from_black_alpha((pose.lift * alpha) as u8),
            Stroke::NONE,
        );
    }
    card(rect, visuals.window_fill, Stroke::new(1.0_f32, accent));
    let center = pos2(
        origin.x + padding.x + LIBRARY_ICON_SIZE * 0.5,
        rect.center().y,
    );
    let icon_rect = Rect::from_center_size(turn(center), egui::Vec2::splat(LIBRARY_ICON_SIZE));
    draw_library_icon(&painter, icon_rect, icon, text_color, accent);
    let at = center
        + vec2(
            LIBRARY_ICON_SIZE * 0.5 + LIBRARY_ICON_GAP,
            -galley.size().y * 0.5,
        );
    let mut title = TextShape::new(turn(at), galley, text_color);
    title.angle = pose.lean;
    painter.add(title);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::EditorApp;
    use egui::{Event, PointerButton};

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        }
    }

    #[test]
    fn a_symbol_follows_the_mouse_but_lands_at_the_actual_release_point() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let mut app = EditorApp::default();
        app.settings = Default::default();
        app.settings.theme.apply(&ctx);
        let mut project = crate::state::default_project();
        let mut symbol = project.q0rgs[0].clone();
        symbol.q0rg_id = 2;
        symbol.name = "ribbon".into();
        project.q0rgs.push(symbol);
        app.open_online_project(project).unwrap();
        let frame = |app: &mut EditorApp, events| {
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1140., 720.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::SidePanel::left("library")
                        .exact_width(350.)
                        .show(ctx, |ui| super::super::render(app, ui));
                    egui::CentralPanel::default()
                        .show(ctx, |ui| crate::panels::stage::render(app, ui));
                },
            );
            app.flush_pending_actions();
            out
        };
        frame(&mut app, vec![]);
        let out = frame(&mut app, vec![]);
        let start = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.job.text == "ribbon" => {
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            })
            .expect("library row");
        frame(
            &mut app,
            vec![Event::PointerMoved(start), button(start, true)],
        );
        let dest = pos2(682., 312.);
        frame(&mut app, vec![Event::PointerMoved(dest)]);
        let source = ctx.dragged_id().expect("library drag");
        let anchor = || {
            ctx.data(|d| d.get_temp::<Carry>(source.with("library_carry")))
                .unwrap()
                .anchor
        };
        let trail = dest.distance(anchor());
        assert!(trail > 1. && trail <= 44.01);
        frame(&mut app, vec![]);
        assert!(dest.distance(anchor()) < trail);
        let release = dest + vec2(118., 32.);
        frame(
            &mut app,
            vec![Event::PointerMoved(release), button(release, false)],
        );
        let placed = &app.state.project.q0rgs[0].layers[0].placements;
        assert_eq!(placed.len(), 1);
        assert_eq!(placed[0].target, q0s_format::v2::Target::Q0rg(2));
        let cursor = app.session.stage_cursor.unwrap();
        assert_eq!(
            (placed[0].transform.tx, placed[0].transform.ty),
            (cursor.x, cursor.y)
        );
    }
}
