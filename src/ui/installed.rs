use crate::core::mods::{
    install_local_mod, install_workshop_mod, mods_dir, remove_mod, set_mod_enabled,
    InstalledModEntry,
};
use crate::core::workshop::{fetch_image_cached, WorkshopMod};
use crate::ui::{make_framed_preview, spawn_bg, spawn_bg_progress, AppState, BgMsg};
use adw::prelude::*;
use gtk::{gdk, gio};
use std::cell::RefCell;
use std::process::Command;
use std::rc::Rc;

pub fn build_page(state: &Rc<RefCell<AppState>>) -> gtk::Widget {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 14);
    root.set_margin_top(18);
    root.set_margin_bottom(18);
    root.set_margin_start(18);
    root.set_margin_end(18);

    // Top action bar
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let add_local_btn = gtk::Button::builder()
        .icon_name("list-add-symbolic")
        .label("Add Local Mod")
        .build();
    let update_all_btn = gtk::Button::builder()
        .icon_name("view-refresh-symbolic")
        .label("Update All")
        .css_classes(["suggested-action"])
        .build();
    let open_folder_btn = gtk::Button::builder()
        .icon_name("document-open-symbolic")
        .label("Open Mods Folder")
        .build();

    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);

    bar.append(&add_local_btn);
    bar.append(&update_all_btn);
    bar.append(&spacer);
    bar.append(&open_folder_btn);

    let progress_bar = gtk::ProgressBar::builder().show_text(true).build();
    progress_bar.set_visible(false);

    let list_box = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();

    let empty_status = adw::StatusPage::builder()
        .icon_name("folder-symbolic")
        .title("No Mods Installed")
        .description("Install mods from the Workshop tab or add a local .dll / .zip file.")
        .vexpand(true)
        .build();

    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .vexpand(true)
        .child(&list_box)
        .build();

    root.append(&bar);
    root.append(&progress_bar);
    root.append(&empty_status);
    root.append(&scroll);

    // Refresh hook
    {
        let state_ref = Rc::clone(state);
        let list_box = list_box.clone();
        let empty_status = empty_status.clone();
        let scroll = scroll.clone();
        let update_all_btn = update_all_btn.clone();
        let add_local_btn = add_local_btn.clone();
        let open_folder_btn = open_folder_btn.clone();

        let hook: Rc<dyn Fn()> = Rc::new(move || {
            while let Some(child) = list_box.first_child() {
                list_box.remove(&child);
            }

            let (mods, has_prefix) = {
                let st = state_ref.borrow();
                (
                    st.installed_mods.clone(),
                    st.discovery.prefix_user_path.is_some(),
                )
            };

            add_local_btn.set_sensitive(has_prefix);
            open_folder_btn.set_sensitive(has_prefix);

            let updates_count = mods.iter().filter(|m| m.update_available).count();
            update_all_btn.set_sensitive(updates_count > 0);
            update_all_btn.set_label(&format!("Update All ({updates_count})"));

            if mods.is_empty() {
                empty_status.set_visible(true);
                scroll.set_visible(false);
                return;
            }
            empty_status.set_visible(false);
            scroll.set_visible(true);

            for m in mods {
                let ver_text = match (&m.installed_version, &m.latest_version) {
                    (Some(i), Some(l)) if m.update_available => format!("v{i} -> v{l}"),
                    (Some(i), _) => format!("v{i}"),
                    (None, Some(l)) => format!("v{l}"),
                    _ => "local".to_string(),
                };
                let origin = if m.is_local_only { "Local" } else { "Workshop" };
                let size_kb = (m.size_bytes as f64 / 1024.0).max(1.0);
                let subtitle = format!(
                    "{}  •  {}  •  {}  •  {:.0} KB",
                    m.file_name, ver_text, origin, size_kb
                );

                let row = adw::ActionRow::builder()
                    .title(glib::markup_escape_text(&m.display_name))
                    .subtitle(glib::markup_escape_text(&subtitle))
                    .build();

                let info_btn = gtk::Button::builder()
                    .icon_name("dialog-information-symbolic")
                    .valign(gtk::Align::Center)
                    .css_classes(["flat"])
                    .tooltip_text("View mod details")
                    .build();
                {
                    let state_info = Rc::clone(&state_ref);
                    let entry_info = m.clone();
                    info_btn.connect_clicked(move |btn| {
                        open_mod_info_dialog(btn, &state_info, &entry_info);
                    });
                }

                let switch = gtk::Switch::builder()
                    .active(m.enabled)
                    .valign(gtk::Align::Center)
                    .tooltip_text("Enable or disable mod")
                    .build();

                {
                    let state_sw = Rc::clone(&state_ref);
                    let path_sw = m.actual_path.clone();
                    let name_sw = m.display_name.clone();
                    switch.connect_state_set(move |_, active| {
                        {
                            let mut st = state_sw.borrow_mut();
                            match set_mod_enabled(&path_sw, active, &mut st.config) {
                                Ok(_) => {
                                    let verb = if active { "Enabled" } else { "Disabled" };
                                    st.log(format!("{verb} mod '{name_sw}'"));
                                    st.refresh_local_state();
                                }
                                Err(e) => {
                                    st.log(format!("Failed to toggle '{name_sw}': {e:#}"));
                                    st.show_toast("Failed to toggle mod state");
                                }
                            }
                        }
                        let state_notify = Rc::clone(&state_sw);
                        glib::idle_add_local_once(move || {
                            AppState::notify_ui(&state_notify);
                        });
                        glib::Propagation::Proceed
                    });
                }

                let del_btn = gtk::Button::builder()
                    .icon_name("user-trash-symbolic")
                    .valign(gtk::Align::Center)
                    .css_classes(["flat"])
                    .tooltip_text("Remove mod")
                    .build();
                {
                    let state_del = Rc::clone(&state_ref);
                    let path_del = m.actual_path.clone();
                    let name_del = m.display_name.clone();
                    del_btn.connect_clicked(move |_| {
                        {
                            let mut st = state_del.borrow_mut();
                            match remove_mod(&path_del, &mut st.config) {
                                Ok(()) => {
                                    st.log(format!("Removed mod '{name_del}'"));
                                    st.refresh_local_state();
                                    st.show_toast(&format!("Removed {name_del}"));
                                }
                                Err(e) => {
                                    st.log(format!("Failed to remove '{name_del}': {e:#}"));
                                    st.show_toast("Failed to remove mod");
                                }
                            }
                        }
                        let state_notify = Rc::clone(&state_del);
                        glib::idle_add_local_once(move || {
                            AppState::notify_ui(&state_notify);
                        });
                    });
                }

                row.add_suffix(&info_btn);
                row.add_suffix(&switch);
                row.add_suffix(&del_btn);
                list_box.append(&row);
            }
        });

        state.borrow_mut().add_refresh_hook(hook);
    }

    // Add local mod
    {
        let state = Rc::clone(state);
        add_local_btn.connect_clicked(move |btn| {
            let filter = gtk::FileFilter::new();
            filter.set_name(Some("TLD Mods (*.dll, *.zip)"));
            filter.add_pattern("*.dll");
            filter.add_pattern("*.zip");

            let filters = gio::ListStore::new::<gtk::FileFilter>();
            filters.append(&filter);

            let dialog = gtk::FileDialog::builder()
                .title("Select Local Mod")
                .filters(&filters)
                .build();

            let parent_win = btn.root().and_downcast::<gtk::Window>();
            let state_cb = Rc::clone(&state);
            dialog.open(parent_win.as_ref(), gio::Cancellable::NONE, move |res| {
                let Ok(file) = res else {
                    return;
                };
                let Some(path) = file.path() else {
                    return;
                };
                {
                    let mut st = state_cb.borrow_mut();
                    let Some(pp) = st.discovery.prefix_user_path.clone() else {
                        st.show_toast("Prefix path not configured");
                        return;
                    };
                    let mut cfg = st.config.clone();
                    match install_local_mod(&path, &pp, &mut cfg) {
                        Ok(name) => {
                            st.config = cfg;
                            st.refresh_local_state();
                            st.log(format!("Installed local mod: {name}"));
                            st.show_toast(&format!("Added {name}"));
                        }
                        Err(e) => {
                            st.log(format!("Failed to add local mod: {e:#}"));
                            st.show_toast("Failed to add local mod");
                        }
                    }
                }
                AppState::notify_ui(&state_cb);
            });
        });
    }

    // Update all button with progress bar
    {
        let state = Rc::clone(state);
        let btn_ref = update_all_btn.clone();
        let prog_ref = progress_bar.clone();
        update_all_btn.connect_clicked(move |_| {
            let (to_update, pp, client, mut cfg, catalog) = {
                let st = state.borrow();
                let list: Vec<_> = st
                    .installed_mods
                    .iter()
                    .filter(|im| im.update_available)
                    .filter_map(|im| {
                        st.workshop_mods
                            .iter()
                            .find(|wm| {
                                wm.file_name.eq_ignore_ascii_case(&im.file_name)
                                    || wm.name.eq_ignore_ascii_case(&im.display_name)
                            })
                            .cloned()
                    })
                    .collect();
                (
                    list,
                    st.discovery.prefix_user_path.clone(),
                    st.http.clone(),
                    st.config.clone(),
                    st.workshop_mods.clone(),
                )
            };
            let Some(pp) = pp else {
                return;
            };
            if to_update.is_empty() {
                return;
            }

            btn_ref.set_sensitive(false);
            prog_ref.set_visible(true);
            prog_ref.set_fraction(0.0);
            prog_ref.set_text(Some("Updating mods..."));

            let state_done = Rc::clone(&state);
            let btn_done = btn_ref.clone();
            let prog_step = prog_ref.clone();
            let prog_done = prog_ref.clone();

            spawn_bg_progress(
                move |tx| {
                    let total = to_update.len().max(1);
                    let mut updated = 0usize;
                    let mut errors = Vec::new();
                    for (i, m) in to_update.iter().enumerate() {
                        let _ = tx.send(BgMsg::Progress(
                            Some((i as f64 + 0.5) / total as f64),
                            format!("Updating {} ({}/{})...", m.name, i + 1, total),
                        ));
                        match install_workshop_mod(&client, m, &pp, &mut cfg, &catalog) {
                            Ok(_) => updated += 1,
                            Err(e) => errors.push(format!("{}: {e}", m.name)),
                        }
                    }
                    (updated, errors, cfg)
                },
                move |frac, text| {
                    if let Some(f) = frac {
                        prog_step.set_fraction(f);
                    }
                    prog_step.set_text(Some(&text));
                },
                move |(updated, errors, new_cfg)| {
                    btn_done.set_sensitive(true);
                    prog_done.set_visible(false);
                    {
                        let mut st = state_done.borrow_mut();
                        st.config = new_cfg;
                        st.refresh_local_state();
                        st.log(format!("Updated {updated} mod(s)"));
                        for err in errors {
                            st.log(format!("Update error: {err}"));
                        }
                        st.show_toast(&format!("Updated {updated} mod(s)"));
                    }
                    AppState::notify_ui(&state_done);
                },
            );
        });
    }

    // Open Mods folder
    {
        let state = Rc::clone(state);
        open_folder_btn.connect_clicked(move |_| {
            let pp = state.borrow().discovery.prefix_user_path.clone();
            let Some(pp) = pp else {
                return;
            };
            let dir = mods_dir(&pp);
            let _ = std::fs::create_dir_all(&dir);
            let _ = Command::new("xdg-open").arg(&dir).spawn();
        });
    }

    root.upcast()
}

