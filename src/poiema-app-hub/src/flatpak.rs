//! Lightweight, crash-safe Flatpak and native app operations.
//!
//! Uses the `flatpak` CLI with `--user` scope so everyday users on immutable
//! Fedora Atomic never face administrator password prompts or system breakage.

use std::collections::HashMap;
use std::path::Path;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallScope {
    User,
    System,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledFlatpak {
    pub app_id: String,
    pub name: String,
    pub scope: InstallScope,
}

/// Checks whether a binary exists on `PATH`.
pub fn command_exists(name: &str) -> bool {
    if name.contains('/') {
        return Path::new(name).is_file();
    }
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return true;
        }
    }
    false
}

pub fn has_flatpak() -> bool {
    command_exists("flatpak")
}

/// Parses `flatpak list --app --columns=application,name,installation` output.
pub fn parse_flatpak_list(stdout: &str) -> HashMap<String, InstalledFlatpak> {
    let mut map: HashMap<String, InstalledFlatpak> = HashMap::new();
    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let parts: Vec<&str> = trimmed.split('\t').collect();
        let app_id = parts.first().copied().unwrap_or("").trim();
        if app_id.is_empty() {
            continue;
        }
        let name = parts
            .get(1)
            .copied()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(app_id);
        let scope_str = parts.get(2).copied().unwrap_or("user").trim().to_lowercase();
        let scope = if scope_str.contains("system") {
            InstallScope::System
        } else {
            InstallScope::User
        };

        // Prefer User scope if installed in both so uninstall works cleanly.
        let replace = match map.get(app_id) {
            None => true,
            Some(existing) => existing.scope == InstallScope::System && scope == InstallScope::User,
        };
        if replace {
            map.insert(
                app_id.to_string(),
                InstalledFlatpak {
                    app_id: app_id.to_string(),
                    name: name.to_string(),
                    scope,
                },
            );
        }
    }
    map
}

/// Lists all installed Flatpak desktop apps (both user and system installations).
pub fn list_installed_flatpaks() -> HashMap<String, InstalledFlatpak> {
    if !has_flatpak() {
        return HashMap::new();
    }
    let output = Command::new("flatpak")
        .args(["list", "--app", "--columns=application,name,installation"])
        .output();

    match output {
        Ok(out) if out.status.success() => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            parse_flatpak_list(&stdout)
        }
        _ => HashMap::new(),
    }
}

/// Ensures Flathub is configured in the user's Flatpak remotes so installs work out of the box.
pub fn ensure_flathub_remote() -> Result<(), String> {
    if !has_flatpak() {
        return Err("Flatpak is not available on this computer.".to_string());
    }
    let out = Command::new("flatpak")
        .args([
            "remote-add",
            "--user",
            "--if-not-exists",
            "flathub",
            "https://dl.flathub.org/repo/flathub.flatpakrepo",
        ])
        .output()
        .map_err(|e| friendly_error(&e.to_string()))?;

    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr);
        Err(friendly_error(&stderr))
    }
}

/// Installs an app from Flathub into `--user` scope (no password required).
pub fn install_flatpak(app_id: &str) -> Result<(), String> {
    ensure_flathub_remote()?;

    let out = Command::new("flatpak")
        .args([
            "install",
            "--user",
            "--noninteractive",
            "-y",
            "flathub",
            app_id,
        ])
        .output()
        .map_err(|e| friendly_error(&e.to_string()))?;

    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        let combined = if stderr.trim().is_empty() {
            stdout.to_string()
        } else {
            stderr.to_string()
        };
        Err(friendly_error(&combined))
    }
}

/// Removes a Flatpak app cleanly.
pub fn uninstall_flatpak(app_id: &str, scope: &InstallScope) -> Result<(), String> {
    if !has_flatpak() {
        return Err("Flatpak is not available on this computer.".to_string());
    }
    let scope_flag = match scope {
        InstallScope::User => "--user",
        InstallScope::System => "--system",
    };

    let out = Command::new("flatpak")
        .args(["uninstall", scope_flag, "--noninteractive", "-y", app_id])
        .output()
        .map_err(|e| friendly_error(&e.to_string()))?;

    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr);
        Err(friendly_error(&stderr))
    }
}

