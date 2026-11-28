use crate::core::mods::{install_workshop_mod, remove_mod};
use crate::core::workshop::{collect_categories, fetch_image_cached, WorkshopMod};
use crate::ui::{spawn_bg, AppState};
use adw::prelude::*;
use gtk::gdk;
use std::cell::RefCell;
use std::rc::Rc;

pub fn build_page(state: &Rc<RefCell<AppState>>) -> gtk::Widget {
    let paned = gtk::Paned::new(gtk::Orientation::Horizontal);
    paned.set_position(275);
    paned.set_shrink_start_child(false);
    paned.set_shrink_end_child(false);
    paned.set_resize_start_child(false);
    paned.set_resize_end_child(true);

    // Left panel: Search + Category + ListBox
    let left_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
    left_box.set_margin_top(12);
    left_box.set_margin_bottom(12);
    left_box.set_margin_start(12);
    left_box.set_margin_end(8);
    left_box.set_size_request(265, -1);

    let search_entry = gtk::SearchEntry::builder()
        .placeholder_text("Search mods...")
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

    // Right panel: Mod details
    let right_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .hexpand(true)
        .vexpand(true)
        .build();

    let detail_box = gtk::Box::new(gtk::Orientation::Vertical, 12);
    detail_box.set_margin_top(16);
    detail_box.set_margin_bottom(16);
    detail_box.set_margin_start(16);
    detail_box.set_margin_end(16);

    let empty_status = adw::StatusPage::builder()
        .icon_name("system-software-install-symbolic")
        .title("Select a Mod")
        .description("Choose a mod from the list to inspect details and install.")
        .vexpand(true)
        .build();

    let detail_content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    detail_content.set_visible(false);

    let title_label = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .css_classes(["title-2"])
        .build();

    let meta_label = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .css_classes(["dim-label"])
        .build();

    let action_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let install_btn = gtk::Button::builder()
        .label("Install")
        .css_classes(["suggested-action"])
        .build();
    let remove_btn = gtk::Button::builder()
        .label("Remove")
        .css_classes(["destructive-action"])
        .build();
    remove_btn.set_visible(false);
    action_row.append(&install_btn);
    action_row.append(&remove_btn);

    let preview_picture = gtk::Picture::builder()
        .can_shrink(true)
        .content_fit(gtk::ContentFit::Contain)
        .height_request(180)
        .build();
    preview_picture.set_visible(false);

    let dep_label = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .css_classes(["caption"])
        .build();
    dep_label.set_visible(false);

    let desc_title = gtk::Label::builder()
        .label("Description")
        .xalign(0.0)
        .css_classes(["heading"])
        .build();
    let desc_label = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .selectable(true)
        .build();

    let changelog_title = gtk::Label::builder()
        .label("Changelog")
        .xalign(0.0)
        .css_classes(["heading"])
        .build();
    let changelog_label = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .selectable(true)
        .build();

    detail_content.append(&title_label);
    detail_content.append(&meta_label);
    detail_content.append(&action_row);
    detail_content.append(&preview_picture);
    detail_content.append(&dep_label);
    detail_content.append(&desc_title);
    detail_content.append(&desc_label);
    detail_content.append(&changelog_title);
    detail_content.append(&changelog_label);

    detail_box.append(&empty_status);
    detail_box.append(&detail_content);
    right_scroll.set_child(Some(&detail_box));

    paned.set_start_child(Some(&left_box));
    paned.set_end_child(Some(&right_scroll));

    let filtered_mods: Rc<RefCell<Vec<WorkshopMod>>> = Rc::new(RefCell::new(Vec::new()));
    let selected_mod: Rc<RefCell<Option<WorkshopMod>>> = Rc::new(RefCell::new(None));

    let update_detail = {
        let state = Rc::clone(state);
        let selected_mod = Rc::clone(&selected_mod);
        let empty_status = empty_status.clone();
        let detail_content = detail_content.clone();
        let title_label = title_label.clone();
        let meta_label = meta_label.clone();
        let install_btn = install_btn.clone();
        let remove_btn = remove_btn.clone();
        let preview_picture = preview_picture.clone();
        let dep_label = dep_label.clone();
        let desc_label = desc_label.clone();
        let changelog_title = changelog_title.clone();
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

            title_label.set_text(&m.name);
            meta_label.set_text(&format!(
                "Author: {}  |  Version: {}  |  Category: {}  |  Date: {}",
                if m.author.is_empty() { "Unknown" } else { &m.author },
                if m.version.is_empty() { "-" } else { &m.version },
                m.normalized_category(),
                if m.date.is_empty() { "-" } else { &m.date }
            ));

            let deps = m.dependencies();
            if deps.is_empty() {
                dep_label.set_visible(false);
            } else {
                dep_label.set_text(&format!("Dependencies: {}", deps.join(", ")));
                dep_label.set_visible(true);
            }

            desc_label.set_text(if m.description.trim().is_empty() {
                "No description provided."
            } else {
                m.description.trim()
            });

            if m.changelog.trim().is_empty() {
                changelog_title.set_visible(false);
                changelog_label.set_visible(false);
            } else {
                changelog_title.set_visible(true);
                changelog_label.set_visible(true);
                changelog_label.set_text(m.changelog.trim());
            }

            // Check install state
            let st = state.borrow();
            let installed = st.installed_mods.iter().find(|im| {
                im.file_name.eq_ignore_ascii_case(&m.file_name)
                    || im.display_name.eq_ignore_ascii_case(&m.name)
            });

            match installed {
                Some(im) => {
                    remove_btn.set_visible(true);
                    if im.update_available {
                        install_btn.set_label("Update");
                    } else {
                        install_btn.set_label("Reinstall");
                    }
                }
                None => {
                    remove_btn.set_visible(false);
                    install_btn.set_label("Install");
                }
            }
            install_btn.set_sensitive(st.discovery.prefix_user_path.is_some());

            // Fetch preview image if available
            if m.picture_link.trim().is_empty() {
                preview_picture.set_visible(false);
            } else {
                preview_picture.set_visible(false);
                let url = m.picture_link.clone();
                let client = st.http.clone();
                let cache_dir = st.cache_dir.clone();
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
                            let gbytes = glib::Bytes::from(&bytes);
                            if let Ok(tex) = gdk::Texture::from_bytes(&gbytes) {
                                pic.set_paintable(Some(&tex));
                                pic.set_visible(true);
                            }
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
        let filtered_mods = Rc::clone(&filtered_mods);
        let selected_mod = Rc::clone(&selected_mod);

        Rc::new(move || {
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

            for m in &filtered {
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
            if selected_mod.borrow().is_none() {
                if let Some(first_row) = list_box.row_at_index(0) {
                    list_box.select_row(Some(&first_row));
                }
            }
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

    // Install / Update button
    {
        let state = Rc::clone(state);
        let selected_mod = Rc::clone(&selected_mod);
        let install_btn_ref = install_btn.clone();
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
                state.borrow().show_toast("Proton prefix path not found");
                return;
            };

            install_btn_ref.set_sensitive(false);
            state
                .borrow_mut()
                .log(format!("Installing mod '{}'...", m.name));

            let state_done = Rc::clone(&state);
            let btn_done = install_btn_ref.clone();
            let mod_name = m.name.clone();

            spawn_bg(
                move || {
                    let res = install_workshop_mod(&client, &m, &pp, &mut cfg, &catalog);
                    (res, cfg)
                },
                move |(res, new_cfg)| {
                    btn_done.set_sensitive(true);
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
