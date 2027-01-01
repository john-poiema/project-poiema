//! Poiema Care two-plane update status reader for Poiema Home.
//!
//! Keeps OS updates (`bootc` / `rpm-ostree`) and application updates (Flatpak)
//! strictly independent:
//! - System plane: only a staged OS deployment sets `restart_needed = true`.
//! - Application plane: reflects system + user Flatpak update status without
//!   ever triggering a system restart prompt.

use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::flatpak::command_exists;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemPlaneState {
    UpToDate,
    RestartNeeded,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppsPlaneState {
    UpToDate,
    Checking,
    Deferred,
    Offline,
    Error,
    PendingFirstCheck,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CareStatus {
    pub system_state: SystemPlaneState,
    pub system_label: String,
    pub system_detail: String,
    pub restart_needed: bool,
    pub apps_state: AppsPlaneState,
    pub apps_label: String,
    pub apps_detail: String,
}

impl Default for CareStatus {
    fn default() -> Self {
        Self {
            system_state: SystemPlaneState::Unavailable,
            system_label: "System is protected".to_string(),
            system_detail: "Updates stage quietly in the background without surprise restarts."
                .to_string(),
            restart_needed: false,
            apps_state: AppsPlaneState::PendingFirstCheck,
            apps_label: "Automatic app updates enabled".to_string(),
            apps_detail: "Apps check for updates quietly in the background.".to_string(),
        }
    }
}

#[derive(Debug, Deserialize)]
struct CliCareOutput {
    system: CliSystemPlane,
    apps: CliAppsPlane,
}

#[derive(Debug, Deserialize)]
struct CliSystemPlane {
    state: String,
    restart_needed: bool,
    label: String,
    detail: String,
}

#[derive(Debug, Deserialize)]
struct CliAppsPlane {
    state: String,
    label: String,
    detail: String,
}

#[derive(Debug, Deserialize)]
struct FlatpakScopeState {
    status: String,
    #[serde(default)]
    message: String,
}

/// Parses JSON emitted by `poiema-care-status --json`.
pub fn parse_care_cli_json(raw: &str) -> Option<CareStatus> {
    let parsed: CliCareOutput = serde_json::from_str(raw).ok()?;
    let system_state = match parsed.system.state.as_str() {
        "restart_needed" => SystemPlaneState::RestartNeeded,
        "up_to_date" => SystemPlaneState::UpToDate,
        _ => SystemPlaneState::Unavailable,
    };
    let apps_state = match parsed.apps.state.as_str() {
        "up_to_date" => AppsPlaneState::UpToDate,
        "checking" => AppsPlaneState::Checking,
        "deferred" => AppsPlaneState::Deferred,
        "offline" => AppsPlaneState::Offline,
        "error" => AppsPlaneState::Error,
        _ => AppsPlaneState::PendingFirstCheck,
    };
    let restart_needed =
        parsed.system.restart_needed && system_state == SystemPlaneState::RestartNeeded;
    Some(CareStatus {
        system_state,
        system_label: parsed.system.label,
        system_detail: parsed.system.detail,
        restart_needed,
        apps_state,
        apps_label: parsed.apps.label,
        apps_detail: parsed.apps.detail,
    })
}

/// Parses a staged revision digest/checksum from `bootc status --json`.
pub fn parse_bootc_staged_revision(raw: &str) -> Option<String> {
    let val: serde_json::Value = serde_json::from_str(raw).ok()?;
    let staged = val.get("status")?.get("staged")?;
    if !staged.is_object() {
        return None;
    }
    if let Some(digest) = staged
        .get("image")
        .and_then(|img| img.get("imageDigest"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Some(digest.to_string());
    }
    staged
        .get("ostree")
        .and_then(|ost| ost.get("checksum"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Parses a staged deployment checksum from `rpm-ostree status --json`.
pub fn parse_rpm_ostree_staged_revision(raw: &str) -> Option<String> {
    let val: serde_json::Value = serde_json::from_str(raw).ok()?;
    let deployments = val.get("deployments")?.as_array()?;
    for dep in deployments {
        if dep.get("staged").and_then(|v| v.as_bool()) == Some(true) {
            if let Some(checksum) = dep
                .get("checksum")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                return Some(checksum.to_string());
            }
        }
    }
    None
}

fn read_scope_state(path: &Path) -> Option<FlatpakScopeState> {
    let content = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&content).ok()
}

fn combine_app_scopes(
    user_scope: Option<&FlatpakScopeState>,
    system_scope: Option<&FlatpakScopeState>,
) -> (AppsPlaneState, String, String) {
    let present: Vec<&FlatpakScopeState> = [user_scope, system_scope]
        .into_iter()
        .flatten()
        .collect();

    if present.is_empty() {
        return (
            AppsPlaneState::PendingFirstCheck,
            "Automatic app updates enabled".to_string(),
            "Apps check for updates quietly in the background.".to_string(),
        );
    }

    if present.iter().any(|s| s.status == "checking") {
        return (
            AppsPlaneState::Checking,
            "Checking for app updates…".to_string(),
            "Updating your apps quietly in the background.".to_string(),
        );
    }

    if let Some(err) = present.iter().find(|s| s.status == "error") {
        let detail = if err.message.trim().is_empty() {
            "Could not finish checking for app updates.".to_string()
        } else {
            err.message.clone()
        };
        return (
            AppsPlaneState::Error,
            "App update check needs attention".to_string(),
            detail,
        );
    }

    if let Some(off) = present.iter().find(|s| s.status == "offline") {
        let detail = if off.message.trim().is_empty() {
            "Connect to the internet to check for app updates.".to_string()
        } else {
            off.message.clone()
        };
        return (
            AppsPlaneState::Offline,
            "Offline — apps will update when connected".to_string(),
            detail,
        );
    }

    if let Some(def) = present
        .iter()
        .find(|s| s.status == "deferred_metered" || s.status == "deferred_battery")
    {
        let detail = if def.message.trim().is_empty() {
            "Paused to save data or battery.".to_string()
        } else {
            def.message.clone()
        };
        return (
            AppsPlaneState::Deferred,
            "App updates paused".to_string(),
            detail,
        );
    }

    if present
        .iter()
        .any(|s| s.status == "up_to_date" || s.status == "updated")
    {
        let detail = if present.iter().any(|s| s.status == "updated") {
            "Updated automatically in the background.".to_string()
        } else {
            "Checked automatically in the background.".to_string()
        };
        return (
            AppsPlaneState::UpToDate,
            "Apps are up to date".to_string(),
            detail,
        );
    }

    (
        AppsPlaneState::PendingFirstCheck,
        "Automatic app updates enabled".to_string(),
        "Apps check for updates quietly in the background.".to_string(),
    )
}

fn user_apps_state_path() -> Option<PathBuf> {
    if let Ok(override_path) = std::env::var("POIEMA_CARE_USER_STATE_FILE") {
        let trimmed = override_path.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    let base = std::env::var("XDG_STATE_HOME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var("HOME")
                .ok()
                .map(|h| PathBuf::from(h).join(".local/state"))
        })?;
    Some(base.join("poiema/care/apps-user.json"))
}

fn system_apps_state_path() -> PathBuf {
    if let Ok(override_path) = std::env::var("POIEMA_CARE_SYSTEM_STATE_FILE") {
        let trimmed = override_path.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    PathBuf::from("/var/lib/poiema/care/apps-system.json")
}

/// Inspects Poiema Care status across both independent planes.
/// Prefers `poiema-care-status --json` when installed, falling back to direct inspection.
pub fn load_care_status() -> CareStatus {
    if command_exists("poiema-care-status") {
        if let Ok(out) = Command::new("poiema-care-status").arg("--json").output() {
            if out.status.success() {
                let stdout = String::from_utf8_lossy(&out.stdout);
                if let Some(status) = parse_care_cli_json(&stdout) {
                    return status;
                }
            }
        }
    }

    // Fallback direct inspection when running outside the installed image
    let mut checked_os = false;
    let mut staged_rev: Option<String> = None;

    if command_exists("bootc") {
        if let Ok(out) = Command::new("bootc").args(["status", "--json"]).output() {
            if out.status.success() {
                checked_os = true;
                staged_rev = parse_bootc_staged_revision(&String::from_utf8_lossy(&out.stdout));
            }
        }
    }
    if staged_rev.is_none() && command_exists("rpm-ostree") {
        if let Ok(out) = Command::new("rpm-ostree")
            .args(["status", "--json"])
            .output()
        {
            if out.status.success() {
                checked_os = true;
                staged_rev =
                    parse_rpm_ostree_staged_revision(&String::from_utf8_lossy(&out.stdout));
            }
        }
    }

    let (system_state, system_label, system_detail, restart_needed) = if staged_rev.is_some() {
        (
            SystemPlaneState::RestartNeeded,
            "System restart needed".to_string(),
            "A system update is ready and will apply at your next restart.".to_string(),
            true,
        )
    } else if checked_os {
        (
            SystemPlaneState::UpToDate,
            "System is up to date".to_string(),
            "Updates stage quietly in the background without surprise restarts.".to_string(),
            false,
        )
    } else {
        (
            SystemPlaneState::Unavailable,
            "System is protected".to_string(),
            "Updates stage quietly in the background without surprise restarts.".to_string(),
            false,
        )
    };

    let usr = user_apps_state_path().and_then(|p| read_scope_state(&p));
    let sys = read_scope_state(&system_apps_state_path());
    let (apps_state, apps_label, apps_detail) = combine_app_scopes(usr.as_ref(), sys.as_ref());

    CareStatus {
        system_state,
        system_label,
        system_detail,
        restart_needed,
        apps_state,
        apps_label,
        apps_detail,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bootc_and_rpm_ostree_staged_deployments() {
        let bootc_staged = r#"{
            "status": {
                "booted": { "image": { "imageDigest": "sha256:old" } },
                "staged": { "image": { "imageDigest": "sha256:new123" } }
            }
        }"#;
        assert_eq!(
            parse_bootc_staged_revision(bootc_staged).as_deref(),
            Some("sha256:new123")
        );

        let bootc_clean = r#"{"status": {"staged": null}}"#;
        assert_eq!(parse_bootc_staged_revision(bootc_clean), None);

        let ostree_staged = r#"{
            "deployments": [
                {"staged": true, "checksum": "abc999"},
                {"booted": true, "checksum": "abc111"}
            ]
        }"#;
        assert_eq!(
            parse_rpm_ostree_staged_revision(ostree_staged).as_deref(),
            Some("abc999")
        );

        let ostree_clean = r#"{"deployments": [{"booted": true, "checksum": "abc111"}]}"#;
        assert_eq!(parse_rpm_ostree_staged_revision(ostree_clean), None);
    }

    #[test]
    fn combines_app_scopes_independently_of_system_restart() {
        let updated = FlatpakScopeState {
            status: "updated".to_string(),
            message: "Apps updated automatically.".to_string(),
        };
        let up_to_date = FlatpakScopeState {
            status: "up_to_date".to_string(),
            message: "Apps are up to date.".to_string(),
        };
        let (st, lbl, _) = combine_app_scopes(Some(&updated), Some(&up_to_date));
        assert_eq!(st, AppsPlaneState::UpToDate);
        assert_eq!(lbl, "Apps are up to date");

        let offline = FlatpakScopeState {
            status: "offline".to_string(),
            message: "Offline — apps will check automatically when connected.".to_string(),
        };
        let (st_off, _, _) = combine_app_scopes(Some(&offline), Some(&up_to_date));
        assert_eq!(st_off, AppsPlaneState::Offline);

        let err = FlatpakScopeState {
            status: "error".to_string(),
            message: "Remote unreachable.".to_string(),
        };
        let (st_err, _, detail) = combine_app_scopes(Some(&up_to_date), Some(&err));
        assert_eq!(st_err, AppsPlaneState::Error);
        assert_eq!(detail, "Remote unreachable.");
    }

    #[test]
    fn parses_care_cli_json_separating_apps_and_system_planes() {
        let sample = r#"{
            "system": {
                "state": "restart_needed",
                "restart_needed": true,
                "label": "System restart needed",
                "detail": "A system update is ready and will apply at your next restart."
            },
            "apps": {
                "state": "up_to_date",
                "label": "Apps are up to date",
                "detail": "Updated automatically in the background."
            }
        }"#;
        let care = parse_care_cli_json(sample).expect("parse care JSON");
        assert!(care.restart_needed);
        assert_eq!(care.system_state, SystemPlaneState::RestartNeeded);
        assert_eq!(care.system_label, "System restart needed");
        assert_eq!(care.apps_state, AppsPlaneState::UpToDate);
        assert_eq!(care.apps_label, "Apps are up to date");

        let no_restart = r#"{
            "system": {
                "state": "up_to_date",
                "restart_needed": false,
                "label": "System is up to date",
                "detail": "Updates stage quietly."
            },
            "apps": {
                "state": "up_to_date",
                "label": "Apps are up to date",
                "detail": "Updated automatically in the background."
            }
        }"#;
        let care2 = parse_care_cli_json(no_restart).expect("parse clean care JSON");
        assert!(!care2.restart_needed);
        assert_eq!(care2.system_state, SystemPlaneState::UpToDate);
        assert_eq!(care2.apps_state, AppsPlaneState::UpToDate);
    }
}