/// Updates all user-installed Flatpak apps quietly.
/// Prefers `poiema-flatpak-update --user --force --json` so manual checks and
/// background timer checks share the exact same Poiema Care status file.
pub fn update_user_flatpaks() -> Result<String, String> {
    if command_exists("poiema-flatpak-update") {
        if let Ok(out) = Command::new("poiema-flatpak-update")
            .args(["--user", "--force", "--json"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let parsed_msg = serde_json::from_str::<serde_json::Value>(&stdout)
                .ok()
                .and_then(|v| v.get("message").and_then(|m| m.as_str()).map(str::to_string));

            if out.status.success() {
                return Ok(parsed_msg
                    .unwrap_or_else(|| "All of your apps are already up to date.".to_string()));
            }
            let err_msg = parsed_msg.unwrap_or_else(|| {
                let stderr = String::from_utf8_lossy(&out.stderr);
                friendly_error(&stderr)
            });
            return Err(err_msg);
        }
    }

    if !has_flatpak() {
        return Err("Flatpak is not available on this computer.".to_string());
    }
    let out = Command::new("flatpak")
        .args(["update", "--user", "--noninteractive", "-y"])
        .output()
        .map_err(|e| friendly_error(&e.to_string()))?;

    if out.status.success() {
        let stdout = String::from_utf8_lossy(&out.stdout);
        if stdout.to_lowercase().contains("nothing to do") || stdout.trim().is_empty() {
            Ok("All of your apps are already up to date.".to_string())
        } else {
            Ok("Your apps have been updated cleanly.".to_string())
        }
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr);
        Err(friendly_error(&stderr))
    }
}

/// Launches a Flatpak app in a detached process.
pub fn launch_flatpak(app_id: &str) -> Result<(), String> {
    Command::new("flatpak")
        .args(["run", app_id])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not open app: {e}"))
}

/// Launches any native command in a detached process.
pub fn launch_command(program: &str, args: &[&str]) -> Result<(), String> {
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not open {program}: {e}"))
}

/// Translates raw Flatpak/network errors into calm, plain-English explanations.
pub fn friendly_error(raw: &str) -> String {
    let lower = raw.to_lowercase();
    if lower.contains("could not resolve")
        || lower.contains("temporary failure in name resolution")
        || lower.contains("unable to load summary")
        || lower.contains("network is unreachable")
        || lower.contains("connection timed out")
        || lower.contains("failed to connect")
    {
        return "Could not connect to the internet. Please check your Wi-Fi or network cable and try again.".to_string();
    }
    if lower.contains("no space left") || lower.contains("not enough disk") {
        return "Your computer is running low on storage space. Free up a little space and try again.".to_string();
    }
    if lower.contains("permission denied") || lower.contains("not authorized") || lower.contains("polkit") {
        return "This app is built into the system image and cannot be removed here.".to_string();
    }
    if lower.contains("nothing matches") || lower.contains("not found") {
        return "This app could not be found in the app catalog right now. Please try again later.".to_string();
    }
    let clean = raw
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("Something unexpected happened.");
    format!("Could not complete this action: {clean}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_flatpak_tab_output() {
        let sample = "us.zoom.Zoom\tZoom\tuser\norg.mozilla.firefox\tFirefox\tsystem\n";
        let map = parse_flatpak_list(sample);
        assert_eq!(map.len(), 2);
        assert_eq!(map["us.zoom.Zoom"].name, "Zoom");
        assert_eq!(map["us.zoom.Zoom"].scope, InstallScope::User);
        assert_eq!(map["org.mozilla.firefox"].scope, InstallScope::System);
    }

    #[test]
    fn translates_network_and_disk_errors_to_plain_english() {
        let net = friendly_error("error: Unable to load summary from remote flathub: Could not resolve host");
        assert!(net.contains("internet"));

        let disk = friendly_error("error: Writing content object: No space left on device");
        assert!(disk.contains("storage space"));
    }
}
