//! My Computer view: 5 calm click-to-open rows with Project Poiema's glossy app icons,
//! smart in-place Remote Help setup, optional ★ bar pinning for Files, and a quiet
//! system-protection / backups footer line.

use gtk4::prelude::*;
use gtk4::{Align, Box as GtkBox, Button, Image, Label, Orientation, ScrolledWindow};
use std::rc::Rc;

use crate::catalog::{ComputerAction, ComputerActionKind, COMPUTER_ACTIONS};
use crate::ui::{build_named_icon_tile, clear_box, HubController};

pub struct ComputerWidgets {
    pub root: GtkBox,
    pub list_box: GtkBox,
}

pub fn build_computer_view(controller: &Rc<HubController>) -> ComputerWidgets {
    let scroll = ScrolledWindow::new();
    scroll.set_vexpand(true);
    scroll.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);

    let inner = GtkBox::new(Orientation::Vertical, 12);
    inner.set_margin_top(14);
    inner.set_margin_bottom(14);
    inner.set_margin_start(16);
    inner.set_margin_end(16);

    let list_card = GtkBox::new(Orientation::Vertical, 0);
    list_card.add_css_class("list-card");
    inner.append(&list_card);

    // Quiet System Protection & Backups line
    let safety_card = GtkBox::new(Orientation::Horizontal, 10);
    safety_card.add_css_class("safety-card");

    let shield = Image::from_icon_name("security-high-symbolic");
    shield.set_pixel_size(18);
    shield.add_css_class("shield-icon");
    shield.set_valign(Align::Center);
    safety_card.append(&shield);

    let safety_lbl = Label::new(Some(
        "Protected automatically. Back up personal files anytime.",
    ));
    safety_lbl.add_css_class("card-detail");
    safety_lbl.set_xalign(0.0);
    safety_lbl.set_wrap(true);
    safety_lbl.set_hexpand(true);
    safety_lbl.set_valign(Align::Center);
    safety_card.append(&safety_lbl);

    let links = GtkBox::new(Orientation::Horizontal, 8);
    links.set_valign(Align::Center);

    let backups_btn = Button::with_label("Backups");
    backups_btn.add_css_class("quiet-link");
    {
        let ctrl = Rc::clone(controller);
        backups_btn.connect_clicked(move |_| ctrl.run_computer_action(ComputerActionKind::Backups));
    }
    links.append(&backups_btn);

    let welcome_btn = Button::new();
    welcome_btn.add_css_class("quiet-muted-link");
    let welcome_box = GtkBox::new(Orientation::Horizontal, 6);
    welcome_box.set_valign(Align::Center);
    let welcome_img = Image::from_icon_name("poiema-welcome");
    welcome_img.set_pixel_size(18);
    welcome_box.append(&welcome_img);
    welcome_box.append(&Label::new(Some("Welcome Guide")));
    welcome_btn.set_child(Some(&welcome_box));
    {
        let ctrl = Rc::clone(controller);
        welcome_btn.connect_clicked(move |_| ctrl.run_computer_action(ComputerActionKind::Welcome));
    }
    links.append(&welcome_btn);

    safety_card.append(&links);
    inner.append(&safety_card);

    scroll.set_child(Some(&inner));

    let root = GtkBox::new(Orientation::Vertical, 0);
    root.set_vexpand(true);
    root.append(&scroll);

    ComputerWidgets {
        root,
        list_box: list_card,
    }
}

pub fn render_computer(widgets: &ComputerWidgets, controller: &Rc<HubController>) {
    clear_box(&widgets.list_box);

    let primary_kinds = [
        ComputerActionKind::Files,
        ComputerActionKind::Settings,
        ComputerActionKind::Layout,
        ComputerActionKind::Accounts,
        ComputerActionKind::RemoteHelp,
    ];

    let mut first = true;
    for kind in primary_kinds {
        if let Some(action) = COMPUTER_ACTIONS.iter().find(|a| a.kind == kind) {
            let row = build_computer_row(action, controller);
            if !first {
                row.add_css_class("list-row-sep");
            }
            first = false;
            widgets.list_box.append(&row);
        }
    }
}

