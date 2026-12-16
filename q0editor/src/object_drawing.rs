//! A drawing object is a private one-frame group. The parent only sees a
//! display object, so even later merge drawing, cuts and erasing cannot
//! reach its paths. Editing in place exposes ordinary editable vectors.

use q0s_format::v2::{
    Asset, Layer, Path, Placement, Q0rg, Rgba, Stroke, Target, Transform2D, Tween, Vec2,
    VectorAsset, VectorMaterial,
};

use crate::app::EditorApp;
use crate::state::{LayerPatch, Selection};

pub(crate) const HINT: &str = "Keep each stroke or shape separate. Double-click with Select to edit it. Use Break Apart for raw artwork.";
pub(crate) const EDIT_HINT: &str =
    "Strokes merge inside this drawing object. Exit to draw separate objects.";

/// In-place edits work on the object's own geometry. Leaving it restores
/// the user's mode without changing their saved preference.
pub(crate) fn editing(app: &EditorApp) -> bool {
    app.state
        .project
        .q0rgs
        .iter()
        .find(|q| q.q0rg_id == app.session.current_q0rg_id)
        .is_some_and(crate::graphics::is_drawing_object)
}

pub(crate) fn enabled(app: &EditorApp) -> bool {
    app.settings.aids.object_drawing && !editing(app)
}

pub(crate) fn commit(
    app: &mut EditorApp,
    paths: Vec<Path>,
    fill: Option<Rgba>,
    stroke: Option<Stroke>,
    material: Option<VectorMaterial>,
) {
    let q0rg_id = app.session.current_q0rg_id;
    let layer_id = app.session.current_layer_id;
    let frame = app.session.current_frame;
    let project = &mut app.state.project;
    let mut vector = VectorAsset {
        asset_id: 0,
        paths,
        fill,
        stroke,
    };
    let Some((min, _)) = crate::paint::vector_bounds(&vector) else {
        return;
    };
    let Some(object_id) = project
        .q0rgs
        .iter()
        .map(|q| q.q0rg_id)
        .max()
        .and_then(|id| id.checked_add(1))
    else {
        app.session.status = "No more drawing object IDs available".into();
        return;
    };
    if project.assets.iter().any(|asset| asset.id() == u16::MAX) {
        app.session.status = "No more drawing asset IDs available".into();
        return;
    }

    let Some(mut patch) = LayerPatch::capture_layers(project, &[(q0rg_id, layer_id)]) else {
        return;
    };
    let first_new_asset = project.assets.len();
    if crate::tools::materialize_layer_keyframe_for_edit(project, q0rg_id, layer_id, frame)
        .is_none()
    {
        return;
    }
    // Materializing an in-between frame can itself allocate shape assets.
    let asset_id = crate::tools::next_asset_id_pub(project);
    vector.asset_id = asset_id;
    let origin = Vec2::new(min.x.floor(), min.y.floor());
    crate::selection_edit::translate_vector(&mut vector, Vec2::new(-origin.x, -origin.y));
    project.assets.push(Asset::Vector(vector));
    if let Some(material) = material {
        let mut appearance = crate::tools::plain_appearance();
        appearance.material = material;
        project.asset_appearances.insert(asset_id, appearance);
    }
    for asset in &project.assets[first_new_asset..] {
        patch.record_new_asset(asset.id());
    }
    project.q0rgs.push(Q0rg {
        q0rg_id: object_id,
        name: crate::graphics::drawing_object_name(object_id),
        frame_count: 1,
        script: String::new(),
        layers: vec![Layer {
            layer_id: 1,
            timeline_frame_count: None,
            name: "Drawing".into(),
            explicit_keyframes: Vec::new(),
            placements: vec![Placement {
                instance_id: 0,
                frame: 0,
                target: Target::Asset(asset_id),
                pivot: None,
                transform: Transform2D::IDENTITY,
                tween: Tween::None,
                fx: Default::default(),
            }],
        }],
    });
    patch.drawing_objects.push((object_id, None));
    let layer = project
        .q0rgs
        .iter_mut()
        .find(|q| q.q0rg_id == q0rg_id)
        .and_then(|q| q.layers.iter_mut().find(|l| l.layer_id == layer_id))
        .expect("materialized drawing layer");
    let index = layer.placements.len();
    layer.push_placement(Placement {
        instance_id: 0,
        frame,
        target: Target::Q0rg(object_id),
        pivot: None,
        transform: Transform2D {
            tx: origin.x,
            ty: origin.y,
            ..Transform2D::IDENTITY
        },
        tween: Tween::None,
        fx: Default::default(),
    });
    app.history
        .push_layer_patch_with_pivot(patch, Some(app.session.history_pivot_state()));
    app.state.mark_dirty();
    app.textures.invalidate_asset(asset_id);
    app.session.selection = Selection::None;
    crate::tools::finish_drawing(app, Some(index));
    app.session.status = "Drawing object created".into();
}
