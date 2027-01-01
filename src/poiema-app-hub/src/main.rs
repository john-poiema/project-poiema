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

fn main() -> glib::ExitCode {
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
}
