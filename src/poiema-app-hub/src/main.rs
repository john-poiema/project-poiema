mod care;
mod catalog;
mod desktop_apps;
mod favorites;
mod flatpak;
mod layer_shell;
mod ui;
mod webapp;

use gtk4::gio::ApplicationFlags;
use gtk4::prelude::*;
use gtk4::{glib, Application};
use std::cell::RefCell;
use std::rc::Rc;

const APP_ID: &str = "org.projectpoiema.Home";

#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct LaunchOptions {
    requested_tab: Option<String>,
    force_window: bool,
}

fn parse_launch_options(args: &[String]) -> LaunchOptions {
    let mut opts = LaunchOptions::default();
    let mut iter = args.iter().skip(1);
    while let Some(arg) = iter.next() {
        if arg == "--window" {
            opts.force_window = true;
        } else if let Some(val) = arg.strip_prefix("--tab=") {
            opts.requested_tab = normalize_tab_arg(val);
        } else if arg == "--tab" {
            if let Some(val) = iter.next() {
                opts.requested_tab = normalize_tab_arg(val);
            }
        }
    }
    opts
}

fn normalize_tab_arg(raw: &str) -> Option<String> {
    match raw.trim().to_lowercase().as_str() {
        "computer" | "my-computer" | "home" => Some("computer".to_string()),
        "my-apps" | "my_apps" | "apps" => Some("my_apps".to_string()),
        "get-apps" | "get_apps" | "explore" | "store" => Some("get_apps".to_string()),
        _ => None,
    }
}

/// Removes `libgtk4-layer-shell*` entries from an `LD_PRELOAD` value while
/// preserving any unrelated preloads the user or environment configured.
/// Returns `None` if `LD_PRELOAD` should be unset completely.
fn strip_layer_shell_from_ld_preload(raw: &str) -> Option<String> {
    let kept: Vec<&str> = raw
        .split(|c: char| c == ':' || c.is_ascii_whitespace())
        .filter(|entry| !entry.is_empty() && !entry.contains("libgtk4-layer-shell"))
        .collect();
    if kept.is_empty() {
        None
    } else {
        Some(kept.join(":"))
    }
}

/// Clears the `libgtk4-layer-shell` `LD_PRELOAD` entry set by `/usr/bin/poiema-home`
/// once the dynamic linker has already loaded it into this process.
///
/// Must be called at the very start of `main()` before GTK or any worker thread
/// spawns, so apps launched from Poiema Home (`cosmic-files`, Firefox, Flatpaks,
/// etc.) inherit a clean `LD_PRELOAD` and cannot crash from preloading
/// `libgtk4-layer-shell` into non-GTK4 processes.
fn scrub_layer_shell_preload() {
    let Ok(current) = std::env::var("LD_PRELOAD") else {
        return;
    };
    if !current.contains("libgtk4-layer-shell") {
        return;
    }
    match strip_layer_shell_from_ld_preload(&current) {
        Some(cleaned) => std::env::set_var("LD_PRELOAD", cleaned),
        None => std::env::remove_var("LD_PRELOAD"),
    }
}

fn main() -> glib::ExitCode {
    scrub_layer_shell_preload();

    let app = Application::builder()
        .application_id(APP_ID)
        .flags(ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();

    let controller_slot: Rc<RefCell<Option<Rc<ui::HubController>>>> = Rc::new(RefCell::new(None));

    {
        let slot = Rc::clone(&controller_slot);
        app.connect_command_line(move |app, cmdline| {
            let raw_args: Vec<String> = cmdline
                .arguments()
                .into_iter()
                .filter_map(|s| s.into_string().ok())
                .collect();
            let opts = parse_launch_options(&raw_args);

            if let Some(existing) = slot.borrow().as_ref() {
                existing.handle_reinvoke(opts.requested_tab.as_deref());
                return glib::ExitCode::SUCCESS.into();
            }

            let (controller, window) = ui::HubController::build_window(
                app,
                opts.requested_tab.as_deref(),
                opts.force_window,
            );
            *slot.borrow_mut() = Some(controller);
            window.present();
            glib::ExitCode::SUCCESS.into()
        });
    }

    app.run()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn parses_tab_and_window_flags() {
        let args = vec![
            "poiema-home".to_string(),
            "--tab=get-apps".to_string(),
            "--window".to_string(),
        ];
        let opts = parse_launch_options(&args);
        assert_eq!(opts.requested_tab.as_deref(), Some("get_apps"));
        assert!(opts.force_window);

        let legacy = vec!["poiema-app-hub".to_string(), "--tab".to_string(), "explore".to_string()];
        assert_eq!(parse_launch_options(&legacy).requested_tab.as_deref(), Some("get_apps"));
    }

    #[test]
    fn strips_layer_shell_from_ld_preload() {
        assert_eq!(
            strip_layer_shell_from_ld_preload("/usr/lib64/libgtk4-layer-shell.so.0"),
            None
        );
        assert_eq!(
            strip_layer_shell_from_ld_preload(
                "/usr/lib64/libgtk4-layer-shell.so.0:/usr/lib64/libcustom.so"
            ),
            Some("/usr/lib64/libcustom.so".to_string())
        );
        assert_eq!(
            strip_layer_shell_from_ld_preload(
                "/opt/a.so /usr/lib/libgtk4-layer-shell.so.0:/opt/b.so"
            ),
            Some("/opt/a.so:/opt/b.so".to_string())
        );
    }

    #[test]
    fn child_processes_do_not_inherit_layer_shell_ld_preload() {
        let prev = std::env::var_os("LD_PRELOAD");
        std::env::set_var("LD_PRELOAD", "/usr/lib64/libgtk4-layer-shell.so.0");
        scrub_layer_shell_preload();

        let out = Command::new("/bin/sh")
            .args(["-c", "printf '%s' \"${LD_PRELOAD:-UNSET}\""])
            .output()
            .expect("spawn child shell");
        assert!(out.status.success());
        assert_eq!(String::from_utf8_lossy(&out.stdout), "UNSET");

        std::env::set_var(
            "LD_PRELOAD",
            "/usr/lib64/libgtk4-layer-shell.so.0:/usr/lib64/libkeep.so",
        );
        scrub_layer_shell_preload();
        let out2 = Command::new("/bin/sh")
            .args(["-c", "printf '%s' \"${LD_PRELOAD:-UNSET}\""])
            .output()
            .expect("spawn child shell");
        assert!(out2.status.success());
        assert_eq!(
            String::from_utf8_lossy(&out2.stdout),
            "/usr/lib64/libkeep.so"
        );

        match prev {
            Some(v) => std::env::set_var("LD_PRELOAD", v),
            None => std::env::remove_var("LD_PRELOAD"),
        }
    }
}
