//! Get Apps view: clean intro row with "+ Add a Website", full-width wrapping
//! category pills (nothing ever clipped or hidden), click-to-open installed rows,
//! one-click Get/Add for new apps, and the sole Poiema App Store link at the bottom.

use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, FlowBox, Image, Label, Orientation, ScrolledWindow, SelectionMode,
};
use std::rc::Rc;

use crate::catalog::{filter_catalog, AppKind, CatalogEntry, Category};
use crate::flatpak::command_exists;
use crate::ui::my_apps::build_click_to_open_app_row;
use crate::ui::{build_catalog_icon_tile, clear_box, HubController};

pub struct ExploreWidgets {
    pub root: GtkBox,
    pub category_flow: FlowBox,
    pub list_box: GtkBox,
}

pub fn build_explore_view(controller: &Rc<HubController>) -> ExploreWidgets {
    let root = GtkBox::new(Orientation::Vertical, 10);
    root.set_margin_top(14);
    root.set_margin_bottom(14);
    root.set_margin_start(16);
    root.set_margin_end(16);
    root.set_vexpand(true);

    // Top intro row with "+ Add a Website" cleanly separated from category pills
    let top_row = GtkBox::new(Orientation::Horizontal, 10);

    let intro_lbl = Label::new(Some(
        "Trusted everyday apps, or add any favorite website.",
    ));
    intro_lbl.add_css_class("section-note");
    intro_lbl.set_xalign(0.0);
    intro_lbl.set_wrap(true);
    intro_lbl.set_hexpand(true);
    intro_lbl.set_valign(Align::Center);
    top_row.append(&intro_lbl);

    let add_web_btn = Button::with_label("+ Add a Website");
    add_web_btn.add_css_class("poiema-secondary");
    add_web_btn.set_valign(Align::Center);
    {
        let ctrl = Rc::clone(controller);
        add_web_btn.connect_clicked(move |_| ctrl.open_webapp_modal(None));
    }
    top_row.append(&add_web_btn);
    root.append(&top_row);

    // Full-width wrapping FlowBox of category pills so no button (e.g. Games & Books) is ever hidden
    let category_flow = FlowBox::new();
    category_flow.set_selection_mode(SelectionMode::None);
    category_flow.set_homogeneous(false);
    category_flow.set_row_spacing(6);
    category_flow.set_column_spacing(6);
    category_flow.set_max_children_per_line(7);
    category_flow.set_min_children_per_line(3);
    category_flow.add_css_class("category-flow");
    root.append(&category_flow);

    // Scrollable single-column catalog + quiet Poiema App Store link at bottom
    let scroll = ScrolledWindow::new();
    scroll.set_vexpand(true);
    scroll.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);

    let scroll_inner = GtkBox::new(Orientation::Vertical, 10);
    scroll_inner.set_margin_bottom(4);

    let list_box = GtkBox::new(Orientation::Vertical, 0);
    scroll_inner.append(&list_box);

    // Full App Store referenced ONLY here on Get Apps
    if command_exists("cosmic-store") {
        let store_row = GtkBox::new(Orientation::Horizontal, 0);
        store_row.set_halign(Align::End);
        store_row.set_margin_top(2);

        let store_btn = Button::new();
        store_btn.add_css_class("quiet-muted-link");

        let btn_box = GtkBox::new(Orientation::Horizontal, 6);
        btn_box.set_valign(Align::Center);
        let store_icon = Image::from_icon_name("poiema-app-store");
        store_icon.set_pixel_size(18);
        btn_box.append(&store_icon);
        btn_box.append(&Label::new(Some(
            "Need specialized Linux software? Open Poiema App Store →",
        )));
        store_btn.set_child(Some(&btn_box));
        {
            let ctrl = Rc::clone(controller);
            store_btn.connect_clicked(move |_| ctrl.open_app_store());
        }
        store_row.append(&store_btn);
        scroll_inner.append(&store_row);
    }

    scroll.set_child(Some(&scroll_inner));
    root.append(&scroll);

    ExploreWidgets {
        root,
        category_flow,
        list_box,
    }
}

pub fn render_explore(widgets: &ExploreWidgets, controller: &Rc<HubController>) {
    let active_cat = controller.selected_category();

    // Refresh wrapping category pills
    while let Some(child) = widgets.category_flow.first_child() {
        widgets.category_flow.remove(&child);
    }
    for &cat in Category::ALL_TABS {
        let pill = Button::with_label(cat.label());
        pill.set_tooltip_text(Some(cat.subtitle()));
        pill.add_css_class("cat-pill");
        if cat == active_cat {
            pill.add_css_class("active-pill");
        }
        let ctrl = Rc::clone(controller);
        pill.connect_clicked(move |_| {
            ctrl.set_category(cat);
        });
        widgets.category_flow.insert(&pill, -1);
    }

    // Refresh catalog list
    clear_box(&widgets.list_box);
    let matches = filter_catalog(active_cat, "");

    let card = GtkBox::new(Orientation::Vertical, 0);
    card.add_css_class("list-card");

    let mut first = true;
    for entry in matches {
        let row = build_catalog_row(entry, controller);
        if !first {
            row.add_css_class("list-row-sep");
        }
        first = false;
        card.append(&row);
    }
    widgets.list_box.append(&card);
}

pub fn build_catalog_row(entry: &'static CatalogEntry, controller: &Rc<HubController>) -> GtkBox {
    let installed = controller.is_catalog_entry_installed(entry);
    let desktop_id = entry.desktop_id();

    if installed {
        let icon = build_catalog_icon_tile(entry, controller);
        let ctrl = Rc::clone(controller);
        return build_click_to_open_app_row(
            icon,
            entry.name,
            entry.plain_summary,
            &desktop_id,
            move || ctrl.launch_catalog_entry(entry),
            None,
            false,
            controller,
        );
    }

    let row = GtkBox::new(Orientation::Horizontal, 12);
    row.add_css_class("app-row");
    row.set_margin_start(14);
    row.set_margin_end(14);
    row.set_margin_top(10);
    row.set_margin_bottom(10);

    let icon = build_catalog_icon_tile(entry, controller);
    row.append(&icon);

    let text_col = GtkBox::new(Orientation::Vertical, 2);
    text_col.set_hexpand(true);
    text_col.set_valign(Align::Center);

    let title = Label::new(Some(entry.name));
    title.add_css_class("card-title");
    title.set_xalign(0.0);
    title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    text_col.append(&title);

    let summary = Label::new(Some(entry.plain_summary));
    summary.add_css_class("card-detail");
    summary.set_xalign(0.0);
    summary.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    text_col.append(&summary);

    row.append(&text_col);

    let is_busy = controller.is_busy_with(&desktop_id);
    let btn_label = if is_busy {
        "Adding…"
    } else if entry.is_webapp() {
        "Add"
    } else {
        "Get"
    };
    let install_btn = Button::with_label(btn_label);
    install_btn.add_css_class("poiema-primary");
    install_btn.set_valign(Align::Center);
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
    row.append(&install_btn);
    row
}
