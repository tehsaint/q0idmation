//! Critters with the same switch still get to appear in the preview.
//! Hover across one of the little screens to hold a particular variant.
use super::*;
use CursorKind::*;

pub(in crate::cursors) fn hint(kind: CursorKind) -> &'static str {
    match kind {
        Arrow => "The jelly drop follows the mouse nose first. Give it nine quiet seconds for a nap.",
        Subselect => "The path kite points with its tip and swings a Bézier handle on its tail.",
        Link => "The button frog sticks out its tongue. Let go for a tiny heart.",
        Text => "A bookworm balances on the caret. The middle stays still while you type.",
        Grab => "An open paw. Pick something up to curl the toes.",
        Grabbing => "The paw holds on tight until you let go.",
        Move => "The little octopus reaches in the direction you move.",
        Crosshair => "One big eye for bones, gizmos and precise picks.",
        ResizeH | ResizeV => "Grab a panel edge or handle and stretch the caterpillar.",
        ResizeNwSe | ResizeNeSw => "Stretch a corner or zoom the camera. Move across the preview to try both diagonals.",
        Rotate => "Drag to rotate. The dragon chases its own tail.",
        SkewH | SkewV => "Two fish swim against each other as you skew. Move across the preview to try both axes.",
        Scrub => "Drag a number. The wheels keep rolling even when the pointer wraps around.",
        Pen => "The squid draws paths with its beak. Press to leave a drop of ink.",
        Pencil => "The pencil bee draws with its stinger and beats its wings as you go.",
        Bucket => "Click to fill. The hermit crab tips its bucket and splashes paint.",
        Eyedropper => "Pick a colour. The mosquito keeps it in its belly.",
        Knife => "The swordfish cuts along the very tip of its nose.",
        Lasso => "Draw a selection and the spider pulls its loop of silk tight.",
        Line | Rect | Oval | Polygon => "Aim with the cross. Move across the preview to meet the stick insect, box, puffer fish and starfish.",
        RasterBrush => "The fox paints with its tail. Press to spread the tuft and release to flick off a drop.",
        RasterEraser => "The eraser bunny flops its ears and leaves crumbs as you rub.",
        Smudge => "Drag the snail to smear paint. Watch the shell roll.",
        LibraryDrop => "The parcel swings under a propeller. Release to place it at the hub.",
        PenClose => "Click the first point to close the path. The squid draws a ring around it.",
        ScreenPick => "The duck samples the pixel in the empty middle of its swim ring.",
        FrameDrag => "Drag frames on the timeline. A little bat carries the keyframe diamond.",
        ParentLink => "Release over a layer to make it the parent. Look for the heart between the links.",
        ParentUnlink => "Release away from the other layers to separate the pair.",
        KnifeCut => "The swordfish bites and throws sparks while cutting.",
        SelectAdd => "The sibling with the floppy ears adds to your selection while you hold Shift.",
        SelectRemove => "The grumpy sibling takes an item out of your selection while you hold Shift.",
        CopyDrag => "Hold Alt and drag to split a copy off the original.",
        Pivot => "The little moon orbits the transform anchor as you move it.",
        Snap => "The magnet catches the snap point between its jaws.",
        Locked => "The watchdog won't let you draw on a locked layer, hidden layer or folder.",
    }
}

pub(super) fn variants(kind: CursorKind) -> &'static [CursorKind] {
    match kind {
        Rect => &[Rect, Oval, Polygon, Line],
        ResizeNwSe => &[ResizeNwSe, ResizeNeSw],
        SkewH => &[SkewH, SkewV],
        _ => &[],
    }
}

/// The motion demos have different phases, so the whole settings page
/// doesn't bounce, blink and fall asleep in lockstep.
pub(in crate::cursors) fn stage(
    ui: &Ui,
    response: &Response,
    kind: CursorKind,
    time: f64,
    animated: bool,
) -> (CursorKind, Motion) {
    let time = (time + (kind as u32 as f64 * 1.753)).rem_euclid(16.8);
    let family = variants(kind);
    let kind = if family.is_empty() {
        kind
    } else {
        let rect = response.rect;
        let i = if let Some(mouse) = response.hover_pos() {
            (((mouse.x - rect.left()) / rect.width()) * family.len() as f32) as usize
        } else if animated {
            (time / 2.8) as usize % family.len()
        } else {
            0
        }
        .min(family.len() - 1);
        for n in 0..family.len() {
            let x = rect.center().x + (n as f32 - (family.len() - 1) as f32 * 0.5) * 5.;
            let colour = if i == n {
                ui.visuals().text_color()
            } else {
                ui.visuals().text_color().gamma_multiply(0.4)
            };
            ui.painter()
                .circle_filled(pos2(x, rect.bottom() - 3.5), 1.25, colour);
        }
        family[i]
    };
    let motion = if animated {
        let mut demo = Motion::demo(time.min(11.199));
        demo.now = time as f32;
        demo.still = ((time - 11.2) * 2.4).max(0.) as f32;
        demo
    } else {
        Motion::REST
    };
    (kind, motion)
}
