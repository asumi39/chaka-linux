//! ISO 3166-1 alpha-2 country code extraction and flag emoji conversion.

pub fn extract_iso_code(
    region_flag: Option<&str>,
    region: Option<&str>,
    node_name: &str,
) -> Option<String> {
    if let Some(flag) = region_flag {
        if let Some(code) = decode_flag_emoji(flag) {
            return Some(code);
        }
        if let Some(code) = normalize_code(flag) {
            return Some(code);
        }
    }
    if let Some(reg) = region {
        if let Some(code) = normalize_code(reg) {
            return Some(code);
        }
        if let Some(code) = decode_flag_emoji(reg) {
            return Some(code);
        }
    }
    if let Some(code) = decode_flag_emoji(node_name) {
        return Some(code);
    }
    let upper = node_name.trim().to_ascii_uppercase();
    let prefix: String = upper.chars().take(2).collect();
    if prefix.len() == 2 && prefix.chars().all(|c| c.is_ascii_uppercase()) {
        if let Some(rest) = upper.get(2..) {
            if rest.is_empty()
                || rest.starts_with('-')
                || rest.starts_with('_')
                || rest.starts_with(' ')
                || rest.starts_with("DR")
                || rest.starts_with("RS")
                || rest.starts_with("CF")
            {
                return Some(prefix);
            }
        }
    }
    None
}

pub fn iso_to_flag_emoji(code: &str) -> Option<String> {
    let norm = normalize_code(code)?;
    let bytes = norm.as_bytes();
    let c1 = char::from_u32(0x1F1E6 + (bytes[0] - b'A') as u32)?;
    let c2 = char::from_u32(0x1F1E6 + (bytes[1] - b'A') as u32)?;
    let mut out = String::with_capacity(8);
    out.push(c1);
    out.push(c2);
    Some(out)
}

fn normalize_code(raw: &str) -> Option<String> {
    let s = raw.trim().to_ascii_uppercase();
    if s.len() == 2 && s.bytes().all(|b| b.is_ascii_uppercase()) {
        Some(s)
    } else {
        None
    }
}

fn decode_flag_emoji(raw: &str) -> Option<String> {
    let mut chars = raw.chars().filter(|c| (0x1F1E6..=0x1F1FF).contains(&(*c as u32)));
    let a = chars.next()? as u32;
    let b = chars.next()? as u32;
    let mut out = String::with_capacity(2);
    out.push(char::from_u32(b'A' as u32 + (a - 0x1F1E6))?);
    out.push(char::from_u32(b'A' as u32 + (b - 0x1F1E6))?);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_flags_and_round_trips() {
        assert_eq!(
            extract_iso_code(Some("🇺🇸"), None, "US-HY2").as_deref(),
            Some("US")
        );
        assert_eq!(
            extract_iso_code(None, Some("jp"), "node").as_deref(),
            Some("JP")
        );
        assert_eq!(
            extract_iso_code(None, None, "🇯🇵DR-Hysteria2").as_deref(),
            Some("JP")
        );
        assert_eq!(iso_to_flag_emoji("jp").as_deref(), Some("🇯🇵"));
        assert_eq!(iso_to_flag_emoji("us").as_deref(), Some("🇺🇸"));
    }
}
