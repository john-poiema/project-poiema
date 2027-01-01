//! My Apps view: click any app's icon or name to open it directly, with discreet
//! ★ bar-pinning and trash-icon removal (safe confirmation dialog).

use gtk4::prelude::*;
use gtk4::{Align, Box as GtkBox, Button, Image, Label, Orientation, ScrolledWindow};
use std::rc::Rc;

use crate::catalog::{AppKind, CATALOG};
use crate::desktop_apps::DesktopApp;
use crate::flatpak::InstallScope;
use crate::ui::{
    build_app_icon_tile, build_file_or_monogram_tile, build_named_icon_tile, clear_box,
    HubController,
};
use crate::webapp::WebApp;

pub struct MyAppsWidgets {
    pub root: GtkBox,
    pub update_btn: Button,
    pub list_box: GtkBox,
}

pub fn build_my_apps_view(controller: &Rc<HubController>) -> MyAppsWidgets {
    let root = GtkBox::new(Orientation::Vertical, 10);
    root.set_margin_top(14);
    root.set_margin_bottom(14);
    root.set_margin_start(16);
    root.set_margin_end(16);
    root.set_vexpand(true);

    // Top helper line + quiet Check for Updates link
    let top_row = GtkBox::new(Orientation::Horizontal, 10);

    let note = Label::new(Some(
        "Click any app to open it. Use ★ to pin it to your bar.",
    ));
    note.add_css_class("section-note");
    note.set_xalign(0.0);
    note.set_wrap(true);
    note.set_hexpand(true);
    note.set_valign(Align::Center);
    top_row.append(&note);

    let update_btn = Button::with_label("Check for Updates");
    update_btn.add_css_class("quiet-link");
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

    let list_box = GtkBox::new(Orientation::Vertical, 0);
    list_box.set_margin_bottom(4);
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
    let desktop_apps = controller.desktop_apps();

    if webapps.is_empty() && flatpaks.is_empty() && desktop_apps.is_empty() {
        let empty = GtkBox::new(Orientation::Vertical, 10);
        empty.add_css_class("empty-state");

        let title = Label::new(Some("No extra apps installed yet"));
        title.add_css_class("card-title");
        title.set_xalign(0.0);

        let desc = Label::new(Some(
            "Apps you get and websites you add will appear here.",
        ));
        desc.add_css_class("card-detail");
        desc.set_xalign(0.0);
        desc.set_wrap(true);

        let btn_row = GtkBox::new(Orientation::Horizontal, 8);
        let get_btn = Button::with_label("Get Apps");
        get_btn.add_css_class("poiema-primary");
        {
            let ctrl = Rc::clone(controller);
            get_btn.connect_clicked(move |_| ctrl.switch_tab("get_apps"));
        }
        let web_btn = Button::with_label("+ Add a Website");
        web_btn.add_css_class("poiema-secondary");
        {
            let ctrl = Rc::clone(controller);
            web_btn.connect_clicked(move |_| ctrl.open_webapp_modal(None));
        }
        btn_row.append(&get_btn);
        btn_row.append(&web_btn);

        empty.append(&title);
        empty.append(&desc);
        empty.append(&btn_row);
        widgets.list_box.append(&empty);
        return;
    }

    let card = GtkBox::new(Orientation::Vertical, 0);
    card.add_css_class("list-card");

    let mut first = true;
    for app in webapps {
        let row = build_webapp_row(&app, true, controller);
        if !first {
            row.add_css_class("list-row-sep");
        }
        first = false;
        card.append(&row);
    }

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
        let accent = catalog_match.map(|c| c.accent_hex).unwrap_or("#1565C0");

        let icon = build_app_icon_tile(&fp.app_id, &display_name, accent);
        let row = build_click_to_open_app_row(
            icon,
            &display_name,
            &summary_text,
            &fp.app_id,
            {
                let ctrl = Rc::clone(controller);
                let id = fp.app_id.clone();
                let name = display_name.clone();
                move || ctrl.launch_flatpak_app(&id, &name)
            },
            if fp.scope == InstallScope::User {
                let ctrl = Rc::clone(controller);
                let id = fp.app_id.clone();
                let name = display_name.clone();
                let scope = fp.scope.clone();
                Some(Box::new(move || {
                    ctrl.confirm_remove_flatpak(&id, &name, scope.clone());
                }) as Box<dyn Fn()>)
            } else {
                None
            },
            true,
            controller,
        );
        if !first {
            row.add_css_class("list-row-sep");
        }
        first = false;
        card.append(&row);
    }

    for app in desktop_apps {
        let row = build_desktop_app_row(&app, controller);
        if !first {
            row.add_css_class("list-row-sep");
        }
        first = false;
        card.append(&row);
    }

    widgets.list_box.append(&card);
}

