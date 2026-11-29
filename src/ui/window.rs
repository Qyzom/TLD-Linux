use crate::core::steam::{discover_environment, is_tld_running, launch_game, stop_tld_game};
use crate::core::workshop::{fetch_modpacks, fetch_mods};
use crate::ui::{installed, modpacks, settings, spawn_bg, workshop, AppState};
use adw::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

pub const WINDOW_WIDTH: i32 = 1160;
pub const WINDOW_HEIGHT: i32 = 640;

const APP_ICON_SVG: &[u8] = include_bytes!("../../assets/icons/tld-linux.svg");
const APP_ICON_PNG: &[u8] = include_bytes!("../../assets/logo.png");

struct NavItem {
    id: &'static str,
    title: &'static str,
    icon: &'static str,
}

const NAV_ITEMS: &[NavItem] = &[
    NavItem {
        id: "workshop",
        title: "Workshop",
        icon: "system-software-install-symbolic",
    },
    NavItem {
        id: "installed",
        title: "Installed",
        icon: "folder-symbolic",
    },
    NavItem {
        id: "modpacks",
        title: "Modpacks",
        icon: "package-x-generic-symbolic",
    },
    NavItem {
        id: "settings",
        title: "Settings",
        icon: "preferences-system-symbolic",
    },
];

fn write_if_changed(path: &std::path::Path, bytes: &[u8]) -> bool {
    let needs_write = std::fs::read(path)
        .map(|existing| existing != bytes)
        .unwrap_or(true);
    if needs_write {
        std::fs::write(path, bytes).is_ok()
    } else {
        false
    }
}

fn ensure_icon_registered() {
    gtk::Window::set_default_icon_name("io.github.qyzom.TldLinux");

    if let Some(data_dir) = directories::BaseDirs::new().map(|b| b.data_local_dir().to_path_buf())
    {
        let svg_dir = data_dir.join("icons/hicolor/scalable/apps");
        let png_dir = data_dir.join("icons/hicolor/256x256/apps");
        let mut updated_icons = false;
        if std::fs::create_dir_all(&svg_dir).is_ok() {
            updated_icons |= write_if_changed(
                &svg_dir.join("io.github.qyzom.TldLinux.svg"),
                APP_ICON_SVG,
            );
        }
        if std::fs::create_dir_all(&png_dir).is_ok() {
            updated_icons |= write_if_changed(
                &png_dir.join("io.github.qyzom.TldLinux.png"),
                APP_ICON_PNG,
            );
        }
        if updated_icons {
            let _ = std::process::Command::new("gtk-update-icon-cache")
                .arg("-f")
                .arg("-t")
                .arg(data_dir.join("icons/hicolor"))
                .status();
        }
        if let Some(display) = gtk::gdk::Display::default() {
            let theme = gtk::IconTheme::for_display(&display);
            theme.add_search_path(data_dir.join("icons"));
        }

        // Register a user .desktop entry for AppImage / standalone runs so GNOME Wayland shows the dock icon
        let system_desktop =
            std::path::Path::new("/usr/share/applications/io.github.qyzom.TldLinux.desktop");
        if !system_desktop.exists() && std::env::var_os("TLD_SCREENSHOT_DIR").is_none() {
            let exec_path = std::env::var_os("APPIMAGE")
                .map(std::path::PathBuf::from)
                .or_else(|| std::env::current_exe().ok());
            if let Some(exe) = exec_path {
                let apps_dir = data_dir.join("applications");
                if std::fs::create_dir_all(&apps_dir).is_ok() {
                    let desktop_path = apps_dir.join("io.github.qyzom.TldLinux.desktop");
                    let desktop_body = format!(
                        "[Desktop Entry]\nType=Application\nName=TLD-Linux\nComment=Native Linux mod loader and workshop manager for The Long Drive\nExec=\"{}\"\nIcon=io.github.qyzom.TldLinux\nTerminal=false\nCategories=Game;Utility;\nStartupWMClass=io.github.qyzom.TldLinux\nStartupNotify=true\n",
                        exe.display()
                    );
                    if write_if_changed(&desktop_path, desktop_body.as_bytes()) {
                        let _ = std::process::Command::new("update-desktop-database")
                            .arg(&apps_dir)
                            .status();
                    }
                }
            }
        }
    }
}

