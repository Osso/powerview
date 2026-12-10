use anyhow::{Context, Result};
use serde_json::{Value, json};

use crate::ShadesCommand;
use crate::client::HubClient;
use crate::util::{decode_name, percent_to_pos, pos_to_percent};

/// A single shade position channel (the hub may report up to two).
#[derive(Debug, Clone, PartialEq, Eq)]
struct ShadePosition {
    pos_kind: u8,
    position: u16,
}

/// A shade parsed from the Gen 2 hub API.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Shade {
    id: u32,
    name: String,
    room_id: Option<u32>,
    battery_status: Option<u8>,
    battery_strength: Option<u32>,
    positions: Vec<ShadePosition>,
    firmware: Option<String>,
}

/// Dispatch a `shades` subcommand.
///
/// `json` requests raw JSON output instead of formatted text.
pub fn run(client: &HubClient, cmd: &ShadesCommand, json: bool) -> Result<()> {
    match cmd {
        ShadesCommand::List => list(client, json),
        ShadesCommand::Get(arg) => show(client, arg.id, false, json),
        ShadesCommand::Refresh(arg) => show(client, arg.id, true, json),
        ShadesCommand::Move { id, percent } => move_shade(client, *id, *percent, json),
        ShadesCommand::Open(arg) => move_shade(client, arg.id, 100, json),
        ShadesCommand::Close(arg) => move_shade(client, arg.id, 0, json),
    }
}

fn list(client: &HubClient, json: bool) -> Result<()> {
    let value = client.get_json("/api/shades")?;
    if json {
        print_pretty(&value)?;
        return Ok(());
    }

    let mut shades = parse_shade_list(&value)?;
    shades.sort_by(|a, b| a.name.cmp(&b.name));
    print!("{}", format_list_table(&shades));
    Ok(())
}

fn show(client: &HubClient, id: u32, refresh: bool, json: bool) -> Result<()> {
    let path = if refresh {
        format!("/api/shades/{id}?refresh=true")
    } else {
        format!("/api/shades/{id}")
    };
    let value = client.get_json(&path)?;
    if json {
        print_pretty(&value)?;
        return Ok(());
    }

    let shade = parse_single_shade(&value)?;
    print!("{}", format_detail(&shade));
    Ok(())
}

fn move_shade(client: &HubClient, id: u32, percent: u8, json: bool) -> Result<()> {
    let body = build_move_body(id, percent);
    let value = client.put_json(&format!("/api/shades/{id}"), &body)?;
    if json {
        print_pretty(&value)?;
        return Ok(());
    }

    let shade = parse_single_shade(&value)?;
    match shade.positions.first() {
        Some(p) => println!(
            "Shade {} ({}) moved to {}%",
            shade.id,
            shade.name,
            pos_to_percent(p.position)
        ),
        None => println!(
            "Shade {} ({}) moved (no position reported)",
            shade.id, shade.name
        ),
    }
    Ok(())
}

/// Build the PUT body that moves a shade to `percent` open on `posKind1`.
fn build_move_body(id: u32, percent: u8) -> Value {
    json!({
        "shade": {
            "id": id,
            "positions": {
                "posKind1": 1,
                "position1": percent_to_pos(percent),
            }
        }
    })
}

/// Parse the `GET /api/shades` envelope into a list of shades.
fn parse_shade_list(value: &Value) -> Result<Vec<Shade>> {
    let data = value
        .get("shadeData")
        .and_then(Value::as_array)
        .context("response missing `shadeData` array")?;
    data.iter().map(parse_shade).collect()
}

/// Parse the `GET /api/shades/{id}` (or PUT) envelope into a single shade.
fn parse_single_shade(value: &Value) -> Result<Shade> {
    let shade = value
        .get("shade")
        .context("response missing `shade` object")?;
    parse_shade(shade)
}

/// Parse one shade object (the inner record, not the envelope).
fn parse_shade(value: &Value) -> Result<Shade> {
    let id = u64_field(value, "id").context("shade missing `id`")? as u32;
    let name = value
        .get("name")
        .and_then(Value::as_str)
        .map(decode_name)
        .unwrap_or_default();
    let room_id = u64_field(value, "roomId").map(|v| v as u32);
    let battery_status = u64_field(value, "batteryStatus").map(|v| v as u8);
    let battery_strength = u64_field(value, "batteryStrength").map(|v| v as u32);
    let positions = parse_positions(value.get("positions"));
    let firmware = value.get("firmware").map(format_firmware);

    Ok(Shade {
        id,
        name,
        room_id,
        battery_status,
        battery_strength,
        positions,
        firmware,
    })
}

/// Read an unsigned integer field from a JSON object.
fn u64_field(value: &Value, key: &str) -> Option<u64> {
    value.get(key).and_then(Value::as_u64)
}

