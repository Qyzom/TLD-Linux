use crate::ui::AppState;
use adw::prelude::*;
use gtk::gio;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

pub fn build_page(state: &Rc<RefCell<AppState>>) -> gtk::Widget {
    let scrolled = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .vexpand(true)
        .build();

    let clamp = adw::Clamp::builder()
        .maximum_size(820)
        .margin_top(16)
        .margin_bottom(16)
        .margin_start(16)
        .margin_end(16)
        .build();

    let root = gtk::Box::new(gtk::Orientation::Vertical, 16);

    let paths_group = adw::PreferencesGroup::builder()
        .title("Paths")
        .description("Override automatic Steam, game, or Proton prefix detection")
        .build();

    let auto_btn = gtk::Button::builder()
        .label("Auto-Detect All")
        .valign(gtk::Align::Center)
        .build();
    paths_group.set_header_suffix(Some(&auto_btn));

    let steam_row = adw::ActionRow::builder().title("Steam Root").build();
    let steam_pick = gtk::Button::from_icon_name("folder-open-symbolic");
    steam_pick.set_valign(gtk::Align::Center);
    steam_row.add_suffix(&steam_pick);

    let game_row = adw::ActionRow::builder()
        .title("The Long Drive Folder")
        .build();
    let game_pick = gtk::Button::from_icon_name("folder-open-symbolic");
    game_pick.set_valign(gtk::Align::Center);
    game_row.add_suffix(&game_pick);

    let prefix_row = adw::ActionRow::builder()
        .title("Proton Documents/TheLongDrive Folder")
        .build();
    let prefix_pick = gtk::Button::from_icon_name("folder-open-symbolic");
    prefix_pick.set_valign(gtk::Align::Center);
    prefix_row.add_suffix(&prefix_pick);

    paths_group.add(&steam_row);
    paths_group.add(&game_row);
    paths_group.add(&prefix_row);

    let prefs_group = adw::PreferencesGroup::builder()
        .title("Preferences")
        .build();
    let updates_switch = adw::SwitchRow::builder()
        .title("Check for Mod Updates")
        .subtitle("Compare installed mod versions with the workshop catalog")
        .active(state.borrow().config.check_mod_updates)
        .build();
    prefs_group.add(&updates_switch);

    let logs_group = adw::PreferencesGroup::builder()
        .title("Diagnostics Log")
        .build();
    let log_buffer = gtk::TextBuffer::new(None);
    let log_view = gtk::TextView::builder()
        .buffer(&log_buffer)
        .editable(false)
        .monospace(true)
        .wrap_mode(gtk::WrapMode::WordChar)
        .top_margin(8)
        .bottom_margin(8)
        .left_margin(8)
        .right_margin(8)
        .build();
    let log_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .height_request(180)
        .child(&log_view)
        .build();
    let log_frame = gtk::Frame::builder().child(&log_scroll).build();
    logs_group.add(&log_frame);

    root.append(&paths_group);
    root.append(&prefs_group);
    root.append(&logs_group);

    clamp.set_child(Some(&root));
    scrolled.set_child(Some(&clamp));

    // Refresh hook
    {
        let state_ref = Rc::clone(state);
        let steam_row = steam_row.clone();
        let game_row = game_row.clone();
        let prefix_row = prefix_row.clone();
        let log_buffer = log_buffer.clone();

        let hook: Rc<dyn Fn()> = Rc::new(move || {
            let st = state_ref.borrow();
            steam_row.set_subtitle(
                &st.discovery
                    .steam_root
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "Not set".to_string()),
            );
            game_row.set_subtitle(
                &st.discovery
                    .game_path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "Not set".to_string()),
            );
            prefix_row.set_subtitle(
                &st.discovery
                    .prefix_user_path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "Not set".to_string()),
            );
            log_buffer.set_text(&st.logs.join("\n"));
        });
        state.borrow_mut().add_refresh_hook(hook);
    }

    // Auto-detect button
    {
        let state = Rc::clone(state);
        auto_btn.connect_clicked(move |_| {
            {
                let mut st = state.borrow_mut();
                st.config.steam_path = None;
                st.config.game_path = None;
                st.config.prefix_user_path = None;
                st.redetect();
                st.log("Cleared manual overrides and re-ran auto-detection");
                st.show_toast("Auto-detection complete");
            }
            AppState::notify_ui(&state);
        });
    }

    // Folder pickers
    wire_folder_picker(&steam_pick, "Select Steam Root", state, |cfg, p| {
        cfg.steam_path = Some(p);
    });
    wire_folder_picker(&game_pick, "Select The Long Drive Folder", state, |cfg, p| {
        cfg.game_path = Some(p);
    });
    wire_folder_picker(
        &prefix_pick,
        "Select Proton Documents/TheLongDrive Folder",
        state,
        |cfg, p| {
            cfg.prefix_user_path = Some(p);
        },
    );

    // Update switch
    {
        let state = Rc::clone(state);
        updates_switch.connect_active_notify(move |sw| {
            let mut st = state.borrow_mut();
            st.config.check_mod_updates = sw.is_active();
            let _ = st.config.save();
        });
    }

    scrolled.upcast()
}

fn wire_folder_picker<F>(
    btn: &gtk::Button,
    title: &'static str,
    state: &Rc<RefCell<AppState>>,
    apply: F,
) where
    F: Fn(&mut crate::core::config::AppConfig, PathBuf) + 'static + Clone,
{
    let state = Rc::clone(state);
    btn.connect_clicked(move |b| {
        let dialog = gtk::FileDialog::builder().title(title).build();
        let parent = b.root().and_downcast::<gtk::Window>();
        let state_cb = Rc::clone(&state);
        let apply_cb = apply.clone();
        dialog.select_folder(parent.as_ref(), gio::Cancellable::NONE, move |res| {
            let Ok(file) = res else {
                return;
            };
            let Some(path) = file.path() else {
                return;
            };
            {
                let mut st = state_cb.borrow_mut();
                apply_cb(&mut st.config, path.clone());
                st.redetect();
                st.log(format!("Updated path: {}", path.display()));
                st.show_toast("Path updated");
            }
            AppState::notify_ui(&state_cb);
        });
    });
}
