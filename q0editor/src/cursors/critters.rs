//! Critters are drawn from the contact point out. A nib, nose, toe or end of
//! a tongue stays there even when the rest of the animal is bouncing.
use super::*;

mod actions;
mod drawing;
mod faces;
mod handles;
mod pointers;
pub(super) mod preview;
mod raster;
mod shapes;
mod swatches;

use faces::{curve, Pose};

pub(super) fn paint(
    shapes: &mut Vec<Shape>,
    kind: CursorKind,
    at: Pos2,
    (scale, deform): (f32, Xf),
    pal: Palette,
    motion: &Motion,
) {
    let pose = Pose::new(kind, motion);
    for shadow in [true, false] {
        if shadow && pal.shadow.a() == 0 {
            continue;
        }
        let origin = if shadow { at + v(0.5, 1.4) * scale } else { at };
        let mut c = Canvas::new(origin, scale, pal, shadow);
        c.xf = deform;
        c.line = (1.1 * scale).max(0.8);
        draw_critter(&mut c, kind, &pose);
        shapes.extend(c.shapes);
    }
}

fn draw_critter(c: &mut Canvas, kind: CursorKind, p: &Pose) {
    use CursorKind::*;
    match kind {
        Arrow => pointers::jelly(c, p),
        Subselect => pointers::kite(c, p),
        Link => pointers::frog(c, p),
        Text => pointers::bookworm(c, p),
        Grab | Grabbing => pointers::paw(c, p, kind == Grabbing),
        Crosshair => pointers::peeper(c, p),
        Move => handles::octopus(c, p),
        ResizeH | ResizeV | ResizeNwSe | ResizeNeSw => handles::stretch(c, p, kind),
        Rotate => handles::dragon(c, p),
        SkewH | SkewV => handles::shoal(c, p, kind == SkewV),
        Scrub => handles::skater(c, p),
        Pen | PenClose => drawing::squid(c, p, kind == PenClose),
        Pencil => drawing::bee(c, p),
        Bucket => swatches::bucket(c, p),
        Eyedropper => swatches::mosquito(c, p),
        ScreenPick => swatches::diver(c, p),
        Knife | KnifeCut => drawing::shark(c, p, kind == KnifeCut),
        Lasso => drawing::spider(c, p),
        Line | Rect | Oval | Polygon => shapes::shape(c, p, kind),
        RasterBrush => raster::fox(c, p),
        RasterEraser => raster::bunny(c, p),
        Smudge => raster::snail(c, p),
        LibraryDrop => actions::delivery(c, p),
        FrameDrag => actions::bat(c, p),
        ParentLink | ParentUnlink => actions::friends(c, p, kind == ParentLink),
        SelectAdd | SelectRemove => actions::selection(c, p, kind == SelectAdd),
        CopyDrag => actions::twins(c, p),
        Pivot => actions::orbit(c, p),
        Snap => actions::magnet(c, p),
        Locked => actions::watchdog(c, p),
    }
}

/// Offset from the contact point to the middle of the moving silhouette.
/// The duck sits above its ring, and the frog hangs to the right of its tongue.
pub(super) fn preview_center(kind: CursorKind) -> Vec2 {
    use CursorKind::*;
    match kind {
        Arrow | Subselect | Link => v(6., 8.),
        Text => v(0., -1.65),
        Grab | Grabbing | Rotate => Vec2::ZERO,
        ScreenPick => v(0., -2.75),
        ParentLink => v(6.1, -6.1),
        ParentUnlink => v(8., -8.),
        Smudge => v(8., -6.55),
        RasterEraser => v(7.74, -7.1),
        Lasso => v(7., -5.2),
        Pen | PenClose | Eyedropper | RasterBrush | Pencil => v(7., -8.6),
        _ => kind.preview_center(),
    }
}

#[cfg(test)]
mod tests;
