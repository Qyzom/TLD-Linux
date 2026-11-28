use crate::core::mods::{
    apply_mod_list, delete_local_modpack, install_modpack, save_local_modpack, LocalModpack,
};
use crate::core::workshop::{fetch_image_cached, WorkshopMod};
use crate::ui::{make_framed_preview, spawn_bg, spawn_bg_progress, AppState, BgMsg};
use adw::prelude::*;
use gtk::gdk;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

pub fn build_page(state: &Rc<RefCell<AppState>>) -> gtk::Widget {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);

    // Sub-header bar for Workshop vs Local Modpacks + New Modpack
    let top_bar = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    top_bar.set_margin_top(12);
    top_bar.set_margin_bottom(8);
    top_bar.set_margin_start(14);
    top_bar.set_margin_end(14);

    let mode_stack = gtk::Stack::builder()
        .transition_type(gtk::StackTransitionType::Crossfade)
        .vexpand(true)
        .hexpand(true)
        .build();

    let workshop_toggle = gtk::ToggleButton::builder()
        .label("Workshop Modpacks")
        .active(true)
        .build();
    let local_toggle = gtk::ToggleButton::builder()
        .label("My Modpacks")
        .group(&workshop_toggle)
        .build();

    let seg_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    seg_box.add_css_class("linked");
    seg_box.append(&workshop_toggle);
    seg_box.append(&local_toggle);

    let new_pack_btn = gtk::Button::builder()
        .icon_name("list-add-symbolic")
        .label("Create Modpack")
        .css_classes(["suggested-action"])
        .build();

    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);

    top_bar.append(&seg_box);
    top_bar.append(&spacer);
    top_bar.append(&new_pack_btn);

    let sep = gtk::Separator::new(gtk::Orientation::Horizontal);

    mode_stack.add_named(&build_workshop_modpacks(state), Some("workshop"));
    mode_stack.add_named(&build_local_modpacks(state), Some("local"));
    mode_stack.set_visible_child_name("workshop");

    {
        let ms = mode_stack.clone();
        workshop_toggle.connect_toggled(move |btn| {
            if btn.is_active() {
                ms.set_visible_child_name("workshop");
            }
        });
    }
    {
        let ms = mode_stack.clone();
        local_toggle.connect_toggled(move |btn| {
            if btn.is_active() {
                ms.set_visible_child_name("local");
            }
        });
    }

    // Create new modpack dialog
    {
        let state = Rc::clone(state);
        let local_toggle_c = local_toggle.clone();
        new_pack_btn.connect_clicked(move |btn| {
            open_create_modpack_dialog(btn, &state, &local_toggle_c);
        });
    }

    root.append(&top_bar);
    root.append(&sep);
    root.append(&mode_stack);

    root.upcast()
}

