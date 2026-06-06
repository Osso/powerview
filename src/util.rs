use base64::Engine;
use base64::engine::general_purpose::STANDARD;

/// Decode a base64-encoded resource name (shade/scene/room/hub names from the
/// Gen 2 hub API). Falls back to returning the raw input on invalid base64 or
/// non-UTF-8 payloads so we never lose information.
pub fn decode_name(b64: &str) -> String {
    match STANDARD.decode(b64) {
        Ok(bytes) => String::from_utf8(bytes).unwrap_or_else(|_| b64.to_string()),
        Err(_) => b64.to_string(),
    }
}

/// Convert a 0-100 percentage to a 0-65535 shade position.
/// 0% -> 0 (closed), 100% -> 65535 (fully open). Rounds to nearest.
pub fn percent_to_pos(p: u8) -> u16 {
    let p = (p.min(100)) as u32;
    ((p * 65535 + 50) / 100) as u16
}

/// Convert a 0-65535 shade position back to a 0-100 percentage.
/// 0 -> 0%, 65535 -> 100%. Rounds to nearest.
pub fn pos_to_percent(pos: u16) -> u8 {
    let pos = pos as u32;
    ((pos * 100 + 32767) / 65535) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_name_valid_base64() {
        // "U2hhZGVzIEh1Yg==" is base64 for "Shades Hub"
        assert_eq!(decode_name("U2hhZGVzIEh1Yg=="), "Shades Hub");
    }

    #[test]
    fn decode_name_invalid_base64_falls_back_to_raw() {
        assert_eq!(decode_name("not valid base64!!!"), "not valid base64!!!");
    }

    #[test]
    fn decode_name_empty() {
        assert_eq!(decode_name(""), "");
    }

    #[test]
    fn percent_to_pos_boundaries() {
        assert_eq!(percent_to_pos(0), 0);
        assert_eq!(percent_to_pos(100), 65535);
    }

    #[test]
    fn percent_to_pos_midpoint() {
        assert_eq!(percent_to_pos(50), 32768);
    }

    #[test]
    fn percent_to_pos_clamps_over_100() {
        assert_eq!(percent_to_pos(200), 65535);
    }

    #[test]
    fn pos_to_percent_boundaries() {
        assert_eq!(pos_to_percent(0), 0);
        assert_eq!(pos_to_percent(65535), 100);
    }

    #[test]
    fn pos_to_percent_midpoint() {
        assert_eq!(pos_to_percent(32768), 50);
        assert_eq!(pos_to_percent(32767), 50);
    }

    #[test]
    fn roundtrip_common_percentages() {
        for p in [0u8, 25, 50, 75, 100] {
            let pos = percent_to_pos(p);
            assert_eq!(pos_to_percent(pos), p, "roundtrip failed for {p}%");
        }
    }
}
