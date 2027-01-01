//! Runtime Wayland layer-shell integration (`libgtk4-layer-shell.so.0`) plus
//! COSMIC layout & Light/Dark mode detection for Poiema Home's Start-Menu popup.
//!
//! Loading `libgtk4-layer-shell.so.0` dynamically keeps `Cargo.lock` completely
//! offline-friendly (zero extra crate dependencies) and guarantees a graceful
//! fallback to a standard GTK4 window when Wayland layer-shell is unavailable.

use gtk4::prelude::*;
use gtk4::ApplicationWindow;
use std::ffi::{c_char, c_int, c_void, CString};
use std::fs;
use std::path::{Path, PathBuf};

const RTLD_NOW: c_int = 0x0002;
const RTLD_GLOBAL: c_int = 0x0100;

const GTK_LAYER_SHELL_LAYER_TOP: c_int = 2;
const GTK_LAYER_SHELL_EDGE_LEFT: c_int = 0;
const GTK_LAYER_SHELL_EDGE_BOTTOM: c_int = 3;
const GTK_LAYER_SHELL_KEYBOARD_MODE_ON_DEMAND: c_int = 2;

extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

type FnIsSupported = unsafe extern "C" fn() -> c_int;
type FnInitForWindow = unsafe extern "C" fn(*mut c_void);
type FnSetLayer = unsafe extern "C" fn(*mut c_void, c_int);
type FnSetAnchor = unsafe extern "C" fn(*mut c_void, c_int, c_int);
type FnSetMargin = unsafe extern "C" fn(*mut c_void, c_int, c_int);
type FnSetKeyboardMode = unsafe extern "C" fn(*mut c_void, c_int);
type FnSetNamespace = unsafe extern "C" fn(*mut c_void, *const c_char);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutPreset {
    EasyRead,
    Breeze,
    Ember,
    Horizon,
}

