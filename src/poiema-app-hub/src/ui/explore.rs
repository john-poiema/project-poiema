//! Explore Apps view: goal-based categories, plain-English search, and
//! one-click installation for curated Flatpaks and WebApps.

use gtk4::prelude::*;
use gtk4::{Align, Box as GtkBox, Button, Image, Label, Orientation, ScrolledWindow, SearchEntry};
use std::rc::Rc;

use crate::catalog::{filter_catalog, AppKind, CatalogEntry, Category};
use crate::ui::{clear_box, icon_widget_for_catalog, HubController};

pub struct ExploreWidgets {
    pub root: GtkBox,
    pub search_entry: SearchEntry,
    pub category_bar: GtkBox,
    pub subtitle_label: Label,
    pub list_box: GtkBox,
}

pub fn build_explore_view(controller: &Rc<HubController>) -> ExploreWidgets {
    let root = GtkBox::new(Orientation::Vertical, 12);
    root.set_margin_top(16);
    root.set_margin_bottom(14);
    root.set_margin_start(22);
    root.set_margin_end(22);
    root.set_vexpand(true);

    // Plain-English search entry
    let search_entry = SearchEntry::new();
    search_entry.set_placeholder_text(Some(
        "What would you like to do? Try \"video calls\", \"email\", \"letters\", or \"solitaire\"…",
    ));
    search_entry.add_css_class("hub-search");
    {
        let ctrl = Rc::clone(controller);
        search_entry.connect_search_changed(move |entry| {
            ctrl.set_search_query(entry.text().to_string());
        });
    }
    root.append(&search_entry);

    // Horizontally scrollable goal category pills
    let cat_scroll = ScrolledWindow::new();
    cat_scroll.set_policy(gtk4::PolicyType::Automatic, gtk4::PolicyType::Never);
    cat_scroll.set_hexpand(true);

    let category_bar = GtkBox::new(Orientation::Horizontal, 8);
    cat_scroll.set_child(Some(&category_bar));
    root.append(&cat_scroll);

    let subtitle_label = Label::new(Some(Category::All.subtitle()));
    subtitle_label.set_xalign(0.0);
    subtitle_label.set_wrap(true);
    subtitle_label.add_css_class("section-note");
    root.append(&subtitle_label);

    // Scrollable list of app cards
    let scroll = ScrolledWindow::new();
    scroll.set_vexpand(true);
    scroll.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);

    let list_box = GtkBox::new(Orientation::Vertical, 10);
    list_box.set_margin_bottom(8);
    scroll.set_child(Some(&list_box));
    root.append(&scroll);

    ExploreWidgets {
        root,
        search_entry,
        category_bar,
        subtitle_label,
        list_box,
    }
}

pub fn render_explore(widgets: &ExploreWidgets, controller: &Rc<HubController>) {
    let active_cat = controller.selected_category();
    let query = controller.search_query();

    // Refresh category pills
    clear_box(&widgets.category_bar);
    for &cat in Category::ALL_TABS {
        let pill = Button::with_label(cat.label());
        pill.add_css_class("cat-pill");
        if cat == active_cat && query.trim().is_empty() {
            pill.add_css_class("active-pill");
        }
        let ctrl = Rc::clone(controller);
        pill.connect_clicked(move |_| {
            ctrl.set_category(cat);
        });
        widgets.category_bar.append(&pill);
    }

    if query.trim().is_empty() {
        widgets.subtitle_label.set_text(active_cat.subtitle());
    } else {
        widgets
            .subtitle_label
            .set_text(&format!("Showing results for \"{}\"", query.trim()));
    }

    // Refresh cards
    clear_box(&widgets.list_box);
    let matches = filter_catalog(active_cat, &query);

    if matches.is_empty() {
        let empty = GtkBox::new(Orientation::Vertical, 10);
        empty.add_css_class("empty-state");
        empty.set_halign(Align::Fill);

        let title = Label::new(Some("No matching apps in the quick catalog"));
        title.add_css_class("card-title");
        title.set_xalign(0.0);

        let hint = Label::new(Some(
            "You can turn any website into an app in seconds, or browse the full COSMIC Store for specialized Linux software.",
        ));
        hint.add_css_class("card-detail");
        hint.set_xalign(0.0);
        hint.set_wrap(true);

        let actions = GtkBox::new(Orientation::Horizontal, 10);
        let to_web = Button::with_label("Turn a Website into an App");
        to_web.add_css_class("poiema-primary");
        {
            let ctrl = Rc::clone(controller);
            to_web.connect_clicked(move |_| ctrl.switch_tab("webapp"));
        }
        actions.append(&to_web);

        if crate::flatpak::command_exists("cosmic-store") {
            let open_store = Button::with_label("Open Full COSMIC Store");
            open_store.add_css_class("poiema-secondary");
            {
                let ctrl = Rc::clone(controller);
                open_store.connect_clicked(move |_| ctrl.open_cosmic_store());
            }
            actions.append(&open_store);
        }

        empty.append(&title);
        empty.append(&hint);
        empty.append(&actions);
        widgets.list_box.append(&empty);
        return;
    }

    for entry in matches {
        widgets.list_box.append(&build_catalog_card(entry, controller));
    }
}

