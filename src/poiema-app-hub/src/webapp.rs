//! Website-to-WebApp engine for Project Poiema.
//!
//! Turns any website into a clean standalone desktop app (`.desktop` entry +
//! crisp local icon + optional pin to Easy Read bar / COSMIC Dock) with zero
//! browser profile duplication and safe Flatpak-compatible browser commands.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::favorites;
use crate::flatpak::{command_exists, list_installed_flatpaks};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WebApp {
    pub slug: String,
    pub name: String,
    pub url: String,
    pub icon_path: String,
    pub desktop_id: String,
    pub browser_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedBrowser {
    pub label: String,
    pub exec_prefix: Vec<String>,
    pub is_chromium_family: bool,
}

fn home_dir() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "Could not locate your home folder.".to_string())
}

pub fn data_dir() -> Result<PathBuf, String> {
    Ok(home_dir()?
        .join(".local")
        .join("share")
        .join("poiema-app-hub"))
}

pub fn icons_dir() -> Result<PathBuf, String> {
    Ok(data_dir()?.join("icons"))
}

pub fn applications_dir() -> Result<PathBuf, String> {
    Ok(home_dir()?.join(".local").join("share").join("applications"))
}

pub fn registry_path() -> Result<PathBuf, String> {
    Ok(data_dir()?.join("webapps.json"))
}

/// Normalizes and validates user-entered website addresses.
///
/// Only `http://` and `https://` URLs are accepted; control characters and
/// whitespace are strictly rejected to prevent `.desktop` injection.
pub fn normalize_url(input: &str) -> Result<String, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Please enter a website address (for example, gmail.com).".to_string());
    }
    if trimmed
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '\'' | '`' | '$'))
    {
        return Err("Website addresses cannot contain spaces or special quote characters.".to_string());
    }

    let with_scheme = if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        trimmed.to_string()
    } else if trimmed.contains("://") {
        return Err("Only standard websites starting with https:// or http:// are supported.".to_string());
    } else {
        format!("https://{trimmed}")
    };

    let host = extract_host(&with_scheme).ok_or_else(|| {
        "That doesn't look like a valid website address. Try something like example.com.".to_string()
    })?;

    if !host.contains('.') && host != "localhost" {
        return Err("Please include the full website address (for example, example.com).".to_string());
    }

    Ok(with_scheme)
}

/// Extracts the lowercase hostname (without port or path) from an http(s) URL.
pub fn extract_host(url: &str) -> Option<String> {
    let after_scheme = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let authority = after_scheme.split(['/', '?', '#']).next()?;
    let host_port = authority.rsplit('@').next()?;
    let host = host_port.split(':').next()?.trim().to_lowercase();
    if host.is_empty()
        || !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
    {
        return None;
    }
    Some(host)
}

/// Derives a friendly default app name from a URL when the user leaves the name blank.
pub fn suggest_name_from_url(url: &str) -> String {
    let Some(host) = extract_host(url) else {
        return "Web App".to_string();
    };
    let clean = host
        .strip_prefix("www.")
        .or_else(|| host.strip_prefix("web."))
        .or_else(|| host.strip_prefix("m."))
        .unwrap_or(&host);
    let label = clean.split('.').next().unwrap_or(clean);
    let mut chars = label.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => "Web App".to_string(),
    }
}

/// Produces a safe filesystem slug from an app name or host.
pub fn slugify(text: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for c in text.trim().to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "site".to_string()
    } else {
        trimmed.chars().take(48).collect()
    }
}

/// Strips control characters so `.desktop` values can never inject extra keys.
pub fn sanitize_desktop_text(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string()
}

/// Quotes and escapes a single argument for a Freedesktop `.desktop` `Exec=` line.
pub fn escape_desktop_exec_arg(arg: &str) -> String {
    // Freedesktop spec: `%` must be doubled as `%%` in Exec lines.
    let pct_safe = arg.replace('%', "%%");
    let mut escaped = String::with_capacity(pct_safe.len() + 2);
    escaped.push('"');
    for ch in pct_safe.chars() {
        match ch {
            '"' | '\\' | '`' | '$' => {
                escaped.push('\\');
                escaped.push(ch);
            }
            c if c.is_control() => {}
            c => escaped.push(c),
        }
    }
    escaped.push('"');
    escaped
}