fn build_workshop_modpacks(state: &Rc<RefCell<AppState>>) -> gtk::Widget {
    let paned = gtk::Paned::new(gtk::Orientation::Horizontal);
    paned.set_position(255);
    paned.set_shrink_start_child(false);
    paned.set_shrink_end_child(false);
    paned.set_resize_start_child(false);
    paned.set_resize_end_child(true);

    let list_box = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::Single)
        .css_classes(["boxed-list"])
        .build();

    let left_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(8)
        .width_request(245)
        .vexpand(true)
        .child(&list_box)
        .build();

    let right_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .hexpand(true)
        .vexpand(true)
        .build();

    let detail_box = gtk::Box::new(gtk::Orientation::Vertical, 16);
    detail_box.set_margin_top(20);
    detail_box.set_margin_bottom(20);
    detail_box.set_margin_start(20);
    detail_box.set_margin_end(20);

    let empty_status = adw::StatusPage::builder()
        .icon_name("package-x-generic-symbolic")
        .title("Select a Modpack")
        .description("Choose a curated modpack to view included mods and install.")
        .vexpand(true)
        .build();

    let detail_content = gtk::Box::new(gtk::Orientation::Vertical, 16);
    detail_content.set_visible(false);

    let header_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let title_label = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .hexpand(true)
        .css_classes(["title-1"])
        .build();
    let install_btn = gtk::Button::builder()
        .label("Install Modpack")
        .valign(gtk::Align::Center)
        .css_classes(["suggested-action"])
        .build();
    header_row.append(&title_label);
    header_row.append(&install_btn);

    let progress_bar = gtk::ProgressBar::builder().show_text(true).build();
    progress_bar.set_visible(false);

    let hero_box = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    let (preview_frame, preview_picture) = make_framed_preview(220, 135);

    let meta_group = adw::PreferencesGroup::new();
    meta_group.set_hexpand(true);
    let author_row = adw::ActionRow::builder().title("Author").build();
    let version_row = adw::ActionRow::builder().title("Version").build();
    let date_row = adw::ActionRow::builder().title("Date").build();
    meta_group.add(&author_row);
    meta_group.add(&version_row);
    meta_group.add(&date_row);

    hero_box.append(&preview_frame);
    hero_box.append(&meta_group);

    let desc_group = adw::PreferencesGroup::builder()
        .title("Description")
        .build();
    let desc_label = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .selectable(true)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(14)
        .margin_end(14)
        .build();
    let desc_card = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();
    desc_card.append(&desc_label);
    desc_group.add(&desc_card);

    detail_content.append(&header_row);
    detail_content.append(&progress_bar);
    detail_content.append(&hero_box);
    detail_content.append(&desc_group);

    detail_box.append(&empty_status);
    detail_box.append(&detail_content);
    right_scroll.set_child(Some(&detail_box));

    paned.set_start_child(Some(&left_scroll));
    paned.set_end_child(Some(&right_scroll));

    let selected_pack: Rc<RefCell<Option<WorkshopMod>>> = Rc::new(RefCell::new(None));

    let update_detail = {
        let state = Rc::clone(state);
        let selected_pack = Rc::clone(&selected_pack);
        let empty_status = empty_status.clone();
        let detail_content = detail_content.clone();
        let title_label = title_label.clone();
        let author_row = author_row.clone();
        let version_row = version_row.clone();
        let date_row = date_row.clone();
        let preview_frame = preview_frame.clone();
        let preview_picture = preview_picture.clone();
        let desc_label = desc_label.clone();
        let install_btn = install_btn.clone();

        Rc::new(move || {
            let sel = selected_pack.borrow().clone();
            let Some(p) = sel else {
                empty_status.set_visible(true);
                detail_content.set_visible(false);
                return;
            };
            empty_status.set_visible(false);
            detail_content.set_visible(true);
            title_label.set_text(&p.name);
            author_row.set_subtitle(&glib::markup_escape_text(if p.author.is_empty() {
                "Unknown"
            } else {
                &p.author
            }));
            version_row.set_subtitle(&glib::markup_escape_text(if p.version.is_empty() {
                "-"
            } else {
                &p.version
            }));
            date_row.set_subtitle(&glib::markup_escape_text(if p.date.is_empty() {
                "-"
            } else {
                &p.date
            }));
            desc_label.set_text(if p.description.trim().is_empty() {
                "No description provided."
            } else {
                p.description.trim()
            });

            let st = state.borrow();
            install_btn.set_sensitive(st.discovery.prefix_user_path.is_some());

            if p.picture_link.trim().is_empty() {
                preview_frame.set_visible(false);
            } else {
                preview_frame.set_visible(false);
                let url = p.picture_link.clone();
                let client = st.http.clone();
                let cache_dir = st.cache_dir.clone();
                let frame_c = preview_frame.clone();
                let pic = preview_picture.clone();
                let selected_check = Rc::clone(&selected_pack);
                let expected_name = p.name.clone();

                spawn_bg(
                    move || fetch_image_cached(&client, &url, cache_dir.as_deref()),
                    move |res| {
                        let still_same = selected_check
                            .borrow()
                            .as_ref()
                            .map(|cur| cur.name == expected_name)
                            .unwrap_or(false);
                        if !still_same {
                            return;
                        }
                        if let Ok(bytes) = res {
                            let gbytes = glib::Bytes::from(&bytes);
                            if let Ok(tex) = gdk::Texture::from_bytes(&gbytes) {
                                pic.set_paintable(Some(&tex));
                                frame_c.set_visible(true);
                            }
                        }
                    },
                );
            }
        })
    };

    {
        let state_ref = Rc::clone(state);
        let list_box = list_box.clone();
        let selected_pack = Rc::clone(&selected_pack);
        let update_detail = Rc::clone(&update_detail);

        let hook: Rc<dyn Fn()> = Rc::new(move || {
            while let Some(child) = list_box.first_child() {
                list_box.remove(&child);
            }
            let packs = state_ref.borrow().modpacks.clone();
            for p in packs {
                let sub = format!("{}  •  v{}", p.author, p.version);
                let row = adw::ActionRow::builder()
                    .title(glib::markup_escape_text(&p.name))
                    .subtitle(glib::markup_escape_text(&sub))
                    .activatable(true)
                    .build();
                list_box.append(&row);
            }
            if selected_pack.borrow().is_none() {
                if let Some(first_row) = list_box.row_at_index(0) {
                    list_box.select_row(Some(&first_row));
                }
            }
            update_detail();
        });
        state.borrow_mut().add_refresh_hook(hook);
    }

    {
        let state = Rc::clone(state);
        let selected_pack = Rc::clone(&selected_pack);
        let update_detail = Rc::clone(&update_detail);
        list_box.connect_row_selected(move |_, row| {
            let sel = row.and_then(|r| {
                let idx = r.index() as usize;
                state.borrow().modpacks.get(idx).cloned()
            });
            *selected_pack.borrow_mut() = sel;
            update_detail();
        });
    }

    // Install Modpack with progress bar
    {
        let state = Rc::clone(state);
        let selected_pack = Rc::clone(&selected_pack);
        let btn_ref = install_btn.clone();
        let prog_ref = progress_bar.clone();
        install_btn.connect_clicked(move |_| {
            let Some(p) = selected_pack.borrow().clone() else {
                return;
            };
            let (pp, client, mut cfg, catalog) = {
                let st = state.borrow();
                (
                    st.discovery.prefix_user_path.clone(),
                    st.http.clone(),
                    st.config.clone(),
                    st.workshop_mods.clone(),
                )
            };
            let Some(pp) = pp else {
                return;
            };

            btn_ref.set_sensitive(false);
            prog_ref.set_visible(true);
            prog_ref.set_fraction(0.0);
            prog_ref.set_text(Some("Downloading modpack..."));
            state
                .borrow_mut()
                .log(format!("Installing modpack '{}'...", p.name));

            let state_done = Rc::clone(&state);
            let btn_done = btn_ref.clone();
            let prog_step = prog_ref.clone();
            let prog_done = prog_ref.clone();
            let pack_name = p.name.clone();

            spawn_bg_progress(
                move |tx| {
                    let res = install_modpack(&client, &p, &pp, &mut cfg, &catalog, |frac, msg| {
                        let _ = tx.send(BgMsg::Progress(
                            Some(frac),
                            format!("Installing {msg}..."),
                        ));
                    });
                    (res, cfg)
                },
                move |frac, text| {
                    if let Some(f) = frac {
                        prog_step.set_fraction(f);
                    }
                    prog_step.set_text(Some(&text));
                },
                move |(res, new_cfg)| {
                    btn_done.set_sensitive(true);
                    prog_done.set_visible(false);
                    {
                        let mut st = state_done.borrow_mut();
                        match res {
                            Ok((count, missing)) => {
                                st.config = new_cfg;
                                st.refresh_local_state();
                                if missing.is_empty() {
                                    st.log(format!(
                                        "Installed modpack '{pack_name}' ({count} mods)"
                                    ));
                                    st.show_toast(&format!("Installed {pack_name} ({count} mods)"));
                                } else {
                                    st.log(format!(
                                        "Installed modpack '{pack_name}' ({count} mods; {} not in catalog: {})",
                                        missing.len(),
                                        missing.join(", ")
                                    ));
                                    st.show_toast(&format!(
                                        "Installed {count} mods ({} missing from catalog)",
                                        missing.len()
                                    ));
                                }
                            }
                            Err(e) => {
                                st.log(format!("Failed to install modpack '{pack_name}': {e:#}"));
                                st.show_toast("Modpack installation failed");
                            }
                        }
                    }
                    AppState::notify_ui(&state_done);
                },
            );
        });
    }

    paned.upcast()
}

