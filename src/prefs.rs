//! Local JSON preferences with tri-state post-sign-in startup defaults.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::l10n::AppLanguage;
use crate::platform;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PreferencesData {
    pub language: String,
    pub launch_at_login: Option<bool>,
    pub silent_launch: Option<bool>,
    pub auto_install_updates: bool,
    pub dismissed_update_version: Option<String>,
    pub dismissed_announcements: Vec<String>,
}

impl Default for PreferencesData {
    fn default() -> Self {
        Self {
            language: "system".into(),
            launch_at_login: None,
            silent_launch: None,
            auto_install_updates: true,
            dismissed_update_version: None,
            dismissed_announcements: Vec::new(),
        }
    }
}

pub struct AppPreferences {
    path: PathBuf,
    pub data: PreferencesData,
}

impl AppPreferences {
    pub fn load_default() -> Self {
        Self::load_from(platform::config_dir().join("preferences.json"))
    }

    pub fn load_from(path: PathBuf) -> Self {
        let data = fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<PreferencesData>(&raw).ok())
            .unwrap_or_default();
        Self { path, data }
    }

    pub fn save(&self) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create prefs dir: {e}"))?;
        }
        let body = serde_json::to_string_pretty(&self.data).map_err(|e| e.to_string())?;
        fs::write(&self.path, body).map_err(|e| format!("write prefs: {e}"))
    }

    pub fn get_language(&self) -> AppLanguage {
        AppLanguage::from_wire(&self.data.language)
    }

    pub fn set_language(&mut self, lang: AppLanguage) {
        self.data.language = lang.to_wire().to_string();
        let _ = self.save();
    }

    pub fn is_launch_at_login_enabled(&self, has_bound_account: bool) -> bool {
        if !has_bound_account {
            return false;
        }
        self.data.launch_at_login.unwrap_or(false)
    }

    pub fn is_silent_launch_enabled(&self, has_bound_account: bool) -> bool {
        if !has_bound_account {
            return false;
        }
        self.data.silent_launch.unwrap_or(false)
    }

    pub fn has_explicit_launch_at_login(&self) -> bool {
        self.data.launch_at_login.is_some()
    }

    /// Enables startup defaults exactly once after sign-in when unset, while preserving explicit user toggles.
    pub fn enable_post_sign_in_defaults_if_unset(&mut self, allow_launch_at_login: bool) -> bool {
        let mut changed = false;
        if self.data.launch_at_login.is_none() && allow_launch_at_login {
            self.data.launch_at_login = Some(true);
            changed = true;
        }
        if self.data.silent_launch.is_none() {
            self.data.silent_launch = Some(true);
            changed = true;
        }
        if changed {
            let _ = self.save();
        }
        changed
    }

    pub fn mark_announcement_dismissed(&mut self, id: &str) {
        if !id.is_empty() && !self.data.dismissed_announcements.iter().any(|x| x == id) {
            self.data.dismissed_announcements.push(id.to_string());
            let _ = self.save();
        }
    }

    pub fn has_persisted_account(data_dir: &Path) -> bool {
        data_dir.join("account.json").is_file()
    }

    pub fn should_start_silently(args: &[String], silent_enabled: bool, has_bound_account: bool) -> bool {
        if !has_bound_account {
            return false;
        }
        if args.iter().any(|a| a.starts_with("chaka://") || a.starts_with("asumi://")) {
            return false;
        }
        args.iter().any(|a| a == "--silent") || silent_enabled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tri_state_post_sign_in_defaults_respect_explicit_opt_out() {
        let tmp = std::env::temp_dir().join(format!("chaka-linux-prefs-{}.json", std::process::id()));
        let _ = fs::remove_file(&tmp);

        let mut prefs = AppPreferences::load_from(tmp.clone());
        assert!(!prefs.is_launch_at_login_enabled(false));
        assert!(!prefs.is_silent_launch_enabled(false));

        // User explicitly disables launch at login before post-sign-in defaults apply.
        prefs.data.launch_at_login = Some(false);
        assert!(prefs.enable_post_sign_in_defaults_if_unset(true));
        assert_eq!(prefs.data.launch_at_login, Some(false));
        assert_eq!(prefs.data.silent_launch, Some(true));

        let reloaded = AppPreferences::load_from(tmp.clone());
        assert!(!reloaded.is_launch_at_login_enabled(true));
        assert!(reloaded.is_silent_launch_enabled(true));
        assert!(!AppPreferences::should_start_silently(&["--silent".into()], true, false));
        assert!(AppPreferences::should_start_silently(&[], true, true));
        assert!(!AppPreferences::should_start_silently(
            &["chaka://auth?token=x".into()],
            true,
            true
        ));

        let _ = fs::remove_file(&tmp);
    }
}
