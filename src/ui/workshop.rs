use crate::core::mods::{install_workshop_mod_with_progress, remove_mod};
use crate::core::workshop::{collect_categories, fetch_image_cached, WorkshopMod};
use crate::ui::{
    make_framed_preview, set_preview_bytes, spawn_bg, spawn_bg_progress, AppState, BgMsg,
    SmoothProgress,
};
use adw::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

pub fn build_page(state: &Rc<RefCell<AppState>>) -> gtk::Widget {
    let paned = gtk::Paned::new(gtk::Orientation::Horizontal);
    paned.set_position(295);
    paned.set_shrink_start_child(false);
    paned.set_shrink_end_child(false);
    paned.set_resize_start_child(false);
    paned.set_resize_end_child(true);

    // Left panel: Search + Category + ListBox
    let left_box = gtk::Box::new(gtk::Orientation::Vertical, 10);
    left_box.set_margin_top(12);
    left_box.set_margin_bottom(12);
    left_box.set_margin_start(12);
    left_box.set_margin_end(8);
    left_box.set_size_request(285, -1);

    let search_entry = gtk::SearchEntry::builder()
        .placeholder_text("Search workshop mods...")
        .build();

    let category_model = gtk::StringList::new(&["All"]);
    let category_dropdown = gtk::DropDown::builder()
        .model(&category_model)
        .build();

    let list_box = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::Single)
        .css_classes(["boxed-list"])
        .build();

    let left_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .vexpand(true)
        .child(&list_box)
        .build();

    left_box.append(&search_entry);
    left_box.append(&category_dropdown);
    left_box.append(&left_scroll);

    // Right panel: Mod card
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
        .icon_name("system-software-install-symbolic")
        .title("Select a Mod")
        .description("Choose a mod from the list to inspect details and install.")
        .vexpand(true)
        .build();

    let detail_content = gtk::Box::new(gtk::Orientation::Vertical, 16);
    detail_content.set_visible(false);

    // Header title + actions
    let header_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let title_label = gtk::Label::builder()
        .xalign(0.0)
        .single_line_mode(true)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .hexpand(true)
        .css_classes(["title-1"])
        .build();

    let install_btn = gtk::Button::builder()
        .label("Install")
        .valign(gtk::Align::Center)
        .css_classes(["suggested-action"])
        .build();
    let remove_btn = gtk::Button::builder()
        .label("Remove")
        .valign(gtk::Align::Center)
        .css_classes(["destructive-action"])
        .build();
    remove_btn.set_visible(false);

    header_row.append(&title_label);
    header_row.append(&install_btn);
    header_row.append(&remove_btn);

    let progress = SmoothProgress::new();

    // Compact preview + metadata card side by side
    let hero_box = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    hero_box.set_hexpand(true);
    let (preview_frame, preview_picture) = make_framed_preview(290, 216);

    let meta_group = adw::PreferencesGroup::new();
    meta_group.set_hexpand(true);
    meta_group.set_halign(gtk::Align::Fill);
    let author_row = adw::ActionRow::builder().title("Author").subtitle_lines(1).build();
    let version_row = adw::ActionRow::builder().title("Version").subtitle_lines(1).build();
    let category_row = adw::ActionRow::builder().title("Category").subtitle_lines(1).build();
    let date_row = adw::ActionRow::builder().title("Updated").subtitle_lines(1).build();
    let dep_row = adw::ActionRow::builder().title("Dependencies").subtitle_lines(1).build();
    dep_row.set_visible(false);

    meta_group.add(&author_row);
    meta_group.add(&version_row);
    meta_group.add(&category_row);
    meta_group.add(&date_row);
    meta_group.add(&dep_row);

    hero_box.append(&preview_frame);
    hero_box.append(&meta_group);

    // Description card
    let desc_group = adw::PreferencesGroup::new();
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

    // Changelog card
    let changelog_group = adw::PreferencesGroup::builder()
        .title("Changelog")
        .build();
    let changelog_label = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .selectable(true)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(14)
        .margin_end(14)
        .build();
    let changelog_card = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();
    changelog_card.append(&changelog_label);
    changelog_group.add(&changelog_card);

    detail_content.append(&header_row);
    detail_content.append(progress.widget());
    detail_content.append(&hero_box);
    detail_content.append(&desc_group);
    detail_content.append(&changelog_group);

    detail_box.append(&empty_status);
    detail_box.append(&detail_content);
    right_scroll.set_child(Some(&detail_box));

    paned.set_start_child(Some(&left_box));
    paned.set_end_child(Some(&right_scroll));

    let filtered_mods: Rc<RefCell<Vec<WorkshopMod>>> = Rc::new(RefCell::new(Vec::new()));
    let selected_mod: Rc<RefCell<Option<WorkshopMod>>> = Rc::new(RefCell::new(None));
    let installing_mod: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));

    let update_detail = {
        let state = Rc::clone(state);
        let selected_mod = Rc::clone(&selected_mod);
        let installing_mod = Rc::clone(&installing_mod);
        let progress_c = progress.clone();
        let empty_status = empty_status.clone();
        let detail_content = detail_content.clone();
        let title_label = title_label.clone();
        let author_row = author_row.clone();
        let version_row = version_row.clone();
        let category_row = category_row.clone();
        let date_row = date_row.clone();
        let dep_row = dep_row.clone();
        let install_btn = install_btn.clone();
        let remove_btn = remove_btn.clone();
        let preview_frame = preview_frame.clone();
        let preview_picture = preview_picture.clone();
        let desc_label = desc_label.clone();
        let changelog_group = changelog_group.clone();
        let changelog_label = changelog_label.clone();

        Rc::new(move || {
            let sel = selected_mod.borrow().clone();
            let Some(m) = sel else {
                empty_status.set_visible(true);
                detail_content.set_visible(false);
                return;
            };

            empty_status.set_visible(false);
            detail_content.set_visible(true);

            let is_this_installing = installing_mod.borrow().as_deref() == Some(&m.name);
            progress_c.widget().set_visible(is_this_installing);

            title_label.set_text(&m.name);
            author_row.set_subtitle(&glib::markup_escape_text(if m.author.is_empty() {
                "Unknown"
            } else {
                &m.author
            }));
            version_row.set_subtitle(&glib::markup_escape_text(if m.version.is_empty() {
                "-"
            } else {
                &m.version
            }));
            category_row.set_subtitle(&glib::markup_escape_text(m.normalized_category()));
            date_row.set_subtitle(&glib::markup_escape_text(if m.date.is_empty() {
                "-"
            } else {
                &m.date
            }));

            let deps = m.dependencies();
            if deps.is_empty() {
                dep_row.set_visible(false);
            } else {
                dep_row.set_subtitle(&glib::markup_escape_text(&deps.join(", ")));
                dep_row.set_visible(true);
            }

            desc_label.set_text(if m.description.trim().is_empty() {
                "No description provided."
            } else {
                m.description.trim()
            });

            if m.changelog.trim().is_empty() {
                changelog_group.set_visible(false);
            } else {
                changelog_group.set_visible(true);
                changelog_label.set_text(m.changelog.trim());
            }

            // Check install state: installed -> gray disabled "Installed"
            let st = state.borrow();
            let has_prefix = st.discovery.prefix_user_path.is_some();
            let any_installing = installing_mod.borrow().is_some();
            let installed = st.installed_mods.iter().find(|im| {
                im.file_name.eq_ignore_ascii_case(&m.file_name)
                    || im.display_name.eq_ignore_ascii_case(&m.name)
            });

            match installed {
                Some(im) => {
                    remove_btn.set_visible(true);
                    remove_btn.set_sensitive(!any_installing);
                    if im.broken_archive {
                        install_btn.set_label("Repair");
                        install_btn.add_css_class("suggested-action");
                        install_btn.set_sensitive(has_prefix && !any_installing);
                    } else if im.update_available {
                        install_btn.set_label("Update");
                        install_btn.add_css_class("suggested-action");
                        install_btn.set_sensitive(has_prefix && !any_installing);
                    } else {
                        install_btn.set_label("Installed");
                        install_btn.remove_css_class("suggested-action");
                        install_btn.set_sensitive(false);
                    }
                }
                None => {
                    remove_btn.set_visible(false);
                    install_btn.set_label("Install");
                    install_btn.add_css_class("suggested-action");
                    install_btn.set_sensitive(has_prefix && !any_installing);
                }
            }

            // Fetch preview image if available
            if m.picture_link.trim().is_empty() {
                preview_frame.set_visible(false);
            } else {
                preview_frame.set_visible(false);
                let url = m.picture_link.clone();
                let client = st.http.clone();
                let cache_dir = st.cache_dir.clone();
                let frame_c = preview_frame.clone();
                let pic = preview_picture.clone();
                let selected_check = Rc::clone(&selected_mod);
                let expected_name = m.name.clone();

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
                            set_preview_bytes(&frame_c, &pic, &bytes, 290, 216);
                        }
                    },
                );
            }
        })
    };

    let rebuild_list = {
        let state = Rc::clone(state);
        let search_entry = search_entry.clone();
        let category_dropdown = category_dropdown.clone();
        let list_box = list_box.clone();
        let left_scroll = left_scroll.clone();
        let filtered_mods = Rc::clone(&filtered_mods);
        let selected_mod = Rc::clone(&selected_mod);

        Rc::new(move || {
            let saved_scroll = left_scroll.vadjustment().value();
            let prev_selected_name = selected_mod.borrow().as_ref().map(|m| m.name.clone());

            while let Some(child) = list_box.first_child() {
                list_box.remove(&child);
            }

            let query = search_entry.text().to_lowercase();
            let selected_cat = category_dropdown
                .selected_item()
                .and_downcast::<gtk::StringObject>()
                .map(|s| s.string().to_string())
                .unwrap_or_else(|| "All".to_string());

            let st = state.borrow();
            let mut filtered = Vec::new();

            for m in &st.workshop_mods {
                if selected_cat != "All" && m.normalized_category() != selected_cat {
                    continue;
                }
                if !query.is_empty() {
                    let hay = format!(
                        "{} {} {}",
                        m.name.to_lowercase(),
                        m.author.to_lowercase(),
                        m.description.to_lowercase()
                    );
                    if !hay.contains(&query) {
                        continue;
                    }
                }
                filtered.push(m.clone());
            }

            let mut reselect_idx: Option<i32> = None;
            for (i, m) in filtered.iter().enumerate() {
                if prev_selected_name.as_deref() == Some(&m.name) {
                    reselect_idx = Some(i as i32);
                }
                let is_installed = st.installed_mods.iter().any(|im| {
                    im.file_name.eq_ignore_ascii_case(&m.file_name)
                        || im.display_name.eq_ignore_ascii_case(&m.name)
                });
                let subtitle = if is_installed {
                    format!("{}  •  v{}  •  Installed", m.author, m.version)
                } else {
                    format!("{}  •  v{}", m.author, m.version)
                };
                let row = adw::ActionRow::builder()
                    .title(glib::markup_escape_text(&m.name))
                    .subtitle(glib::markup_escape_text(&subtitle))
                    .activatable(true)
                    .build();
                list_box.append(&row);
            }

            *filtered_mods.borrow_mut() = filtered;
            if let Some(idx) = reselect_idx {
                if let Some(row) = list_box.row_at_index(idx) {
                    list_box.select_row(Some(&row));
                }
            } else if let Some(first_row) = list_box.row_at_index(0) {
                list_box.select_row(Some(&first_row));
            } else {
                *selected_mod.borrow_mut() = None;
            }

            let scroll_c = left_scroll.clone();
            glib::idle_add_local_once(move || {
                scroll_c.vadjustment().set_value(saved_scroll);
            });
        })
    };

    // Hook into AppState refresh
    {
        let state_ref = Rc::clone(state);
        let category_model = category_model.clone();
        let rebuild_list = Rc::clone(&rebuild_list);
        let update_detail = Rc::clone(&update_detail);

        let hook: Rc<dyn Fn()> = Rc::new(move || {
            let cats = {
                let st = state_ref.borrow();
                collect_categories(&st.workshop_mods)
            };
            let current_len = category_model.n_items();
            let existing: Vec<String> = (0..current_len)
                .filter_map(|i| category_model.string(i).map(|s| s.to_string()))
                .collect();
            if existing != cats {
                let refs: Vec<&str> = cats.iter().map(String::as_str).collect();
                category_model.splice(0, current_len, &refs);
            }
            rebuild_list();
            update_detail();
        });
        state.borrow_mut().add_refresh_hook(hook);
    }

    // Search & category events
    {
        let rebuild = Rc::clone(&rebuild_list);
        search_entry.connect_search_changed(move |_| rebuild());
    }
    {
        let rebuild = Rc::clone(&rebuild_list);
        category_dropdown.connect_selected_notify(move |_| rebuild());
    }

    // Row selection
    {
        let filtered_mods = Rc::clone(&filtered_mods);
        let selected_mod = Rc::clone(&selected_mod);
        let update_detail = Rc::clone(&update_detail);
        list_box.connect_row_selected(move |_, row| {
            let sel = row.and_then(|r| {
                let idx = r.index() as usize;
                filtered_mods.borrow().get(idx).cloned()
            });
            *selected_mod.borrow_mut() = sel;
            update_detail();
        });
    }

    // Install / Update button with smooth progress bar
    {
        let state = Rc::clone(state);
        let selected_mod = Rc::clone(&selected_mod);
            let install_btn_ref = install_btn.clone();
            let prog_ref = progress.clone();
            let installing_ref = Rc::clone(&installing_mod);
            install_btn.connect_clicked(move |_| {
                let Some(m) = selected_mod.borrow().clone() else {
                    return;
                };
                let (prefix, client, mut cfg, catalog) = {
                    let st = state.borrow();
                    (
                        st.discovery.prefix_user_path.clone(),
                        st.http.clone(),
                        st.config.clone(),
                        st.workshop_mods.clone(),
                    )
                };
                let Some(pp) = prefix else {
                    state.borrow_mut().show_toast("Proton prefix path not found");
                    return;
                };

                *installing_ref.borrow_mut() = Some(m.name.clone());
                install_btn_ref.set_sensitive(false);
                prog_ref.start();
                state
                    .borrow_mut()
                    .log(format!("Installing mod '{}'...", m.name));

                let state_done = Rc::clone(&state);
                let btn_done = install_btn_ref.clone();
                let prog_step = prog_ref.clone();
                let prog_done = prog_ref.clone();
                let installing_done = Rc::clone(&installing_ref);
                let mod_name = m.name.clone();

                spawn_bg_progress(
                    move |tx| {
                        let res = install_workshop_mod_with_progress(
                            &client,
                            &m,
                            &pp,
                            &mut cfg,
                            &catalog,
                            |frac| {
                                let _ = tx.send(BgMsg::Progress(frac, String::new()));
                            },
                        );
                        (res, cfg)
                    },
                    move |frac, _| {
                        prog_step.set_target(frac);
                    },
                    move |(res, new_cfg)| {
                        *installing_done.borrow_mut() = None;
                        btn_done.set_sensitive(true);
                        prog_done.finish();
                    {
                        let mut st = state_done.borrow_mut();
                        match res {
                            Ok(installed_names) => {
                                st.config = new_cfg;
                                st.refresh_local_state();
                                st.log(format!("Installed: {}", installed_names.join(", ")));
                                st.show_toast(&format!("Installed {mod_name}"));
                            }
                            Err(e) => {
                                st.log(format!("Failed to install {mod_name}: {e:#}"));
                                st.show_toast("Mod installation failed");
                            }
                        }
                    }
                    AppState::notify_ui(&state_done);
                },
            );
        });
    }

    // Remove button
    {
        let state = Rc::clone(state);
        let selected_mod = Rc::clone(&selected_mod);
        remove_btn.connect_clicked(move |_| {
            let Some(m) = selected_mod.borrow().clone() else {
                return;
            };
            let target_path = {
                let st = state.borrow();
                st.installed_mods
                    .iter()
                    .find(|im| {
                        im.file_name.eq_ignore_ascii_case(&m.file_name)
                            || im.display_name.eq_ignore_ascii_case(&m.name)
                    })
                    .map(|im| im.actual_path.clone())
            };
            let Some(path) = target_path else {
                return;
            };
            {
                let mut st = state.borrow_mut();
                match remove_mod(&path, &mut st.config) {
                    Ok(()) => {
                        st.log(format!("Removed mod '{}'", m.name));
                        st.refresh_local_state();
                        st.show_toast(&format!("Removed {}", m.name));
                    }
                    Err(e) => {
                        st.log(format!("Failed to remove mod: {e:#}"));
                        st.show_toast("Failed to remove mod");
                    }
                }
            }
            AppState::notify_ui(&state);
        });
    }

    paned.upcast()
}
