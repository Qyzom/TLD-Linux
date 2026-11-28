use crate::core::workshop::{fetch_modpacks, fetch_mods};
use crate::ui::{installed, modpacks, overview, settings, spawn_bg, workshop, AppState};
use adw::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

pub const WINDOW_WIDTH: i32 = 960;
pub const WINDOW_HEIGHT: i32 = 640;

struct NavItem {
    id: &'static str,
    title: &'static str,
    icon: &'static str,
}

const NAV_ITEMS: &[NavItem] = &[
    NavItem {
        id: "overview",
        title: "Overview",
        icon: "applications-games-symbolic",
    },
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

pub fn build_ui(app: &adw::Application) {
    let toast_overlay = adw::ToastOverlay::new();
    let state = AppState::new(toast_overlay.clone());

    let stack = gtk::Stack::builder()
        .transition_type(gtk::StackTransitionType::Crossfade)
        .transition_duration(150)
        .hexpand(true)
        .vexpand(true)
        .build();

    stack.add_named(&overview::build_page(&state), Some("overview"));
    stack.add_named(&workshop::build_page(&state), Some("workshop"));
    stack.add_named(&installed::build_page(&state), Some("installed"));
    stack.add_named(&modpacks::build_page(&state), Some("modpacks"));
    stack.add_named(&settings::build_page(&state), Some("settings"));
    stack.set_visible_child_name("overview");

    // Left navigation sidebar
    let sidebar_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    sidebar_box.set_width_request(184);

    let nav_list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::Single)
        .css_classes(["navigation-sidebar"])
        .margin_top(8)
        .margin_bottom(8)
        .margin_start(6)
        .margin_end(6)
        .vexpand(true)
        .build();

    for item in NAV_ITEMS {
        let row_box = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        row_box.set_margin_top(8);
        row_box.set_margin_bottom(8);
        row_box.set_margin_start(8);
        row_box.set_margin_end(8);

        let icon = gtk::Image::from_icon_name(item.icon);
        let label = gtk::Label::builder()
            .label(item.title)
            .xalign(0.0)
            .build();
        row_box.append(&icon);
        row_box.append(&label);

        let row = gtk::ListBoxRow::builder().child(&row_box).build();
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

    let version_label = gtk::Label::builder()
        .label(concat!("TLD-Linux v", env!("CARGO_PKG_VERSION")))
        .css_classes(["dim-label", "caption"])
        .margin_bottom(10)
        .build();

    sidebar_box.append(&nav_list);
    sidebar_box.append(&version_label);

    let separator = gtk::Separator::new(gtk::Orientation::Vertical);

    let body_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    body_box.set_vexpand(true);
    body_box.set_hexpand(true);
    body_box.append(&sidebar_box);
    body_box.append(&separator);
    body_box.append(&stack);

    let title_widget = adw::WindowTitle::new("TLD-Linux", "Mod Loader & Workshop Manager");
    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&title_widget));

    let refresh_btn = gtk::Button::from_icon_name("view-refresh-symbolic");
    refresh_btn.set_tooltip_text(Some("Refresh environment and workshop catalog"));
    header.pack_end(&refresh_btn);

    let toolbar_view = adw::ToolbarView::new();
    toolbar_view.add_top_bar(&header);
    toolbar_view.set_content(Some(&body_box));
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
        (0, "overview"),
        (1, "workshop"),
        (3, "modpacks"),
        (4, "settings"),
    ];
    let idx = Rc::new(RefCell::new(0usize));

    glib::timeout_add_local(std::time::Duration::from_millis(3800), move || {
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
