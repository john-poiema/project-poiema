mod catalog;
mod favorites;
mod flatpak;
mod ui;
mod webapp;

use gtk4::prelude::*;
use gtk4::{glib, Application};

const APP_ID: &str = "org.projectpoiema.AppHub";

fn main() -> glib::ExitCode {
    let app = Application::builder().application_id(APP_ID).build();

    app.connect_activate(|app| {
        if let Some(existing) = app.active_window() {
            existing.present();
            return;
        }
        let window = ui::HubController::build_window(app);
        window.present();
    });

    app.run()
}