/// Parse the optional `positions` object into 0..2 position channels.
fn parse_positions(value: Option<&Value>) -> Vec<ShadePosition> {
    let Some(obj) = value else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for n in [1u8, 2u8] {
        let kind = obj.get(format!("posKind{n}")).and_then(Value::as_u64);
        let pos = obj.get(format!("position{n}")).and_then(Value::as_u64);
        if let (Some(kind), Some(pos)) = (kind, pos) {
            out.push(ShadePosition {
                pos_kind: kind as u8,
                position: pos.min(u16::MAX as u64) as u16,
            });
        }
    }
    out
}

/// Format a `firmware` object as "rev.subRev.build".
fn format_firmware(value: &Value) -> String {
    let part = |k: &str| value.get(k).and_then(Value::as_u64).unwrap_or(0);
    format!(
        "{}.{}.{}",
        part("revision"),
        part("subRevision"),
        part("build")
    )
}

/// Map a hub battery status code to a human-readable word.
fn battery_word(status: Option<u8>) -> &'static str {
    match status {
        Some(0) => "unavailable",
        Some(1) => "low",
        Some(2) => "medium",
        Some(3) => "high",
        Some(4) => "plugged-in",
        Some(_) => "unknown",
        None => "-",
    }
}

/// The percentage open of the primary (posKind1) channel, if present.
fn primary_percent(shade: &Shade) -> Option<u8> {
    shade.positions.first().map(|p| pos_to_percent(p.position))
}

/// Render the `list` table (header + one row per shade).
fn format_list_table(shades: &[Shade]) -> String {
    let mut rows = vec![[
        "ID".to_string(),
        "NAME".to_string(),
        "ROOM ID".to_string(),
        "POS%".to_string(),
        "BATTERY".to_string(),
    ]];
    for s in shades {
        rows.push(format_list_row(s));
    }
    render_table(&rows)
}

/// Render a single shade as a list row.
fn format_list_row(shade: &Shade) -> [String; 5] {
    [
        shade.id.to_string(),
        shade.name.clone(),
        or_dash(shade.room_id),
        or_dash(primary_percent(shade)),
        battery_word(shade.battery_status).to_string(),
    ]
}

