//! Unified Poiema Home GTK4 Start-Menu popup & state controller.
//!
//! Combines My Computer (Files, Settings, Desktop Look, Online Accounts, smart
//! in-place Remote Help, Backups & Welcome Guide), My Apps, Get Apps, and a
//! focused "+ Add a Website" modal into one calm, single-column Rust + GTK4 app.

pub mod computer;
pub mod explore;
pub mod my_apps;
pub mod webapp_creator;

use gtk4::gdk;
use gtk4::prelude::*;
use gtk4::{
    gio, glib, Align, AlertDialog, Application, ApplicationWindow, Box as GtkBox, Button,
    CssProvider, EventControllerKey, IconTheme, Image, Label, Orientation, ScrolledWindow,
    SearchEntry, Spinner, Stack, StackTransitionType,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use crate::care::{self, CareStatus};
use crate::catalog::{
    filter_catalog, filter_computer_actions, AppKind, CatalogEntry, Category, ComputerActionKind,
};
use crate::desktop_apps::{self, DesktopApp};
use crate::favorites;
use crate::flatpak::{self, command_exists, InstallScope, InstalledFlatpak};
use crate::layer_shell::{self, LayoutPreset};
use crate::webapp::{self, WebApp};

use computer::{build_computer_row, build_computer_view, render_computer, ComputerWidgets};
use explore::{build_catalog_row, build_explore_view, render_explore, ExploreWidgets};
use my_apps::{
    build_desktop_app_row, build_my_apps_view, build_webapp_row, render_my_apps, MyAppsWidgets,
};

enum WorkerEvent {
    Refreshed {
        flatpaks: HashMap<String, InstalledFlatpak>,
        webapps: Vec<WebApp>,
        desktop_apps: Vec<DesktopApp>,
        favorites: Vec<String>,
        care: CareStatus,
    },
    FlatpakInstalled {
        app_id: String,
        name: String,
        launch_after: bool,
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
        switch_to_my_apps: bool,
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
    desktop_apps: Vec<DesktopApp>,
    favorites: Vec<String>,
    care: CareStatus,
    selected_category: Category,
    search_query: String,
    active_tab: String,
    busy_target: Option<String>,
    layout: LayoutPreset,
    is_dark: bool,
    is_layer_shell_menu: bool,
    modal_open: bool,
}

struct UiRefs {
    window: ApplicationWindow,
    stack: Stack,
    search_entry: SearchEntry,
    search_scroll: ScrolledWindow,
    search_results_box: GtkBox,
    tab_computer: Button,
    tab_my_apps: Button,
    tab_get_apps: Button,
    spinner: Spinner,
    status_label: Label,
    computer: ComputerWidgets,
    my_apps: MyAppsWidgets,
    explore: ExploreWidgets,
}

pub struct HubController {
    state: RefCell<State>,
    ui: RefCell<Option<UiRefs>>,
    tx: async_channel::Sender<WorkerEvent>,
}

impl HubController {
    pub fn build_window(
        app: &Application,
        initial_tab: Option<&str>,
        force_window: bool,
    ) -> (Rc<Self>, ApplicationWindow) {
        let is_dark = layer_shell::is_cosmic_dark_mode();
        let layout = layer_shell::detect_active_layout();

        // Install Poiema Home CSS + per-brand monogram accent classes once per display
        if let Some(display) = gdk::Display::default() {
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
            for action in crate::catalog::COMPUTER_ACTIONS {
                if seen_accents.insert(action.accent_hex) {
                    let cls = accent_css_class(action.accent_hex);
                    css.push_str(&format!(".{cls} {{ background-color: {}; }}\n", action.accent_hex));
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
            .title("Poiema Home")
            .default_width(640)
            .default_height(580)
            .resizable(force_window)
            .build();
        window.add_css_class("poiema-window");
        if is_dark {
            window.add_css_class("poiema-dark");
        }

        let is_layer_shell_menu = if force_window {
            false
        } else {
            let ok = layer_shell::configure_as_menu(&window, layout.anchor_style());
            if ok {
                window.set_decorated(false);
                window.add_css_class("poiema-menu-popup");
            }
            ok
        };

        let start_tab = initial_tab.unwrap_or("computer").to_string();
        let (tx, rx) = async_channel::unbounded::<WorkerEvent>();

        let controller = Rc::new(HubController {
            state: RefCell::new(State {
                installed_flatpaks: HashMap::new(),
                webapps: webapp::load_webapps(),
                desktop_apps: Vec::new(),
                favorites: favorites::read_favorites(),
                care: CareStatus::default(),
                selected_category: Category::All,
                search_query: String::new(),
                active_tab: start_tab.clone(),
                busy_target: None,
                layout,
                is_dark,
                is_layer_shell_menu,
                modal_open: false,
            }),
            ui: RefCell::new(None),
            tx,
        });

        let root = GtkBox::new(Orientation::Vertical, 0);
        root.add_css_class("poiema-menu-frame");

        // --- Single-Row Header: Brand + 3 Rooms ---
        let header = GtkBox::new(Orientation::Horizontal, 12);
        header.add_css_class("hub-header");

        let brand_box = GtkBox::new(Orientation::Horizontal, 10);
        brand_box.set_hexpand(true);
        brand_box.set_valign(Align::Center);

        let app_icon = build_header_icon();
        brand_box.append(&app_icon);

        let title = Label::new(Some("Poiema Home"));
        title.add_css_class("hub-title");
        title.set_xalign(0.0);
        brand_box.append(&title);
        header.append(&brand_box);

        let nav_bar = GtkBox::new(Orientation::Horizontal, 4);
        nav_bar.add_css_class("nav-bar");
        nav_bar.set_valign(Align::Center);

        let tab_computer = Button::with_label("My Computer");
        tab_computer.add_css_class("nav-tab");

        let tab_my_apps = Button::with_label("My Apps");
        tab_my_apps.add_css_class("nav-tab");

        let tab_get_apps = Button::with_label("Get Apps");
        tab_get_apps.add_css_class("nav-tab");

        nav_bar.append(&tab_computer);
        nav_bar.append(&tab_my_apps);
        nav_bar.append(&tab_get_apps);
        header.append(&nav_bar);
        root.append(&header);

        // --- Single Universal Search Bar ---
        let search_wrap = GtkBox::new(Orientation::Horizontal, 0);
        search_wrap.add_css_class("search-strip");

        let search_entry = SearchEntry::new();
        search_entry.set_placeholder_text(Some(
            "Find an app, setting, file, or website…",
        ));
        search_entry.add_css_class("hub-search");
        search_entry.set_hexpand(true);
        {
            let ctrl = Rc::clone(&controller);
            search_entry.connect_search_changed(move |entry| {
                ctrl.set_search_query(entry.text().to_string());
            });
        }
        {
            let ctrl = Rc::clone(&controller);
            search_entry.connect_activate(move |_| {
                ctrl.activate_top_search_result();
            });
        }
        search_wrap.append(&search_entry);
        root.append(&search_wrap);

        // --- Main Content Area: Universal Search Results OR Active Tab Stack ---
        let stack = Stack::new();
        stack.set_vexpand(true);
        stack.set_transition_type(StackTransitionType::Crossfade);
        stack.set_transition_duration(100);

        let computer = build_computer_view(&controller);
        let my_apps = build_my_apps_view(&controller);
        let explore = build_explore_view(&controller);

        stack.add_named(&computer.root, Some("computer"));
        stack.add_named(&my_apps.root, Some("my_apps"));
        stack.add_named(&explore.root, Some("get_apps"));
        stack.set_visible_child_name(&start_tab);
        root.append(&stack);

        let search_scroll = ScrolledWindow::new();
        search_scroll.set_vexpand(true);
        search_scroll.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
        search_scroll.set_visible(false);

        let search_results_box = GtkBox::new(Orientation::Vertical, 10);
        search_results_box.set_margin_top(14);
        search_results_box.set_margin_bottom(14);
        search_results_box.set_margin_start(16);
        search_results_box.set_margin_end(16);
        search_scroll.set_child(Some(&search_results_box));
        root.append(&search_scroll);

        // --- Quiet Status Footer (No store link here — store link lives strictly on Get Apps) ---
        let footer = GtkBox::new(Orientation::Horizontal, 8);
        footer.add_css_class("hub-footer");

        let spinner = Spinner::new();
        spinner.set_visible(false);
        footer.append(&spinner);

        let status_label = Label::new(Some("Ready"));
        status_label.add_css_class("status-text");
        status_label.set_xalign(0.0);
        status_label.set_hexpand(true);
        status_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        footer.append(&status_label);
        root.append(&footer);

        window.set_child(Some(&root));

        // Wire tab clicks
        {
            let ctrl = Rc::clone(&controller);
            tab_computer.connect_clicked(move |_| ctrl.switch_tab("computer"));
        }
        {
            let ctrl = Rc::clone(&controller);
            tab_my_apps.connect_clicked(move |_| ctrl.switch_tab("my_apps"));
        }
        {
            let ctrl = Rc::clone(&controller);
            tab_get_apps.connect_clicked(move |_| ctrl.switch_tab("get_apps"));
        }

        // Start-Menu dismissal: Escape key & click-outside (focus loss)
        let key_ctrl = EventControllerKey::new();
        {
            let ctrl = Rc::clone(&controller);
            key_ctrl.connect_key_pressed(move |_, key, _, _| {
                if key == gdk::Key::Escape && !ctrl.is_modal_open() {
                    if !ctrl.search_query().is_empty() {
                        ctrl.clear_search();
                    } else {
                        ctrl.dismiss_menu();
                    }
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            });
        }
        window.add_controller(key_ctrl);

        if is_layer_shell_menu {
            let ctrl = Rc::clone(&controller);
            window.connect_is_active_notify(move |win| {
                if !win.is_active() && win.is_visible() && !ctrl.is_modal_open() {
                    ctrl.dismiss_menu();
                }
            });
        }

        // If user closes window while a Flatpak install is running, hide instead of killing it
        {
            let ctrl = Rc::clone(&controller);
            window.connect_close_request(move |win| {
                if ctrl.is_any_busy() {
                    win.set_visible(false);
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            });
        }

        *controller.ui.borrow_mut() = Some(UiRefs {
            window: window.clone(),
            stack,
            search_entry,
            search_scroll,
            search_results_box,
            tab_computer,
            tab_my_apps,
            tab_get_apps,
            spinner,
            status_label,
            computer,
            my_apps,
            explore,
        });

        controller.sync_tab_styles(&start_tab);
        controller.render_all();

        // Zero-polling async worker channel
        {
            let ctrl = Rc::clone(&controller);
            glib::MainContext::default().spawn_local(async move {
                while let Ok(event) = rx.recv().await {
                    ctrl.handle_worker_event(event);
                }
            });
        }

        controller.refresh_state_async();

        (controller, window)
    }

    /// Handles clicking the Home button again (or launching with `--tab=...`) while
    /// an instance is already running: toggles visibility like a Start Menu, or
    /// brings the menu forward on the requested tab.
    pub fn handle_reinvoke(self: &Rc<Self>, requested_tab: Option<&str>) {
        let Some(window) = self.window() else {
            return;
        };

        if let Some(tab) = requested_tab {
            self.switch_tab(tab);
            window.set_visible(true);
            window.present();
            self.refresh_state_async();
            return;
        }

        if window.is_visible() && self.state.borrow().is_layer_shell_menu {
            self.dismiss_menu();
        } else {
            // Refresh live layout/dark-mode state on reopen
            let dark = layer_shell::is_cosmic_dark_mode();
            let layout = layer_shell::detect_active_layout();
            {
                let mut st = self.state.borrow_mut();
                st.is_dark = dark;
                st.layout = layout;
            }
            if dark {
                window.add_css_class("poiema-dark");
            } else {
                window.remove_css_class("poiema-dark");
            }
            window.set_visible(true);
            window.present();
            self.refresh_state_async();
        }
    }

    pub fn dismiss_menu(&self) {
        let Some(window) = self.window() else {
            return;
        };
        if self.is_any_busy() {
            // Keep process alive silently in background until install/update completes
            window.set_visible(false);
        } else {
            window.close();
        }
    }

    pub fn window(&self) -> Option<ApplicationWindow> {
        self.ui.borrow().as_ref().map(|u| u.window.clone())
    }

    pub fn is_dark_mode(&self) -> bool {
        self.state.borrow().is_dark
    }

    pub fn is_modal_open(&self) -> bool {
        self.state.borrow().modal_open
    }

    pub fn set_modal_open(&self, open: bool) {
        self.state.borrow_mut().modal_open = open;
    }

    pub fn active_layout_name(&self) -> &'static str {
        self.state.borrow().layout.display_name()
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

    pub fn is_remote_help_installed(&self) -> bool {
        command_exists("rustdesk")
            || self
                .state
                .borrow()
                .installed_flatpaks
                .contains_key("com.rustdesk.RustDesk")
    }

    pub fn webapps(&self) -> Vec<WebApp> {
        self.state.borrow().webapps.clone()
    }

    pub fn desktop_apps(&self) -> Vec<DesktopApp> {
        self.state.borrow().desktop_apps.clone()
    }

    pub fn care_status(&self) -> CareStatus {
        self.state.borrow().care.clone()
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
            AppKind::CuratedWebApp { slug, .. } => state.webapps.iter().any(|w| w.slug == slug),
        }
    }

    fn sync_tab_styles(&self, active: &str) {
        if let Some(ui) = self.ui.borrow().as_ref() {
            for (btn, tab_name) in [
                (&ui.tab_computer, "computer"),
                (&ui.tab_my_apps, "my_apps"),
                (&ui.tab_get_apps, "get_apps"),
            ] {
                if tab_name == active {
                    btn.add_css_class("active-tab");
                } else {
                    btn.remove_css_class("active-tab");
                }
            }
        }
    }

    pub fn switch_tab(self: &Rc<Self>, name: &str) {
        {
            let mut st = self.state.borrow_mut();
            st.active_tab = name.to_string();
            st.search_query.clear();
        }
        if let Some(ui) = self.ui.borrow().as_ref() {
            if !ui.search_entry.text().is_empty() {
                ui.search_entry.set_text("");
            }
            ui.stack.set_visible_child_name(name);
            ui.search_scroll.set_visible(false);
            ui.stack.set_visible(true);
        }
        self.sync_tab_styles(name);
        if name == "my_apps" {
            self.refresh_state_async();
        }
    }

    pub fn set_category(self: &Rc<Self>, category: Category) {
        self.state.borrow_mut().selected_category = category;
        if let Some(ui) = self.ui.borrow().as_ref() {
            render_explore(&ui.explore, self);
        }
    }

    pub fn clear_search(self: &Rc<Self>) {
        if let Some(ui) = self.ui.borrow().as_ref() {
            ui.search_entry.set_text("");
        }
        self.set_search_query(String::new());
    }

    pub fn set_search_query(self: &Rc<Self>, query: String) {
        self.state.borrow_mut().search_query = query;
        self.render_search_view();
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

    fn render_search_view(self: &Rc<Self>) {
        let query = self.search_query();
        let trimmed = query.trim().to_string();

        let Some(ui) = self.ui.borrow().as_ref().map(|u| {
            (
                u.stack.clone(),
                u.search_scroll.clone(),
                u.search_results_box.clone(),
            )
        }) else {
            return;
        };
        let (stack, search_scroll, results_box) = ui;

        if trimmed.is_empty() {
            search_scroll.set_visible(false);
            stack.set_visible(true);
            return;
        }

        stack.set_visible(false);
        search_scroll.set_visible(true);
        clear_box(&results_box);

        let top_row = GtkBox::new(Orientation::Horizontal, 8);
        let lbl = Label::new(Some(&format!("Results for \"{trimmed}\"")));
        lbl.add_css_class("section-note");
        lbl.set_xalign(0.0);
        lbl.set_hexpand(true);
        top_row.append(&lbl);

        let clear_btn = Button::with_label("Clear");
        clear_btn.add_css_class("quiet-link");
        {
            let ctrl = Rc::clone(self);
            clear_btn.connect_clicked(move |_| ctrl.clear_search());
        }
        top_row.append(&clear_btn);
        results_box.append(&top_row);

        let comp_hits = filter_computer_actions(&trimmed);
        let cat_hits = filter_catalog(Category::All, &trimmed);
        let cat_desktop_ids: std::collections::HashSet<String> =
            cat_hits.iter().map(|c| c.desktop_id()).collect();
        let q_lower = trimmed.to_lowercase();
        let custom_webapps: Vec<WebApp> = self
            .webapps()
            .into_iter()
            .filter(|w| {
                let in_cat = crate::catalog::CATALOG.iter().any(|c| match c.kind {
                    AppKind::CuratedWebApp { slug, .. } => slug == w.slug,
                    _ => false,
                });
                if in_cat {
                    return false;
                }
                let hay = format!("{} {} website webapp", w.name, w.url).to_lowercase();
                q_lower.split_whitespace().all(|tok| hay.contains(tok))
            })
            .collect();
        let desktop_hits: Vec<DesktopApp> = self
            .desktop_apps()
            .into_iter()
            .filter(|app| !cat_desktop_ids.contains(&app.desktop_id) && app.matches_query(&trimmed))
            .collect();

        if !comp_hits.is_empty()
            || !custom_webapps.is_empty()
            || !desktop_hits.is_empty()
            || !cat_hits.is_empty()
        {
            let card = GtkBox::new(Orientation::Vertical, 0);
            card.add_css_class("list-card");

            let mut first = true;
            for action in comp_hits {
                let row = build_computer_row(action, self);
                if !first {
                    row.add_css_class("list-row-sep");
                }
                first = false;
                card.append(&row);
            }
            for wa in &custom_webapps {
                let row = build_webapp_row(wa, true, self);
                if !first {
                    row.add_css_class("list-row-sep");
                }
                first = false;
                card.append(&row);
            }
            for app in &desktop_hits {
                let row = build_desktop_app_row(app, self);
                if !first {
                    row.add_css_class("list-row-sep");
                }
                first = false;
                card.append(&row);
            }
            for entry in cat_hits {
                let row = build_catalog_row(entry, self);
                if !first {
                    row.add_css_class("list-row-sep");
                }
                first = false;
                card.append(&row);
            }
            results_box.append(&card);
        }

        // Zero-dead-end fallback: turn searched site/name into a Website App
        let web_cta = GtkBox::new(Orientation::Horizontal, 10);
        web_cta.add_css_class("empty-state");

        let cta_lbl = Label::new(Some(&format!(
            "Want \"{trimmed}\" as its own desktop app?"
        )));
        cta_lbl.add_css_class("card-detail");
        cta_lbl.set_xalign(0.0);
        cta_lbl.set_wrap(true);
        cta_lbl.set_hexpand(true);
        cta_lbl.set_valign(Align::Center);
        web_cta.append(&cta_lbl);

        let cta_btn = Button::with_label("+ Add as Website App");
        cta_btn.add_css_class("poiema-secondary");
        cta_btn.set_valign(Align::Center);
        {
            let ctrl = Rc::clone(self);
            let prefill = trimmed.clone();
            cta_btn.connect_clicked(move |_| ctrl.open_webapp_modal(Some(&prefill)));
        }
        web_cta.append(&cta_btn);
        results_box.append(&web_cta);
    }

    fn render_all(self: &Rc<Self>) {
        let count_my_apps = {
            let state = self.state.borrow();
            state.webapps.len() + state.installed_flatpaks.len() + state.desktop_apps.len()
        };
        if let Some(ui) = self.ui.borrow().as_ref() {
            let tab_lbl = if count_my_apps > 0 {
                format!("My Apps ({count_my_apps})")
            } else {
                "My Apps".to_string()
            };
            ui.tab_my_apps.set_label(&tab_lbl);
            render_computer(&ui.computer, self);
            render_my_apps(&ui.my_apps, self);
            render_explore(&ui.explore, self);
        }
        if !self.search_query().trim().is_empty() {
            self.render_search_view();
        }
    }

    pub fn open_webapp_modal(self: &Rc<Self>, prefill: Option<&str>) {
        webapp_creator::open_webapp_dialog(self, prefill);
    }

    pub fn refresh_state_async(&self) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            favorites::prune_retired_favorites();
            let flatpaks = flatpak::list_installed_flatpaks();
            let webapps = webapp::load_webapps();
            let mut exclude_ids: std::collections::HashSet<String> =
                flatpaks.keys().cloned().collect();
            for wa in &webapps {
                exclude_ids.insert(wa.desktop_id.clone());
            }
            let desktop_apps = desktop_apps::load_desktop_apps(&exclude_ids);
            let favs = favorites::read_favorites();
            let care = care::load_care_status();
            let _ = tx.send_blocking(WorkerEvent::Refreshed {
                flatpaks,
                webapps,
                desktop_apps,
                favorites: favs,
                care,
            });
        });
    }

    fn activate_top_search_result(self: &Rc<Self>) {
        let query = self.search_query();
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return;
        }
        let comp_hits = filter_computer_actions(trimmed);
        if let Some(first_action) = comp_hits.first() {
            self.run_computer_action(first_action.kind);
            return;
        }
        let q_lower = trimmed.to_lowercase();
        if let Some(webapp) = self.webapps().into_iter().find(|w| {
            let hay = format!("{} {} website webapp", w.name, w.url).to_lowercase();
            q_lower.split_whitespace().all(|tok| hay.contains(tok))
        }) {
            self.launch_webapp(&webapp);
            return;
        }
        if let Some(desktop_app) = self
            .desktop_apps()
            .into_iter()
            .find(|a| a.matches_query(trimmed))
        {
            self.launch_desktop_app(&desktop_app);
            return;
        }
        let cat_hits = filter_catalog(Category::All, trimmed);
        if let Some(entry) = cat_hits
            .into_iter()
            .find(|e| self.is_catalog_entry_installed(e))
        {
            self.launch_catalog_entry(entry);
        }
    }

    pub fn run_computer_action(self: &Rc<Self>, kind: ComputerActionKind) {
        match kind {
            ComputerActionKind::Files => {
                let res = if command_exists("cosmic-files") {
                    flatpak::launch_command("cosmic-files", &[])
                } else {
                    let home = std::env::var("HOME").unwrap_or_else(|_| "/".to_string());
                    flatpak::launch_command("xdg-open", &[&home])
                };
                self.handle_launch_result("Files & Photos", res);
            }
            ComputerActionKind::Settings => {
                let res = if command_exists("cosmic-settings") {
                    flatpak::launch_command("cosmic-settings", &[])
                } else {
                    flatpak::launch_command("poiema-layout-picker", &[])
                };
                self.handle_launch_result("Poiema Settings", res);
            }
            ComputerActionKind::Wallpaper => {
                let res = if command_exists("cosmic-settings") {
                    flatpak::launch_command("cosmic-settings", &["wallpaper"])
                } else {
                    flatpak::launch_command("poiema-layout-picker", &[])
                };
                self.handle_launch_result("Wallpaper Settings", res);
            }
            ComputerActionKind::Layout => {
                let res = flatpak::launch_command("poiema-layout-picker", &[]);
                self.handle_launch_result("Desktop Look", res);
            }
            ComputerActionKind::Accounts => {
                let res = flatpak::launch_command("gnome-online-accounts-gtk", &[]);
                self.handle_launch_result("Online Accounts", res);
            }
            ComputerActionKind::RemoteHelp => {
                if command_exists("rustdesk") {
                    let res = flatpak::launch_command("rustdesk", &[]);
                    self.handle_launch_result("Remote Help", res);
                } else if self
                    .state
                    .borrow()
                    .installed_flatpaks
                    .contains_key("com.rustdesk.RustDesk")
                {
                    self.launch_flatpak_app("com.rustdesk.RustDesk", "Remote Help");
                } else {
                    // Install RustDesk directly in place instead of showing a dead-end alert!
                    self.install_flatpak_with_launch("com.rustdesk.RustDesk", "RustDesk", true);
                }
            }
            ComputerActionKind::Backups => {
                if command_exists("deja-dup") {
                    let res = flatpak::launch_command("deja-dup", &[]);
                    self.handle_launch_result("Personal Backups", res);
                } else {
                    self.switch_tab("get_apps");
                }
            }
            ComputerActionKind::Welcome => {
                let res = flatpak::launch_command("poiema-welcome", &[]);
                self.handle_launch_result("Welcome Guide", res);
            }
        }
    }

    fn handle_launch_result(self: &Rc<Self>, name: &str, res: Result<(), String>) {
        match res {
            Ok(()) => {
                self.set_status(&format!("Opening {name}…"), false);
                if self.state.borrow().is_layer_shell_menu {
                    self.dismiss_menu();
                }
            }
            Err(e) => self.show_notice(&format!("Could not open {name}"), &e),
        }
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
                self.show_notice(
                    "Could not update bar",
                    &format!("Could not update pinned apps: {e}"),
                );
            }
        }
    }

    pub fn install_flatpak(self: &Rc<Self>, app_id: &str, name: &str) {
        self.install_flatpak_with_launch(app_id, name, false);
    }

    fn install_flatpak_with_launch(
        self: &Rc<Self>,
        app_id: &str,
        name: &str,
        launch_after: bool,
    ) {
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
                app_id: app_id_owned,
                name: name_owned,
                launch_after,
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
        let switch_to_my_apps = preferred_slug.is_none();
        if let Err(err) = webapp::normalize_url(&url) {
            self.show_notice("Check Website Address", &err);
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
        self.set_status(&format!("Adding {label}…"), true);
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
                switch_to_my_apps,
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
                    let res = flatpak::launch_command(cmd, &[]);
                    self.handle_launch_result(entry.name, res);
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

    pub fn launch_flatpak_app(self: &Rc<Self>, app_id: &str, name: &str) {
        let res = flatpak::launch_flatpak(app_id);
        self.handle_launch_result(name, res);
    }

    pub fn launch_webapp(self: &Rc<Self>, app: &WebApp) {
        let res = webapp::launch_webapp(app);
        self.handle_launch_result(&app.name, res);
    }

    pub fn launch_desktop_app(self: &Rc<Self>, app: &DesktopApp) {
        let res = desktop_apps::launch_desktop_app(app);
        self.handle_launch_result(&app.name, res);
    }

    pub fn open_app_store(self: &Rc<Self>) {
        let res = flatpak::launch_command("cosmic-store", &[]);
        self.handle_launch_result("Poiema App Store", res);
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

    pub fn confirm_restart_computer(self: &Rc<Self>) {
        let Some(window) = self.window() else {
            return;
        };
        self.set_modal_open(true);
        let dialog = AlertDialog::builder()
            .message("Restart Project Poiema?")
            .detail(
                "Your staged system update will apply cleanly during restart. Your files stay safe, and automatic rollback protects you if anything goes wrong.",
            )
            .buttons(["Not Yet", "Restart Now"])
            .cancel_button(0)
            .default_button(1)
            .modal(true)
            .build();

        let ctrl = Rc::clone(self);
        dialog.choose(Some(&window), gio::Cancellable::NONE, move |choice| {
            ctrl.set_modal_open(false);
            if matches!(choice, Ok(1)) {
                let res = flatpak::launch_command("systemctl", &["reboot"]);
                ctrl.handle_launch_result("Restart", res);
            }
        });
    }

    pub fn confirm_remove_flatpak(self: &Rc<Self>, app_id: &str, name: &str, scope: InstallScope) {
        let Some(window) = self.window() else {
            return;
        };
        self.set_modal_open(true);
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
            ctrl.set_modal_open(false);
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
        let Some(window) = self.window() else {
            return;
        };
        self.set_modal_open(true);
        let dialog = AlertDialog::builder()
            .message(format!("Remove {name}?"))
            .detail("This only removes the desktop shortcut. Your online account and website data stay safe.")
            .buttons(["Keep App", "Remove"])
            .cancel_button(0)
            .default_button(0)
            .modal(true)
            .build();

        let ctrl = Rc::clone(self);
        let slug_owned = slug.to_string();
        let name_owned = name.to_string();
        dialog.choose(Some(&window), gio::Cancellable::NONE, move |choice| {
            ctrl.set_modal_open(false);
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

    fn show_notice(self: &Rc<Self>, heading: &str, detail: &str) {
        if let Some(window) = self.window() {
            self.set_modal_open(true);
            let dialog = AlertDialog::builder()
                .message(heading)
                .detail(detail)
                .buttons(["OK"])
                .cancel_button(0)
                .default_button(0)
                .modal(true)
                .build();
            let ctrl = Rc::clone(self);
            dialog.choose(Some(&window), gio::Cancellable::NONE, move |_| {
                ctrl.set_modal_open(false);
            });
        }
    }

    fn notify_if_hidden(&self, summary: &str, body: &str) {
        let hidden = self.window().map(|w| !w.is_visible()).unwrap_or(false);
        if hidden && command_exists("notify-send") {
            let _ = flatpak::launch_command(
                "notify-send",
                &["-a", "Poiema Home", "-i", "poiema-home", summary, body],
            );
        }
    }

    fn maybe_exit_if_hidden(&self) {
        if !self.is_any_busy() {
            if let Some(win) = self.window() {
                if !win.is_visible() {
                    win.close();
                }
            }
        }
    }

    fn handle_worker_event(self: &Rc<Self>, event: WorkerEvent) {
        match event {
            WorkerEvent::Refreshed {
                flatpaks,
                webapps,
                desktop_apps,
                favorites,
                care,
            } => {
                let count = flatpaks.len() + webapps.len() + desktop_apps.len();
                let busy = {
                    let mut state = self.state.borrow_mut();
                    state.installed_flatpaks = flatpaks;
                    state.webapps = webapps;
                    state.desktop_apps = desktop_apps;
                    state.favorites = favorites;
                    state.care = care;
                    state.busy_target.is_some()
                };
                if !busy {
                    let status = if count > 0 {
                        format!("Ready · {count} installed apps")
                    } else {
                        "Ready".to_string()
                    };
                    self.set_status(&status, false);
                }
                self.render_all();
            }
            WorkerEvent::FlatpakInstalled {
                app_id,
                name,
                launch_after,
                result,
            } => {
                self.state.borrow_mut().busy_target = None;
                match result {
                    Ok(()) => {
                        let msg = format!("{name} is ready!");
                        self.set_status(&msg, false);
                        self.notify_if_hidden("App Ready", &format!("{name} has been installed."));
                        self.refresh_state_async();
                        if launch_after {
                            self.launch_flatpak_app(&app_id, &name);
                        }
                    }
                    Err(err) => {
                        self.set_status("Could not finish installing app.", false);
                        self.notify_if_hidden("Install Could Not Finish", &err);
                        if self.window().map(|w| w.is_visible()).unwrap_or(false) {
                            self.show_notice(&format!("Could not install {name}"), &err);
                        }
                        self.render_all();
                    }
                }
                self.maybe_exit_if_hidden();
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
                self.maybe_exit_if_hidden();
            }
            WorkerEvent::FlatpaksUpdated { result } => {
                self.state.borrow_mut().busy_target = None;
                match result {
                    Ok(msg) => {
                        self.set_status(&msg, false);
                        self.notify_if_hidden("App Updates", &msg);
                        self.refresh_state_async();
                    }
                    Err(err) => {
                        self.set_status("Could not check for updates.", false);
                        self.show_notice("App Update Check", &err);
                        self.render_all();
                    }
                }
                self.maybe_exit_if_hidden();
            }
            WorkerEvent::WebAppCreated {
                switch_to_my_apps,
                result,
            } => {
                self.state.borrow_mut().busy_target = None;
                match result {
                    Ok(app) => {
                        let msg = format!("{} added to My Apps!", app.name);
                        self.set_status(&msg, false);
                        self.notify_if_hidden("Website App Ready", &msg);
                        if switch_to_my_apps {
                            self.switch_tab("my_apps");
                        }
                        self.refresh_state_async();
                    }
                    Err(err) => {
                        self.set_status("Could not add website app.", false);
                        self.show_notice("Could not add website app", &err);
                        self.render_all();
                    }
                }
                self.maybe_exit_if_hidden();
            }
            WorkerEvent::WebAppRemoved { name, result } => {
                self.state.borrow_mut().busy_target = None;
                match result {
                    Ok(()) => {
                        self.set_status(&format!("Removed {name}."), false);
                        self.refresh_state_async();
                    }
                    Err(err) => {
                        self.set_status("Could not remove website app.", false);
                        self.show_notice(&format!("Could not remove {name}"), &err);
                        self.render_all();
                    }
                }
                self.maybe_exit_if_hidden();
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
    if let Some(display) = gdk::Display::default() {
        if IconTheme::for_display(&display).has_icon("poiema-home") {
            let img = Image::from_icon_name("poiema-home");
            img.set_pixel_size(36);
            return img.upcast();
        }
    }

    let png = Path::new("/usr/share/icons/hicolor/64x64/apps/poiema-home.png");
    if png.is_file() {
        let img = Image::from_file(png);
        img.set_pixel_size(36);
        return img.upcast();
    }

    build_monogram_tile("P", "#1565C0").upcast()
}

pub fn build_monogram_tile(name: &str, accent_hex: &str) -> GtkBox {
    let tile = GtkBox::new(Orientation::Horizontal, 0);
    tile.add_css_class("monogram-tile");
    tile.add_css_class(&accent_css_class(accent_hex));
    tile.set_size_request(42, 42);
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
    lbl.set_size_request(42, 42);
    lbl.set_halign(Align::Center);
    lbl.set_valign(Align::Center);
    tile.append(&lbl);
    tile
}

fn wrap_image_tile(img: Image) -> GtkBox {
    let tile = GtkBox::new(Orientation::Horizontal, 0);
    tile.add_css_class("icon-tile");
    tile.set_size_request(42, 42);
    tile.set_hexpand(false);
    tile.set_vexpand(false);
    tile.set_valign(Align::Center);
    tile.set_halign(Align::Start);
    img.set_pixel_size(40);
    img.set_size_request(40, 40);
    img.set_halign(Align::Center);
    img.set_valign(Align::Center);
    tile.append(&img);
    tile
}

/// Loads a real Poiema/system app icon from the active icon theme, falling back
/// cleanly to a symbolic icon tile or crisp monogram.
pub fn build_named_icon_tile(
    icon_name: &str,
    fallback_symbolic: &str,
    name: &str,
    accent_hex: &str,
) -> GtkBox {
    if let Some(display) = gdk::Display::default() {
        let theme = IconTheme::for_display(&display);
        if theme.has_icon(icon_name) {
            return wrap_image_tile(Image::from_icon_name(icon_name));
        }
        let png_path = format!("/usr/share/icons/hicolor/64x64/apps/{icon_name}.png");
        if Path::new(&png_path).is_file() {
            return wrap_image_tile(Image::from_file(&png_path));
        }
        if theme.has_icon(fallback_symbolic) {
            let tile = GtkBox::new(Orientation::Horizontal, 0);
            tile.add_css_class("symbolic-tile");
            tile.add_css_class(&accent_css_class(accent_hex));
            tile.set_size_request(42, 42);
            tile.set_valign(Align::Center);
            tile.set_halign(Align::Start);
            let img = Image::from_icon_name(fallback_symbolic);
            img.set_pixel_size(22);
            img.set_size_request(42, 42);
            img.set_halign(Align::Center);
            img.set_valign(Align::Center);
            tile.append(&img);
            return tile;
        }
    }
    build_monogram_tile(name, accent_hex)
}

pub fn build_file_or_monogram_tile(icon_path: &str, name: &str, accent_hex: &str) -> GtkBox {
    if !icon_path.is_empty() && Path::new(icon_path).is_file() {
        return wrap_image_tile(Image::from_file(icon_path));
    }
    build_monogram_tile(name, accent_hex)
}

pub fn build_app_icon_tile(app_id: &str, name: &str, accent_hex: &str) -> GtkBox {
    if let Some(display) = gdk::Display::default() {
        let theme = IconTheme::for_display(&display);
        if theme.has_icon(app_id) {
            return wrap_image_tile(Image::from_icon_name(app_id));
        }
    }
    build_monogram_tile(name, accent_hex)
}

pub fn build_catalog_icon_tile(entry: &CatalogEntry, controller: &HubController) -> GtkBox {
    match entry.kind {
        AppKind::Flatpak { app_id, .. } => build_app_icon_tile(app_id, entry.name, entry.accent_hex),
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