/// Picks the best installed browser for WebApps:
/// Chromium-family browsers support clean frameless `--app=` windows;
/// Firefox works cleanly as a fallback via `--new-window`.
pub fn detect_best_browser() -> DetectedBrowser {
    let native_chromium = [
        ("Google Chrome", "google-chrome-stable"),
        ("Google Chrome", "google-chrome"),
        ("Chromium", "chromium-browser"),
        ("Chromium", "chromium"),
        ("Brave", "brave-browser"),
        ("Microsoft Edge", "microsoft-edge"),
        ("Vivaldi", "vivaldi"),
    ];
    for (label, bin) in native_chromium {
        if command_exists(bin) {
            return DetectedBrowser {
                label: label.to_string(),
                exec_prefix: vec![bin.to_string()],
                is_chromium_family: true,
            };
        }
    }

    let flatpaks = list_installed_flatpaks();
    let flatpak_chromium = [
        ("Google Chrome", "com.google.Chrome"),
        ("Chromium", "org.chromium.Chromium"),
        ("Brave", "com.brave.Browser"),
        ("Microsoft Edge", "com.microsoft.Edge"),
    ];
    for (label, app_id) in flatpak_chromium {
        if flatpaks.contains_key(app_id) {
            return DetectedBrowser {
                label: label.to_string(),
                exec_prefix: vec!["flatpak".to_string(), "run".to_string(), app_id.to_string()],
                is_chromium_family: true,
            };
        }
    }

    if command_exists("firefox") {
        return DetectedBrowser {
            label: "Firefox".to_string(),
            exec_prefix: vec!["firefox".to_string()],
            is_chromium_family: false,
        };
    }

    if flatpaks.contains_key("org.mozilla.firefox") {
        return DetectedBrowser {
            label: "Firefox".to_string(),
            exec_prefix: vec![
                "flatpak".to_string(),
                "run".to_string(),
                "org.mozilla.firefox".to_string(),
            ],
            is_chromium_family: false,
        };
    }

    DetectedBrowser {
        label: "Default Browser".to_string(),
        exec_prefix: vec!["xdg-open".to_string()],
        is_chromium_family: false,
    }
}

pub fn build_exec_line(browser: &DetectedBrowser, url: &str, wm_class: &str) -> String {
    let mut parts: Vec<String> = browser.exec_prefix.clone();
    if browser.is_chromium_family {
        parts.push(escape_desktop_exec_arg(&format!("--app={url}")));
        parts.push(escape_desktop_exec_arg(&format!("--class={wm_class}")));
    } else if browser
        .exec_prefix
        .iter()
        .any(|p| p.contains("firefox"))
    {
        parts.push("--new-window".to_string());
        parts.push(escape_desktop_exec_arg(url));
    } else {
        parts.push(escape_desktop_exec_arg(url));
    }
    parts.join(" ")
}

/// Validates image magic bytes so an HTML 404 page is never saved as an icon.
pub fn detect_image_extension(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() < 12 {
        return None;
    }
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some("png");
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some("jpg");
    }
    if &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("webp");
    }
    if bytes.starts_with(&[0x00, 0x00, 0x01, 0x00]) {
        return Some("ico");
    }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(256)]).to_lowercase();
    if head.contains("<svg") {
        return Some("svg");
    }
    None
}

fn try_download_icon(url: &str) -> Option<(Vec<u8>, &'static str)> {
    if !command_exists("curl") {
        return None;
    }
    let output = Command::new("curl")
        .args([
            "--silent",
            "--fail",
            "--location",
            "--max-time",
            "5",
            "--max-filesize",
            "524288",
            url,
        ])
        .output()
        .ok()?;
    if !output.status.success() || output.stdout.len() < 64 {
        return None;
    }
    let ext = detect_image_extension(&output.stdout)?;
    Some((output.stdout, ext))
}

/// Generates a crisp, high-contrast Poiema-styled SVG monogram icon as an
/// instant offline-safe fallback.
pub fn generate_monogram_svg(name: &str, accent_override: Option<&str>) -> String {
    let initial = name
        .trim()
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "W".to_string());

    let palette = [
        "#1565C0", "#0369A1", "#0F766E", "#1D4ED8", "#B45309", "#7C3AED", "#15803D",
    ];
    let hash: usize = name.bytes().fold(0usize, |acc, b| acc.wrapping_add(b as usize));
    let bg = accent_override.unwrap_or(palette[hash % palette.len()]);

    let escaped_initial = initial
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");

    format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128" width="128" height="128">
  <rect x="6" y="6" width="116" height="116" rx="28" fill="{bg}"/>
  <rect x="6" y="6" width="116" height="116" rx="28" fill="none" stroke="#FFFFFF" stroke-opacity="0.22" stroke-width="3"/>
  <text x="64" y="84" text-anchor="middle" font-family="Sans, Noto Sans, DejaVu Sans, sans-serif" font-size="62" font-weight="700" fill="#FFFFFF">{escaped_initial}</text>
