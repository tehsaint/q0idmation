use crate::hotkeys::{HotkeySettings, ShortcutCommand};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Topic {
    Drawing,
    Editing,
    Timeline,
    Animation,
    Symbols,
    Effects,
    Flipbook,
    Workspace,
}

use Topic::*;

impl Topic {
    pub const ALL: [Self; 8] = [
        Drawing, Editing, Timeline, Animation, Symbols, Effects, Flipbook, Workspace,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Drawing => "Drawing",
            Editing => "Editing",
            Timeline => "Timeline",
            Animation => "Animation",
            Symbols => "Symbols",
            Effects => "Effects",
            Flipbook => "Flipbook",
            Workspace => "Workspace",
        }
    }
}

pub(super) struct Tip {
    pub topic: Topic,
    pub title: &'static str,
    pub detail: &'static str,
    hint: Hint,
}

enum Hint {
    Command(ShortcutCommand),
    Gesture(&'static str),
}

use Hint::{Command as Key, Gesture as Keys};
use ShortcutCommand as C;

impl Tip {
    pub fn is_command(&self) -> bool {
        matches!(self.hint, Key(_))
    }

    pub fn shortcut(&self, settings: &HotkeySettings) -> String {
        match self.hint {
            Key(cmd) => settings
                .shortcuts(cmd)
                .first()
                .map(|c| c.display())
                .unwrap_or_default(),
            Keys(text) => text.into(),
        }
    }
}

const fn tip(topic: Topic, title: &'static str, detail: &'static str, hint: Hint) -> Tip {
    Tip {
        topic,
        title,
        detail,
        hint,
    }
}

// Interleave topics so consecutive days teach different parts of the editor.
// Only gestures handled directly by a tool (including the flipbook) use literal keys.
pub(super) const TIPS: &[Tip] = &[
    tip(
        Drawing,
        "Draw from the center",
        "Hold Alt to draw a rectangle or ellipse from its center.",
        Keys("Alt + Drag"),
    ),
    tip(
        Editing,
        "Drag to copy",
        "With Select, hold Alt and drag to move a copy.",
        Keys("Alt + Drag"),
    ),
    tip(
        Timeline,
        "Repeat the last pose",
        "Insert a keyframe to start from the previous drawing.",
        Key(C::InsertKeyframe),
    ),
    tip(
        Animation,
        "Add a motion tween",
        "Right-click between two keys to create a motion tween.",
        Key(C::MotionTween),
    ),
    tip(
        Symbols,
        "Reuse a drawing",
        "Convert a drawing to a symbol to reuse it from the Library.",
        Key(C::ConvertToSymbol),
    ),
    tip(
        Effects,
        "Target wind by group",
        "In Force, pick the collision groups affected by the wind.",
        Keys(""),
    ),
    tip(
        Flipbook,
        "Reorder a rough cut",
        "Shift-drag a Flipbook thumbnail to move it with its timing.",
        Keys("Shift + Drag"),
    ),
    tip(
        Workspace,
        "Hide the panels",
        "Toggle stage-only view to hide the panels while drawing.",
        Key(C::StageOnly),
    ),
    tip(
        Drawing,
        "Pen corners and curves",
        "With the Pen, click for a corner or drag for a curve.",
        Key(C::ToolPen),
    ),
    tip(
        Editing,
        "Bend a straight line",
        "Drag a straight segment with Subselect to bend it.",
        Key(C::ToolSubselect),
    ),
    tip(
        Timeline,
        "Start with a clean frame",
        "Insert a blank keyframe to start a new drawing.",
        Key(C::InsertBlankKeyframe),
    ),
    tip(
        Animation,
        "Morph a drawing",
        "Create a shape tween between two drawings on one layer.",
        Key(C::ShapeTween),
    ),
    tip(
        Symbols,
        "Turn frames into a q0rg",
        "Select frames across layers, then right-click and choose Q0rgify.",
        Keys(""),
    ),
    tip(
        Effects,
        "Attach a lamp",
        "Select a hand and use Follows in Light to attach a lamp.",
        Keys(""),
    ),
    tip(
        Flipbook,
        "Sketch the next pose",
        "In Flipbook, press F6 to duplicate the current drawing.",
        Keys("F6"),
    ),
    tip(
        Workspace,
        "Preview one scene",
        "Use Fast preview to play just the current scene.",
        Key(C::FastPreviewScene),
    ),
    tip(
        Drawing,
        "Undo a Pen point",
        "With the Pen, press Backspace to undo the last point.",
        Keys("Backspace"),
    ),
    tip(
        Editing,
        "Pick a whole outline",
        "With Select, double-click a line to select connected lines.",
        Keys("Double-click"),
    ),
    tip(
        Timeline,
        "Hold a pose",
        "Insert a frame to hold a pose for one more frame.",
        Key(C::InsertFrame),
    ),
    tip(
        Animation,
        "Edit tween timing",
        "Select a tween and open Edit curve to adjust its timing.",
        Keys(""),
    ),
    tip(
        Symbols,
        "Copy nested symbols",
        "Duplicate Symbol also copies the symbols nested inside it.",
        Keys(""),
    ),
    tip(
        Effects,
        "Attach an emitter",
        "Use Follows in Particles to attach an emitter to an object.",
        Keys(""),
    ),
    tip(
        Flipbook,
        "Erase in Flipbook",
        "In Flipbook, drag with the right mouse button to erase.",
        Keys("Right-drag"),
    ),
    tip(
        Workspace,
        "Pan mid-drawing",
        "Hold Space and drag to pan without switching tools.",
        Keys("Space + Drag"),
    ),
    tip(
        Drawing,
        "Smooth a shaky line",
        "Choose Smooth in Pencil to soften shaky strokes.",
        Key(C::ToolPencil),
    ),
    tip(
        Editing,
        "Paste in place",
        "Use Paste in place to keep a drawing aligned across frames.",
        Key(C::PasteInPlace),
    ),
    tip(
        Timeline,
        "Scroll the timeline",
        "Hold Shift and scroll to move along the timeline.",
        Keys("Shift + Wheel"),
    ),
    tip(
        Animation,
        "Edit a frame range",
        "In Edit frames, drag the handles on the ruler to set the range.",
        Keys(""),
    ),
    tip(
        Symbols,
        "Make a symbol variant",
        "Use Make Variant in Properties to redraw a copy of a symbol.",
        Keys(""),
    ),
    tip(
        Effects,
        "Adjust a force",
        "Hold Ctrl and drag a force up or down to change its strength.",
        Keys("Ctrl + Drag"),
    ),
    tip(
        Flipbook,
        "Hold a Flipbook pose",
        "Right-click a Flipbook thumbnail and raise Hold to pause on it.",
        Keys(""),
    ),
    tip(
        Workspace,
        "Switch projects",
        "Cycle through open projects from the keyboard.",
        Key(C::NextTab),
    ),
    tip(
        Drawing,
        "Snap to 45° steps",
        "Hold Shift to snap a line to 45° steps.",
        Keys("Shift + Drag"),
    ),
    tip(
        Editing,
        "Sample a stroke color",
        "Hold Shift with the Eyedropper to sample a stroke color.",
        Keys("Shift + Click"),
    ),
    tip(
        Timeline,
        "Zoom the timeline",
        "Hold Ctrl and scroll to zoom around a frame on the timeline.",
        Keys("Ctrl + Wheel"),
    ),
    tip(
        Animation,
        "Hide onion skin lights",
        "Enable ‘no lights’ in onion skin to see poses in dark scenes.",
        Keys(""),
    ),
    tip(
        Symbols,
        "Slow down a loop",
        "Set a symbol’s speed to 0.5× in Properties for half speed.",
        Keys(""),
    ),
    tip(
        Effects,
        "Bake selected frames",
        "In Physics, use Selected frames to bake just the selected range.",
        Keys(""),
    ),
    tip(
        Flipbook,
        "Toggle ghost drawings",
        "In Flipbook, press O to show or hide the neighboring drawings.",
        Keys("O"),
    ),
    tip(
        Workspace,
        "Preview the whole movie",
        "Use Fast preview for all scenes to check transitions.",
        Key(C::FastPreview),
    ),
    tip(
        Drawing,
        "Straighten a stroke",
        "Choose Straighten in Pencil to tidy up nearly straight lines.",
        Key(C::ToolPencil),
    ),
    tip(
        Editing,
        "Cut without a gap",
        "Set the Knife gap to zero to split a shape without losing material.",
        Key(C::ToolKnife),
    ),
    tip(
        Timeline,
        "Resize layer names",
        "Drag the edge of the layer names to resize. Double-click to reset.",
        Keys(""),
    ),
    tip(
        Animation,
        "Link layers",
        "In Parenting view, drag a layer’s square onto its parent.",
        Keys(""),
    ),
    tip(
        Symbols,
        "Swap a symbol",
        "Select an instance and use Replace q0rg in Properties to swap it.",
        Keys(""),
    ),
    tip(
        Effects,
        "Add lamp flicker",
        "Adjust Flicker and Flicker speed in Light to animate a lamp.",
        Keys(""),
    ),
    tip(
        Flipbook,
        "Set Flipbook speed",
        "Drag the fps value during Flipbook playback to change the speed.",
        Keys(""),
    ),
    tip(
        Workspace,
        "Edit title bar buttons",
        "Click the sliders in the title bar to add your favorite actions.",
        Keys(""),
    ),
    tip(
        Drawing,
        "Draw a star",
        "Choose Star in the Polygon tool and set the number of points.",
        Key(C::ToolPolygon),
    ),
    tip(
        Editing,
        "Select with Lasso",
        "Draw a loop with Lasso to select the objects it touches or encloses.",
        Key(C::ToolLasso),
    ),
    tip(
        Timeline,
        "Jump to a frame",
        "Click the frame number and type the frame you want.",
        Keys(""),
    ),
    tip(
        Animation,
        "Step through a preview",
        "In Animation preview, step through frames with Left and Right.",
        Keys("Left / Right"),
    ),
    tip(
        Symbols,
        "Group a selection",
        "Group a selection to move all its pieces together.",
        Key(C::GroupSelection),
    ),
    tip(
        Effects,
        "Fill a shape with liquid",
        "In Physics, use a selected shape to fill a region with liquid.",
        Keys(""),
    ),
    tip(
        Flipbook,
        "Edit a Flipbook",
        "Choose Open in editor to keep editing your Flipbook animation.",
        Keys(""),
    ),
    tip(
        Workspace,
        "Reorder project tabs",
        "Drag the dotted grip on a project tab to reorder it.",
        Keys(""),
    ),
    tip(
        Drawing,
        "Finish a Pen path",
        "Press Enter to finish a Pen path or click its first point to close it.",
        Keys("Enter"),
    ),
    tip(
        Editing,
        "Move several points",
        "With Subselect, drag a box around points to move them together.",
        Key(C::ToolSubselect),
    ),
    tip(
        Timeline,
        "Copy a whole layer",
        "Right-click a layer to copy it with all its frames.",
        Keys(""),
    ),
    tip(
        Animation,
        "Reuse an easing curve",
        "Open Library in the tween easing controls to reuse a saved curve.",
        Keys(""),
    ),
    tip(
        Symbols,
        "Unpack a group",
        "Use Break apart on a group to edit its pieces separately.",
        Key(C::BreakApart),
    ),
    tip(
        Effects,
        "Bake a force tween",
        "Bake a tween in Force to edit its strength on individual frames.",
        Keys(""),
    ),
    tip(
        Flipbook,
        "Save a looping GIF",
        "Choose Save GIF in Flipbook to export a looping animation.",
        Keys(""),
    ),
    tip(
        Workspace,
        "Edit timeline controls",
        "Use the timeline toolbar menu to choose which controls stay visible.",
        Keys(""),
    ),
];
