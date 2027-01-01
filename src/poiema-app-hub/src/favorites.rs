//! Reads and atomically updates COSMIC's pinned favorites list so that
//! pinning an app or WebApp immediately updates both COSMIC Panel/Dock and
//! Project Poiema's Easy Read bar (`poiema-easy-bar`).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub fn favorites_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(
        PathBuf::from(home)
            .join(".config")
            .join("cosmic")
            .join("com.system76.CosmicAppList")
            .join("v1")
            .join("favorites"),
    )
}

/// Parses quoted app IDs from COSMIC's RON favorites list.
pub fn parse_favorites(content: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut chars = content.chars().peekable();

    while let Some(c) = chars.next() {
        if c == '"' {
            let mut item = String::new();
            while let Some(next) = chars.next() {
                if next == '\\' {
                    if let Some(escaped) = chars.next() {
                        item.push(escaped);
                    }
                } else if next == '"' {
                    break;
                } else {
                    item.push(next);
                }
            }
            if !item.is_empty() && !result.contains(&item) {
                result.push(item);
            }
        }
    }
    result
}

/// Formats app IDs back into COSMIC's exact RON array syntax.
pub fn format_favorites(ids: &[String]) -> String {
    let mut out = String::from("[\n");
    for id in ids {
        let escaped = id.replace('\\', "\\\\").replace('"', "\\\"");
        out.push_str(&format!("    \"{escaped}\",\n"));
    }
    out.push_str("]\n");
    out
}

pub fn read_favorites_from(path: &Path) -> Vec<String> {
    match fs::read_to_string(path) {
        Ok(content) => parse_favorites(&content),
        Err(_) => Vec::new(),
    }
}

pub fn read_favorites() -> Vec<String> {
    favorites_path()
        .map(|p| read_favorites_from(&p))
        .unwrap_or_default()
}

pub fn write_favorites_atomic(path: &Path, ids: &[String]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, format_favorites(ids))?;
    fs::rename(&tmp, path)?;
    Ok(())
}

pub fn set_pinned_at(path: &Path, desktop_id: &str, pinned: bool) -> io::Result<bool> {
    let clean = desktop_id.trim_end_matches(".desktop").to_string();
    let mut ids = read_favorites_from(path);
    let already = ids
        .iter()
        .any(|id| id.trim_end_matches(".desktop") == clean);

    if pinned && !already {
        ids.push(clean);
        write_favorites_atomic(path, &ids)?;
        Ok(true)
    } else if !pinned && already {
        ids.retain(|id| id.trim_end_matches(".desktop") != clean);
        write_favorites_atomic(path, &ids)?;
        Ok(false)
    } else {
        Ok(pinned)
    }
}

pub fn set_pinned(desktop_id: &str, pinned: bool) -> io::Result<bool> {
    let path = favorites_path().ok_or_else(|| {
        io::Error::new(io::ErrorKind::NotFound, "Could not locate home directory")
    })?;
    set_pinned_at(&path, desktop_id, pinned)
}

/// Removes retired legacy `poiema-app-hub` pins from existing users' COSMIC
/// favorites after upgrading to unified Poiema Home, keeping `poiema-home`
/// pinned so no duplicate house icon appears on the taskbar or dock.
pub fn prune_retired_favorites_at(path: &Path) -> io::Result<bool> {
    if !path.is_file() {
        return Ok(false);
    }
    let mut ids = read_favorites_from(path);
    let before = ids.len();
    ids.retain(|id| id.trim_end_matches(".desktop") != "poiema-app-hub");
    if ids.len() == before {
        return Ok(false);
    }
    if !ids
        .iter()
        .any(|id| id.trim_end_matches(".desktop") == "poiema-home")
    {
        ids.insert(0, "poiema-home".to_string());
    }
    write_favorites_atomic(path, &ids)?;
    Ok(true)
}

pub fn prune_retired_favorites() {
    if let Some(path) = favorites_path() {
        let _ = prune_retired_favorites_at(&path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_cosmic_ron_favorites() {
        let sample = "[\n    \"poiema-home\",\n    \"com.system76.CosmicFiles\",\n    \"poiema-app-hub\",\n]\n";
        let parsed = parse_favorites(sample);
        assert_eq!(
            parsed,
            vec!["poiema-home", "com.system76.CosmicFiles", "poiema-app-hub"]
        );
        assert_eq!(format_favorites(&parsed), sample);
    }

    #[test]
    fn toggles_pin_atomically() {
        let dir = std::env::temp_dir().join(format!("poiema-fav-test-{}", std::process::id()));
        let path = dir.join("favorites");
        let _ = fs::remove_dir_all(&dir);

        assert!(set_pinned_at(&path, "us.zoom.Zoom", true).unwrap());
        assert_eq!(read_favorites_from(&path), vec!["us.zoom.Zoom"]);

        // Pinning again does not duplicate
        assert!(set_pinned_at(&path, "us.zoom.Zoom.desktop", true).unwrap());
        assert_eq!(read_favorites_from(&path), vec!["us.zoom.Zoom"]);

        // Unpinning removes cleanly
        assert!(!set_pinned_at(&path, "us.zoom.Zoom", false).unwrap());
        assert!(read_favorites_from(&path).is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn prunes_retired_app_hub_favorite() {
        let dir =
            std::env::temp_dir().join(format!("poiema-fav-prune-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("favorites");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            &path,
            "[\n    \"poiema-home\",\n    \"poiema-app-hub\",\n    \"org.mozilla.firefox\",\n]\n",
        )
        .unwrap();

        assert!(prune_retired_favorites_at(&path).unwrap());
        assert_eq!(
            read_favorites_from(&path),
            vec!["poiema-home", "org.mozilla.firefox"]
        );
        assert!(!prune_retired_favorites_at(&path).unwrap());

        let _ = fs::remove_dir_all(&dir);
    }
}