pub fn build_computer_row(action: &'static ComputerAction, controller: &Rc<HubController>) -> GtkBox {
    let subtitle = match action.kind {
        ComputerActionKind::Layout => format!(
            "Using {} — switch styles anytime",
            controller.active_layout_name()
        ),
        ComputerActionKind::RemoteHelp if controller.is_remote_help_installed() => {
            "Ready — share your screen with a trusted family member".to_string()
        }
        _ => action.summary.to_string(),
    };

    // Smart in-place setup button for Remote Help before RustDesk is installed
    if action.kind == ComputerActionKind::RemoteHelp && !controller.is_remote_help_installed() {
        let row = GtkBox::new(Orientation::Horizontal, 12);
        row.add_css_class("app-row");
        row.set_margin_start(14);
        row.set_margin_end(14);
        row.set_margin_top(10);
        row.set_margin_bottom(10);

        let icon = build_named_icon_tile(
            action.icon_name,
            "computer-symbolic",
            action.name,
            action.accent_hex,
        );
        row.append(&icon);

        let text_col = GtkBox::new(Orientation::Vertical, 2);
        text_col.set_hexpand(true);
        text_col.set_valign(Align::Center);

        let title = Label::new(Some(action.name));
        title.add_css_class("card-title");
        title.set_xalign(0.0);
        let desc = Label::new(Some(&subtitle));
        desc.add_css_class("card-detail");
        desc.set_xalign(0.0);
        desc.set_wrap(true);

        text_col.append(&title);
        text_col.append(&desc);
        row.append(&text_col);

        let busy = controller.is_busy_with("com.rustdesk.RustDesk");
        let setup_btn = Button::with_label(if busy { "Setting Up…" } else { "Set Up Help" });
        setup_btn.add_css_class("poiema-primary");
        setup_btn.set_valign(Align::Center);
        setup_btn.set_sensitive(!controller.is_any_busy());
        {
            let ctrl = Rc::clone(controller);
            setup_btn.connect_clicked(move |_| {
                ctrl.run_computer_action(ComputerActionKind::RemoteHelp);
            });
        }
        row.append(&setup_btn);
        return row;
    }

    // Click-anywhere row (icon + name + subtitle opens directly)
    let row = GtkBox::new(Orientation::Horizontal, 6);
    row.add_css_class("app-row");

    let open_btn = Button::new();
    open_btn.add_css_class("row-open-btn");
    open_btn.set_hexpand(true);
    open_btn.set_tooltip_text(Some(&format!("Open {}", action.name)));

    let content = GtkBox::new(Orientation::Horizontal, 12);
    let fallback = match action.kind {
        ComputerActionKind::Files => "system-file-manager-symbolic",
        ComputerActionKind::Settings => "preferences-system-symbolic",
        ComputerActionKind::Wallpaper => "preferences-desktop-wallpaper-symbolic",
        ComputerActionKind::Layout => "preferences-desktop-display-symbolic",
        ComputerActionKind::Accounts => "avatar-default-symbolic",
        ComputerActionKind::RemoteHelp => "computer-symbolic",
        ComputerActionKind::Backups => "drive-harddisk-symbolic",
        ComputerActionKind::Welcome => "poiema-home",
    };
    let icon = build_named_icon_tile(action.icon_name, fallback, action.name, action.accent_hex);
    content.append(&icon);

    let text_col = GtkBox::new(Orientation::Vertical, 2);
    text_col.set_hexpand(true);
    text_col.set_valign(Align::Center);

    let title = Label::new(Some(action.name));
    title.add_css_class("card-title");
    title.set_xalign(0.0);
    let desc = Label::new(Some(&subtitle));
    desc.add_css_class("card-detail");
    desc.set_xalign(0.0);
    desc.set_wrap(true);
    text_col.append(&title);
    text_col.append(&desc);
    content.append(&text_col);

    open_btn.set_child(Some(&content));
    {
        let ctrl = Rc::clone(controller);
        let kind = action.kind;
        open_btn.connect_clicked(move |_| ctrl.run_computer_action(kind));
    }
    row.append(&open_btn);

    // Optional discreet ★ pin for Files & Photos (unpinned from taskbar by default)
    if action.kind == ComputerActionKind::Files {
        let pinned = controller.is_pinned("com.system76.CosmicFiles");
        let pin_btn = Button::with_label(if pinned { "★" } else { "☆" });
        pin_btn.add_css_class("ghost-icon-btn");
        if pinned {
            pin_btn.add_css_class("is-pinned");
        }
        pin_btn.set_valign(Align::Center);
        pin_btn.set_margin_end(10);
        pin_btn.set_tooltip_text(Some(if pinned {
            "Pinned to desktop bar — click to unpin"
        } else {
            "Pin Files to desktop bar"
        }));
        {
            let ctrl = Rc::clone(controller);
            pin_btn.connect_clicked(move |_| {
                ctrl.toggle_pin("com.system76.CosmicFiles", "Files");
            });
        }
        row.append(&pin_btn);
    }

    row
}
