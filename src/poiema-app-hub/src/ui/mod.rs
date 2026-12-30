//! Main GTK4 window, state controller, and zero-polling background event loop.

pub mod explore;
pub mod my_apps;
pub mod webapp_creator;

use gtk4::prelude::*;
use gtk4::{
    gio, glib, Align, AlertDialog, Application, ApplicationWindow, Box as GtkBox, Button,
    CssProvider, IconTheme, Image, Label, Orientation, Spinner, Stack, StackTransitionType,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use crate::catalog::{AppKind, CatalogEntry, Category};
use crate::favorites;
use crate::flatpak::{
    self, command_exists, InstallScope, InstalledFlatpak,
};
use crate::webapp::{self, WebApp};

use explore::{build_explore_view, render_explore, ExploreWidgets};
use my_apps::{build_my_apps_view, render_my_apps, MyAppsWidgets};
use webapp_creator::{build_webapp_creator_view, WebAppCreatorWidgets};

enum WorkerEvent {
    Refreshed {
        flatpaks: HashMap<String, InstalledFlatpak>,
        webapps: Vec<WebApp>,
        favorites: Vec<String>,
    },
    FlatpakInstalled {
        name: String,
        result: Result<(), String>,
    },
    FlatpakRemoved {
        name: String,
        result: Result<(), String>,
    },
    FlatpaksUpdated {
        result: Result<String, String>,
    },
    WebAppCreated {
        from_creator_tab: bool,
        result: Result<WebApp, String>,
    },
    WebAppRemoved {
        name: String,
        result: Result<(), String>,
    },
}

struct State {
    installed_flatpaks: HashMap<String, InstalledFlatpak>,
    webapps: Vec<WebApp>,
    favorites: Vec<String>,
    selected_category: Category,
    search_query: String,
    busy_target: Option<String>,
}

struct UiRefs {
    window: ApplicationWindow,
    stack: Stack,
    tab_explore: Button,
    tab_my_apps: Button,
    tab_webapp: Button,
    spinner: Spinner,
    status_label: Label,
    explore: ExploreWidgets,
    my_apps: MyAppsWidgets,
    creator: WebAppCreatorWidgets,
}

pub struct HubController {
    state: RefCell<State>,
    ui: RefCell<Option<UiRefs>>,
    tx: async_channel::Sender<WorkerEvent>,
}

impl HubController {
    pub fn build_window(app: &Application) -> ApplicationWindow {
        // Install Poiema App Hub CSS + per-brand monogram accent rules once per display
        if let Some(display) = gtk4::gdk::Display::default() {
            let mut css = String::from(include_str!("style.css"));
            css.push_str("\n.accent-1565c0 { background-color: #1565C0; }\n");
            let mut seen_accents = std::collections::HashSet::new();
            seen_accents.insert("#1565C0");
            for entry in crate::catalog::CATALOG {
                if seen_accents.insert(entry.accent_hex) {
                    let cls = accent_css_class(entry.accent_hex);
                    css.push_str(&format!(".{cls} {{ background-color: {}; }}\n", entry.accent_hex));
                }
            }
            let provider = CssProvider::new();
            provider.load_from_data(&css);
            gtk4::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }

        let window = ApplicationWindow::builder()
            .application(app)
            .title("Poiema App Hub")
            .default_width(940)
            .default_height(680)
            .build();
        window.add_css_class("poiema-window");

        let (tx, rx) = async_channel::unbounded::<WorkerEvent>();

        let controller = Rc::new(HubController {
            state: RefCell::new(State {
                installed_flatpaks: HashMap::new(),
                webapps: webapp::load_webapps(),
                favorites: favorites::read_favorites(),
                selected_category: Category::All,
                search_query: String::new(),
                busy_target: None,
            }),
            ui: RefCell::new(None),
            tx,
        });

        let root = GtkBox::new(Orientation::Vertical, 0);

        // --- Header ---
        let header = GtkBox::new(Orientation::Horizontal, 16);
        header.add_css_class("hub-header");

        let brand_box = GtkBox::new(Orientation::Horizontal, 12);
        brand_box.set_hexpand(true);

        let app_icon = build_header_icon();
        brand_box.append(&app_icon);

        let title_col = GtkBox::new(Orientation::Vertical, 2);
        let title = Label::new(Some("Poiema App Hub"));
        title.add_css_class("hub-title");
        title.set_xalign(0.0);
        let subtitle = Label::new(Some(
            "Simple, safe apps and website shortcuts — in plain English.",
        ));
        subtitle.add_css_class("hub-subtitle");
        subtitle.set_xalign(0.0);
        title_col.append(&title);
        title_col.append(&subtitle);
        brand_box.append(&title_col);
        header.append(&brand_box);

        // Navigation tabs
        let nav_bar = GtkBox::new(Orientation::Horizontal, 4);
        nav_bar.add_css_class("nav-bar");
        nav_bar.set_valign(Align::Center);

        let tab_explore = Button::with_label("Explore Apps");
        tab_explore.add_css_class("nav-tab");
        tab_explore.add_css_class("active-tab");

        let tab_my_apps = Button::with_label("My Apps");
        tab_my_apps.add_css_class("nav-tab");

        let tab_webapp = Button::with_label("Website → App");
        tab_webapp.add_css_class("nav-tab");

        nav_bar.append(&tab_explore);
        nav_bar.append(&tab_my_apps);
        nav_bar.append(&tab_webapp);
        header.append(&nav_bar);
        root.append(&header);

        // --- Main Content Stack ---
        let stack = Stack::new();
        stack.set_vexpand(true);
        stack.set_transition_type(StackTransitionType::Crossfade);
        stack.set_transition_duration(120);

        let explore = build_explore_view(&controller);
        let my_apps = build_my_apps_view(&controller);
        let creator = build_webapp_creator_view(&controller);

        stack.add_named(&explore.root, Some("explore"));
        stack.add_named(&my_apps.root, Some("my_apps"));
        stack.add_named(&creator.root, Some("webapp"));
        stack.set_visible_child_name("explore");
        root.append(&stack);

        // --- Calm Footer ---
        let footer = GtkBox::new(Orientation::Horizontal, 12);
        footer.add_css_class("hub-footer");

        let status_left = GtkBox::new(Orientation::Horizontal, 8);
        status_left.set_hexpand(true);
        status_left.set_valign(Align::Center);

        let spinner = Spinner::new();
        spinner.set_visible(false);
        status_left.append(&spinner);

        let status_label = Label::new(Some("Checking your installed apps…"));
        status_label.add_css_class("status-text");
        status_label.set_xalign(0.0);
        status_label.set_wrap(true);
        status_left.append(&status_label);
        footer.append(&status_left);

        if command_exists("cosmic-store") {
            let store_link = Button::with_label("Need something else? Open full COSMIC Store");
            store_link.add_css_class("quiet-link");
            store_link.set_valign(Align::Center);
            let ctrl = Rc::clone(&controller);
            store_link.connect_clicked(move |_| ctrl.open_cosmic_store());
            footer.append(&store_link);
        }

        root.append(&footer);
        window.set_child(Some(&root));

        // Wire tab switches
        {
            let ctrl = Rc::clone(&controller);
            tab_explore.connect_clicked(move |_| ctrl.switch_tab("explore"));
        }
        {
            let ctrl = Rc::clone(&controller);
            tab_my_apps.connect_clicked(move |_| ctrl.switch_tab("my_apps"));
        }
        {
            let ctrl = Rc::clone(&controller);
            tab_webapp.connect_clicked(move |_| ctrl.switch_tab("webapp"));
        }

        *controller.ui.borrow_mut() = Some(UiRefs {
            window: window.clone(),
            stack,
            tab_explore,
            tab_my_apps,
            tab_webapp,
            spinner,
            status_label,
            explore,
            my_apps,
            creator,
        });

        // Initial render from instant local data (webapps + favorites)
        controller.render_all();

        // Zero-polling async event loop for background worker completions
        {
            let ctrl = Rc::clone(&controller);
            glib::MainContext::default().spawn_local(async move {
                while let Ok(event) = rx.recv().await {
                    ctrl.handle_worker_event(event);
                }
            });
        }

        // Load installed Flatpaks off the UI thread so window startup stays instant
        controller.refresh_state_async();

        window
    }

    pub fn selected_category(&self) -> Category {
        self.state.borrow().selected_category
    }

    pub fn search_query(&self) -> String {
        self.state.borrow().search_query.clone()
    }

    pub fn is_any_busy(&self) -> bool {
        self.state.borrow().busy_target.is_some()
    }

    pub fn is_busy_with(&self, id: &str) -> bool {
        self.state.borrow().busy_target.as_deref() == Some(id)
    }

    pub fn is_pinned(&self, desktop_id: &str) -> bool {
        let clean = desktop_id.trim_end_matches(".desktop");
        self.state
            .borrow()
            .favorites
            .iter()
            .any(|id| id.trim_end_matches(".desktop") == clean)
    }

    pub fn webapps(&self) -> Vec<WebApp> {
        self.state.borrow().webapps.clone()
    }

    pub fn installed_flatpaks_vec(&self) -> Vec<InstalledFlatpak> {
        self.state
            .borrow()
            .installed_flatpaks
            .values()
            .cloned()
            .collect()
    }

    pub fn is_catalog_entry_installed(&self, entry: &CatalogEntry) -> bool {
        let state = self.state.borrow();
        match entry.kind {
            AppKind::Flatpak {
                app_id,
                native_cmds,
            } => {
                state.installed_flatpaks.contains_key(app_id)
                    || native_cmds.iter().any(|cmd| command_exists(cmd))
            }
            AppKind::CuratedWebApp { slug, .. } => {
                state.webapps.iter().any(|w| w.slug == slug)
            }
        }
    }

    pub fn switch_tab(self: &Rc<Self>, name: &str) {
        if let Some(ui) = self.ui.borrow().as_ref() {
            ui.stack.set_visible_child_name(name);
            for (btn, tab_name) in [
                (&ui.tab_explore, "explore"),
                (&ui.tab_my_apps, "my_apps"),
                (&ui.tab_webapp, "webapp"),
            ] {
                if tab_name == name {
                    btn.add_css_class("active-tab");
                } else {
                    btn.remove_css_class("active-tab");
                }
            }
        }
        if name == "my_apps" {
            self.refresh_state_async();
        }
    }

    pub fn set_category(self: &Rc<Self>, category: Category) {
        {
            let mut state = self.state.borrow_mut();
            state.selected_category = category;
            state.search_query.clear();
        }
        if let Some(ui) = self.ui.borrow().as_ref() {
            if !ui.explore.search_entry.text().is_empty() {
                ui.explore.search_entry.set_text("");
            }
        }
        self.render_explore_only();
    }

    pub fn set_search_query(self: &Rc<Self>, query: String) {
        self.state.borrow_mut().search_query = query;
        self.render_explore_only();
    }

    fn set_status(&self, text: &str, spinning: bool) {
        if let Some(ui) = self.ui.borrow().as_ref() {
            ui.status_label.set_text(text);
            ui.spinner.set_visible(spinning);
            if spinning {
                ui.spinner.start();
            } else {
                ui.spinner.stop();
            }
        }
    }

    fn set_creator_feedback(&self, text: Option<&str>, is_error: bool) {
        if let Some(ui) = self.ui.borrow().as_ref() {
            let box_w = &ui.creator.feedback_box;
            box_w.remove_css_class("error-banner");
            box_w.remove_css_class("success-banner");
            match text {
                Some(msg) => {
                    box_w.add_css_class(if is_error {
                        "error-banner"
                    } else {
                        "success-banner"
                    });
                    ui.creator.feedback_label.set_text(msg);
                    box_w.set_visible(true);
                }
                None => {
                    box_w.set_visible(false);
                }
            }
        }
    }

    fn render_explore_only(self: &Rc<Self>) {
        if let Some(ui) = self.ui.borrow().as_ref() {
            render_explore(&ui.explore, self);
        }
    }

    fn render_all(self: &Rc<Self>) {
        let count_my_apps = {
            let state = self.state.borrow();
            state.webapps.len() + state.installed_flatpaks.len()
        };
        if let Some(ui) = self.ui.borrow().as_ref() {
            let tab_lbl = if count_my_apps > 0 {
                format!("My Apps ({count_my_apps})")
            } else {
                "My Apps".to_string()
            };
            ui.tab_my_apps.set_label(&tab_lbl);
            ui.creator.create_btn.set_sensitive(!self.is_any_busy());
            render_explore(&ui.explore, self);
            render_my_apps(&ui.my_apps, self);
        }
    }

    pub fn refresh_state_async(&self) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let flatpaks = flatpak::list_installed_flatpaks();
            let webapps = webapp::load_webapps();
            let favs = favorites::read_favorites();
            let _ = tx.send_blocking(WorkerEvent::Refreshed {
                flatpaks,
                webapps,
                favorites: favs,
            });
        });
    }

    pub fn toggle_pin(self: &Rc<Self>, desktop_id: &str, display_name: &str) {
        let currently_pinned = self.is_pinned(desktop_id);
        match favorites::set_pinned(desktop_id, !currently_pinned) {
            Ok(now_pinned) => {
                self.state.borrow_mut().favorites = favorites::read_favorites();
                let msg = if now_pinned {
                    format!("Pinned {display_name} to your desktop bar.")
                } else {
                    format!("Removed {display_name} from your desktop bar.")
                };
                self.set_status(&msg, false);
                self.render_all();
            }
            Err(e) => {
                self.show_notice("Could not update bar", &format!("Could not update pinned apps: {e}"));
            }
        }
    }

    pub fn install_flatpak(self: &Rc<Self>, app_id: &str, name: &str) {
        if self.is_any_busy() {
            return;
        }
        self.state.borrow_mut().busy_target = Some(app_id.to_string());
        self.set_status(&format!("Installing {name}… this may take a minute."), true);
        self.render_all();

        let tx = self.tx.clone();
        let app_id_owned = app_id.to_string();
        let name_owned = name.to_string();
        std::thread::spawn(move || {
            let result = flatpak::install_flatpak(&app_id_owned);
            let _ = tx.send_blocking(WorkerEvent::FlatpakInstalled {
                name: name_owned,
                result,
            });
        });
    }

    pub fn create_webapp(
        self: &Rc<Self>,
        name: String,
        url: String,
        preferred_slug: Option<String>,
        accent_override: Option<String>,
        pin_to_bar: bool,
    ) {
        if self.is_any_busy() {
            return;
        }
        let from_creator_tab = preferred_slug.is_none();
        if from_creator_tab {
            self.set_creator_feedback(None, false);
        }
        if let Err(err) = webapp::normalize_url(&url) {
            if from_creator_tab {
                self.set_creator_feedback(Some(&err), true);
            } else {
                self.show_notice("Check Website Address", &err);
            }
            return;
        }

        let target_key = preferred_slug
            .as_deref()
            .map(|s| format!("poiema-webapp-{s}"))
            .unwrap_or_else(|| "webapp-creator".to_string());
        self.state.borrow_mut().busy_target = Some(target_key);
        let label = if name.trim().is_empty() {
            url.trim().to_string()
        } else {
            name.trim().to_string()
        };
        self.set_status(&format!("Creating WebApp for {label}…"), true);
        self.render_all();

        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = webapp::create_webapp(
                &name,
                &url,
                preferred_slug.as_deref(),
                accent_override.as_deref(),
                pin_to_bar,
            );
            let _ = tx.send_blocking(WorkerEvent::WebAppCreated {
                from_creator_tab,
                result,
            });
        });
    }

    pub fn launch_catalog_entry(self: &Rc<Self>, entry: &CatalogEntry) {
        match entry.kind {
            AppKind::Flatpak {
                app_id,
                native_cmds,
            } => {
                let is_fp = self.state.borrow().installed_flatpaks.contains_key(app_id);
                if is_fp {
                    self.launch_flatpak_app(app_id, entry.name);
                } else if let Some(cmd) = native_cmds.iter().find(|c| command_exists(c)) {
                    match flatpak::launch_command(cmd, &[]) {
                        Ok(()) => self.set_status(&format!("Opening {}…", entry.name), false),
                        Err(e) => self.show_notice("Could not open app", &e),
                    }
                } else {
                    self.show_notice(
                        "App not installed",
                        &format!("{} does not appear to be installed yet.", entry.name),
                    );
                }
            }
            AppKind::CuratedWebApp { slug, .. } => {
                let found = self
                    .state
                    .borrow()
                    .webapps
                    .iter()
                    .find(|w| w.slug == slug)
                    .cloned();
                if let Some(app) = found {
                    self.launch_webapp(&app);
                }
            }
        }
    }

    pub fn launch_flatpak_app(&self, app_id: &str, name: &str) {
        match flatpak::launch_flatpak(app_id) {
            Ok(()) => self.set_status(&format!("Opening {name}…"), false),
            Err(e) => self.show_notice("Could not open app", &e),
        }
    }

    pub fn launch_webapp(&self, app: &WebApp) {
        match webapp::launch_webapp(app) {
            Ok(()) => self.set_status(&format!("Opening {}…", app.name), false),
            Err(e) => self.show_notice("Could not open WebApp", &e),
        }
    }

    pub fn open_cosmic_store(&self) {
        match flatpak::launch_command("cosmic-store", &[]) {
            Ok(()) => self.set_status("Opened COSMIC Store.", false),
            Err(e) => self.show_notice("Could not open COSMIC Store", &e),
        }
    }

    pub fn update_all_flatpaks(self: &Rc<Self>) {
        if self.is_any_busy() {
            return;
        }
        self.state.borrow_mut().busy_target = Some("update-all".to_string());
        self.set_status("Checking for app updates…", true);
        self.render_all();

        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = flatpak::update_user_flatpaks();
            let _ = tx.send_blocking(WorkerEvent::FlatpaksUpdated { result });
        });
    }

    pub fn confirm_remove_flatpak(self: &Rc<Self>, app_id: &str, name: &str, scope: InstallScope) {
        let Some(window) = self.ui.borrow().as_ref().map(|u| u.window.clone()) else {
            return;
        };
        let dialog = AlertDialog::builder()
            .message(format!("Remove {name}?"))
            .detail("Your personal files won't be deleted, and you can install this app again anytime.")
            .buttons(["Keep App", "Remove"])
            .cancel_button(0)
            .default_button(0)
            .modal(true)
            .build();

        let ctrl = Rc::clone(self);
        let id = app_id.to_string();
        let app_name = name.to_string();
        dialog.choose(Some(&window), gio::Cancellable::NONE, move |choice| {
            if matches!(choice, Ok(1)) {
                ctrl.remove_flatpak_confirmed(id, app_name, scope);
            }
        });
    }

    fn remove_flatpak_confirmed(self: &Rc<Self>, app_id: String, name: String, scope: InstallScope) {
        if self.is_any_busy() {
            return;
        }
        self.state.borrow_mut().busy_target = Some(app_id.clone());
        self.set_status(&format!("Removing {name}…"), true);
        self.render_all();

        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = flatpak::uninstall_flatpak(&app_id, &scope);
            if result.is_ok() {
                let _ = favorites::set_pinned(&app_id, false);
            }
            let _ = tx.send_blocking(WorkerEvent::FlatpakRemoved { name, result });
        });
    }

    pub fn confirm_remove_webapp(self: &Rc<Self>, slug: &str, name: &str) {
        let Some(window) = self.ui.borrow().as_ref().map(|u| u.window.clone()) else {
            return;
        };
        let dialog = AlertDialog::builder()
            .message(format!("Remove {name} shortcut?"))
            .detail("This only removes the desktop app shortcut. Your online account and website data stay safe.")
            .buttons(["Keep Shortcut", "Remove"])
            .cancel_button(0)
            .default_button(0)
            .modal(true)
            .build();

        let ctrl = Rc::clone(self);
        let slug_owned = slug.to_string();
        let name_owned = name.to_string();
        dialog.choose(Some(&window), gio::Cancellable::NONE, move |choice| {
            if matches!(choice, Ok(1)) {
                ctrl.remove_webapp_confirmed(slug_owned, name_owned);
            }
        });
    }

    fn remove_webapp_confirmed(self: &Rc<Self>, slug: String, name: String) {
        if self.is_any_busy() {
            return;
        }
        self.state.borrow_mut().busy_target = Some(format!("poiema-webapp-{slug}"));
        self.set_status(&format!("Removing {name}…"), true);
        self.render_all();

        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = webapp::remove_webapp(&slug);
            let _ = tx.send_blocking(WorkerEvent::WebAppRemoved { name, result });
        });
    }

    fn show_notice(&self, heading: &str, detail: &str) {
        if let Some(window) = self.ui.borrow().as_ref().map(|u| u.window.clone()) {
            let dialog = AlertDialog::builder()
                .message(heading)
                .detail(detail)
                .buttons(["OK"])
                .cancel_button(0)
                .default_button(0)
                .modal(true)
                .build();
            dialog.show(Some(&window));
        }
    }

    fn handle_worker_event(self: &Rc<Self>, event: WorkerEvent) {
        match event {
            WorkerEvent::Refreshed {
                flatpaks,
                webapps,
                favorites,
            } => {
                let count = flatpaks.len() + webapps.len();
                let busy = {
                    let mut state = self.state.borrow_mut();
                    state.installed_flatpaks = flatpaks;
                    state.webapps = webapps;
                    state.favorites = favorites;
                    state.busy_target.is_some()
                };
                if !busy {
                    let status = if flatpak::has_flatpak() {
                        format!("Ready — {count} installed apps and WebApps.")
                    } else {
                        "Ready — Website-to-WebApp creator is active.".to_string()
                    };
                    self.set_status(&status, false);
                }
                self.render_all();
            }
            WorkerEvent::FlatpakInstalled { name, result } => {
                self.state.borrow_mut().busy_target = None;
                match result {
                    Ok(()) => {
                        self.set_status(
                            &format!("{name} is ready! Click Open or Pin to Bar anytime."),
                            false,
                        );
                        self.refresh_state_async();
                    }
                    Err(err) => {
                        self.set_status("Could not finish installing app.", false);
                        self.show_notice(&format!("Could not install {name}"), &err);
                        self.render_all();
                    }
                }
            }
            WorkerEvent::FlatpakRemoved { name, result } => {
                self.state.borrow_mut().busy_target = None;
                match result {
                    Ok(()) => {
                        self.set_status(&format!("Removed {name}."), false);
                        self.refresh_state_async();
                    }
                    Err(err) => {
                        self.set_status("Could not remove app.", false);
                        self.show_notice(&format!("Could not remove {name}"), &err);
                        self.render_all();
                    }
                }
            }
            WorkerEvent::FlatpaksUpdated { result } => {
                self.state.borrow_mut().busy_target = None;
                match result {
                    Ok(msg) => {
                        self.set_status(&msg, false);
                        self.refresh_state_async();
                    }
                    Err(err) => {
                        self.set_status("Could not check for updates.", false);
                        self.show_notice("App Update Check", &err);
                        self.render_all();
                    }
                }
            }
            WorkerEvent::WebAppCreated {
                from_creator_tab,
                result,
            } => {
                self.state.borrow_mut().busy_target = None;
                match result {
                    Ok(app) => {
                        let msg = format!(
                            "{} has been added! You can open it from My Apps or your desktop bar.",
                            app.name
                        );
                        self.set_status(&msg, false);
                        if from_creator_tab {
                            if let Some(ui) = self.ui.borrow().as_ref() {
                                ui.creator.url_entry.set_text("");
                                ui.creator.name_entry.set_text("");
                            }
                            self.set_creator_feedback(Some(&msg), false);
                        }
                        self.refresh_state_async();
                    }
                    Err(err) => {
                        self.set_status("Could not create WebApp.", false);
                        if from_creator_tab {
                            self.set_creator_feedback(Some(&err), true);
                        } else {
                            self.show_notice("Could not create WebApp", &err);
                        }
                        self.render_all();
                    }
                }
            }
            WorkerEvent::WebAppRemoved { name, result } => {
                self.state.borrow_mut().busy_target = None;
                match result {
                    Ok(()) => {
                        self.set_status(&format!("Removed {name} shortcut."), false);
                        self.refresh_state_async();
                    }
                    Err(err) => {
                        self.set_status("Could not remove WebApp.", false);
                        self.show_notice(&format!("Could not remove {name}"), &err);
                        self.render_all();
                    }
                }
            }
        }
    }
}

