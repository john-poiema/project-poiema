//! My Apps view: manage installed WebApps and Flatpak apps with Open,
//! Pin to Bar, safe Remove confirmation, and one-click App Updates.

use gtk4::prelude::*;
use gtk4::{Align, Box as GtkBox, Button, Image, Label, Orientation, ScrolledWindow};
use std::path::Path;
use std::rc::Rc;

use crate::catalog::{AppKind, CATALOG};
use crate::flatpak::InstallScope;
use crate::ui::{clear_box, HubController};

pub struct MyAppsWidgets {
    pub root: GtkBox,
    pub update_btn: Button,
    pub list_box: GtkBox,
}

pub fn build_my_apps_view(controller: &Rc<HubController>) -> MyAppsWidgets {
    let root = GtkBox::new(Orientation::Vertical, 12);
    root.set_margin_top(16);
    root.set_margin_bottom(14);
    root.set_margin_start(22);
    root.set_margin_end(22);
    root.set_vexpand(true);

    // Top summary row with "Check for App Updates" button
    let top_row = GtkBox::new(Orientation::Horizontal, 12);
    let title_col = GtkBox::new(Orientation::Vertical, 2);
    title_col.set_hexpand(true);

    let heading = Label::new(Some("Your Installed Apps & WebApps"));
    heading.add_css_class("section-heading");
    heading.set_xalign(0.0);

    let note = Label::new(Some(
        "Open your apps, pin favorites to your desktop bar, or remove ones you no longer need.",
    ));
    note.add_css_class("section-note");
    note.set_xalign(0.0);
    note.set_wrap(true);

    title_col.append(&heading);
    title_col.append(&note);
    top_row.append(&title_col);

    let update_btn = Button::with_label("Check for App Updates");
    update_btn.add_css_class("poiema-secondary");
    update_btn.set_valign(Align::Center);
    {
        let ctrl = Rc::clone(controller);
        update_btn.connect_clicked(move |_| {
            ctrl.update_all_flatpaks();
        });
    }
    top_row.append(&update_btn);
    root.append(&top_row);

    let scroll = ScrolledWindow::new();
    scroll.set_vexpand(true);
    scroll.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);

    let list_box = GtkBox::new(Orientation::Vertical, 10);
    list_box.set_margin_bottom(8);
    scroll.set_child(Some(&list_box));
    root.append(&scroll);

    MyAppsWidgets {
        root,
        update_btn,
        list_box,
    }
}

