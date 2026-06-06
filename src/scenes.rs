use anyhow::{Context, Result};
use serde_json::Value;

use crate::ScenesCommand;
use crate::client::HubClient;
use crate::util::decode_name;

/// A scene as parsed from a `/api/scenes` `sceneData` entry.
#[derive(Debug, Clone, PartialEq)]
struct Scene {
    id: u64,
    name: String,
    room_id: u64,
    order: i64,
}

/// Dispatch a `scenes` subcommand.
///
/// `json` requests raw JSON output instead of formatted text.
pub fn run(client: &HubClient, cmd: &ScenesCommand, json: bool) -> Result<()> {
    match cmd {
        ScenesCommand::List => list(client, json),
        ScenesCommand::Activate(arg) => activate(client, arg.id, json),
    }
}

/// List all scenes as a table sorted by room then order.
fn list(client: &HubClient, json: bool) -> Result<()> {
    let body = client
        .get_json("/api/scenes")
        .context("failed to fetch /api/scenes")?;

    if json {
        println!("{}", serde_json::to_string_pretty(&body)?);
        return Ok(());
    }

    let scenes = parse_scenes(&body).context("failed to parse scenes from /api/scenes")?;
    print_scene_table(&scenes);
    Ok(())
}

/// Activate a scene and report how many shades it triggered.
fn activate(client: &HubClient, id: u32, json: bool) -> Result<()> {
    let path = format!("/api/scenes?sceneId={id}");
    let body = client
        .get_json(&path)
        .with_context(|| format!("failed to activate scene {id}"))?;

    if json {
        println!("{}", serde_json::to_string_pretty(&body)?);
        return Ok(());
    }

    let count = triggered_count(&body)
        .with_context(|| format!("activation response for scene {id} had no shade id array"))?;
    println!("Activated scene {id}: triggered {count} shade(s)");
    Ok(())
}

/// Parse the `sceneData` array into sorted `Scene` structs (room, then order).
fn parse_scenes(body: &Value) -> Result<Vec<Scene>> {
    let data = body
        .get("sceneData")
        .context("missing sceneData")?
        .as_array()
        .context("sceneData is not an array")?;

    let mut scenes = data.iter().map(parse_scene).collect::<Result<Vec<_>>>()?;
    scenes.sort_by_key(|s| (s.room_id, s.order, s.id));
    Ok(scenes)
}

/// Parse a single `sceneData` entry into a `Scene`.
fn parse_scene(entry: &Value) -> Result<Scene> {
    let id = entry
        .get("id")
        .and_then(Value::as_u64)
        .context("scene missing id")?;
    let name = entry
        .get("name")
        .and_then(Value::as_str)
        .map(decode_name)
        .with_context(|| format!("scene {id} missing name"))?;
    let room_id = entry
        .get("roomId")
        .and_then(Value::as_u64)
        .with_context(|| format!("scene {id} missing roomId"))?;
    // order is optional; default to 0 so absent fields don't panic.
    let order = entry.get("order").and_then(Value::as_i64).unwrap_or(0);
    Ok(Scene {
        id,
        name,
        room_id,
        order,
    })
}

/// Number of shades affected by an activation response. Accepts either
/// `shadeIds` or `sceneIds` as the array key (hub firmware varies).
fn triggered_count(body: &Value) -> Option<usize> {
    let arr = body
        .get("shadeIds")
        .or_else(|| body.get("sceneIds"))?
        .as_array()?;
    Some(arr.len())
}

/// Format a single scene as a table row.
fn format_scene_row(scene: &Scene) -> String {
    format!("{:<8} {:<32} {}", scene.id, scene.name, scene.room_id)
}

/// Print the scene table with a header.
fn print_scene_table(scenes: &[Scene]) {
    println!("{:<8} {:<32} {}", "ID", "NAME", "ROOM ID");
    for scene in scenes {
        println!("{}", format_scene_row(scene));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCENES: &str = include_str!("../tests/fixtures/scenes.json");

    fn fixture() -> Value {
        serde_json::from_str(SCENES).unwrap()
    }

    #[test]
    fn scene_count_matches_scene_ids() {
        let v = fixture();
        let id_count = v["sceneIds"].as_array().unwrap().len();
        let scenes = parse_scenes(&v).unwrap();
        assert_eq!(id_count, 7);
        assert_eq!(scenes.len(), id_count);
    }

    #[test]
    fn scene_names_decode_from_base64() {
        let v = fixture();
        let scenes = parse_scenes(&v).unwrap();
        let names: Vec<&str> = scenes.iter().map(|s| s.name.as_str()).collect();
        assert!(names.contains(&"Open Bedroom"));
        assert!(names.contains(&"Close All but Living Room"));
        assert!(names.contains(&"Early Morning"));
    }

    #[test]
    fn scenes_sorted_by_room_then_order() {
        let v = fixture();
        let scenes = parse_scenes(&v).unwrap();
        // Verify the (room_id, order, id) key is non-decreasing across the list.
        for pair in scenes.windows(2) {
            let a = (pair[0].room_id, pair[0].order, pair[0].id);
            let b = (pair[1].room_id, pair[1].order, pair[1].id);
            assert!(a <= b, "not sorted: {a:?} then {b:?}");
        }
        // Concrete: room 27867 entries appear in order 4,5,6.
        let room_27867: Vec<i64> = scenes
            .iter()
            .filter(|s| s.room_id == 27867)
            .map(|s| s.order)
            .collect();
        assert_eq!(room_27867, vec![4, 5, 6]);
    }

    #[test]
    fn parses_known_scene_fields() {
        let v = fixture();
        let scenes = parse_scenes(&v).unwrap();
        let open_bedroom = scenes.iter().find(|s| s.id == 63287).unwrap();
        assert_eq!(open_bedroom.name, "Open Bedroom");
        assert_eq!(open_bedroom.room_id, 56615);
        assert_eq!(open_bedroom.order, 2);
    }

    #[test]
    fn triggered_count_accepts_shade_ids() {
        let body = serde_json::json!({"shadeIds": [1, 2, 3]});
        assert_eq!(triggered_count(&body), Some(3));
    }

    #[test]
    fn triggered_count_accepts_scene_ids() {
        let body = serde_json::json!({"sceneIds": [10, 20]});
        assert_eq!(triggered_count(&body), Some(2));
    }

    #[test]
    fn triggered_count_missing_array_is_none() {
        let body = serde_json::json!({"foo": 1});
        assert_eq!(triggered_count(&body), None);
    }

    #[test]
    fn parse_scene_missing_id_errors() {
        let entry = serde_json::json!({"name": "QQ==", "roomId": 1});
        assert!(parse_scene(&entry).is_err());
    }

    #[test]
    fn parse_scene_missing_order_defaults_to_zero() {
        let entry = serde_json::json!({"id": 5, "name": "QQ==", "roomId": 1});
        let scene = parse_scene(&entry).unwrap();
        assert_eq!(scene.order, 0);
        assert_eq!(scene.name, "A");
    }
}