impl LayoutPreset {
    pub fn display_name(self) -> &'static str {
        match self {
            LayoutPreset::EasyRead => "Easy Read",
            LayoutPreset::Breeze => "Breeze",
            LayoutPreset::Ember => "Ember",
            LayoutPreset::Horizon => "Horizon",
        }
    }

    pub fn anchor_style(self) -> MenuAnchor {
        match self {
            LayoutPreset::EasyRead => MenuAnchor::BottomLeft {
                margin_bottom: 92,
                margin_left: 14,
            },
            LayoutPreset::Ember => MenuAnchor::BottomLeft {
                margin_bottom: 18,
                margin_left: 72,
            },
            LayoutPreset::Breeze | LayoutPreset::Horizon => MenuAnchor::BottomCenter {
                margin_bottom: 68,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAnchor {
    BottomLeft { margin_bottom: i32, margin_left: i32 },
    BottomCenter { margin_bottom: i32 },
}

fn config_home() -> Option<PathBuf> {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        let p = PathBuf::from(xdg);
        if !p.as_os_str().is_empty() {
            return Some(p);
        }
    }
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config"))
}

/// Detects the active Project Poiema desktop layout from COSMIC/autostart config files.
pub fn detect_active_layout() -> LayoutPreset {
    let Some(cfg) = config_home() else {
        return LayoutPreset::EasyRead;
    };
    detect_layout_in_config_dir(&cfg)
}

pub fn detect_layout_in_config_dir(cfg: &Path) -> LayoutPreset {
    if cfg.join("autostart/poiema-easy-bar.desktop").is_file() {
        return LayoutPreset::EasyRead;
    }

    let cosmic = cfg.join("cosmic");
    let entries = fs::read_to_string(cosmic.join("com.system76.CosmicPanel/v1/entries"))
        .unwrap_or_default();
    let dock_anchor = fs::read_to_string(cosmic.join("com.system76.CosmicPanel.Dock/v1/anchor"))
        .unwrap_or_default();

    if entries.contains("Dock") {
        if dock_anchor.contains("Left") {
            return LayoutPreset::Ember;
        }
        return LayoutPreset::Horizon;
    }

    LayoutPreset::Breeze
}

/// Reads COSMIC's active Light/Dark mode flag (`false` = Poiema Light default).
pub fn is_cosmic_dark_mode() -> bool {
    let Some(cfg) = config_home() else {
        return false;
    };
    is_dark_mode_in_config_dir(&cfg)
}

pub fn is_dark_mode_in_config_dir(cfg: &Path) -> bool {
    let path = cfg.join("cosmic/com.system76.CosmicTheme.Mode/v1/is_dark");
    fs::read_to_string(path)
        .map(|s| s.trim().eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

const RTLD_DEFAULT: *mut c_void = std::ptr::null_mut();

struct LayerShellApi {
    is_supported: FnIsSupported,
    init_for_window: FnInitForWindow,
    set_layer: FnSetLayer,
    set_anchor: FnSetAnchor,
    set_margin: FnSetMargin,
    set_keyboard_mode: FnSetKeyboardMode,
    set_namespace: FnSetNamespace,
}

impl LayerShellApi {
    fn load() -> Option<Self> {
        unsafe fn load_sym<T>(handle: *mut c_void, name: &str) -> Option<T> {
            let c_name = CString::new(name).ok()?;
            let ptr = dlsym(handle, c_name.as_ptr());
            if ptr.is_null() {
                None
            } else {
                Some(std::mem::transmute_copy(&ptr))
            }
        }

        unsafe fn load_from_handle(handle: *mut c_void) -> Option<LayerShellApi> {
            Some(LayerShellApi {
                is_supported: load_sym(handle, "gtk_layer_is_supported")?,
                init_for_window: load_sym(handle, "gtk_layer_init_for_window")?,
                set_layer: load_sym(handle, "gtk_layer_set_layer")?,
                set_anchor: load_sym(handle, "gtk_layer_set_anchor")?,
                set_margin: load_sym(handle, "gtk_layer_set_margin")?,
                set_keyboard_mode: load_sym(handle, "gtk_layer_set_keyboard_mode")?,
                set_namespace: load_sym(handle, "gtk_layer_set_namespace")?,
            })
        }

        // First check RTLD_DEFAULT (when /usr/bin/poiema-home preloaded libgtk4-layer-shell.so.0
        // via LD_PRELOAD before libwayland-client.so.0, which gtk4-layer-shell requires).
        if let Some(api) = unsafe { load_from_handle(RTLD_DEFAULT) } {
            return Some(api);
        }

        let lib_name = CString::new("libgtk4-layer-shell.so.0").ok()?;
        let handle = unsafe { dlopen(lib_name.as_ptr(), RTLD_NOW | RTLD_GLOBAL) };
        if handle.is_null() {
            return None;
        }
        unsafe { load_from_handle(handle) }
    }
}

/// Initializes a GTK4 `ApplicationWindow` as a frameless Start-Menu-style Wayland
/// layer-shell popup anchored above the desktop bar. Returns `true` if layer-shell
/// succeeded, or `false` if the caller should keep standard window chrome.
pub fn configure_as_menu(window: &ApplicationWindow, anchor: MenuAnchor) -> bool {
    let Some(api) = LayerShellApi::load() else {
        return false;
    };

    unsafe {
        if (api.is_supported)() == 0 {
            return false;
        }

        let gtk_win: &gtk4::Window = window.upcast_ref();
        let win_ptr: *mut c_void = gtk_win.as_ptr() as *mut c_void;

        (api.init_for_window)(win_ptr);
        (api.set_layer)(win_ptr, GTK_LAYER_SHELL_LAYER_TOP);
        (api.set_keyboard_mode)(win_ptr, GTK_LAYER_SHELL_KEYBOARD_MODE_ON_DEMAND);

        if let Ok(ns) = CString::new("poiema-home") {
            (api.set_namespace)(win_ptr, ns.as_ptr());
        }

        match anchor {
            MenuAnchor::BottomLeft {
                margin_bottom,
                margin_left,
            } => {
                (api.set_anchor)(win_ptr, GTK_LAYER_SHELL_EDGE_BOTTOM, 1);
                (api.set_anchor)(win_ptr, GTK_LAYER_SHELL_EDGE_LEFT, 1);
                (api.set_margin)(win_ptr, GTK_LAYER_SHELL_EDGE_BOTTOM, margin_bottom);
                (api.set_margin)(win_ptr, GTK_LAYER_SHELL_EDGE_LEFT, margin_left);
            }
            MenuAnchor::BottomCenter { margin_bottom } => {
                (api.set_anchor)(win_ptr, GTK_LAYER_SHELL_EDGE_BOTTOM, 1);
                (api.set_anchor)(win_ptr, GTK_LAYER_SHELL_EDGE_LEFT, 0);
                (api.set_margin)(win_ptr, GTK_LAYER_SHELL_EDGE_BOTTOM, margin_bottom);
            }
        }
    }

    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_all_four_poiema_layouts() {
        let dir = std::env::temp_dir().join(format!("poiema-layout-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        // Breeze (no Easy Read autostart, no Dock entry)
        fs::create_dir_all(dir.join("cosmic/com.system76.CosmicPanel/v1")).unwrap();
        fs::write(
            dir.join("cosmic/com.system76.CosmicPanel/v1/entries"),
            "[\"Panel\"]\n",
        )
        .unwrap();
        assert_eq!(detect_layout_in_config_dir(&dir), LayoutPreset::Breeze);

        // Horizon (Bottom Dock)
        fs::write(
            dir.join("cosmic/com.system76.CosmicPanel/v1/entries"),
            "[\"Panel\", \"Dock\"]\n",
        )
        .unwrap();
        fs::create_dir_all(dir.join("cosmic/com.system76.CosmicPanel.Dock/v1")).unwrap();
        fs::write(
            dir.join("cosmic/com.system76.CosmicPanel.Dock/v1/anchor"),
            "Bottom\n",
        )
        .unwrap();
        assert_eq!(detect_layout_in_config_dir(&dir), LayoutPreset::Horizon);

        // Ember (Left Dock)
        fs::write(
            dir.join("cosmic/com.system76.CosmicPanel.Dock/v1/anchor"),
            "Left\n",
        )
        .unwrap();
        assert_eq!(detect_layout_in_config_dir(&dir), LayoutPreset::Ember);

        // Easy Read (Easy Read autostart present)
        fs::create_dir_all(dir.join("autostart")).unwrap();
        fs::write(dir.join("autostart/poiema-easy-bar.desktop"), "[Desktop Entry]\n").unwrap();
        assert_eq!(detect_layout_in_config_dir(&dir), LayoutPreset::EasyRead);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_cosmic_dark_mode_safely() {
        let dir = std::env::temp_dir().join(format!("poiema-dark-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        assert!(!is_dark_mode_in_config_dir(&dir));

        let mode_dir = dir.join("cosmic/com.system76.CosmicTheme.Mode/v1");
        fs::create_dir_all(&mode_dir).unwrap();
        fs::write(mode_dir.join("is_dark"), "true\n").unwrap();
        assert!(is_dark_mode_in_config_dir(&dir));

        fs::write(mode_dir.join("is_dark"), "false\n").unwrap();
        assert!(!is_dark_mode_in_config_dir(&dir));

        let _ = fs::remove_dir_all(&dir);
    }
}