fn build_local_modpacks(state: &Rc<RefCell<AppState>>) -> gtk::Widget {
    let paned = gtk::Paned::new(gtk::Orientation::Horizontal);
    paned.set_position(255);
    paned.set_shrink_start_child(false);
    paned.set_shrink_end_child(false);
    paned.set_resize_start_child(false);
    paned.set_resize_end_child(true);

    let list_box = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::Single)
        .css_classes(["boxed-list"])
        .build();

    let left_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(8)
        .width_request(245)
        .vexpand(true)
        .child(&list_box)
        .build();

    let right_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .hexpand(true)
        .vexpand(true)
        .build();

    let detail_box = gtk::Box::new(gtk::Orientation::Vertical, 16);
    detail_box.set_margin_top(20);
    detail_box.set_margin_bottom(20);
    detail_box.set_margin_start(20);
    detail_box.set_margin_end(20);

    let empty_status = adw::StatusPage::builder()
        .icon_name("package-x-generic-symbolic")
        .title("No Local Modpacks")
        .description("Install a modpack from Workshop or click Create Modpack to build your own.")
        .vexpand(true)
        .build();

    let editor_box = gtk::Box::new(gtk::Orientation::Vertical, 14);
    editor_box.set_visible(false);

    let action_bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let apply_btn = gtk::Button::builder()
        .label("Apply Modpack")
        .css_classes(["suggested-action"])
        .build();
    let save_btn = gtk::Button::builder().label("Save Changes").build();
    let delete_btn = gtk::Button::builder()
        .label("Delete")
        .css_classes(["destructive-action"])
        .build();
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    action_bar.append(&apply_btn);
    action_bar.append(&save_btn);
    action_bar.append(&spacer);
    action_bar.append(&delete_btn);

    let progress_bar = gtk::ProgressBar::builder().show_text(true).build();
    progress_bar.set_visible(false);

    let name_group = adw::PreferencesGroup::builder()
        .title("Modpack Details")
        .build();
    let name_entry = adw::EntryRow::builder().title("Modpack Name").build();
    name_group.add(&name_entry);

    let mods_group = adw::PreferencesGroup::builder()
        .title("Included Mods")
        .description("Check or uncheck mods to include in this modpack")
        .build();
    let mods_list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();
    mods_group.add(&mods_list);

    editor_box.append(&action_bar);
    editor_box.append(&progress_bar);
    editor_box.append(&name_group);
    editor_box.append(&mods_group);

    detail_box.append(&empty_status);
    detail_box.append(&editor_box);
    right_scroll.set_child(Some(&detail_box));

    paned.set_start_child(Some(&left_scroll));
    paned.set_end_child(Some(&right_scroll));

    let selected_local: Rc<RefCell<Option<LocalModpack>>> = Rc::new(RefCell::new(None));
    let checked_mods: Rc<RefCell<BTreeSet<String>>> = Rc::new(RefCell::new(BTreeSet::new()));

    let update_editor = {
        let state = Rc::clone(state);
        let selected_local = Rc::clone(&selected_local);
        let checked_mods = Rc::clone(&checked_mods);
        let empty_status = empty_status.clone();
        let editor_box = editor_box.clone();
        let name_entry = name_entry.clone();
        let mods_list = mods_list.clone();

        Rc::new(move || {
            while let Some(child) = mods_list.first_child() {
                mods_list.remove(&child);
            }

            let sel = selected_local.borrow().clone();
            let Some(pack) = sel else {
                empty_status.set_visible(true);
                editor_box.set_visible(false);
                return;
            };

            empty_status.set_visible(false);
            editor_box.set_visible(true);
            name_entry.set_text(&pack.name);

            let mut set = BTreeSet::new();
            for m in &pack.mods {
                set.insert(m.clone());
            }
            *checked_mods.borrow_mut() = set.clone();

            // Merge pack mods + installed mods + workshop mods so user can add/remove freely
            let mut candidates: BTreeSet<String> = set.clone();
            {
                let st = state.borrow();
                for im in &st.installed_mods {
                    candidates.insert(im.file_name.clone());
                }
                for wm in &st.workshop_mods {
                    if !wm.file_name.is_empty() {
                        candidates.insert(wm.file_name.clone());
                    }
                }
            }

            for file_name in candidates {
                let row = adw::ActionRow::builder()
                    .title(glib::markup_escape_text(&file_name))
                    .build();
                let check = gtk::CheckButton::builder()
                    .active(set.contains(&file_name))
                    .valign(gtk::Align::Center)
                    .build();
                let checked_c = Rc::clone(&checked_mods);
                let fname_c = file_name.clone();
                check.connect_toggled(move |cb| {
                    let mut map = checked_c.borrow_mut();
                    if cb.is_active() {
                        map.insert(fname_c.clone());
                    } else {
                        map.remove(&fname_c);
                    }
                });
                row.add_prefix(&check);
                mods_list.append(&row);
            }
        })
    };

    {
        let state_ref = Rc::clone(state);
        let list_box = list_box.clone();
        let selected_local = Rc::clone(&selected_local);
        let update_editor = Rc::clone(&update_editor);

        let hook: Rc<dyn Fn()> = Rc::new(move || {
            while let Some(child) = list_box.first_child() {
                list_box.remove(&child);
            }
            let packs = state_ref.borrow().local_modpacks.clone();
            for p in &packs {
                let row = adw::ActionRow::builder()
                    .title(glib::markup_escape_text(&p.name))
                    .subtitle(format!("{} mods  •  {}", p.mods.len(), p.file_name))
                    .activatable(true)
                    .build();
                list_box.append(&row);
            }
            if selected_local.borrow().is_none() {
                if let Some(first) = list_box.row_at_index(0) {
                    list_box.select_row(Some(&first));
                }
            }
            update_editor();
        });
        state.borrow_mut().add_refresh_hook(hook);
    }

    {
        let state = Rc::clone(state);
        let selected_local = Rc::clone(&selected_local);
        let update_editor = Rc::clone(&update_editor);
        list_box.connect_row_selected(move |_, row| {
            let sel = row.and_then(|r| {
                let idx = r.index() as usize;
                state.borrow().local_modpacks.get(idx).cloned()
            });
            *selected_local.borrow_mut() = sel;
            update_editor();
        });
    }

    // Save changes
    {
        let state = Rc::clone(state);
        let selected_local = Rc::clone(&selected_local);
        let checked_mods = Rc::clone(&checked_mods);
        let name_entry = name_entry.clone();
        save_btn.connect_clicked(move |_| {
            let Some(old_pack) = selected_local.borrow().clone() else {
                return;
            };
            let new_name = name_entry.text().to_string();
            let mods_vec: Vec<String> = checked_mods.borrow().iter().cloned().collect();
            let pp = state.borrow().discovery.prefix_user_path.clone();
            let Some(pp) = pp else {
                return;
            };

            if !new_name.trim().is_empty() && new_name.trim() != old_pack.name {
                let _ = delete_local_modpack(&pp, &old_pack.file_name);
            }
            match save_local_modpack(&pp, &new_name, &mods_vec) {
                Ok(path) => {
                    let fname = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(&old_pack.file_name)
                        .to_string();
                    *selected_local.borrow_mut() = Some(LocalModpack {
                        file_name: fname,
                        name: new_name.clone(),
                        mods: mods_vec,
                    });
                    {
                        let mut st = state.borrow_mut();
                        st.refresh_local_state();
                        st.log(format!("Saved modpack '{new_name}'"));
                        st.show_toast("Modpack saved");
                    }
                    AppState::notify_ui(&state);
                }
                Err(e) => {
                    let mut st = state.borrow_mut();
                    st.log(format!("Failed to save modpack: {e:#}"));
                    st.show_toast("Failed to save modpack");
                }
            }
        });
    }

    // Delete modpack
    {
        let state = Rc::clone(state);
        let selected_local = Rc::clone(&selected_local);
        delete_btn.connect_clicked(move |_| {
            let Some(pack) = selected_local.borrow().clone() else {
                return;
            };
            let pp = state.borrow().discovery.prefix_user_path.clone();
            let Some(pp) = pp else {
                return;
            };
            if delete_local_modpack(&pp, &pack.file_name).is_ok() {
                *selected_local.borrow_mut() = None;
                {
                    let mut st = state.borrow_mut();
                    st.refresh_local_state();
                    st.log(format!("Deleted modpack '{}'", pack.name));
                    st.show_toast("Modpack deleted");
                }
                AppState::notify_ui(&state);
            }
        });
    }

    // Apply local modpack
    {
        let state = Rc::clone(state);
        let checked_mods = Rc::clone(&checked_mods);
        let apply_btn_ref = apply_btn.clone();
        let prog_ref = progress_bar.clone();
        apply_btn.connect_clicked(move |_| {
            let mods_vec: Vec<String> = checked_mods.borrow().iter().cloned().collect();
            let (pp, client, mut cfg, catalog) = {
                let st = state.borrow();
                (
                    st.discovery.prefix_user_path.clone(),
                    st.http.clone(),
                    st.config.clone(),
                    st.workshop_mods.clone(),
                )
            };
            let Some(pp) = pp else {
                return;
            };

            apply_btn_ref.set_sensitive(false);
            prog_ref.set_visible(true);
            prog_ref.set_fraction(0.0);
            prog_ref.set_text(Some("Applying modpack..."));

            let state_done = Rc::clone(&state);
            let btn_done = apply_btn_ref.clone();
            let prog_step = prog_ref.clone();
            let prog_done = prog_ref.clone();

            spawn_bg_progress(
                move |tx| {
                    let res = apply_mod_list(&client, &mods_vec, &pp, &mut cfg, &catalog, |f, m| {
                        let _ = tx.send(BgMsg::Progress(Some(f), format!("Applying {m}...")));
                    });
                    (res, cfg)
                },
                move |frac, text| {
                    if let Some(f) = frac {
                        prog_step.set_fraction(f);
                    }
                    prog_step.set_text(Some(&text));
                },
                move |(res, new_cfg)| {
                    btn_done.set_sensitive(true);
                    prog_done.set_visible(false);
                    {
                        let mut st = state_done.borrow_mut();
                        match res {
                            Ok((count, _)) => {
                                st.config = new_cfg;
                                st.refresh_local_state();
                                st.log(format!("Applied modpack ({count} mods active)"));
                                st.show_toast(&format!("Applied modpack ({count} mods)"));
                            }
                            Err(e) => {
                                st.log(format!("Failed to apply modpack: {e:#}"));
                                st.show_toast("Failed to apply modpack");
                            }
                        }
                    }
                    AppState::notify_ui(&state_done);
                },
            );
        });
    }

    paned.upcast()
}