</svg>
"##
    )
}

fn fetch_or_create_icon(slug: &str, name: &str, url: &str, accent_override: Option<&str>) -> Result<PathBuf, String> {
    let dir = icons_dir()?;
    fs::create_dir_all(&dir).map_err(|e| format!("Could not prepare icon folder: {e}"))?;

    if let Some(host) = extract_host(url) {
        let candidates = [
            format!("https://{host}/apple-touch-icon.png"),
            format!("https://www.google.com/s2/favicons?sz=128&domain={host}"),
            format!("https://{host}/favicon.ico"),
        ];
        for candidate in candidates {
            if let Some((bytes, ext)) = try_download_icon(&candidate) {
                let path = dir.join(format!("{slug}.{ext}"));
                if fs::write(&path, bytes).is_ok() {
                    return Ok(path);
                }
            }
        }
    }

    let svg_path = dir.join(format!("{slug}.svg"));
    let svg = generate_monogram_svg(name, accent_override);
    fs::write(&svg_path, svg).map_err(|e| format!("Could not save app icon: {e}"))?;
    Ok(svg_path)
}

pub fn load_webapps() -> Vec<WebApp> {
    let Ok(path) = registry_path() else {
        return Vec::new();
    };
    let Ok(raw) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<WebApp>>(&raw).unwrap_or_default()
}

fn save_webapps(apps: &[WebApp]) -> Result<(), String> {
    let path = registry_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Could not create app data folder: {e}"))?;
    }
    let json = serde_json::to_string_pretty(apps)
        .map_err(|e| format!("Could not serialize WebApp list: {e}"))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(|e| format!("Could not save WebApp list: {e}"))?;
    fs::rename(&tmp, &path).map_err(|e| format!("Could not finalize WebApp list: {e}"))?;
    Ok(())
}

pub fn render_desktop_entry(
    name: &str,
    url: &str,
    exec_line: &str,
    icon_path: &Path,
    wm_class: &str,
) -> String {
    let safe_name = sanitize_desktop_text(name);
    let safe_url = sanitize_desktop_text(url);
    let safe_icon = sanitize_desktop_text(&icon_path.to_string_lossy());
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Version=1.0\n\
         Name={safe_name}\n\
         Comment=Open {safe_name} ({safe_url})\n\
         Exec={exec_line}\n\
         Icon={safe_icon}\n\
         Terminal=false\n\
         Categories=Network;WebApp;\n\
         StartupNotify=true\n\
         StartupWMClass={wm_class}\n\
         X-Poiema-WebApp=true\n\
         X-Poiema-WebApp-URL={safe_url}\n"
    )
}