fn build_catalog_card(entry: &'static CatalogEntry, controller: &Rc<HubController>) -> GtkBox {
    let card = GtkBox::new(Orientation::Horizontal, 14);
    card.add_css_class("app-card");

    // Icon tile
    let icon_tile = GtkBox::new(Orientation::Horizontal, 0);
    icon_tile.add_css_class("icon-tile");
    icon_tile.set_valign(Align::Center);
    icon_tile.set_halign(Align::Center);
    let icon: Image = icon_widget_for_catalog(entry, controller);
    icon.set_pixel_size(36);
    icon_tile.append(&icon);
    card.append(&icon_tile);

    // Text column
    let text_col = GtkBox::new(Orientation::Vertical, 4);
    text_col.set_hexpand(true);
    text_col.set_valign(Align::Center);

    let top_row = GtkBox::new(Orientation::Horizontal, 8);
    let title = Label::new(Some(entry.name));
    title.add_css_class("card-title");
    title.set_xalign(0.0);
    top_row.append(&title);

    let installed = controller.is_catalog_entry_installed(entry);
    if installed {
        let badge = Label::new(Some("Installed"));
        badge.add_css_class("badge-installed");
        badge.set_valign(Align::Center);
        top_row.append(&badge);
    }
    if entry.is_webapp() {
        let badge = Label::new(Some("WebApp"));
        badge.add_css_class("badge-webapp");
        badge.set_valign(Align::Center);
        top_row.append(&badge);
    }
    text_col.append(&top_row);

    let summary = Label::new(Some(entry.plain_summary));
    summary.add_css_class("card-summary");
    summary.set_xalign(0.0);
    summary.set_wrap(true);
    text_col.append(&summary);

    let detail = Label::new(Some(entry.detail));
    detail.add_css_class("card-detail");
    detail.set_xalign(0.0);
    detail.set_wrap(true);
    text_col.append(&detail);

    card.append(&text_col);

    // Action column
    let actions = GtkBox::new(Orientation::Horizontal, 8);
    actions.set_valign(Align::Center);

    let desktop_id = entry.desktop_id();
    let is_busy = controller.is_busy_with(&desktop_id);

    if installed {
        let pinned = controller.is_pinned(&desktop_id);
        let pin_btn = Button::with_label(if pinned { "Pinned ★" } else { "Pin to Bar" });
        pin_btn.add_css_class(if pinned {
            "poiema-pinned"
        } else {
            "poiema-secondary"
        });
        pin_btn.set_tooltip_text(Some("Show or hide this app on your desktop bar"));
        {
            let ctrl = Rc::clone(controller);
            let id = desktop_id.clone();
            let app_name = entry.name.to_string();
            pin_btn.connect_clicked(move |_| {
                ctrl.toggle_pin(&id, &app_name);
            });
        }
        actions.append(&pin_btn);

        let open_btn = Button::with_label("Open");
        open_btn.add_css_class("poiema-primary");
        {
            let ctrl = Rc::clone(controller);
            open_btn.connect_clicked(move |_| {
                ctrl.launch_catalog_entry(entry);
            });
        }
        actions.append(&open_btn);
    } else {
        let btn_label = if is_busy {
            "Installing…"
        } else if entry.is_webapp() {
            "Add App"
        } else {
            "Get"
        };
        let install_btn = Button::with_label(btn_label);
        install_btn.add_css_class("poiema-primary");
        install_btn.set_sensitive(!controller.is_any_busy());
        {
            let ctrl = Rc::clone(controller);
            install_btn.connect_clicked(move |_| match entry.kind {
                AppKind::Flatpak { app_id, .. } => {
                    ctrl.install_flatpak(app_id, entry.name);
                }
                AppKind::CuratedWebApp { slug, url } => {
                    ctrl.create_webapp(
                        entry.name.to_string(),
                        url.to_string(),
                        Some(slug.to_string()),
                        Some(entry.accent_hex.to_string()),
                        true,
                    );
                }
            });
        }
        actions.append(&install_btn);
    }

    card.append(&actions);
    card
}
