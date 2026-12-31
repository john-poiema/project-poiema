//! Focused "Add a Website as an App" modal dialog.
//!
//! Opens cleanly from the "+ Add a Website" button on Get Apps or from Universal
//! Search so everyday users never have to decipher a 4th top-level tab.

use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, CheckButton, Entry, FlowBox, Label, Orientation, SelectionMode,
    Window,
};
use std::rc::Rc;

use crate::catalog::WEBAPP_STARTERS;
use crate::ui::HubController;
use crate::webapp;

pub fn open_webapp_dialog(controller: &Rc<HubController>, prefill: Option<&str>) {
    let Some(parent) = controller.window() else {
        return;
    };

    controller.set_modal_open(true);

    let dialog = Window::builder()
        .title("Add a Website as an App")
        .transient_for(&parent)
        .modal(true)
        .resizable(false)
        .default_width(460)
        .build();
    dialog.add_css_class("poiema-dialog");
    if controller.is_dark_mode() {
        dialog.add_css_class("poiema-dark");
    }

    {
        let ctrl = Rc::clone(controller);
        dialog.connect_close_request(move |_| {
            ctrl.set_modal_open(false);
            gtk4::glib::Propagation::Proceed
        });
    }

    let root = GtkBox::new(Orientation::Vertical, 14);
    root.set_margin_top(20);
    root.set_margin_bottom(20);
    root.set_margin_start(22);
    root.set_margin_end(22);

    let heading = Label::new(Some("Add a Website as an App"));
    heading.add_css_class("section-heading");
    heading.set_xalign(0.0);
    root.append(&heading);

    let intro = Label::new(Some(
        "Put your bank, church, email, or favorite site right on your desktop in its own clean window.",
    ));
    intro.add_css_class("section-note");
    intro.set_xalign(0.0);
    intro.set_wrap(true);
    root.append(&intro);

    // Quick-fill starter chips
    let starters_lbl = Label::new(Some("Quick ideas:"));
    starters_lbl.add_css_class("field-label");
    starters_lbl.set_xalign(0.0);
    root.append(&starters_lbl);

    let chips_flow = FlowBox::new();
    chips_flow.set_selection_mode(SelectionMode::None);
    chips_flow.set_row_spacing(6);
    chips_flow.set_column_spacing(6);
    chips_flow.set_max_children_per_line(4);
    root.append(&chips_flow);

    // Step 1: Website address
    let url_block = GtkBox::new(Orientation::Vertical, 4);
    let url_lbl = Label::new(Some("Website address"));
    url_lbl.add_css_class("field-label");
    url_lbl.set_xalign(0.0);
    let url_hint = Label::new(Some("Example: mybank.com or biblegateway.com"));
    url_hint.add_css_class("field-hint");
    url_hint.set_xalign(0.0);
    let url_entry = Entry::new();
    url_entry.set_placeholder_text(Some("Type or paste web address"));
    url_entry.add_css_class("hub-input");
    url_block.append(&url_lbl);
    url_block.append(&url_hint);
    url_block.append(&url_entry);
    root.append(&url_block);

    // Step 2: Friendly name
    let name_block = GtkBox::new(Orientation::Vertical, 4);
    let name_lbl = Label::new(Some("Name (optional)"));
    name_lbl.add_css_class("field-label");
    name_lbl.set_xalign(0.0);
    let name_hint = Label::new(Some("What you want the icon to say."));
    name_hint.add_css_class("field-hint");
    name_hint.set_xalign(0.0);
    let name_entry = Entry::new();
    name_entry.set_placeholder_text(Some("Example: My Bank"));
    name_entry.add_css_class("hub-input");
    name_block.append(&name_lbl);
    name_block.append(&name_hint);
    name_block.append(&name_entry);
    root.append(&name_block);

    if let Some(raw) = prefill.map(str::trim).filter(|s| !s.is_empty()) {
        if raw.contains('.') {
            url_entry.set_text(raw);
        } else {
            let mut chars = raw.chars();
            let cap = match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            };
            name_entry.set_text(&cap);
        }
    }

    let pin_check = CheckButton::with_label("Pin to my desktop bar");
    pin_check.set_active(true);
    root.append(&pin_check);

    // Inline error banner (hidden until validation error)
    let error_box = GtkBox::new(Orientation::Horizontal, 8);
    error_box.add_css_class("error-banner");
    error_box.set_visible(false);
    let error_lbl = Label::new(None);
    error_lbl.set_xalign(0.0);
    error_lbl.set_wrap(true);
    error_box.append(&error_lbl);
    root.append(&error_box);

    // Starter chip wiring
    for &(label, url) in WEBAPP_STARTERS {
        let chip = Button::with_label(label);
        chip.add_css_class("starter-chip");
        let u_e = url_entry.clone();
        let n_e = name_entry.clone();
        chip.connect_clicked(move |_| {
            u_e.set_text(url);
            n_e.set_text(label);
        });
        chips_flow.insert(&chip, -1);
    }

    // Action row
    let action_row = GtkBox::new(Orientation::Horizontal, 10);
    action_row.set_halign(Align::End);
    action_row.set_margin_top(4);

    let cancel_btn = Button::with_label("Cancel");
    cancel_btn.add_css_class("poiema-secondary");
    {
        let dlg = dialog.clone();
        cancel_btn.connect_clicked(move |_| dlg.close());
    }
    action_row.append(&cancel_btn);

    let add_btn = Button::with_label("Add App");
    add_btn.add_css_class("poiema-primary");
    action_row.append(&add_btn);
    root.append(&action_row);

    let submit = {
        let ctrl = Rc::clone(controller);
        let u_e = url_entry.clone();
        let n_e = name_entry.clone();
        let pin = pin_check.clone();
        let err_b = error_box.clone();
        let err_l = error_lbl.clone();
        let dlg = dialog.clone();
        move || {
            let url_str = u_e.text().to_string();
            if let Err(msg) = webapp::normalize_url(&url_str) {
                err_l.set_text(&msg);
                err_b.set_visible(true);
                u_e.grab_focus();
                return;
            }
            err_b.set_visible(false);
            ctrl.create_webapp(
                n_e.text().to_string(),
                url_str,
                None,
                None,
                pin.is_active(),
            );
            dlg.close();
        }
    };

    {
        let s = submit.clone();
        add_btn.connect_clicked(move |_| s());
    }
    {
        let s = submit.clone();
        url_entry.connect_activate(move |_| s());
    }
    {
        let s = submit;
        name_entry.connect_activate(move |_| s());
    }

    dialog.set_child(Some(&root));
    dialog.present();
    url_entry.grab_focus();
}
