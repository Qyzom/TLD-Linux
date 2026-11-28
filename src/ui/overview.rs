use crate::core::patcher::{install_loader, uninstall_loader, LoaderStatus};
use crate::core::steam::{launch_game, RECOMMENDED_LAUNCH_OPTIONS};
use crate::ui::{spawn_bg, AppState};
use adw::prelude::*;
use std::cell::RefCell;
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

    let env_group = adw::PreferencesGroup::builder()
        .title("Environment")
        .description("Detected Steam, game directory, and Proton prefix")
        .build();

    let steam_row = adw::ActionRow::builder().title("Steam Installation").build();
    let steam_icon = gtk::Image::from_icon_name("drive-harddisk-symbolic");
    steam_row.add_prefix(&steam_icon);

    let game_row = adw::ActionRow::builder().title("The Long Drive").build();
    let game_icon = gtk::Image::from_icon_name("applications-games-symbolic");
    game_row.add_prefix(&game_icon);

    let prefix_row = adw::ActionRow::builder().title("Proton Mods Prefix").build();
    let prefix_icon = gtk::Image::from_icon_name("folder-symbolic");
    prefix_row.add_prefix(&prefix_icon);

    env_group.add(&steam_row);
    env_group.add(&game_row);
    env_group.add(&prefix_row);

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

    let launch_opts_row = adw::ActionRow::builder()
        .title("Steam Launch Options")
        .subtitle(RECOMMENDED_LAUNCH_OPTIONS)
        .build();
    let opts_icon = gtk::Image::from_icon_name("utilities-terminal-symbolic");
    launch_opts_row.add_prefix(&opts_icon);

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

    let summary_group = adw::PreferencesGroup::builder()
        .title("Mods Summary")
        .build();
    let mods_summary_row = adw::ActionRow::builder()
        .title("Installed Mods")
        .subtitle("0 installed")
        .build();
    summary_group.add(&mods_summary_row);

    root.append(&env_group);
    root.append(&loader_group);
    root.append(&summary_group);

    clamp.set_child(Some(&root));
    scrolled.set_child(Some(&clamp));

    // Refresh hook
    {
        let state_ref = Rc::clone(state);
        let steam_row = steam_row.clone();
        let game_row = game_row.clone();
        let prefix_row = prefix_row.clone();
        let loader_row = loader_row.clone();
        let loader_status_icon = loader_status_icon.clone();
        let launch_opts_row = launch_opts_row.clone();
        let mods_summary_row = mods_summary_row.clone();
        let install_btn = install_btn.clone();
        let uninstall_btn = uninstall_btn.clone();
        let play_btn = play_btn.clone();

        let hook: Rc<dyn Fn()> = Rc::new(move || {
            let st = state_ref.borrow();
            match (&st.discovery.steam_root, st.discovery.steam_kind) {
                (Some(p), Some(k)) => {
                    steam_row.set_subtitle(&format!("{} — {}", k.label(), p.display()));
                }
                _ => {
                    steam_row.set_subtitle("Not found automatically (configure in Settings)");
                }
            }

            match &st.discovery.game_path {
                Some(gp) => game_row.set_subtitle(&gp.display().to_string()),
                None => game_row.set_subtitle("Not found"),
            }

            match (&st.discovery.prefix_user_path, st.discovery.prefix_exists) {
                (Some(pp), true) => prefix_row.set_subtitle(&pp.display().to_string()),
                (Some(pp), false) => prefix_row.set_subtitle(&format!(
                    "Pending first game launch ({})",
                    pp.display()
                )),
                (None, _) => prefix_row.set_subtitle("Not found"),
            }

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
                    loader_row.set_subtitle(&format!("Installed and ready (Game {ver})"));
                    loader_status_icon.set_icon_name(Some("emblem-ok-symbolic"));
                    install_btn.set_label("Reinstall");
                    uninstall_btn.set_sensitive(true);
                }
                LoaderStatus::NeedsRepair { missing } => {
                    loader_row.set_subtitle(&format!("Missing files: {}", missing.join(", ")));
                    loader_status_icon.set_icon_name(Some("dialog-error-symbolic"));
                    install_btn.set_label("Repair");
                    uninstall_btn.set_sensitive(true);
                }
                LoaderStatus::GameVersionChanged {
                    installed_for,
                    current,
                } => {
                    loader_row.set_subtitle(&format!(
                        "Game updated ({installed_for} -> {current}); repair recommended"
                    ));
                    loader_status_icon.set_icon_name(Some("dialog-warning-symbolic"));
                    install_btn.set_label("Update Loader");
                    uninstall_btn.set_sensitive(true);
                }
            }

            match st.discovery.launch_options_ok {
                Some(true) => launch_opts_row.set_subtitle(&format!(
                    "Configured: {RECOMMENDED_LAUNCH_OPTIONS}"
                )),
                Some(false) => launch_opts_row.set_subtitle(&format!(
                    "Not detected in Steam config — set: {RECOMMENDED_LAUNCH_OPTIONS}"
                )),
                None => launch_opts_row.set_subtitle(RECOMMENDED_LAUNCH_OPTIONS),
            }

            let total = st.installed_mods.len();
            let enabled = st.installed_mods.iter().filter(|m| m.enabled).count();
            let updates = st
                .installed_mods
                .iter()
                .filter(|m| m.update_available)
                .count();
            mods_summary_row.set_subtitle(&format!(
                "{total} total, {enabled} enabled, {updates} updates available"
            ));
        });

        state.borrow_mut().add_refresh_hook(hook);
    }

    // Install / Repair button
    {
        let state = Rc::clone(state);
        let install_btn_ref = install_btn.clone();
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
            state.borrow_mut().log("Starting TLDLoader installation...");
            let state_done = Rc::clone(&state);
            let btn_done = install_btn_ref.clone();

            spawn_bg(
                move || {
                    let mut steps = Vec::new();
                    let res = install_loader(&client, &gp, &pp, |msg| {
                        steps.push(msg.to_string());
                    });
                    (res, steps)
                },
                move |(res, steps)| {
                    btn_done.set_sensitive(true);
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

    scrolled.upcast()
}