fn open_create_modpack_dialog(
    anchor: &gtk::Button,
    state: &Rc<RefCell<AppState>>,
    local_toggle: &gtk::ToggleButton,
) {
    let dialog = adw::Dialog::builder()
        .title("Create Modpack")
        .content_width(440)
        .content_height(380)
        .build();

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&adw::HeaderBar::new());

    let box_body = gtk::Box::new(gtk::Orientation::Vertical, 14);
    box_body.set_margin_top(16);
    box_body.set_margin_bottom(16);
    box_body.set_margin_start(16);
    box_body.set_margin_end(16);

    let group = adw::PreferencesGroup::builder()
        .title("New Modpack")
        .description("Pre-filled with your currently enabled mods")
        .build();
    let name_entry = adw::EntryRow::builder()
        .title("Modpack Name")
        .text("MyModpack")
        .build();
    group.add(&name_entry);

    let installed_enabled: Vec<String> = state
        .borrow()
        .installed_mods
        .iter()
        .filter(|m| m.enabled)
        .map(|m| m.file_name.clone())
        .collect();

    let count_label = gtk::Label::builder()
        .label(format!("{} enabled mod(s) will be included", installed_enabled.len()))
        .xalign(0.0)
        .css_classes(["dim-label"])
        .build();

    let create_btn = gtk::Button::builder()
        .label("Create")
        .css_classes(["suggested-action"])
        .halign(gtk::Align::End)
        .build();

    let state_c = Rc::clone(state);
    let dialog_c = dialog.clone();
    let local_toggle_c = local_toggle.clone();
    create_btn.connect_clicked(move |_| {
        let name = name_entry.text().to_string();
        let pp = state_c.borrow().discovery.prefix_user_path.clone();
        let Some(pp) = pp else {
            state_c.borrow().show_toast("Prefix path not configured");
            return;
        };
        match save_local_modpack(&pp, &name, &installed_enabled) {
            Ok(_) => {
                {
                    let mut st = state_c.borrow_mut();
                    st.refresh_local_state();
                    st.log(format!("Created modpack '{name}'"));
                    st.show_toast(&format!("Created {name}"));
                }
                AppState::notify_ui(&state_c);
                local_toggle_c.set_active(true);
                dialog_c.close();
            }
            Err(e) => {
                state_c.borrow_mut().log(format!("Create modpack error: {e:#}"));
                state_c.borrow().show_toast("Failed to create modpack");
            }
        }
    });

    box_body.append(&group);
    box_body.append(&count_label);
    box_body.append(&create_btn);

    toolbar.set_content(Some(&box_body));
    dialog.set_child(Some(&toolbar));
    dialog.present(Some(anchor));
}