/// Render rows as a left-aligned, space-padded table.
fn render_table(rows: &[[String; 5]]) -> String {
    let mut widths = [0usize; 5];
    for row in rows {
        for (i, cell) in row.iter().enumerate() {
            widths[i] = widths[i].max(cell.chars().count());
        }
    }
    let mut out = String::new();
    for row in rows {
        let mut line = String::new();
        for (i, cell) in row.iter().enumerate() {
            if i + 1 < row.len() {
                line.push_str(&format!("{:<width$}  ", cell, width = widths[i]));
            } else {
                line.push_str(cell);
            }
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

/// Render the multi-line `get`/`refresh` detail view.
fn format_detail(shade: &Shade) -> String {
    let mut out = String::new();
    out.push_str(&format!("ID:       {}\n", shade.id));
    out.push_str(&format!("Name:     {}\n", shade.name));
    out.push_str(&format!("Room ID:  {}\n", or_dash(shade.room_id)));
    out.push_str(&format!(
        "Battery:  {} (strength {})\n",
        battery_word(shade.battery_status),
        or_dash(shade.battery_strength)
    ));
    out.push_str(&format_position_lines(&shade.positions));
    out.push_str(&format!(
        "Firmware: {}\n",
        shade.firmware.as_deref().unwrap_or("-")
    ));
    out
}

/// Render an optional value, or `-` when it is absent.
fn or_dash<T: ToString>(value: Option<T>) -> String {
    value
        .map(|v| v.to_string())
        .unwrap_or_else(|| "-".to_string())
}

/// Render one `Position:` line per channel, or `Position: -` when there are none.
fn format_position_lines(positions: &[ShadePosition]) -> String {
    if positions.is_empty() {
        return "Position: -\n".to_string();
    }
    positions
        .iter()
        .map(|p| {
            format!(
                "Position: posKind{} = {}% (raw {})\n",
                p.pos_kind,
                pos_to_percent(p.position),
                p.position
            )
        })
        .collect()
}

/// Pretty-print a JSON value to stdout.
fn print_pretty(value: &Value) -> Result<()> {
    println!(
        "{}",
        serde_json::to_string_pretty(value).context("failed to serialize JSON")?
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../tests/fixtures/shades.json");

    fn parsed_fixture() -> Value {
        serde_json::from_str(FIXTURE).expect("fixture is valid JSON")
    }

    #[test]
    fn shade_count_matches_shade_ids() {
        let value = parsed_fixture();
        let ids = value["shadeIds"].as_array().unwrap();
        let shades = parse_shade_list(&value).unwrap();
        assert_eq!(ids.len(), 11);
        assert_eq!(shades.len(), ids.len());
    }

    #[test]
    fn names_decode_to_readable_utf8() {
        let shades = parse_shade_list(&parsed_fixture()).unwrap();
        let by_id = |id: u32| shades.iter().find(|s| s.id == id).unwrap();
        assert_eq!(by_id(37238).name, "Guest Bedroom 1");
        assert_eq!(by_id(63172).name, "Skilift 1");
        assert_eq!(by_id(37056).name, "Dining 1");
        assert_eq!(by_id(49695).name, "Living Room 1");
    }

    #[test]
    fn position_to_percent_for_known_shades() {
        let shades = parse_shade_list(&parsed_fixture()).unwrap();
        let by_id = |id: u32| shades.iter().find(|s| s.id == id).unwrap();

        // 37238 "Guest Bedroom 1" is fully closed (position1 == 0).
        assert_eq!(primary_percent(by_id(37238)), Some(0));
        // 63172 "Skilift 1" is fully open (position1 == 65535).
        assert_eq!(primary_percent(by_id(63172)), Some(100));
    }

    #[test]
    fn battery_status_mapping_from_fixture() {
        let shades = parse_shade_list(&parsed_fixture()).unwrap();
        let by_id = |id: u32| shades.iter().find(|s| s.id == id).unwrap();

        // 37238: batteryStatus 0 -> unavailable
        assert_eq!(battery_word(by_id(37238).battery_status), "unavailable");
        // 20793: batteryStatus 1 -> low, strength 44
        assert_eq!(battery_word(by_id(20793).battery_status), "low");
        assert_eq!(by_id(20793).battery_strength, Some(44));
        // 37056: batteryStatus 3 -> high, strength 153
        assert_eq!(battery_word(by_id(37056).battery_status), "high");
        assert_eq!(by_id(37056).battery_strength, Some(153));
    }

    #[test]
    fn firmware_parsed_for_known_shade() {
        let shades = parse_shade_list(&parsed_fixture()).unwrap();
        let shade = shades.iter().find(|s| s.id == 37056).unwrap();
        assert_eq!(shade.firmware.as_deref(), Some("2.1.2813"));
    }

    #[test]
    fn move_body_construction() {
        // 100% -> 65535 (fully open).
        let body = build_move_body(2243, 100);
        assert_eq!(
            body,
            json!({
                "shade": {
                    "id": 2243,
                    "positions": { "posKind1": 1, "position1": 65535 }
                }
            })
        );

        // 0% -> 0 (closed).
        let closed = build_move_body(2243, 0);
        assert_eq!(closed["shade"]["positions"]["position1"], json!(0));

        // 50% -> 32768.
        let half = build_move_body(2243, 50);
        assert_eq!(half["shade"]["positions"]["position1"], json!(32768));
    }

    #[test]
    fn parse_single_shade_envelope() {
        let value = json!({
            "shade": {
                "id": 99,
                "name": "RGluaW5nIDE=",
                "roomId": 7,
                "batteryStatus": 3,
                "batteryStrength": 100,
                "positions": { "posKind1": 1, "position1": 65535 },
                "firmware": { "revision": 2, "subRevision": 1, "build": 2813 }
            }
        });
        let shade = parse_single_shade(&value).unwrap();
        assert_eq!(shade.id, 99);
        assert_eq!(shade.name, "Dining 1");
        assert_eq!(primary_percent(&shade), Some(100));
    }

    #[test]
    fn parse_shade_tolerates_missing_positions() {
        let value = json!({ "id": 5, "name": "RGluaW5nIDE=" });
        let shade = parse_shade(&value).unwrap();
        assert!(shade.positions.is_empty());
        assert_eq!(primary_percent(&shade), None);
    }

    #[test]
    fn parse_positions_reads_second_channel() {
        let value = json!({
            "posKind1": 1, "position1": 0,
            "posKind2": 3, "position2": 65535
        });
        let positions = parse_positions(Some(&value));
        assert_eq!(positions.len(), 2);
        assert_eq!(positions[1].pos_kind, 3);
        assert_eq!(positions[1].position, 65535);
    }

    #[test]
    fn list_table_is_sorted_by_name_and_has_header() {
        let mut shades = parse_shade_list(&parsed_fixture()).unwrap();
        shades.sort_by(|a, b| a.name.cmp(&b.name));
        let table = format_list_table(&shades);
        let mut lines = table.lines();
        assert!(lines.next().unwrap().starts_with("ID"));
        // First data row, sorted by name, is "Dining 1".
        assert!(lines.next().unwrap().contains("Dining 1"));
    }
}
