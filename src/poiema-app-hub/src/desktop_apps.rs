//! Discovers installed native desktop applications (`.desktop` entries) so
//! Poiema Home's **My Apps** tab and universal search replace the separate
//! COSMIC App Library cleanly without missing Firefox, Poiema Terminal,
//! Poiema Text Editor, Poiema Media Player, or other built-in apps.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::flatpak::{command_exists, launch_command};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopApp {
    /// Desktop entry ID without `.desktop` suffix (e.g. `org.mozilla.firefox`).
    pub desktop_id: String,
    pub name: String,
    pub comment: String,
    pub icon: String,
    pub keywords: String,
    pub desktop_path: PathBuf,
}

impl DesktopApp {
    pub fn matches_query(&self, query: &str) -> bool {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return true;
        }
        let hay = format!(
            "{} {} {} {}",
            self.name, self.comment, self.keywords, self.desktop_id
        )
        .to_lowercase();
        q.split_whitespace().all(|tok| hay.contains(tok))
    }
}

/// System/Poiema entries that already live on My Computer, at the bottom of
/// Get Apps (Poiema App Store), or are Poiema Home itself / internal utilities.
const EXCLUDED_DESKTOP_IDS: &[&str] = &[
    "poiema-home",
    "poiema-app-hub",
    "poiema-welcome",
    "poiema-layout-picker",
    "poiema-install",
    "poiema-live-welcome",
    "com.system76.CosmicFiles",
    "com.system76.CosmicSettings",
    "com.system76.CosmicStore",
    "com.system76.CosmicAppLibrary",
    "com.system76.CosmicAppletAppLibrary",
    "com.system76.CosmicLauncher",
    "com.system76.CosmicInitialSetup",
    "org.gnome.Settings",
    "org.gnome.DejaDup",
];

/// Parses the `[Desktop Entry]` section of a `.desktop` file into a `DesktopApp`
/// if it should be shown as a launchable user application.
pub fn parse_desktop_file(path: &Path) -> Option<DesktopApp> {
    let fname = path.file_name()?.to_str()?;
    if !fname.ends_with(".desktop") {
        return None;
    }
    let desktop_id = fname.trim_end_matches(".desktop").to_string();
    if desktop_id.is_empty() || desktop_id.starts_with("poiema-webapp-") {
        return None;
    }
    if EXCLUDED_DESKTOP_IDS.contains(&desktop_id.as_str()) {
        return None;
    }

    let content = fs::read_to_string(path).ok()?;
    let mut in_entry = false;
    let mut entry_type = String::new();
    let mut name = String::new();
    let mut generic_name = String::new();
    let mut comment = String::new();
    let mut icon = String::new();
    let mut exec = String::new();
    let mut keywords = String::new();
    let mut no_display = false;
    let mut hidden = false;
    let mut only_show_in = String::new();
    let mut not_show_in = String::new();

    for raw in content.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match key {
            "Type" => entry_type = val.to_string(),
            "Name" => name = val.to_string(),
            "GenericName" => generic_name = val.to_string(),
            "Comment" => comment = val.to_string(),
            "Icon" => icon = val.to_string(),
            "Exec" => exec = val.to_string(),
            "Keywords" => keywords = val.replace(';', " "),
            "NoDisplay" => no_display = val.eq_ignore_ascii_case("true"),
            "Hidden" => hidden = val.eq_ignore_ascii_case("true"),
            "OnlyShowIn" => only_show_in = val.to_string(),
            "NotShowIn" => not_show_in = val.to_string(),
            _ => {}
        }
    }

    if entry_type != "Application" || no_display || hidden || name.is_empty() || exec.is_empty() {
        return None;
    }

    if !only_show_in.is_empty() {
        let allowed = only_show_in
            .split(';')
            .any(|de| de.eq_ignore_ascii_case("COSMIC"));
        if !allowed {
            return None;
        }
    }
    if !not_show_in.is_empty() {
        let excluded = not_show_in
            .split(';')
            .any(|de| de.eq_ignore_ascii_case("COSMIC"));
        if excluded {
            return None;
        }
    }

    let summary = if !comment.is_empty() {
        comment
    } else if !generic_name.is_empty() && generic_name != name {
        generic_name
    } else {
        "Installed application".to_string()
    };

    Some(DesktopApp {
        desktop_id,
        name,
        comment: summary,
        icon,
        keywords,
        desktop_path: path.to_path_buf(),
    })
}

