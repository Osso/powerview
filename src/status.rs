use anyhow::{Context, Result};
use serde_json::Value;

use crate::client::HubClient;
use crate::util::decode_name;

/// Show hub status: name, firmware version, and (optionally) raw JSON.
///
/// Fetches `/api/fwversion` and `/api/userdata`. With `json`, dumps both raw
/// responses; otherwise prints the decoded hub name and the firmware version
/// formatted as `revision.subRevision.build`.
pub fn run(client: &HubClient, json: bool) -> Result<()> {
    let fwversion = client
        .get_json("/api/fwversion")
        .context("failed to fetch /api/fwversion")?;
    let userdata = client
        .get_json("/api/userdata")
        .context("failed to fetch /api/userdata")?;

    if json {
        let combined = serde_json::json!({
            "fwversion": fwversion,
            "userdata": userdata,
        });
        println!("{}", serde_json::to_string_pretty(&combined)?);
        return Ok(());
    }

    let hub_name = hub_name(&userdata).unwrap_or_else(|| "<unknown>".to_string());
    let version = firmware_version(&fwversion).unwrap_or_else(|| "<unknown>".to_string());

    println!("Hub:      {hub_name}");
    println!("Firmware: {version}");
    Ok(())
}

/// Extract and base64-decode the hub name from a `/api/userdata` response.
fn hub_name(userdata: &Value) -> Option<String> {
    userdata
        .get("userData")?
        .get("hubName")?
        .as_str()
        .map(decode_name)
}

/// Format the main-processor firmware version as `revision.subRevision.build`.
fn firmware_version(fwversion: &Value) -> Option<String> {
    let mp = fwversion.get("firmware")?.get("mainProcessor")?;
    let revision = mp.get("revision")?.as_u64()?;
    let sub = mp.get("subRevision")?.as_u64()?;
    let build = mp.get("build")?.as_u64()?;
    Some(format!("{revision}.{sub}.{build}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FWVERSION: &str = include_str!("../tests/fixtures/fwversion.json");
    const USERDATA: &str = include_str!("../tests/fixtures/userdata.json");

    #[test]
    fn parses_firmware_version_from_fixture() {
        let v: Value = serde_json::from_str(FWVERSION).unwrap();
        assert_eq!(firmware_version(&v).as_deref(), Some("2.0.1056"));
    }

    #[test]
    fn parses_hub_name_from_fixture() {
        let v: Value = serde_json::from_str(USERDATA).unwrap();
        assert_eq!(hub_name(&v).as_deref(), Some("Shades Hub"));
    }

    #[test]
    fn missing_fields_return_none() {
        let empty = serde_json::json!({});
        assert!(firmware_version(&empty).is_none());
        assert!(hub_name(&empty).is_none());
    }
}
