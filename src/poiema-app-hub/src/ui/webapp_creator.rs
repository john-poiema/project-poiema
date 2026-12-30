//! Guided Website-to-WebApp creator tab.
//!
//! Lets non-technical users turn any favorite website (bank, church, news,
//! streaming, email) into a real desktop app icon pinned to their bar.

use gtk4::prelude::*;
use gtk4::{Align, Box as GtkBox, Button, CheckButton, Entry, Label, Orientation, ScrolledWindow};
use std::rc::Rc;

use crate::catalog::WEBAPP_STARTERS;
use crate::ui::HubController;
use crate::webapp::detect_best_browser;

pub struct WebAppCreatorWidgets {
    pub root: GtkBox,
    pub url_entry: Entry,
    pub name_entry: Entry,
    pub create_btn: Button,
    pub feedback_box: GtkBox,
    pub feedback_label: Label,
}

pub fn build_webapp_creator_view(controller: &Rc<HubController>) -> WebAppCreatorWidgets {
    let scroll = ScrolledWindow::new();
    scroll.set_vexpand(true);
    scroll.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);

    let inner = GtkBox::new(Orientation::Vertical, 14);
    inner.set_margin_top(16);
    inner.set_margin_bottom(18);
    inner.set_margin_start(22);
    inner.set_margin_end(22);

    // Friendly intro
    let intro_title = Label::new(Some("Turn any website into its own desktop app"));
    intro_title.add_css_class("section-heading");
    intro_title.set_xalign(0.0);
    inner.append(&intro_title);

    let intro_note = Label::new(Some(
        "Great for websites you visit often—like your bank, church, email, recipes, or favorite news site. It gets its own clean window and icon, just like a regular app.",
    ));
    intro_note.add_css_class("section-note");
    intro_note.set_xalign(0.0);
    intro_note.set_wrap(true);
    inner.append(&intro_note);

    // Quick-fill starter chips
    let starters_card = GtkBox::new(Orientation::Vertical, 8);
    starters_card.add_css_class("info-banner");

    let starters_lbl = Label::new(Some("Quick ideas — click one to fill it in:"));
    starters_lbl.add_css_class("field-label");
    starters_lbl.set_xalign(0.0);
    starters_card.append(&starters_lbl);

    let chips_row = GtkBox::new(Orientation::Horizontal, 8);
    let chips_scroll = ScrolledWindow::new();
    chips_scroll.set_policy(gtk4::PolicyType::Automatic, gtk4::PolicyType::Never);
    chips_scroll.set_child(Some(&chips_row));
    starters_card.append(&chips_scroll);
    inner.append(&starters_card);

    // Main form card
    let form = GtkBox::new(Orientation::Vertical, 14);
    form.add_css_class("form-card");

    // Step 1: Website address
    let url_block = GtkBox::new(Orientation::Vertical, 4);
    let url_lbl = Label::new(Some("1. Website address"));
    url_lbl.add_css_class("field-label");
    url_lbl.set_xalign(0.0);
    let url_hint = Label::new(Some(
        "Type or paste the web address (you don't need to type https://).",
    ));
    url_hint.add_css_class("field-hint");
    url_hint.set_xalign(0.0);
    let url_entry = Entry::new();
    url_entry.set_placeholder_text(Some("Example: gmail.com or www.nytimes.com"));
    url_entry.add_css_class("hub-input");
    url_block.append(&url_lbl);
    url_block.append(&url_hint);
    url_block.append(&url_entry);
    form.append(&url_block);

    // Step 2: App Name
    let name_block = GtkBox::new(Orientation::Vertical, 4);
    let name_lbl = Label::new(Some("2. Friendly name (optional)"));
    name_lbl.add_css_class("field-label");
    name_lbl.set_xalign(0.0);
    let name_hint = Label::new(Some(
        "What you want the icon to say. Leave blank and we'll name it for you.",
    ));
    name_hint.add_css_class("field-hint");
    name_hint.set_xalign(0.0);
    let name_entry = Entry::new();
    name_entry.set_placeholder_text(Some("Example: Family Photos, My Bank, Daily News"));
    name_entry.add_css_class("hub-input");
    name_block.append(&name_lbl);
    name_block.append(&name_hint);
    name_block.append(&name_entry);
    form.append(&name_block);

    // Pin checkbox
    let pin_check = CheckButton::with_label("Pin this new app to my desktop bar right away");
    pin_check.set_active(true);
    form.append(&pin_check);

    // Inline feedback box (hidden until needed)
    let feedback_box = GtkBox::new(Orientation::Horizontal, 8);
    feedback_box.set_visible(false);
    let feedback_label = Label::new(None);
    feedback_label.set_xalign(0.0);
    feedback_label.set_wrap(true);
    feedback_box.append(&feedback_label);
    form.append(&feedback_box);

    // Footer row inside form: browser info + Create button
    let action_row = GtkBox::new(Orientation::Horizontal, 12);
    let browser = detect_best_browser();
    let browser_note = if browser.is_chromium_family {
        format!(
            "Opens cleanly in its own {} app window (no extra tabs or clutter).",
            browser.label
        )
    } else {
        format!("Opens in a dedicated {} window.", browser.label)
    };
    let browser_lbl = Label::new(Some(&browser_note));
    browser_lbl.add_css_class("field-hint");
    browser_lbl.set_xalign(0.0);
    browser_lbl.set_wrap(true);
    browser_lbl.set_hexpand(true);
    browser_lbl.set_valign(Align::Center);
    action_row.append(&browser_lbl);

    let create_btn = Button::with_label("Create WebApp");
    create_btn.add_css_class("poiema-primary");
    create_btn.set_valign(Align::Center);
    action_row.append(&create_btn);
    form.append(&action_row);

    inner.append(&form);

    // Wire starter chips to populate entries
    for &(label, url) in WEBAPP_STARTERS {
        let chip = Button::with_label(label);
        chip.add_css_class("starter-chip");
        let u_entry = url_entry.clone();
        let n_entry = name_entry.clone();
        chip.connect_clicked(move |_| {
            u_entry.set_text(url);
            n_entry.set_text(label);
        });
        chips_row.append(&chip);
    }

    // Wire submit action (button click or Enter key)
    let trigger_submit = {
        let ctrl = Rc::clone(controller);
        let u_entry = url_entry.clone();
        let n_entry = name_entry.clone();
        let pin = pin_check.clone();
        move || {
            ctrl.create_webapp(
                n_entry.text().to_string(),
                u_entry.text().to_string(),
                None,
                None,
                pin.is_active(),
            );
        }
    };

    {
        let submit = trigger_submit.clone();
        create_btn.connect_clicked(move |_| submit());
    }
    {
        let submit = trigger_submit.clone();
        url_entry.connect_activate(move |_| submit());
    }
    {
        let submit = trigger_submit;
        name_entry.connect_activate(move |_| submit());
    }

    scroll.set_child(Some(&inner));

    let root = GtkBox::new(Orientation::Vertical, 0);
    root.set_vexpand(true);
    root.append(&scroll);

    WebAppCreatorWidgets {
        root,
        url_entry,
        name_entry,
        create_btn,
        feedback_box,
        feedback_label,
    }
}
