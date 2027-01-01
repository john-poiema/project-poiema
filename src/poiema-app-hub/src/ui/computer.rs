//! My Computer view: 5 calm click-to-open rows with Project Poiema's glossy app icons,
//! smart in-place Remote Help setup, optional ★ bar pinning for Files, and a quiet
//! system-protection / backups footer line.

use gtk4::prelude::*;
use gtk4::{Align, Box as GtkBox, Button, Image, Label, Orientation, ScrolledWindow};
use std::rc::Rc;

use crate::care::{AppsPlaneState, SystemPlaneState};
use crate::catalog::{ComputerAction, ComputerActionKind, COMPUTER_ACTIONS};
use crate::ui::{build_named_icon_tile, clear_box, HubController};

pub struct ComputerWidgets {
    pub root: GtkBox,
    pub list_box: GtkBox,
    pub care_box: GtkBox,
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

    // Poiema Care two-plane status card (Apps plane + System plane rendered independently)
    let care_card = GtkBox::new(Orientation::Vertical, 8);
    care_card.add_css_class("safety-card");
    care_card.add_css_class("care-card");
    inner.append(&care_card);

    scroll.set_child(Some(&inner));

    let root = GtkBox::new(Orientation::Vertical, 0);
    root.set_vexpand(true);
    root.append(&scroll);

    let _ = controller;
    ComputerWidgets {
        root,
        list_box: list_card,
        care_box: care_card,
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

    render_poiema_care(&widgets.care_box, controller);
}

fn render_poiema_care(care_box: &GtkBox, controller: &Rc<HubController>) {
    clear_box(care_box);
    let care = controller.care_status();
    let busy_apps = controller.is_busy_with("update-all");

    // --- System plane: ONLY staged bootc/rpm-ostree deployment creates a restart prompt ---
    if care.restart_needed && care.system_state == SystemPlaneState::RestartNeeded {
        let banner = GtkBox::new(Orientation::Horizontal, 10);
        banner.add_css_class("care-restart-banner");

        let icon = Image::from_icon_name("system-reboot-symbolic");
        icon.set_pixel_size(18);
        icon.add_css_class("care-icon-accent");
        icon.set_valign(Align::Center);
        banner.append(&icon);

        let text_col = GtkBox::new(Orientation::Vertical, 2);
        text_col.set_hexpand(true);
        text_col.set_valign(Align::Center);

        let title = Label::new(Some(&care.system_label));
        title.add_css_class("care-title");
        title.set_xalign(0.0);
        let detail = Label::new(Some(
            "Ready for your next restart — automatic rollback keeps your computer safe.",
        ));
        detail.add_css_class("card-detail");
        detail.set_xalign(0.0);
        detail.set_wrap(true);
        text_col.append(&title);
        text_col.append(&detail);
        banner.append(&text_col);

        let restart_btn = Button::with_label("Restart Now");
        restart_btn.add_css_class("poiema-primary");
        restart_btn.set_valign(Align::Center);
        {
            let ctrl = Rc::clone(controller);
            restart_btn.connect_clicked(move |_| ctrl.confirm_restart_computer());
        }
        banner.append(&restart_btn);
        care_box.append(&banner);
    }

    // --- Two-plane summary row: Apps plane & System plane reported separately ---
    let planes_row = GtkBox::new(Orientation::Horizontal, 12);
    planes_row.add_css_class("care-row");

    // Left: Application plane (Flatpak)
    let apps_col = GtkBox::new(Orientation::Horizontal, 8);
    apps_col.set_hexpand(true);
    apps_col.set_valign(Align::Center);

    let (apps_icon_name, apps_icon_class) = if busy_apps || care.apps_state == AppsPlaneState::Checking {
        ("emblem-synchronizing-symbolic", "care-icon-accent")
    } else {
        match care.apps_state {
            AppsPlaneState::UpToDate => ("emblem-ok-symbolic", "shield-icon"),
            AppsPlaneState::Error => ("dialog-warning-symbolic", "care-icon-warn"),
            AppsPlaneState::Offline => ("network-offline-symbolic", "care-icon-muted"),
            AppsPlaneState::Deferred | AppsPlaneState::PendingFirstCheck => {
                ("software-update-available-symbolic", "care-icon-muted")
            }
            AppsPlaneState::Checking => ("emblem-synchronizing-symbolic", "care-icon-accent"),
        }
    };

    let apps_icon = Image::from_icon_name(apps_icon_name);
    apps_icon.set_pixel_size(16);
    apps_icon.add_css_class(apps_icon_class);
    apps_icon.set_valign(Align::Center);
    apps_col.append(&apps_icon);

    let apps_label_text = if busy_apps {
        "Checking for app updates…".to_string()
    } else {
        care.apps_label.clone()
    };
    let apps_lbl = Label::new(Some(&apps_label_text));
    apps_lbl.add_css_class("card-detail");
    apps_lbl.set_xalign(0.0);
    apps_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    apps_lbl.set_tooltip_text(Some(&care.apps_detail));
    apps_col.append(&apps_lbl);

    let check_btn = Button::with_label(if busy_apps { "Checking…" } else { "Check Apps" });
    check_btn.add_css_class("quiet-link");
    check_btn.set_valign(Align::Center);
    check_btn.set_sensitive(!controller.is_any_busy());
    {
        let ctrl = Rc::clone(controller);
        check_btn.connect_clicked(move |_| ctrl.update_all_flatpaks());
    }
    apps_col.append(&check_btn);
    planes_row.append(&apps_col);

    // Right: System plane status pill (when not already elevated into the restart banner)
    if !care.restart_needed {
        let sys_col = GtkBox::new(Orientation::Horizontal, 6);
        sys_col.set_valign(Align::Center);

        let shield = Image::from_icon_name("security-high-symbolic");
        shield.set_pixel_size(16);
        shield.add_css_class("shield-icon");
        shield.set_valign(Align::Center);
        sys_col.append(&shield);

        let sys_lbl = Label::new(Some(&care.system_label));
        sys_lbl.add_css_class("card-detail");
        sys_lbl.set_tooltip_text(Some(&care.system_detail));
        sys_col.append(&sys_lbl);

        planes_row.append(&sys_col);
    }

    care_box.append(&planes_row);

    // --- Quiet Protection & Help Footer Links ---
    let footer_row = GtkBox::new(Orientation::Horizontal, 10);
    footer_row.add_css_class("care-footer-row");

    let care_note = Label::new(Some("Poiema Care · Automatic updates & rollback protection"));
    care_note.add_css_class("field-hint");
    care_note.set_xalign(0.0);
    care_note.set_hexpand(true);
    care_note.set_valign(Align::Center);
    footer_row.append(&care_note);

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

    footer_row.append(&links);
    care_box.append(&footer_row);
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
