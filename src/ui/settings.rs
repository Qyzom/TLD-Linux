use crate::core::mods::reload_mods;
use crate::core::patcher::{install_loader, uninstall_loader, LoaderStatus};
use crate::core::steam::{
    is_tld_running, launch_game, stop_tld_game, RECOMMENDED_LAUNCH_OPTIONS,
};
use crate::ui::{spawn_bg_progress, AppState, BgMsg, SmoothProgress};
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
        .margin_top(14)
        .margin_bottom(14)
        .margin_start(18)
        .margin_end(18)
        .build();

    let root = gtk::Box::new(gtk::Orientation::Vertical, 14);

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

    let loader_progress = SmoothProgress::new();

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

    loader_group.add(&loader_row);
    loader_group.add(&launch_opts_row);

    let reload_progress = SmoothProgress::new();

    // 2. Mods
    let mods_group = adw::PreferencesGroup::builder()
        .title("Mods")
        .description("Repair broken mod files and reload TLDLoader")
        .build();

    let reload_row = adw::ActionRow::builder()
        .title("Reload Mods")
        .subtitle(
            "Reinstall mods that were saved as archives and restart The Long Drive so TLDLoader rescans the Mods folder",
        )
        .build();
    reload_row.add_prefix(&gtk::Image::from_icon_name("view-refresh-symbolic"));

    let reload_btn = gtk::Button::builder()
        .label("Reload")
        .valign(gtk::Align::Center)
        .tooltip_text("Repair broken mods and restart the game to reload mods")
        .build();
    reload_row.add_suffix(&reload_btn);

    mods_group.add(&reload_row);

    // 3. Environment & Paths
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

    // 4. Preferences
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

    // 5. Diagnostics Log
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
    root.append(loader_progress.widget());
    root.append(&mods_group);
    root.append(reload_progress.widget());
    root.append(&paths_group);
    root.append(&prefs_group);
    root.append(&logs_group);

    clamp.set_child(Some(&root));
    scrolled.set_child(Some(&clamp));

    outer.append(&beta_banner);
    outer.append(&scrolled);

    let is_loader_busy = Rc::new(std::cell::Cell::new(false));
    let is_reloading = Rc::new(std::cell::Cell::new(false));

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
        let log_buffer = log_buffer.clone();
        let is_loader_busy_hook = Rc::clone(&is_loader_busy);
        let reload_btn = reload_btn.clone();
        let reload_row = reload_row.clone();
        let is_reloading_hook = Rc::clone(&is_reloading);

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

            let reloading = is_reloading_hook.get();
            let reload_ready = st.discovery.prefix_user_path.is_some()
                && st.discovery.game_path.is_some()
                && !reloading;
            reload_btn.set_sensitive(reload_ready);
            if reloading {
                reload_row.set_subtitle("Repairing mods and restarting the game...");
            } else {
                reload_row.set_subtitle(
                    "Reinstall mods that were saved as archives and restart The Long Drive so TLDLoader rescans the Mods folder",
                );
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

            let busy = is_loader_busy_hook.get();
            let can_install =
                st.discovery.game_path.is_some() && st.discovery.prefix_user_path.is_some() && !busy;
            install_btn.set_sensitive(can_install);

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
                    uninstall_btn.set_sensitive(!busy);
                }
                LoaderStatus::NeedsRepair { missing } => {
                    loader_row.set_subtitle(&glib::markup_escape_text(&format!(
                        "Missing files: {}",
                        missing.join(", ")
                    )));
                    loader_status_icon.set_icon_name(Some("dialog-error-symbolic"));
                    install_btn.set_label("Repair");
                    uninstall_btn.set_sensitive(!busy);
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
                    uninstall_btn.set_sensitive(!busy);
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
        let uninstall_btn_ref = uninstall_btn.clone();
        let prog_ref = loader_progress.clone();
        let is_busy_click = Rc::clone(&is_loader_busy);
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
                state.borrow_mut().show_toast("Game or prefix path is missing");
                return;
            };
            is_busy_click.set(true);
            install_btn_ref.set_sensitive(false);
            uninstall_btn_ref.set_sensitive(false);
            prog_ref.start();
            state.borrow_mut().log("Starting TLDLoader installation...");

            let state_done = Rc::clone(&state);
            let btn_done = install_btn_ref.clone();
            let prog_step = prog_ref.clone();
            let prog_done = prog_ref.clone();
            let is_busy_done = Rc::clone(&is_busy_click);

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
                    prog_step.set_target(frac);
                },
                move |(res, steps)| {
                    is_busy_done.set(false);
                    btn_done.set_sensitive(true);
                    prog_done.finish();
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

    // Reload mods: repair broken archives, then optionally restart the game
    {
        let state = Rc::clone(state);
        let reload_btn_ref = reload_btn.clone();
        let prog_ref = reload_progress.clone();
        let is_reloading_flag = Rc::clone(&is_reloading);

        let start: Rc<dyn Fn(bool)> = Rc::new({
            let state = Rc::clone(&state);
            let reload_btn_ref = reload_btn_ref.clone();
            let prog_ref = prog_ref.clone();
            let is_reloading_flag = Rc::clone(&is_reloading_flag);
            move |restart: bool| {
                let (pp, client, mut cfg, catalog, kind) = {
                    let st = state.borrow();
                    (
                        st.discovery.prefix_user_path.clone(),
                        st.http.clone(),
                        st.config.clone(),
                        st.workshop_mods.clone(),
                        st.discovery.steam_kind,
                    )
                };
                let Some(pp) = pp else {
                    state.borrow_mut().show_toast("Proton prefix path not found");
                    return;
                };

                is_reloading_flag.set(true);
                reload_btn_ref.set_sensitive(false);
                prog_ref.start();
                state.borrow_mut().log("Reloading mods...");

                let state_done = Rc::clone(&state);
                let btn_done = reload_btn_ref.clone();
                let prog_step = prog_ref.clone();
                let prog_done = prog_ref.clone();
                let is_reloading_done = Rc::clone(&is_reloading_flag);

                spawn_bg_progress(
                    move |tx| {
                        let report =
                            reload_mods(&client, &pp, &mut cfg, &catalog, |idx, total, name| {
                                let frac = if total > 0 {
                                    Some((idx as f64 / total as f64).clamp(0.0, 0.99))
                                } else {
                                    None
                                };
                                let _ = tx.send(BgMsg::Progress(frac, name.to_string()));
                            });

                        let restart_res = if restart {
                            let _ = stop_tld_game();
                            let deadline = std::time::Instant::now()
                                + std::time::Duration::from_secs(20);
                            while is_tld_running() && std::time::Instant::now() < deadline {
                                std::thread::sleep(std::time::Duration::from_millis(200));
                            }
                            std::thread::sleep(std::time::Duration::from_millis(600));
                            launch_game(kind).map_err(|e| format!("{e:#}"))
                        } else {
                            Ok(())
                        };
                        (report, cfg, restart_res)
                    },
                    move |frac, _| {
                        prog_step.set_target(frac);
                    },
                    move |(report, new_cfg, restart_res)| {
                        is_reloading_done.set(false);
                        btn_done.set_sensitive(true);
                        prog_done.finish();
                        {
                            let mut st = state_done.borrow_mut();
                            st.config = new_cfg;
                            st.refresh_local_state();
                            if report.broken_found == 0 {
                                st.log("Reload mods: no broken archives found");
                            }
                            for name in &report.repaired {
                                st.log(format!("Repaired mod '{name}'"));
                            }
                            for err in &report.failed {
                                st.log(format!("Repair failed: {err}"));
                            }
                            for name in &report.quarantined {
                                st.log(format!("Moved unrepairable mod '{name}' aside"));
                            }
                            if report.stale_records_removed > 0 {
                                st.log(format!(
                                    "Removed {} stale mod record(s)",
                                    report.stale_records_removed
                                ));
                            }

                            let repaired = report.repaired.len();
                            let moved_aside = report.quarantined.len();
                            let toast = if restart {
                                match &restart_res {
                                    Ok(()) => {
                                        st.log("Restarted The Long Drive to reload mods");
                                        if repaired > 0 {
                                            format!(
                                                "Repaired {repaired} mod(s) and restarted the game"
                                            )
                                        } else {
                                            "Restarted The Long Drive to reload mods".to_string()
                                        }
                                    }
                                    Err(e) => {
                                        st.log(format!("Failed to restart game: {e}"));
                                        "Mods repaired, but the game could not be restarted"
                                            .to_string()
                                    }
                                }
                            } else if repaired > 0 {
                                format!("Repaired {repaired} mod(s). Start the game to load them")
                            } else if moved_aside > 0 {
                                format!(
                                    "Moved {moved_aside} unrecoverable mod file(s) aside. Start the game"
                                )
                            } else if report.broken_found == 0 {
                                "All mod files look valid. Start the game to load them"
                                    .to_string()
                            } else {
                                "Reloaded mods. Start the game to load them".to_string()
                            };
                            st.show_toast(&toast);
                        }
                        AppState::notify_ui(&state_done);
                    },
                );
            }
        });

        let start_click = Rc::clone(&start);
        reload_btn.connect_clicked(move |btn| {
            if is_tld_running() {
                let dialog = adw::AlertDialog::builder()
                    .heading("Restart The Long Drive?")
                    .body("TLDLoader only reads the Mods folder when the game starts. Restart the game now to reload your mods? Any unsaved progress will be lost.")
                    .build();
                dialog.add_response("cancel", "Cancel");
                dialog.add_response("restart", "Restart Game");
                dialog.set_response_appearance("restart", adw::ResponseAppearance::Suggested);
                dialog.set_close_response("cancel");
                dialog.set_default_response(Some("cancel"));
                let start_resp = Rc::clone(&start_click);
                if let Some(parent) = btn.root().and_downcast::<gtk::Window>() {
                    dialog.choose(&parent, gtk::gio::Cancellable::NONE, move |response| {
                        if response == "restart" {
                            start_resp(true);
                        }
                    });
                } else {
                    dialog.choose(btn, gtk::gio::Cancellable::NONE, move |response| {
                        if response == "restart" {
                            start_resp(true);
                        }
                    });
                }
            } else {
                start_click(false);
            }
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
                .borrow_mut()
                .show_toast("Launch options copied to clipboard");
        });
    }

    // Auto-detect button with smooth centered loading animation
    {
        let state = Rc::clone(state);
        let auto_btn_ref = auto_btn.clone();
        auto_btn.connect_clicked(move |_| {
            auto_btn_ref.set_sensitive(false);
            let spinner = gtk::Spinner::new();
            spinner.start();
            let box_sp = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            box_sp.set_halign(gtk::Align::Center);
            box_sp.set_valign(gtk::Align::Center);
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
                move || crate::core::steam::discover_environment(None, None, None),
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
            {
                let mut st = state.borrow_mut();
                st.config.check_mod_updates = sw.is_active();
                st.refresh_local_state();
            }
            AppState::notify_ui(&state);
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
