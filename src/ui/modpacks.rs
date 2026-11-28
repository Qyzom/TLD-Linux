use crate::core::mods::install_modpack;
use crate::core::workshop::{fetch_image_cached, WorkshopMod};
use crate::ui::{spawn_bg, AppState};
use adw::prelude::*;
use gtk::gdk;
use std::cell::RefCell;
use std::rc::Rc;

pub fn build_page(state: &Rc<RefCell<AppState>>) -> gtk::Widget {
    let paned = gtk::Paned::new(gtk::Orientation::Horizontal);
    paned.set_position(265);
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
        .width_request(255)
        .vexpand(true)
        .child(&list_box)
        .build();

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
        .icon_name("package-x-generic-symbolic")
        .title("Select a Modpack")
        .description("Choose a curated modpack to view included mods and install.")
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
    let install_btn = gtk::Button::builder()
        .label("Install Modpack")
        .halign(gtk::Align::Start)
        .css_classes(["suggested-action"])
        .build();
    let preview_picture = gtk::Picture::builder()
        .can_shrink(true)
        .content_fit(gtk::ContentFit::Contain)
        .height_request(180)
        .build();
    preview_picture.set_visible(false);
    let desc_label = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .selectable(true)
        .build();

    detail_content.append(&title_label);
    detail_content.append(&meta_label);
    detail_content.append(&install_btn);
    detail_content.append(&preview_picture);
    detail_content.append(&desc_label);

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
        let meta_label = meta_label.clone();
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
            meta_label.set_text(&format!(
                "Author: {}  |  Version: {}  |  Date: {}",
                if p.author.is_empty() { "Unknown" } else { &p.author },
                if p.version.is_empty() { "-" } else { &p.version },
                if p.date.is_empty() { "-" } else { &p.date }
            ));
            desc_label.set_text(if p.description.trim().is_empty() {
                "No description provided."
            } else {
                p.description.trim()
            });

            let st = state.borrow();
            install_btn.set_sensitive(st.discovery.prefix_user_path.is_some());

            if p.picture_link.trim().is_empty() {
                preview_picture.set_visible(false);
            } else {
                preview_picture.set_visible(false);
                let url = p.picture_link.clone();
                let client = st.http.clone();
                let cache_dir = st.cache_dir.clone();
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
                                pic.set_visible(true);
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

    {
        let state = Rc::clone(state);
        let selected_pack = Rc::clone(&selected_pack);
        let btn_ref = install_btn.clone();
        install_btn.connect_clicked(move |_| {
            let Some(p) = selected_pack.borrow().clone() else {
                return;
            };
            let (pp, client, mut cfg) = {
                let st = state.borrow();
                (
                    st.discovery.prefix_user_path.clone(),
                    st.http.clone(),
                    st.config.clone(),
                )
            };
            let Some(pp) = pp else {
                return;
            };
            btn_ref.set_sensitive(false);
            state
                .borrow_mut()
                .log(format!("Installing modpack '{}'...", p.name));

            let state_done = Rc::clone(&state);
            let btn_done = btn_ref.clone();
            let pack_name = p.name.clone();

            spawn_bg(
                move || {
                    let res = install_modpack(&client, &p, &pp, &mut cfg);
                    (res, cfg)
                },
                move |(res, new_cfg)| {
                    btn_done.set_sensitive(true);
                    {
                        let mut st = state_done.borrow_mut();
                        match res {
                            Ok(count) => {
                                st.config = new_cfg;
                                st.refresh_local_state();
                                st.log(format!(
                                    "Installed modpack '{pack_name}' ({count} DLLs)"
                                ));
                                st.show_toast(&format!("Installed {pack_name} ({count} mods)"));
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