pub fn clear_box(container: &GtkBox) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

fn accent_css_class(hex: &str) -> String {
    let clean: String = hex
        .trim_start_matches('#')
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .collect::<String>()
        .to_lowercase();
    if clean.len() == 6 {
        format!("accent-{clean}")
    } else {
        "accent-1565c0".to_string()
    }
}

fn build_header_icon() -> gtk4::Widget {
    if let Some(display) = gtk4::gdk::Display::default() {
        if IconTheme::for_display(&display).has_icon("poiema-app-hub") {
            let img = Image::from_icon_name("poiema-app-hub");
            img.set_pixel_size(46);
            return img.upcast();
        }
    }

    let mut candidates = vec![std::path::PathBuf::from(
        "/usr/share/icons/hicolor/scalable/apps/poiema-app-hub.svg",
    )];
    if let Some(home) = std::env::var_os("HOME") {
        candidates.push(
            std::path::PathBuf::from(home)
                .join(".local/share/icons/hicolor/scalable/apps/poiema-app-hub.svg"),
        );
    }
    for path in candidates {
        if path.is_file() {
            let img = Image::from_file(&path);
            img.set_pixel_size(46);
            return img.upcast();
        }
    }

    build_monogram_tile("Poiema", "#1565C0").upcast()
}

pub fn build_monogram_tile(name: &str, accent_hex: &str) -> GtkBox {
    let tile = GtkBox::new(Orientation::Horizontal, 0);
    tile.add_css_class("monogram-tile");
    tile.add_css_class(&accent_css_class(accent_hex));
    tile.set_size_request(52, 52);
    tile.set_hexpand(false);
    tile.set_vexpand(false);
    tile.set_valign(Align::Center);
    tile.set_halign(Align::Start);

    let initial = name
        .trim()
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "A".to_string());

    let lbl = Label::new(Some(&initial));
    lbl.add_css_class("monogram-letter");
    lbl.set_size_request(52, 52);
    lbl.set_halign(Align::Center);
    lbl.set_valign(Align::Center);
    tile.append(&lbl);
    tile
}