pub fn render_my_apps(widgets: &MyAppsWidgets, controller: &Rc<HubController>) {
    widgets.update_btn.set_sensitive(!controller.is_any_busy());
    clear_box(&widgets.list_box);

    let webapps = controller.webapps();
    let mut flatpaks = controller.installed_flatpaks_vec();
    flatpaks.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

    if webapps.is_empty() && flatpaks.is_empty() {
        let empty = GtkBox::new(Orientation::Vertical, 10);
        empty.add_css_class("empty-state");

        let title = Label::new(Some("No extra apps installed yet"));
        title.add_css_class("card-title");
        title.set_xalign(0.0);

        let desc = Label::new(Some(
            "Apps you install from Explore Apps and websites you turn into WebApps will appear here.",
        ));
        desc.add_css_class("card-detail");
        desc.set_xalign(0.0);
        desc.set_wrap(true);

        let btn_row = GtkBox::new(Orientation::Horizontal, 10);
        let explore_btn = Button::with_label("Explore Apps");
        explore_btn.add_css_class("poiema-primary");
        {
            let ctrl = Rc::clone(controller);
            explore_btn.connect_clicked(move |_| ctrl.switch_tab("explore"));
        }
        let web_btn = Button::with_label("Turn a Website into an App");
        web_btn.add_css_class("poiema-secondary");
        {
            let ctrl = Rc::clone(controller);
            web_btn.connect_clicked(move |_| ctrl.switch_tab("webapp"));
        }
        btn_row.append(&explore_btn);
        btn_row.append(&web_btn);

        empty.append(&title);
        empty.append(&desc);
        empty.append(&btn_row);
        widgets.list_box.append(&empty);
        return;
    }

    if !webapps.is_empty() {
        let header = Label::new(Some("Website Apps"));
        header.add_css_class("field-label");
        header.set_xalign(0.0);
        header.set_margin_top(4);
        widgets.list_box.append(&header);

        for app in webapps {
            let card = GtkBox::new(Orientation::Horizontal, 14);
            card.add_css_class("app-card");

            let icon_tile = GtkBox::new(Orientation::Horizontal, 0);
            icon_tile.add_css_class("icon-tile");
            icon_tile.set_valign(Align::Center);
            let icon = if !app.icon_path.is_empty() && Path::new(&app.icon_path).is_file() {
                Image::from_file(&app.icon_path)
            } else {
                Image::from_icon_name("web-browser-symbolic")
            };
            icon.set_pixel_size(36);
            icon_tile.append(&icon);
            card.append(&icon_tile);

            let text_col = GtkBox::new(Orientation::Vertical, 3);
            text_col.set_hexpand(true);
            text_col.set_valign(Align::Center);

            let title_row = GtkBox::new(Orientation::Horizontal, 8);
            let name_lbl = Label::new(Some(&app.name));
            name_lbl.add_css_class("card-title");
            name_lbl.set_xalign(0.0);
            title_row.append(&name_lbl);

            let badge = Label::new(Some("WebApp"));
            badge.add_css_class("badge-webapp");
            title_row.append(&badge);
            text_col.append(&title_row);

            let url_lbl = Label::new(Some(&format!(
                "{}  •  Opens with {}",
                app.url, app.browser_label
            )));
            url_lbl.add_css_class("card-detail");
            url_lbl.set_xalign(0.0);
            url_lbl.set_wrap(true);
            text_col.append(&url_lbl);

            card.append(&text_col);

            let actions = GtkBox::new(Orientation::Horizontal, 8);
            actions.set_valign(Align::Center);

            let pinned = controller.is_pinned(&app.desktop_id);
            let pin_btn = Button::with_label(if pinned { "Pinned ★" } else { "Pin to Bar" });
            pin_btn.add_css_class(if pinned {
                "poiema-pinned"
            } else {
                "poiema-secondary"
            });
            {
                let ctrl = Rc::clone(controller);
                let id = app.desktop_id.clone();
                let name = app.name.clone();
                pin_btn.connect_clicked(move |_| ctrl.toggle_pin(&id, &name));
            }
            actions.append(&pin_btn);

            let open_btn = Button::with_label("Open");
            open_btn.add_css_class("poiema-primary");
            {
                let ctrl = Rc::clone(controller);
                let app_clone = app.clone();
                open_btn.connect_clicked(move |_| ctrl.launch_webapp(&app_clone));
            }
            actions.append(&open_btn);

            let remove_btn = Button::with_label("Remove");
            remove_btn.add_css_class("poiema-danger");
            remove_btn.set_sensitive(!controller.is_any_busy());
            {
                let ctrl = Rc::clone(controller);
                let slug = app.slug.clone();
                let name = app.name.clone();
                remove_btn.connect_clicked(move |_| ctrl.confirm_remove_webapp(&slug, &name));
            }
            actions.append(&remove_btn);

            card.append(&actions);
            widgets.list_box.append(&card);
        }
    }

    if !flatpaks.is_empty() {
        let header = Label::new(Some("Installed Desktop Apps"));
        header.add_css_class("field-label");
        header.set_xalign(0.0);
        header.set_margin_top(8);
        widgets.list_box.append(&header);

        for fp in flatpaks {
            let catalog_match = CATALOG.iter().find(|entry| match entry.kind {
                AppKind::Flatpak { app_id, .. } => app_id == fp.app_id,
                _ => false,
            });

            let display_name = catalog_match
                .map(|c| c.name.to_string())
                .unwrap_or_else(|| fp.name.clone());
            let summary_text = catalog_match
                .map(|c| c.plain_summary.to_string())
                .unwrap_or_else(|| fp.app_id.clone());

            let card = GtkBox::new(Orientation::Horizontal, 14);
            card.add_css_class("app-card");

            let icon_tile = GtkBox::new(Orientation::Horizontal, 0);
            icon_tile.add_css_class("icon-tile");
            icon_tile.set_valign(Align::Center);
            let icon = controller.icon_for_app_id(
                &fp.app_id,
                catalog_match
                    .map(|c| c.fallback_icon)
                    .unwrap_or("application-x-executable-symbolic"),
            );
            icon.set_pixel_size(36);
            icon_tile.append(&icon);
            card.append(&icon_tile);

            let text_col = GtkBox::new(Orientation::Vertical, 3);
            text_col.set_hexpand(true);
            text_col.set_valign(Align::Center);

            let title_row = GtkBox::new(Orientation::Horizontal, 8);
            let name_lbl = Label::new(Some(&display_name));
            name_lbl.add_css_class("card-title");
            name_lbl.set_xalign(0.0);
            title_row.append(&name_lbl);

            if fp.scope == InstallScope::System {
                let sys = Label::new(Some("Built-in"));
                sys.add_css_class("badge-system");
                title_row.append(&sys);
            }
            text_col.append(&title_row);

            let desc_lbl = Label::new(Some(&summary_text));
            desc_lbl.add_css_class("card-detail");
            desc_lbl.set_xalign(0.0);
            desc_lbl.set_wrap(true);
            text_col.append(&desc_lbl);

            card.append(&text_col);

            let actions = GtkBox::new(Orientation::Horizontal, 8);
            actions.set_valign(Align::Center);

            let pinned = controller.is_pinned(&fp.app_id);
            let pin_btn = Button::with_label(if pinned { "Pinned ★" } else { "Pin to Bar" });
            pin_btn.add_css_class(if pinned {
                "poiema-pinned"
            } else {
                "poiema-secondary"
            });
            {
                let ctrl = Rc::clone(controller);
                let id = fp.app_id.clone();
                let name = display_name.clone();
                pin_btn.connect_clicked(move |_| ctrl.toggle_pin(&id, &name));
            }
            actions.append(&pin_btn);

            let open_btn = Button::with_label("Open");
            open_btn.add_css_class("poiema-primary");
            {
                let ctrl = Rc::clone(controller);
                let id = fp.app_id.clone();
                let name = display_name.clone();
                open_btn.connect_clicked(move |_| ctrl.launch_flatpak_app(&id, &name));
            }
            actions.append(&open_btn);

            if fp.scope == InstallScope::User {
                let remove_btn = Button::with_label("Remove");
                remove_btn.add_css_class("poiema-danger");
                remove_btn.set_sensitive(!controller.is_any_busy());
                {
                    let ctrl = Rc::clone(controller);
                    let id = fp.app_id.clone();
                    let name = display_name.clone();
                    let scope = fp.scope.clone();
                    remove_btn.connect_clicked(move |_| {
                        ctrl.confirm_remove_flatpak(&id, &name, scope.clone());
                    });
                }
                actions.append(&remove_btn);
            }

            card.append(&actions);
            widgets.list_box.append(&card);
        }
    }
}