pub fn build_ui(app: &adw::Application) {
    ensure_icon_registered();

    let toast_overlay = adw::ToastOverlay::new();
    let state = AppState::new(toast_overlay.clone());

    let stack = gtk::Stack::builder()
        .transition_type(gtk::StackTransitionType::Crossfade)
        .transition_duration(150)
        .hexpand(true)
        .vexpand(true)
        .build();

    stack.add_named(&workshop::build_page(&state), Some("workshop"));
    stack.add_named(&installed::build_page(&state), Some("installed"));
    stack.add_named(&modpacks::build_page(&state), Some("modpacks"));
    stack.add_named(&settings::build_page(&state), Some("settings"));
    stack.set_visible_child_name("workshop");

    // Left navigation sidebar
    let sidebar_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    sidebar_box.set_width_request(190);

    let nav_list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::Single)
        .css_classes(["navigation-sidebar"])
        .margin_top(8)
        .margin_bottom(8)
        .margin_start(8)
        .margin_end(8)
        .vexpand(true)
        .build();

    let mut modpacks_row: Option<gtk::ListBoxRow> = None;

    for item in NAV_ITEMS {
        let row_box = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        row_box.set_margin_top(9);
        row_box.set_margin_bottom(9);
        row_box.set_margin_start(10);
        row_box.set_margin_end(10);

        let icon = gtk::Image::from_icon_name(item.icon);
        let label = gtk::Label::builder()
            .label(item.title)
            .xalign(0.0)
            .build();
        row_box.append(&icon);
        row_box.append(&label);

        let row = gtk::ListBoxRow::builder().child(&row_box).build();
        if item.id == "modpacks" {
            modpacks_row = Some(row.clone());
        }
        nav_list.append(&row);
    }

    if let Some(first_row) = nav_list.row_at_index(0) {
        nav_list.select_row(Some(&first_row));
    }

    {
        let stack_c = stack.clone();
        nav_list.connect_row_selected(move |_, row| {
            if let Some(r) = row {
                let idx = r.index() as usize;
                if let Some(item) = NAV_ITEMS.get(idx) {
                    stack_c.set_visible_child_name(item.id);
                }
            }
        });
    }

    let play_btn = gtk::Button::builder()
        .icon_name("media-playback-start-symbolic")
        .label("Play")
        .css_classes(["suggested-action"])
        .margin_start(14)
        .margin_end(14)
        .margin_bottom(10)
        .height_request(36)
        .tooltip_text("Launch The Long Drive via Steam")
        .build();

    let version_label = gtk::Label::builder()
        .label(concat!("TLD-Linux v", env!("CARGO_PKG_VERSION")))
        .css_classes(["dim-label", "caption"])
        .margin_bottom(12)
        .build();

    sidebar_box.append(&nav_list);
    sidebar_box.append(&play_btn);
    sidebar_box.append(&version_label);

    let separator = gtk::Separator::new(gtk::Orientation::Vertical);

    let body_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    body_box.set_vexpand(true);
    body_box.set_hexpand(true);
    body_box.append(&sidebar_box);
    body_box.append(&separator);
    body_box.append(&stack);

    let header = adw::HeaderBar::new();
    header.set_show_title(false);
    header.pack_start(
        &gtk::Label::builder()
            .label("TLD-Linux")
            .css_classes(["title"])
            .margin_start(8)
            .build(),
    );

    let refresh_btn = gtk::Button::builder()
        .icon_name("view-refresh-symbolic")
        .css_classes(["flat"])
        .tooltip_text("Refresh environment and workshop catalog")
        .build();

    header.pack_end(&refresh_btn);

    let toolbar_view = adw::ToolbarView::new();
    toolbar_view.add_top_bar(&header);
    toolbar_view.set_content(Some(&body_box));
    toast_overlay.set_child(Some(&toolbar_view));

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("TLD-Linux")
        .icon_name("io.github.qyzom.TldLinux")
        .content(&toast_overlay)
        .default_width(WINDOW_WIDTH)
        .default_height(WINDOW_HEIGHT)
        .resizable(false)
        .build();
    window.set_size_request(WINDOW_WIDTH, WINDOW_HEIGHT);

    // Refresh hook for modpacks tab visibility & Play button sensitivity
    {
        let state_ref = Rc::clone(&state);
        let modpacks_row = modpacks_row.clone();
        let nav_list = nav_list.clone();
        let stack = stack.clone();
        let play_btn = play_btn.clone();

        let hook: Rc<dyn Fn()> = Rc::new(move || {
            let (show_mp, has_game) = {
                let st = state_ref.borrow();
                (st.config.show_modpacks_tab, st.discovery.game_path.is_some())
            };
            play_btn.set_sensitive(has_game);
            if let Some(ref mp_row) = modpacks_row {
                mp_row.set_visible(show_mp);
                if !show_mp
                    && stack.visible_child_name().as_deref() == Some("modpacks")
                {
                    if let Some(first) = nav_list.row_at_index(0) {
                        nav_list.select_row(Some(&first));
                    }
                }
            }
        });
        state.borrow_mut().add_refresh_hook(hook);
    }

    // Play / Launching / Close Game state machine
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum PlayBtnVisualState {
        Idle(bool),
        Launching,
        Running,
    }

    let launching_until: Rc<std::cell::Cell<Option<std::time::Instant>>> =
        Rc::new(std::cell::Cell::new(None));
    let last_play_visual: Rc<std::cell::Cell<Option<PlayBtnVisualState>>> =
        Rc::new(std::cell::Cell::new(None));

    {
        let state_poll = Rc::clone(&state);
        let play_btn_poll = play_btn.clone();
        let launching_poll = Rc::clone(&launching_until);
        let last_visual_poll = Rc::clone(&last_play_visual);

        let update_play_btn = Rc::new(move || {
            let has_game = state_poll.borrow().discovery.game_path.is_some();
            let running = is_tld_running();
            let next_state = if running {
                launching_poll.set(None);
                PlayBtnVisualState::Running
            } else if let Some(until) = launching_poll.get() {
                if std::time::Instant::now() < until {
                    PlayBtnVisualState::Launching
                } else {
                    launching_poll.set(None);
                    PlayBtnVisualState::Idle(has_game)
                }
            } else {
                PlayBtnVisualState::Idle(has_game)
            };

            if last_visual_poll.get() == Some(next_state) {
                return;
            }
            last_visual_poll.set(Some(next_state));

            match next_state {
                PlayBtnVisualState::Running => {
                    play_btn_poll.remove_css_class("suggested-action");
                    play_btn_poll.add_css_class("destructive-action");
                    play_btn_poll.set_sensitive(true);
                    play_btn_poll.set_tooltip_text(Some("Stop The Long Drive"));
                    let box_cl = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                    box_cl.set_halign(gtk::Align::Center);
                    box_cl.append(&gtk::Image::from_icon_name("process-stop-symbolic"));
                    box_cl.append(&gtk::Label::new(Some("Close Game")));
                    play_btn_poll.set_child(Some(&box_cl));
                }
                PlayBtnVisualState::Launching => {
                    play_btn_poll.remove_css_class("destructive-action");
                    play_btn_poll.add_css_class("suggested-action");
                    play_btn_poll.set_sensitive(false);
                    play_btn_poll.set_tooltip_text(Some("Launching The Long Drive..."));
                    let sp = gtk::Spinner::new();
                    sp.start();
                    let box_ln = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                    box_ln.set_halign(gtk::Align::Center);
                    box_ln.append(&sp);
                    box_ln.append(&gtk::Label::new(Some("Launching...")));
                    play_btn_poll.set_child(Some(&box_ln));
                }
                PlayBtnVisualState::Idle(can_play) => {
                    play_btn_poll.remove_css_class("destructive-action");
                    play_btn_poll.add_css_class("suggested-action");
                    play_btn_poll.set_sensitive(can_play);
                    play_btn_poll.set_tooltip_text(Some("Launch The Long Drive via Steam"));
                    let box_pl = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                    box_pl.set_halign(gtk::Align::Center);
                    box_pl.append(&gtk::Image::from_icon_name("media-playback-start-symbolic"));
                    box_pl.append(&gtk::Label::new(Some("Play")));
                    play_btn_poll.set_child(Some(&box_pl));
                }
            }
        });

        let update_timer = Rc::clone(&update_play_btn);
        glib::timeout_add_local(std::time::Duration::from_millis(1200), move || {
            update_timer();
            glib::ControlFlow::Continue
        });

        let state = Rc::clone(&state);
        let launching_click = Rc::clone(&launching_until);
        let update_click = Rc::clone(&update_play_btn);
        play_btn.connect_clicked(move |_| {
            if is_tld_running() {
                let _ = stop_tld_game();
                state.borrow_mut().log("Sent stop signal to The Long Drive");
                update_click();
                return;
            }
            let kind = state.borrow().discovery.steam_kind;
            match launch_game(kind) {
                Ok(()) => {
                    launching_click.set(Some(
                        std::time::Instant::now() + std::time::Duration::from_secs(15),
                    ));
                    state.borrow_mut().log("Launched The Long Drive via Steam");
                    update_click();
                }
                Err(e) => {
                    let mut st = state.borrow_mut();
                    st.log(format!("Failed to launch game: {e:#}"));
                    st.show_toast("Could not launch Steam");
                }
            }
        });
    }

    // Wire refresh button with immediate local refresh + non-blocking background discovery
    {
        let state = Rc::clone(&state);
        let refresh_btn_c = refresh_btn.clone();
        refresh_btn.connect_clicked(move |_| {
            {
                let mut st = state.borrow_mut();
                st.log("Refreshing environment, loader status, and catalog...");
                st.redetect();
            }
            AppState::notify_ui(&state);
            fetch_catalog_async(&state, Some(refresh_btn_c.clone()), true);
        });
    }

    // Keyboard shortcut: Ctrl+R or F5 to refresh all data
    {
        let key_ctrl = gtk::EventControllerKey::new();
        let refresh_btn_key = refresh_btn.clone();
        key_ctrl.connect_key_pressed(move |_, key, _, mods| {
            let is_ctrl_r = mods.contains(gtk::gdk::ModifierType::CONTROL_MASK)
                && matches!(key, gtk::gdk::Key::r | gtk::gdk::Key::R);
            if is_ctrl_r || key == gtk::gdk::Key::F5 {
                if refresh_btn_key.is_sensitive() {
                    refresh_btn_key.emit_clicked();
                }
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        window.add_controller(key_ctrl);
    }

    // Initial UI sync + async catalog load
    AppState::notify_ui(&state);
    fetch_catalog_async(&state, Some(refresh_btn), false);

    if let Some(dir) = std::env::var_os("TLD_SCREENSHOT_DIR").map(std::path::PathBuf::from) {
        schedule_screenshots(app.clone(), window.clone(), nav_list.clone(), dir);
    }

    window.present();
}

fn schedule_screenshots(
    app: adw::Application,
    window: adw::ApplicationWindow,
    nav_list: gtk::ListBox,
    dir: std::path::PathBuf,
) {
    let _ = std::fs::create_dir_all(&dir);
    let targets: [(usize, &str); 4] = [
        (3, "settings"),
        (2, "modpacks"),
        (1, "installed"),
        (0, "workshop"),
    ];
    let idx = Rc::new(RefCell::new(0usize));

    glib::timeout_add_local(std::time::Duration::from_millis(2600), move || {
        let cur = *idx.borrow();
        if cur >= targets.len() {
            app.quit();
            return glib::ControlFlow::Break;
        }

        let (row_idx, name) = targets[cur];
        if let Some(row) = nav_list.row_at_index(row_idx as i32) {
            nav_list.select_row(Some(&row));
        }

        let dir_c = dir.clone();
        let win_c = window.clone();
        glib::timeout_add_local_once(std::time::Duration::from_millis(900), move || {
            let paintable = gtk::WidgetPaintable::new(Some(&win_c));
            let snapshot = gtk::Snapshot::new();
            paintable.snapshot(&snapshot, WINDOW_WIDTH as f64, WINDOW_HEIGHT as f64);
            if let Some(node) = snapshot.to_node() {
                if let Some(renderer) = win_c.renderer() {
                    let bounds = gtk::graphene::Rect::new(
                        0.0,
                        0.0,
                        WINDOW_WIDTH as f32,
                        WINDOW_HEIGHT as f32,
                    );
                    let tex = renderer.render_texture(&node, Some(&bounds));
                    let _ = tex.save_to_png(dir_c.join(format!("{name}.png")));
                }
            }
        });

        *idx.borrow_mut() = cur + 1;
        glib::ControlFlow::Continue
    });
}

pub fn fetch_catalog_async(
    state: &Rc<RefCell<AppState>>,
    refresh_btn: Option<gtk::Button>,
    also_redetect: bool,
) {
    if let Some(ref btn) = refresh_btn {
        btn.set_sensitive(false);
        btn.set_opacity(0.45);
    }

    let (client, cache_dir, cfg_steam, cfg_game, cfg_prefix) = {
        let st = state.borrow();
        (
            st.http.clone(),
            st.cache_dir.clone(),
            st.config.steam_path.clone(),
            st.config.game_path.clone(),
            st.config.prefix_user_path.clone(),
        )
    };
    let state_clone = Rc::clone(state);

    spawn_bg(
        move || {
            let new_disc = if also_redetect {
                Some(discover_environment(
                    cfg_steam.as_deref(),
                    cfg_game.as_deref(),
                    cfg_prefix.as_deref(),
                ))
            } else {
                None
            };
            let mods_res = fetch_mods(&client, cache_dir.as_deref());
            let packs_res = fetch_modpacks(&client, cache_dir.as_deref());
            (new_disc, mods_res, packs_res)
        },
        move |(new_disc, mods_res, packs_res)| {
            if let Some(btn) = refresh_btn {
                btn.set_opacity(1.0);
                btn.set_sensitive(true);
            }
            {
                let mut st = state_clone.borrow_mut();
                if let Some(disc) = new_disc {
                    st.discovery = disc;
                }
                match mods_res {
                    Ok(mods) => {
                        st.log(format!("Loaded {} workshop mods", mods.len()));
                        st.workshop_mods = mods;
                    }
                    Err(e) => {
                        st.log(format!("Failed to fetch workshop mods: {e:#}"));
                        st.show_toast("Failed to fetch workshop catalog");
                    }
                }
                match packs_res {
                    Ok(packs) => {
                        st.log(format!("Loaded {} modpacks", packs.len()));
                        st.modpacks = packs;
                    }
                    Err(e) => {
                        st.log(format!("Failed to fetch modpacks: {e:#}"));
                    }
                }
                st.refresh_local_state();
                if also_redetect {
                    st.show_toast("Refreshed catalog and loader status");
                }
            }
            AppState::notify_ui(&state_clone);
        },
    );
}