fn wrap_image_tile(img: Image) -> GtkBox {
    let tile = GtkBox::new(Orientation::Horizontal, 0);
    tile.add_css_class("icon-tile");
    tile.set_size_request(52, 52);
    tile.set_hexpand(false);
    tile.set_vexpand(false);
    tile.set_valign(Align::Center);
    tile.set_halign(Align::Start);
    img.set_pixel_size(44);
    img.set_size_request(44, 44);
    img.set_halign(Align::Center);
    img.set_valign(Align::Center);
    tile.append(&img);
    tile
}

pub fn build_file_or_monogram_tile(icon_path: &str, name: &str, accent_hex: &str) -> GtkBox {
    if !icon_path.is_empty() && Path::new(icon_path).is_file() {
        return wrap_image_tile(Image::from_file(icon_path));
    }
    build_monogram_tile(name, accent_hex)
}

pub fn build_app_icon_tile(app_id: &str, name: &str, accent_hex: &str) -> GtkBox {
    if let Some(display) = gtk4::gdk::Display::default() {
        let theme = IconTheme::for_display(&display);
        if theme.has_icon(app_id) {
            return wrap_image_tile(Image::from_icon_name(app_id));
        }
    }
    build_monogram_tile(name, accent_hex)
}

pub fn build_catalog_icon_tile(entry: &CatalogEntry, controller: &HubController) -> GtkBox {
    match entry.kind {
        AppKind::Flatpak { app_id, .. } => {
            build_app_icon_tile(app_id, entry.name, entry.accent_hex)
        }
        AppKind::CuratedWebApp { slug, .. } => {
            if let Some(webapp) = controller.webapps().into_iter().find(|w| w.slug == slug) {
                if !webapp.icon_path.is_empty() && Path::new(&webapp.icon_path).is_file() {
                    return wrap_image_tile(Image::from_file(&webapp.icon_path));
                }
            }
            build_monogram_tile(entry.name, entry.accent_hex)
        }
    }
}