pub fn build_desktop_app_row(app: &DesktopApp, controller: &Rc<HubController>) -> GtkBox {
    let icon_name = if app.icon.is_empty() {
        "application-x-executable"
    } else {
        app.icon.as_str()
    };
    let icon = build_named_icon_tile(icon_name, "application-x-executable", &app.name, "#1565C0");
    let ctrl_open = Rc::clone(controller);
    let app_clone = app.clone();
    build_click_to_open_app_row(
        icon,
        &app.name,
        &app.comment,
        &app.desktop_id,
        move || ctrl_open.launch_desktop_app(&app_clone),
        None,
        true,
        controller,
    )
}

pub fn build_webapp_row(
    app: &WebApp,
    show_remove: bool,
    controller: &Rc<HubController>,
) -> GtkBox {
    let icon = build_file_or_monogram_tile(&app.icon_path, &app.name, "#1565C0");
    let clean_url = app
        .url
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    let subtitle = format!("{clean_url} · Website");

    let remove_cb = if show_remove {
        let ctrl = Rc::clone(controller);
        let slug = app.slug.clone();
        let name = app.name.clone();
        Some(Box::new(move || ctrl.confirm_remove_webapp(&slug, &name)) as Box<dyn Fn()>)
    } else {
        None
    };

    let ctrl_open = Rc::clone(controller);
    let app_clone = app.clone();
    build_click_to_open_app_row(
        icon,
        &app.name,
        &subtitle,
        &app.desktop_id,
        move || ctrl_open.launch_webapp(&app_clone),
        remove_cb,
        show_remove,
        controller,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_click_to_open_app_row<F>(
    icon: GtkBox,
    display_name: &str,
    subtitle: &str,
    desktop_id: &str,
    on_open: F,
    on_remove: Option<Box<dyn Fn()>>,
    reserve_remove_slot: bool,
    controller: &Rc<HubController>,
) -> GtkBox
where
    F: Fn() + 'static,
{
    let row = GtkBox::new(Orientation::Horizontal, 4);
    row.add_css_class("app-row");

    // Clicking anywhere on the icon, title, or subtitle opens the app
    let open_btn = Button::new();
    open_btn.add_css_class("row-open-btn");
    open_btn.set_hexpand(true);
    open_btn.set_tooltip_text(Some(&format!("Open {display_name}")));

    let content = GtkBox::new(Orientation::Horizontal, 12);
    content.append(&icon);

    let text_col = GtkBox::new(Orientation::Vertical, 2);
    text_col.set_hexpand(true);
    text_col.set_valign(Align::Center);

    let title = Label::new(Some(display_name));
    title.add_css_class("card-title");
    title.set_xalign(0.0);
    title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    text_col.append(&title);

    let desc = Label::new(Some(subtitle));
    desc.add_css_class("card-detail");
    desc.set_xalign(0.0);
    desc.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    text_col.append(&desc);

    content.append(&text_col);
    open_btn.set_child(Some(&content));
    open_btn.connect_clicked(move |_| on_open());
    row.append(&open_btn);

    // Discreet right-side ghost controls (40x40 touch targets, whisper-quiet visual weight)
    let controls = GtkBox::new(Orientation::Horizontal, 2);
    controls.set_valign(Align::Center);
    controls.set_margin_end(8);

    let pinned = controller.is_pinned(desktop_id);
    let pin_btn = Button::with_label(if pinned { "★" } else { "☆" });
    pin_btn.add_css_class("ghost-icon-btn");
    if pinned {
        pin_btn.add_css_class("is-pinned");
    }
    pin_btn.set_tooltip_text(Some(if pinned {
        "Pinned to desktop bar — click to unpin"
    } else {
        "Pin to desktop bar"
    }));
    {
        let ctrl = Rc::clone(controller);
        let id = desktop_id.to_string();
        let name = display_name.to_string();
        pin_btn.connect_clicked(move |_| ctrl.toggle_pin(&id, &name));
    }
    controls.append(&pin_btn);

    if let Some(remove_fn) = on_remove {
        let remove_btn = Button::new();
        remove_btn.add_css_class("ghost-icon-btn");
        remove_btn.add_css_class("is-remove");
        remove_btn.set_sensitive(!controller.is_any_busy());
        remove_btn.set_tooltip_text(Some(&format!("Remove {display_name}")));
        let trash = Image::from_icon_name("user-trash-symbolic");
        trash.set_pixel_size(16);
        remove_btn.set_child(Some(&trash));
        remove_btn.connect_clicked(move |_| remove_fn());
        controls.append(&remove_btn);
    } else if reserve_remove_slot {
        let spacer = GtkBox::new(Orientation::Horizontal, 0);
        spacer.set_size_request(38, 1);
        controls.append(&spacer);
    }

    row.append(&controls);
    row
}
