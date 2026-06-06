use anyhow::{Context, Result};
use serde_json::Value;

use crate::RoomsCommand;
use crate::client::HubClient;
use crate::util::decode_name;

/// A room as parsed from a `/api/rooms` `roomData` entry.
#[derive(Debug, Clone, PartialEq)]
struct Room {
    id: u64,
    name: String,
    order: i64,
}

/// Dispatch a `rooms` subcommand.
///
/// `json` requests raw JSON output instead of formatted text.
pub fn run(client: &HubClient, cmd: &RoomsCommand, json: bool) -> Result<()> {
    match cmd {
        RoomsCommand::List => list(client, json),
    }
}

/// List all rooms as a table sorted by order.
fn list(client: &HubClient, json: bool) -> Result<()> {
    let body = client
        .get_json("/api/rooms")
        .context("failed to fetch /api/rooms")?;

    if json {
        println!("{}", serde_json::to_string_pretty(&body)?);
        return Ok(());
    }

    let rooms = parse_rooms(&body).context("failed to parse rooms from /api/rooms")?;
    print_room_table(&rooms);
    Ok(())
}

/// Parse the `roomData` array into sorted `Room` structs (by order, then id).
fn parse_rooms(body: &Value) -> Result<Vec<Room>> {
    let data = body
        .get("roomData")
        .context("missing roomData")?
        .as_array()
        .context("roomData is not an array")?;

    let mut rooms = data.iter().map(parse_room).collect::<Result<Vec<_>>>()?;
    rooms.sort_by_key(|r| (r.order, r.id));
    Ok(rooms)
}

/// Parse a single `roomData` entry into a `Room`.
fn parse_room(entry: &Value) -> Result<Room> {
    let id = entry
        .get("id")
        .and_then(Value::as_u64)
        .context("room missing id")?;
    let name = entry
        .get("name")
        .and_then(Value::as_str)
        .map(decode_name)
        .with_context(|| format!("room {id} missing name"))?;
    // order is optional; default to 0 so absent fields don't panic.
    let order = entry.get("order").and_then(Value::as_i64).unwrap_or(0);
    Ok(Room { id, name, order })
}

/// Format a single room as a table row.
fn format_room_row(room: &Room) -> String {
    format!("{:<8} {}", room.id, room.name)
}

/// Print the room table with a header.
fn print_room_table(rooms: &[Room]) {
    println!("{:<8} {}", "ID", "NAME");
    for room in rooms {
        println!("{}", format_room_row(room));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOMS: &str = include_str!("../tests/fixtures/rooms.json");

    fn fixture() -> Value {
        serde_json::from_str(ROOMS).unwrap()
    }

    #[test]
    fn room_count_matches_room_ids() {
        let v = fixture();
        let id_count = v["roomIds"].as_array().unwrap().len();
        let rooms = parse_rooms(&v).unwrap();
        assert_eq!(id_count, 10);
        assert_eq!(rooms.len(), id_count);
    }

    #[test]
    fn room_names_decode_from_base64() {
        let v = fixture();
        let rooms = parse_rooms(&v).unwrap();
        let names: Vec<&str> = rooms.iter().map(|r| r.name.as_str()).collect();
        assert!(names.contains(&"Master Bedroom"));
        assert!(names.contains(&"Living Room"));
        assert!(names.contains(&"Default Room"));
        assert!(names.contains(&"Repeaters"));
    }

    #[test]
    fn rooms_sorted_by_order() {
        let v = fixture();
        let rooms = parse_rooms(&v).unwrap();
        // order key is non-decreasing across the list.
        for pair in rooms.windows(2) {
            assert!(
                pair[0].order <= pair[1].order,
                "not sorted: {} then {}",
                pair[0].order,
                pair[1].order
            );
        }
        // Concrete: lowest order (0) is "Default Room", highest (9) is "Exercise Room".
        assert_eq!(rooms.first().unwrap().name, "Default Room");
        assert_eq!(rooms.first().unwrap().order, 0);
        assert_eq!(rooms.last().unwrap().name, "Exercise Room");
        assert_eq!(rooms.last().unwrap().order, 9);
    }

    #[test]
    fn parses_known_room_fields() {
        let v = fixture();
        let rooms = parse_rooms(&v).unwrap();
        let living = rooms.iter().find(|r| r.id == 27867).unwrap();
        assert_eq!(living.name, "Living Room");
        assert_eq!(living.order, 7);
    }

    #[test]
    fn parse_room_missing_id_errors() {
        let entry = serde_json::json!({"name": "QQ==", "order": 1});
        assert!(parse_room(&entry).is_err());
    }

    #[test]
    fn parse_room_missing_order_defaults_to_zero() {
        let entry = serde_json::json!({"id": 9, "name": "QQ=="});
        let room = parse_room(&entry).unwrap();
        assert_eq!(room.order, 0);
        assert_eq!(room.name, "A");
    }
}
