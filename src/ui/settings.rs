use crate::core::patcher::{install_loader, uninstall_loader, LoaderStatus};
use crate::core::steam::{launch_game, RECOMMENDED_LAUNCH_OPTIONS};
use crate::ui::{spawn_bg_progress, AppState, BgMsg};
use adw::prelude::*;
use gtk::gio;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

pub fn build_page(state: &Rc<RefCell<AppState>>) -> gtk::Widget {
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 0);

    let beta_banner = adw::Banner::builder()
        .title("Non-vanilla Steam branch detected. TLDLoader targets the stable Mono branch; some beta builds may require BepInEx.")
        .revealed(false)
        .build();

    let scrolled = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .vexpand(true)
        .build();

    let clamp = adw::Clamp::builder()
        .maximum_size(980)
        .margin_top(20)
        .margin_bottom(20)
        .margin_start(20)
        .margin_end(20)
        .build();

    let root = gtk::Box::new(gtk::Orientation::Vertical, 20);

    // 1. TLDLoader & Launch
    let loader_group = adw::PreferencesGroup::builder()
        .title("TLDLoader")
        .description("Unity Doorstop and Harmony mod loader status")
        .build();

    let loader_row = adw::ActionRow::builder().title("Loader Status").build();
    let loader_status_icon = gtk::Image::from_icon_name("system-software-install-symbolic");
    loader_row.add_prefix(&loader_status_icon);

    let install_btn = gtk::Button::builder()
        .label("Install / Repair")
        .valign(gtk::Align::Center)
        .css_classes(["suggested-action"])
        .build();
    let uninstall_btn = gtk::Button::builder()
        .label("Uninstall")
        .valign(gtk::Align::Center)
        .css_classes(["destructive-action"])
        .build();

    let loader_btn_box = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    loader_btn_box.set_valign(gtk::Align::Center);
    loader_btn_box.append(&install_btn);
    loader_btn_box.append(&uninstall_btn);
    loader_row.add_suffix(&loader_btn_box);

    let loader_progress = gtk::ProgressBar::builder()
        .show_text(false)
        .margin_top(4)
        .margin_bottom(4)
        .build();
    loader_progress.set_visible(false);

    let launch_opts_row = adw::ActionRow::builder()
        .title("Steam Launch Options")
        .subtitle(RECOMMENDED_LAUNCH_OPTIONS)
        .build();
    launch_opts_row.add_prefix(&gtk::Image::from_icon_name("utilities-terminal-symbolic"));

    let copy_opts_btn = gtk::Button::builder()
        .icon_name("edit-copy-symbolic")
        .tooltip_text("Copy launch options to clipboard")
        .valign(gtk::Align::Center)
        .build();
    launch_opts_row.add_suffix(&copy_opts_btn);

    let play_row = adw::ActionRow::builder()
        .title("Launch Game")
        .subtitle("Start The Long Drive via Steam")
        .build();
    play_row.add_prefix(&gtk::Image::from_icon_name("applications-games-symbolic"));
    let play_btn = gtk::Button::builder()
        .icon_name("media-playback-start-symbolic")
        .label("Play")
        .valign(gtk::Align::Center)
        .css_classes(["suggested-action"])
        .build();
    play_row.add_suffix(&play_btn);

    loader_group.add(&loader_row);
    loader_group.add(&launch_opts_row);
    loader_group.add(&play_row);

    // 2. Environment & Paths
    let paths_group = adw::PreferencesGroup::builder()
        .title("Environment and Paths")
        .description("Detected Steam, game directory, branch, and Proton prefix")
        .build();

    let auto_btn = gtk::Button::builder()
        .label("Auto-Detect All")
        .valign(gtk::Align::Center)
        .build();
    paths_group.set_header_suffix(Some(&auto_btn));

    let steam_row = adw::ActionRow::builder().title("Steam Installation").build();
    steam_row.add_prefix(&gtk::Image::from_icon_name("drive-harddisk-symbolic"));
    let steam_pick = gtk::Button::from_icon_name("folder-open-symbolic");
    steam_pick.set_valign(gtk::Align::Center);
    steam_row.add_suffix(&steam_pick);

    let game_row = adw::ActionRow::builder()
        .title("The Long Drive Folder")
        .build();
    game_row.add_prefix(&gtk::Image::from_icon_name("applications-games-symbolic"));
    let game_pick = gtk::Button::from_icon_name("folder-open-symbolic");
    game_pick.set_valign(gtk::Align::Center);
    game_row.add_suffix(&game_pick);

    let prefix_row = adw::ActionRow::builder()
        .title("Proton Mods Prefix")
        .build();
    prefix_row.add_prefix(&gtk::Image::from_icon_name("folder-symbolic"));
    let prefix_pick = gtk::Button::from_icon_name("folder-open-symbolic");
    prefix_pick.set_valign(gtk::Align::Center);
    prefix_row.add_suffix(&prefix_pick);

    let branch_row = adw::ActionRow::builder()
        .title("Steam Branch and Mods")
        .build();
    branch_row.add_prefix(&gtk::Image::from_icon_name("emblem-system-symbolic"));

    paths_group.add(&steam_row);
    paths_group.add(&game_row);
    paths_group.add(&prefix_row);
    paths_group.add(&branch_row);

    // 3. Preferences
    let prefs_group = adw::PreferencesGroup::builder()
        .title("Preferences")
        .build();

    let updates_switch = adw::SwitchRow::builder()
        .title("Check for Mod Updates")
        .subtitle("Compare installed mod versions with the workshop catalog")
        .active(state.borrow().config.check_mod_updates)
        .build();

    let modpacks_switch = adw::SwitchRow::builder()
        .title("Show Modpacks Tab")
        .subtitle("Display the Modpacks section in the navigation sidebar")
        .active(state.borrow().config.show_modpacks_tab)
        .build();

    prefs_group.add(&updates_switch);
    prefs_group.add(&modpacks_switch);

    // 4. Diagnostics Log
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
        .height_request(210)
        .child(&log_view)
        .build();
    let log_frame = gtk::Frame::builder().child(&log_scroll).build();
    logs_group.add(&log_frame);

    root.append(&loader_group);
    root.append(&loader_progress);
    root.append(&paths_group);
    root.append(&prefs_group);
    root.append(&logs_group);

    clamp.set_child(Some(&root));
    scrolled.set_child(Some(&clamp));

    outer.append(&beta_banner);
    outer.append(&scrolled);

    // Refresh hook
    {
        let state_ref = Rc::clone(state);
        let beta_banner = beta_banner.clone();
        let steam_row = steam_row.clone();
        let game_row = game_row.clone();
        let prefix_row = prefix_row.clone();
        let branch_row = branch_row.clone();
        let loader_row = loader_row.clone();
        let loader_status_icon = loader_status_icon.clone();
        let launch_opts_row = launch_opts_row.clone();
        let install_btn = install_btn.clone();
        let uninstall_btn = uninstall_btn.clone();
        let play_btn = play_btn.clone();
        let log_buffer = log_buffer.clone();

        let hook: Rc<dyn Fn()> = Rc::new(move || {
            let st = state_ref.borrow();
            let is_beta = st.discovery.is_non_vanilla_branch();
            beta_banner.set_revealed(is_beta);
            if is_beta {
                let bname = st.discovery.branch.as_deref().unwrap_or("beta");
                beta_banner.set_title(&format!(
                    "Non-vanilla Steam branch '{bname}' detected. TLDLoader targets the stable Mono branch; newer betas may require BepInEx."
                ));
            }

            match (&st.discovery.steam_root, st.discovery.steam_kind) {
                (Some(p), Some(k)) => {
                    let sub = format!("{} — {}", k.label(), p.display());
                    steam_row.set_subtitle(&glib::markup_escape_text(&sub));
                }
                _ => {
                    steam_row.set_subtitle("Not found automatically");
                }
            }

            match &st.discovery.game_path {
                Some(gp) => game_row.set_subtitle(&glib::markup_escape_text(&gp.display().to_string())),
                None => game_row.set_subtitle("Not found"),
            }

            match (&st.discovery.prefix_user_path, st.discovery.prefix_exists) {
                (Some(pp), true) => {
                    prefix_row.set_subtitle(&glib::markup_escape_text(&pp.display().to_string()))
                }
                (Some(pp), false) => {
                    let sub = format!("Pending first game launch ({})", pp.display());
                    prefix_row.set_subtitle(&glib::markup_escape_text(&sub));
                }
                (None, _) => prefix_row.set_subtitle("Not found"),
            }

            let branch_label = st.discovery.branch.as_deref().unwrap_or("public (default)");
            let total = st.installed_mods.len();
            let enabled = st.installed_mods.iter().filter(|m| m.enabled).count();
            let updates = st
                .installed_mods
                .iter()
                .filter(|m| m.update_available)
                .count();
            branch_row.set_subtitle(&glib::markup_escape_text(&format!(
                "Branch: {branch_label}  |  Mods: {total} total, {enabled} enabled, {updates} updates"
            )));

            let can_install =
                st.discovery.game_path.is_some() && st.discovery.prefix_user_path.is_some();
            install_btn.set_sensitive(can_install);
            play_btn.set_sensitive(st.discovery.game_path.is_some());

            match &st.loader_status {
                LoaderStatus::NotInstalled => {
                    loader_row.set_subtitle("Not installed");
                    loader_status_icon.set_icon_name(Some("dialog-warning-symbolic"));
                    install_btn.set_label("Install TLDLoader");
                    uninstall_btn.set_sensitive(false);
                }
                LoaderStatus::Installed { game_version } => {
                    let ver = game_version.as_deref().unwrap_or("unknown");
                    loader_row.set_subtitle(&glib::markup_escape_text(&format!(
                        "Installed and ready (Game {ver})"
                    )));
                    loader_status_icon.set_icon_name(Some("emblem-ok-symbolic"));
                    install_btn.set_label("Reinstall");
                    uninstall_btn.set_sensitive(true);
                }
                LoaderStatus::NeedsRepair { missing } => {
                    loader_row.set_subtitle(&glib::markup_escape_text(&format!(
                        "Missing files: {}",
                        missing.join(", ")
                    )));
                    loader_status_icon.set_icon_name(Some("dialog-error-symbolic"));
                    install_btn.set_label("Repair");
                    uninstall_btn.set_sensitive(true);
                }
                LoaderStatus::GameVersionChanged {
                    installed_for,
                    current,
                } => {
                    loader_row.set_subtitle(&glib::markup_escape_text(&format!(
                        "Game updated ({installed_for} -> {current}); repair recommended"
                    )));
                    loader_status_icon.set_icon_name(Some("dialog-warning-symbolic"));
                    install_btn.set_label("Update Loader");
                    uninstall_btn.set_sensitive(true);
                }
            }

            match st.discovery.launch_options_ok {
                Some(true) => launch_opts_row.set_subtitle(&glib::markup_escape_text(&format!(
                    "Configured: {RECOMMENDED_LAUNCH_OPTIONS}"
                ))),
                Some(false) => launch_opts_row.set_subtitle(&glib::markup_escape_text(&format!(
                    "Not detected in Steam config — set: {RECOMMENDED_LAUNCH_OPTIONS}"
                ))),
                None => {
                    launch_opts_row.set_subtitle(&glib::markup_escape_text(RECOMMENDED_LAUNCH_OPTIONS))
                }
            }

            log_buffer.set_text(&st.logs.join("\n"));
        });
        state.borrow_mut().add_refresh_hook(hook);
    }

    // Install / Repair TLDLoader with progress bar
    {
        let state = Rc::clone(state);
        let install_btn_ref = install_btn.clone();
        let prog_ref = loader_progress.clone();
        install_btn.connect_clicked(move |_| {
            let (game_path, prefix_path, client) = {
                let st = state.borrow();
                (
                    st.discovery.game_path.clone(),
                    st.discovery.prefix_user_path.clone(),
                    st.http.clone(),
                )
            };
            let (Some(gp), Some(pp)) = (game_path, prefix_path) else {
                state.borrow().show_toast("Game or prefix path is missing");
                return;
            };
            install_btn_ref.set_sensitive(false);
            prog_ref.set_visible(true);
            prog_ref.set_fraction(0.0);
            state.borrow_mut().log("Starting TLDLoader installation...");

            let state_done = Rc::clone(&state);
            let btn_done = install_btn_ref.clone();
            let prog_step = prog_ref.clone();
            let prog_done = prog_ref.clone();

            spawn_bg_progress(
                move |tx| {
                    let mut step_idx = 0f64;
                    let mut steps = Vec::new();
                    let res = install_loader(&client, &gp, &pp, |msg| {
                        step_idx += 1.0;
                        let frac = (step_idx / 6.0).min(0.95);
                        let _ = tx.send(BgMsg::Progress(Some(frac), String::new()));
                        steps.push(msg.to_string());
                    });
                    (res, steps)
                },
                move |frac, _| {
                    if let Some(f) = frac {
                        prog_step.set_fraction(f);
                    } else {
                        prog_step.pulse();
                    }
                },
                move |(res, steps)| {
                    btn_done.set_sensitive(true);
                    prog_done.set_visible(false);
                    {
                        let mut st = state_done.borrow_mut();
                        for s in steps {
                            st.log(s);
                        }
                        match res {
                            Ok(()) => {
                                st.refresh_local_state();
                                st.show_toast("TLDLoader installed successfully");
                            }
                            Err(e) => {
                                st.log(format!("TLDLoader install failed: {e:#}"));
                                st.show_toast("TLDLoader installation failed");
                            }
                        }
                    }
                    AppState::notify_ui(&state_done);
                },
            );
        });
    }

    // Uninstall button
    {
        let state = Rc::clone(state);
        uninstall_btn.connect_clicked(move |_| {
            let (game_path, prefix_path) = {
                let st = state.borrow();
                (
                    st.discovery.game_path.clone(),
                    st.discovery.prefix_user_path.clone(),
                )
            };
            let Some(gp) = game_path else {
                return;
            };
            let res = uninstall_loader(&gp, prefix_path.as_deref(), false);
            {
                let mut st = state.borrow_mut();
                match res {
                    Ok(()) => {
                        st.log("TLDLoader uninstalled (mods preserved)");
                        st.refresh_local_state();
                        st.show_toast("TLDLoader uninstalled");
                    }
                    Err(e) => {
                        st.log(format!("Uninstall failed: {e:#}"));
                        st.show_toast("Failed to uninstall TLDLoader");
                    }
                }
            }
            AppState::notify_ui(&state);
        });
    }

    // Copy launch options
    {
        let state = Rc::clone(state);
        copy_opts_btn.connect_clicked(move |btn| {
            let display = btn.display();
            let clipboard = display.clipboard();
            clipboard.set_text(RECOMMENDED_LAUNCH_OPTIONS);
            state
                .borrow()
                .show_toast("Launch options copied to clipboard");
        });
    }

    // Play button
    {
        let state = Rc::clone(state);
        play_btn.connect_clicked(move |_| {
            let kind = state.borrow().discovery.steam_kind;
            match launch_game(kind) {
                Ok(()) => {
                    state.borrow_mut().log("Launched The Long Drive via Steam");
                }
                Err(e) => {
                    let mut st = state.borrow_mut();
                    st.log(format!("Failed to launch game: {e:#}"));
                    st.show_toast("Could not launch Steam");
                }
            }
        });
    }

    // Auto-detect button with smooth loading animation
    {
        let state = Rc::clone(state);
        let auto_btn_ref = auto_btn.clone();
        auto_btn.connect_clicked(move |_| {
            auto_btn_ref.set_sensitive(false);
            let spinner = gtk::Spinner::new();
            spinner.start();
            let box_sp = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            box_sp.append(&spinner);
            box_sp.append(&gtk::Label::new(Some("Detecting...")));
            auto_btn_ref.set_child(Some(&box_sp));

            {
                let mut st = state.borrow_mut();
                st.config.steam_path = None;
                st.config.game_path = None;
                st.config.prefix_user_path = None;
            }

            let state_done = Rc::clone(&state);
            let btn_done = auto_btn_ref.clone();
            crate::ui::spawn_bg(
                move || {
                    std::thread::sleep(std::time::Duration::from_millis(450));
                    crate::core::steam::discover_environment(None, None, None)
                },
                move |disc| {
                    btn_done.set_label("Auto-Detect All");
                    btn_done.set_sensitive(true);
                    {
                        let mut st = state_done.borrow_mut();
                        st.discovery = disc;
                        st.refresh_local_state();
                        st.log("Cleared manual overrides and re-ran auto-detection");
                        st.show_toast("Auto-detection complete");
                    }
                    AppState::notify_ui(&state_done);
                },
            );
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

    // Show Modpacks switch
    {
        let state = Rc::clone(state);
        modpacks_switch.connect_active_notify(move |sw| {
            {
                let mut st = state.borrow_mut();
                st.config.show_modpacks_tab = sw.is_active();
                let _ = st.config.save();
            }
            AppState::notify_ui(&state);
        });
    }

    outer.upcast()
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