fn refresh_desktop_database(apps_dir: &Path) {
    if command_exists("update-desktop-database") {
        let _ = Command::new("update-desktop-database")
            .arg(apps_dir)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

/// Creates (or updates) a Website-to-WebApp desktop entry, fetches or generates
/// its icon, saves it to `webapps.json`, and optionally pins it to COSMIC favorites.
pub fn create_webapp(
    raw_name: &str,
    raw_url: &str,
    preferred_slug: Option<&str>,
    accent_override: Option<&str>,
    pin_to_bar: bool,
) -> Result<WebApp, String> {
    let url = normalize_url(raw_url)?;
    let clean_name = sanitize_desktop_text(raw_name);
    let name = if clean_name.is_empty() {
        suggest_name_from_url(&url)
    } else {
        clean_name
    };

    let slug = match preferred_slug {
        Some(s) if !s.trim().is_empty() => slugify(s),
        _ => slugify(&name),
    };
    let desktop_id = format!("poiema-webapp-{slug}");
    let wm_class = format!("poiema-webapp-{slug}");

    let browser = detect_best_browser();
    let exec_line = build_exec_line(&browser, &url, &wm_class);
    let icon_path = fetch_or_create_icon(&slug, &name, &url, accent_override)?;

    let apps_dir = applications_dir()?;
    fs::create_dir_all(&apps_dir)
        .map_err(|e| format!("Could not prepare applications folder: {e}"))?;

    let desktop_path = apps_dir.join(format!("{desktop_id}.desktop"));
    let desktop_body = render_desktop_entry(&name, &url, &exec_line, &icon_path, &wm_class);
    fs::write(&desktop_path, desktop_body)
        .map_err(|e| format!("Could not create app shortcut: {e}"))?;

    refresh_desktop_database(&apps_dir);

    let webapp = WebApp {
        slug: slug.clone(),
        name,
        url,
        icon_path: icon_path.to_string_lossy().to_string(),
        desktop_id: desktop_id.clone(),
        browser_label: browser.label,
    };

    let mut existing = load_webapps();
    existing.retain(|w| w.slug != slug);
    existing.push(webapp.clone());
    existing.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    save_webapps(&existing)?;

    if pin_to_bar {
        let _ = favorites::set_pinned(&desktop_id, true);
    }

    Ok(webapp)
}

/// Opens an installed WebApp cleanly.
pub fn launch_webapp(webapp: &WebApp) -> Result<(), String> {
    if command_exists("gtk-launch") {
        if Command::new("gtk-launch")
            .arg(&webapp.desktop_id)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
        {
            return Ok(());
        }
    }

    let browser = detect_best_browser();
    let Some((program, rest)) = browser.exec_prefix.split_first() else {
        return Err("No web browser found.".to_string());
    };
    let mut cmd = Command::new(program);
    cmd.args(rest);
    if browser.is_chromium_family {
        cmd.arg(format!("--app={}", webapp.url));
        cmd.arg(format!("--class={}", webapp.desktop_id));
    } else if browser.exec_prefix.iter().any(|p| p.contains("firefox")) {
        cmd.arg("--new-window");
        cmd.arg(&webapp.url);
    } else {
        cmd.arg(&webapp.url);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not open {}: {e}", webapp.name))
}

/// Removes a WebApp's `.desktop` file, icon, registry entry, and unpins it from the bar.
pub fn remove_webapp(slug: &str) -> Result<(), String> {
    let mut existing = load_webapps();
    let removed = existing.iter().find(|w| w.slug == slug).cloned();
    existing.retain(|w| w.slug != slug);
    save_webapps(&existing)?;

    let desktop_id = format!("poiema-webapp-{slug}");
    let _ = favorites::set_pinned(&desktop_id, false);

    if let Ok(apps_dir) = applications_dir() {
        let desktop_path = apps_dir.join(format!("{desktop_id}.desktop"));
        let _ = fs::remove_file(&desktop_path);
        refresh_desktop_database(&apps_dir);
    }

    if let Some(app) = removed {
        if !app.icon_path.is_empty() {
            let _ = fs::remove_file(&app.icon_path);
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_validates_urls() {
        assert_eq!(normalize_url("gmail.com").unwrap(), "https://gmail.com");
        assert_eq!(
            normalize_url("  https://Example.com/mail  ").unwrap(),
            "https://Example.com/mail"
        );
        assert!(normalize_url("").is_err());
        assert!(normalize_url("javascript:alert(1)").is_err());
        assert!(normalize_url("file:///etc/passwd").is_err());
        assert!(normalize_url("https://bad host.com").is_err());
        assert!(normalize_url("https://example.com/\"evil").is_err());
    }

    #[test]
    fn suggests_clean_names_and_slugs() {
        assert_eq!(suggest_name_from_url("https://www.nytimes.com/section/us"), "Nytimes");
        assert_eq!(suggest_name_from_url("https://web.whatsapp.com"), "Whatsapp");
        assert_eq!(slugify("My Bank & Bills!"), "my-bank-bills");
    }

    #[test]
    fn escapes_desktop_exec_safely() {
        let escaped = escape_desktop_exec_arg("--app=https://example.com/?q=100%20test");
        assert_eq!(escaped, "\"--app=https://example.com/?q=100%%20test\"");
    }

    #[test]
    fn detects_image_magic_bytes_and_rejects_html() {
        let fake_html = b"<!DOCTYPE html><html><body>404 Not Found</body></html>";
        assert_eq!(detect_image_extension(fake_html), None);

        let png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR";
        assert_eq!(detect_image_extension(png), Some("png"));

        let svg = b"<svg xmlns='http://www.w3.org/2000/svg'></svg>";
        assert_eq!(detect_image_extension(svg), Some("svg"));
    }

    #[test]
    fn generates_valid_monogram_svg() {
        let svg = generate_monogram_svg("Church Notes", Some("#1565C0"));
        assert!(svg.contains("<svg"));
        assert!(svg.contains(">C</text>"));
        assert!(svg.contains("#1565C0"));
    }
}
