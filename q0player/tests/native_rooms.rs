use q0player::{AppGlobals, Player};
use q0s_format::v2::{Layer, ProjectMeta, ProjectV2, Q0rg, Rgba};
use std::fs;

fn room(name: &str, source: &str) -> Vec<u8> {
    let project = ProjectV2 {
        meta: ProjectMeta {
            name: name.into(),
            fps: 24,
            stage_width: 80,
            stage_height: 60,
            background_color: Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            },
            entry_q0rg_id: 1,
        },
        assets: vec![],
        asset_names: Default::default(),
        asset_appearances: Default::default(),
        layer_metadata: Default::default(),
        audio_clips: vec![],
        runtime: Default::default(),
        q0rgs: vec![Q0rg {
            q0rg_id: 1,
            name: "stage".into(),
            frame_count: 2,
            script: source.into(),
            layers: vec![Layer {
                layer_id: 1,
                timeline_frame_count: None,
                name: "logic".into(),
                explicit_keyframes: vec![0],
                placements: vec![],
            }],
        }],
    };
    q0s_format::write_q0s_v2(&project).unwrap()
}

#[test]
fn room_transition_checkpoint_restart_and_integrity() {
    let folder = std::env::temp_dir().join(format!("q0player-rooms-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let a = room(
        "a",
        r#"import q0.scene
import q0.mouse
import q0.data
import q0.input
game.clicks = 0
mouse.hand = true
pb func hover target {
  mouse.hand = mouse.inside
}
listen mouse.move hover
pb func moveOn key {
  game.clicks = game.clicks + 1
  q0data.set("keys", 11, 42)
  q0scene.switch! "b"
}
listen key.down moveOn
"#,
    );
    let b = room(
        "b",
        r#"import q0.app
import q0.input
import q0.data
game.items = q0data.get("keys", 11)
pb func act key {
  if key == "s" {
    game.clicks = 48
    q0data.set("keys", 11, 7)
    q0app.checkpoint! 3
  }
  if key == "r" {
    q0app.restore! 3
  }
  if key == "n" {
    q0app.newgame!
  }
}
listen key.down act
"#,
    );
    fs::write(folder.join("a.q0s"), &a).unwrap();
    fs::write(folder.join("b.q0s"), &b).unwrap();
    let hashes = [
        ("a".into(), q0qir::checksum(&a)),
        ("b".into(), q0qir::checksum(&b)),
    ]
    .into_iter()
    .collect();
    let mut p = Player::from_qir_rooms(
        &a,
        &folder,
        &hashes,
        AppGlobals {
            packaged: true,
            ..Default::default()
        },
    )
    .unwrap();
    let read = |p: &Player, k: &str| p.script_value(k).unwrap().display_lossy();
    assert!(!p.is_hovering_clickable());
    p.dispatch_pointer_event("mouse.move", 30., 25., true, 0., 0.);
    assert!(
        p.is_hovering_clickable(),
        "{:?}",
        p.initial_script_warning()
    );
    p.dispatch_key_event("space", true);
    assert_eq!(p.active_scene_alias(), Some("b"));
    assert!(!p.is_hovering_clickable());
    assert_eq!(read(&p, "room.previous"), "a");
    assert_eq!(read(&p, "game.items"), "42");
    p.dispatch_key_event("s", true);
    assert_eq!(read(&p, "game.clicks"), "48");
    p.dispatch_key_event("r", true);
    assert_eq!(read(&p, "game.clicks"), "1");
    assert_eq!(read(&p, "game.items"), "42");
    assert_eq!(read(&p, "room.previous"), "a");
    p.dispatch_key_event("n", true);
    assert_eq!(p.active_scene_alias(), Some("a"));
    assert_eq!(read(&p, "game.clicks"), "0");
    fs::write(folder.join("b.q0s"), &a).unwrap();
    p.dispatch_key_event("space", true);
    assert_eq!(p.active_scene_alias(), Some("a"));
    assert!(p.initial_script_warning().is_some());
    for file in ["a.q0s", "b.q0s"] {
        fs::remove_file(folder.join(file)).unwrap();
    }
    fs::remove_dir(folder).unwrap();
}