fn open_mod_info_dialog(
    anchor: &gtk::Button,
    state: &Rc<RefCell<AppState>>,
    entry: &InstalledModEntry,
) {
    let catalog_match: Option<WorkshopMod> = {
        let st = state.borrow();
        st.workshop_mods
            .iter()
            .find(|wm| {
                wm.file_name.eq_ignore_ascii_case(&entry.file_name)
                    || wm.name.eq_ignore_ascii_case(&entry.display_name)
            })
            .cloned()
    };

    let dialog = adw::Dialog::builder()
        .title(&entry.display_name)
        .content_width(560)
        .content_height(520)
        .build();

    let toolbar = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    toolbar.add_top_bar(&header);

    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .build();

    let box_body = gtk::Box::new(gtk::Orientation::Vertical, 14);
    box_body.set_margin_top(16);
    box_body.set_margin_bottom(16);
    box_body.set_margin_start(16);
    box_body.set_margin_end(16);

    let (preview_frame, preview_pic) = make_framed_preview(300, 165);
    box_body.append(&preview_frame);

    let info_group = adw::PreferencesGroup::new();
    let file_row = adw::ActionRow::builder()
        .title("File")
        .subtitle(glib::markup_escape_text(&entry.file_name))
        .build();
    let ver_row = adw::ActionRow::builder()
        .title("Version")
        .subtitle(glib::markup_escape_text(
            entry
                .installed_version
                .as_deref()
                .or(entry.latest_version.as_deref())
                .unwrap_or("local"),
        ))
        .build();
    let state_row = adw::ActionRow::builder()
        .title("State")
        .subtitle(if entry.enabled { "Enabled" } else { "Disabled" })
        .build();
    info_group.add(&file_row);
    info_group.add(&ver_row);
    info_group.add(&state_row);

    if let Some(ref wm) = catalog_match {
        let author_row = adw::ActionRow::builder()
            .title("Author")
            .subtitle(glib::markup_escape_text(if wm.author.is_empty() {
                "Unknown"
            } else {
                &wm.author
            }))
            .build();
        let cat_row = adw::ActionRow::builder()
            .title("Category")
            .subtitle(glib::markup_escape_text(wm.normalized_category()))
            .build();
        info_group.add(&author_row);
        info_group.add(&cat_row);
    }

    box_body.append(&info_group);

    if let Some(ref wm) = catalog_match {
        if !wm.description.trim().is_empty() {
            let desc_group = adw::PreferencesGroup::builder()
                .title("Description")
                .build();
            let desc_label = gtk::Label::builder()
                .label(wm.description.trim())
                .xalign(0.0)
                .wrap(true)
                .selectable(true)
                .margin_top(10)
                .margin_bottom(10)
                .margin_start(12)
                .margin_end(12)
                .build();
            let card = gtk::ListBox::builder()
                .selection_mode(gtk::SelectionMode::None)
                .css_classes(["boxed-list"])
                .build();
            card.append(&desc_label);
            desc_group.add(&card);
            box_body.append(&desc_group);
        }

        if !wm.picture_link.trim().is_empty() {
            let url = wm.picture_link.clone();
            let (client, cache_dir) = {
                let st = state.borrow();
                (st.http.clone(), st.cache_dir.clone())
            };
            let frame_c = preview_frame.clone();
            let pic_c = preview_pic.clone();
            spawn_bg(
                move || fetch_image_cached(&client, &url, cache_dir.as_deref()),
                move |res| {
                    if let Ok(bytes) = res {
                        let gbytes = glib::Bytes::from(&bytes);
                        if let Ok(tex) = gdk::Texture::from_bytes(&gbytes) {
                            pic_c.set_paintable(Some(&tex));
                            frame_c.set_visible(true);
                        }
                    }
                },
            );
        }
    }

    scroll.set_child(Some(&box_body));
    toolbar.set_content(Some(&scroll));
    dialog.set_child(Some(&toolbar));
    dialog.present(Some(anchor));
}