/// Scans standard application directories (system first, then user overrides)
/// and returns all native apps not already covered by `exclude_ids` (Flatpaks/WebApps).
pub fn load_desktop_apps_from_dirs(
    dirs: &[PathBuf],
    exclude_ids: &HashSet<String>,
) -> Vec<DesktopApp> {
    let mut by_id: HashMap<String, Option<DesktopApp>> = HashMap::new();

    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let id = stem.to_string();
            // Later directories (e.g. ~/.local/share/applications) override earlier ones,
            // including hiding an app via NoDisplay=true or Hidden=true.
            by_id.insert(id, parse_desktop_file(&path));
        }
    }

    let mut apps: Vec<DesktopApp> = by_id
        .into_values()
        .flatten()
        .filter(|app| !exclude_ids.contains(&app.desktop_id))
        .collect();

    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    apps
}

pub fn load_desktop_apps(exclude_ids: &HashSet<String>) -> Vec<DesktopApp> {
    let mut dirs = vec![
        PathBuf::from("/usr/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join(".local/share/applications"));
    }
    load_desktop_apps_from_dirs(&dirs, exclude_ids)
}

pub fn launch_desktop_app(app: &DesktopApp) -> Result<(), String> {
    let path_str = app.desktop_path.to_string_lossy().to_string();
    if command_exists("gio") {
        launch_command("gio", &["launch", &path_str])
    } else if command_exists("gtk-launch") {
        launch_command("gtk-launch", &[&app.desktop_id])
    } else {
        Err("Could not find a desktop launcher (gio or gtk-launch).".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_filters_and_deduplicates_desktop_apps() {
        let root = std::env::temp_dir().join(format!("poiema-dapps-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let sys_dir = root.join("sys");
        let usr_dir = root.join("usr");
        fs::create_dir_all(&sys_dir).unwrap();
        fs::create_dir_all(&usr_dir).unwrap();

        fs::write(
            sys_dir.join("org.mozilla.firefox.desktop"),
            "[Desktop Entry]\nType=Application\nName=Firefox\nComment=Browse the Web\nIcon=firefox\nExec=firefox %u\nKeywords=internet;browser;\n",
        )
        .unwrap();
        fs::write(
            sys_dir.join("com.system76.CosmicTerm.desktop"),
            "[Desktop Entry]\nType=Application\nName=Poiema Terminal\nComment=Command line\nIcon=poiema-terminal\nExec=cosmic-term\n",
        )
        .unwrap();
        // Should be excluded: store lives strictly on Get Apps
        fs::write(
            sys_dir.join("com.system76.CosmicStore.desktop"),
            "[Desktop Entry]\nType=Application\nName=Poiema App Store\nExec=cosmic-store\n",
        )
        .unwrap();
        // Should be excluded: NoDisplay=true
        fs::write(
            sys_dir.join("hidden-helper.desktop"),
            "[Desktop Entry]\nType=Application\nName=Helper\nNoDisplay=true\nExec=helper\n",
        )
        .unwrap();
        // Should be deduplicated if already listed as a Flatpak
        fs::write(
            sys_dir.join("us.zoom.Zoom.desktop"),
            "[Desktop Entry]\nType=Application\nName=Zoom\nExec=zoom\n",
        )
        .unwrap();

        let mut exclude = HashSet::new();
        exclude.insert("us.zoom.Zoom".to_string());

        let apps = load_desktop_apps_from_dirs(&[sys_dir, usr_dir], &exclude);
        let ids: Vec<&str> = apps.iter().map(|a| a.desktop_id.as_str()).collect();
        assert_eq!(ids, vec!["org.mozilla.firefox", "com.system76.CosmicTerm"]);
        assert!(apps[0].matches_query("internet"));
        assert!(apps[1].matches_query("terminal"));

        let _ = fs::remove_dir_all(&root);
    }
}
