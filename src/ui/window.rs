use crate::core::workshop::{fetch_modpacks, fetch_mods};
use crate::ui::{installed, modpacks, overview, settings, spawn_bg, workshop, AppState};
use adw::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

pub const WINDOW_WIDTH: i32 = 960;
pub const WINDOW_HEIGHT: i32 = 640;

pub fn build_ui(app: &adw::Application) {
    let toast_overlay = adw::ToastOverlay::new();
    let state = AppState::new(toast_overlay.clone());

    let stack = adw::ViewStack::new();
    stack.set_vexpand(true);
    stack.set_hexpand(true);

    let overview_page = overview::build_page(&state);
    let workshop_page = workshop::build_page(&state);
    let installed_page = installed::build_page(&state);
    let modpacks_page = modpacks::build_page(&state);
    let settings_page = settings::build_page(&state);

    stack.add_titled_with_icon(
        &overview_page,
        Some("overview"),
        "Overview",
        "applications-games-symbolic",
    );
    stack.add_titled_with_icon(
        &workshop_page,
        Some("workshop"),
        "Workshop",
        "system-software-install-symbolic",
    );
    stack.add_titled_with_icon(
        &installed_page,
        Some("installed"),
        "Installed",
        "folder-symbolic",
    );
    stack.add_titled_with_icon(
        &modpacks_page,
        Some("modpacks"),
        "Modpacks",
        "package-x-generic-symbolic",
    );
    stack.add_titled_with_icon(
        &settings_page,
        Some("settings"),
        "Settings",
        "preferences-system-symbolic",
    );

    let switcher = adw::ViewSwitcher::builder()
        .stack(&stack)
        .policy(adw::ViewSwitcherPolicy::Wide)
        .build();

    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&switcher));

    let refresh_btn = gtk::Button::from_icon_name("view-refresh-symbolic");
    refresh_btn.set_tooltip_text(Some("Refresh environment and workshop catalog"));
    header.pack_end(&refresh_btn);

    let toolbar_view = adw::ToolbarView::new();
    toolbar_view.add_top_bar(&header);
    toolbar_view.set_content(Some(&stack));
    toast_overlay.set_child(Some(&toolbar_view));

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("TLD-Linux")
        .content(&toast_overlay)
        .default_width(WINDOW_WIDTH)
        .default_height(WINDOW_HEIGHT)
        .resizable(false)
        .build();
    window.set_size_request(WINDOW_WIDTH, WINDOW_HEIGHT);

    // Wire refresh button
    {
        let state = Rc::clone(&state);
        refresh_btn.connect_clicked(move |_| {
            {
                let mut st = state.borrow_mut();
                st.redetect();
                st.log("Refreshing workshop catalog...");
            }
            AppState::notify_ui(&state);
            fetch_catalog_async(&state);
        });
    }

    // Initial UI sync + async catalog load
    AppState::notify_ui(&state);
    fetch_catalog_async(&state);

    if let Some(dir) = std::env::var_os("TLD_SCREENSHOT_DIR").map(std::path::PathBuf::from) {
        schedule_screenshots(app.clone(), window.clone(), stack.clone(), dir);
    }

    window.present();
}

fn schedule_screenshots(
    app: adw::Application,
    window: adw::ApplicationWindow,
    stack: adw::ViewStack,
    dir: std::path::PathBuf,
) {
    let _ = std::fs::create_dir_all(&dir);
    let pages = ["overview", "workshop", "modpacks", "settings"];
    let idx = Rc::new(RefCell::new(0usize));

    glib::timeout_add_local(std::time::Duration::from_millis(3200), move || {
        let cur = *idx.borrow();
        if cur >= pages.len() {
            app.quit();
            return glib::ControlFlow::Break;
        }

        let name = pages[cur];
        stack.set_visible_child_name(name);

        let dir_c = dir.clone();
        let win_c = window.clone();
        glib::timeout_add_local_once(std::time::Duration::from_millis(450), move || {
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

pub fn fetch_catalog_async(state: &Rc<RefCell<AppState>>) {
    let (client, cache_dir) = {
        let st = state.borrow();
        (st.http.clone(), st.cache_dir.clone())
    };
    let state_clone = Rc::clone(state);

    spawn_bg(
        move || {
            let mods_res = fetch_mods(&client, cache_dir.as_deref());
            let packs_res = fetch_modpacks(&client, cache_dir.as_deref());
            (mods_res, packs_res)
        },
        move |(mods_res, packs_res)| {
            {
                let mut st = state_clone.borrow_mut();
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
            }
            AppState::notify_ui(&state_clone);
        },
    );
}
