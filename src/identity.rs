//! Build-time identity and platform metadata for Chaka Linux.

pub const DEFAULT_APP_ID: &str = "xyz.asumi.chaka";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn app_id() -> &'static str {
    match option_env!("CHAKA_BUNDLE_ID") {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                DEFAULT_APP_ID
            } else {
                trimmed
            }
        }
        None => DEFAULT_APP_ID,
    }
}

pub fn platform_token() -> &'static str {
    match std::env::consts::ARCH {
        "aarch64" => "linux-arm64",
        "x86_64" => "linux-amd64",
        _ => "linux",
    }
}

pub fn current_uid() -> u32 {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata("/proc/self")
        .map(|m| m.uid())
        .unwrap_or(1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_id_is_valid_reverse_dns() {
        let id = app_id();
        assert!(!id.is_empty());
        assert!(id.contains('.'));
        assert!(!id.contains(char::is_whitespace));
    }

    #[test]
    fn platform_token_is_linux_prefixed() {
        assert!(platform_token().starts_with("linux"));
    }
}
