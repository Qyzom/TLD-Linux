pub mod installed;
pub mod modpacks;
pub mod settings;
pub mod window;
pub mod workshop;

use crate::core::config::AppConfig;
use crate::core::mods::{
    list_local_modpacks, scan_installed_mods, InstalledModEntry, LocalModpack,
};
use crate::core::patcher::{check_loader_status, LoaderStatus};
use crate::core::steam::{discover_environment, SteamDiscovery};
use crate::core::workshop::{build_http_client, WorkshopMod};
use adw::prelude::*;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

pub struct AppState {
    pub config: AppConfig,
    pub discovery: SteamDiscovery,
    pub loader_status: LoaderStatus,
    pub workshop_mods: Vec<WorkshopMod>,
    pub modpacks: Vec<WorkshopMod>,
    pub local_modpacks: Vec<LocalModpack>,
    pub installed_mods: Vec<InstalledModEntry>,
    pub logs: Vec<String>,
    pub http: reqwest::blocking::Client,
    pub cache_dir: Option<PathBuf>,
    pub toast_overlay: adw::ToastOverlay,
    active_toast: Option<adw::Toast>,
    refresh_hooks: Vec<Rc<dyn Fn()>>,
}

impl AppState {
    pub fn new(toast_overlay: adw::ToastOverlay) -> Rc<RefCell<Self>> {
        let config = AppConfig::load().unwrap_or_default();
        let discovery = discover_environment(
            config.steam_path.as_deref(),
            config.game_path.as_deref(),
            config.prefix_user_path.as_deref(),
        );
        let loader_status = match &discovery.game_path {
            Some(gp) => check_loader_status(gp, discovery.prefix_user_path.as_deref()),
            None => LoaderStatus::NotInstalled,
        };
        let installed_mods = discovery
            .prefix_user_path
            .as_deref()
            .map(|p| scan_installed_mods(p, &config, &[]))
            .unwrap_or_default();
        let local_modpacks = discovery
            .prefix_user_path
            .as_deref()
            .map(list_local_modpacks)
            .unwrap_or_default();

        let http = match build_http_client() {
            Ok(client) => client,
            Err(err) => {
                eprintln!("Failed to create configured HTTP client ({err}); falling back to default client");
                reqwest::blocking::Client::new()
            }
        };
        let cache_dir = AppConfig::default_cache_dir().ok();

        let mut logs = Vec::new();
        logs.push(format!(
            "[{}] TLD-Linux initialized",
            chrono::Local::now().format("%H:%M:%S")
        ));
        if let Some(ref steam) = discovery.steam_root {
            logs.push(format!(
                "[{}] Steam detected ({}): {}",
                chrono::Local::now().format("%H:%M:%S"),
                discovery
                    .steam_kind
                    .map(|k| k.label())
                    .unwrap_or("Unknown"),
                steam.display()
            ));
        } else {
            logs.push(format!(
                "[{}] Steam installation not found automatically",
                chrono::Local::now().format("%H:%M:%S")
            ));
        }
        if discovery.is_non_vanilla_branch() {
            logs.push(format!(
                "[{}] Non-vanilla Steam branch detected: {}",
                chrono::Local::now().format("%H:%M:%S"),
                discovery.branch.as_deref().unwrap_or("unknown")
            ));
        }

        Rc::new(RefCell::new(Self {
            config,
            discovery,
            loader_status,
            workshop_mods: Vec::new(),
            modpacks: Vec::new(),
            local_modpacks,
            installed_mods,
            logs,
            http,
            cache_dir,
            toast_overlay,
            active_toast: None,
            refresh_hooks: Vec::new(),
        }))
    }

    pub fn add_refresh_hook(&mut self, hook: Rc<dyn Fn()>) {
        self.refresh_hooks.push(hook);
    }

    pub fn log(&mut self, msg: impl Into<String>) {
        let line = format!(
            "[{}] {}",
            chrono::Local::now().format("%H:%M:%S"),
            msg.into()
        );
        self.logs.push(line);
        if self.logs.len() > 500 {
            let excess = self.logs.len() - 500;
            self.logs.drain(0..excess);
        }
    }

    pub fn show_toast(&mut self, msg: &str) {
        if let Some(prev) = self.active_toast.take() {
            prev.dismiss();
        }
        let escaped = glib::markup_escape_text(msg);
        let toast = adw::Toast::new(&escaped);
        toast.set_timeout(2);
        self.toast_overlay.add_toast(toast.clone());
        self.active_toast = Some(toast);
    }

    pub fn redetect(&mut self) {
        self.discovery = discover_environment(
            self.config.steam_path.as_deref(),
            self.config.game_path.as_deref(),
            self.config.prefix_user_path.as_deref(),
        );
        self.refresh_local_state();
    }

    pub fn refresh_local_state(&mut self) {
        self.loader_status = match &self.discovery.game_path {
            Some(gp) => check_loader_status(gp, self.discovery.prefix_user_path.as_deref()),
            None => LoaderStatus::NotInstalled,
        };
        self.installed_mods = self
            .discovery
            .prefix_user_path
            .as_deref()
            .map(|p| scan_installed_mods(p, &self.config, &self.workshop_mods))
            .unwrap_or_default();
        self.local_modpacks = self
            .discovery
            .prefix_user_path
            .as_deref()
            .map(list_local_modpacks)
            .unwrap_or_default();
        let _ = self.config.save();
    }

    pub fn notify_ui(state: &Rc<RefCell<Self>>) {
        let hooks: Vec<Rc<dyn Fn()>> = state.borrow().refresh_hooks.clone();
        for h in hooks {
            h();
        }
    }
}

pub enum BgMsg<T> {
    Progress(Option<f64>, String),
    Done(T),
}

pub fn spawn_bg<T, F, C>(work: F, on_done: C)
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
    C: FnOnce(T) + 'static,
{
    let (tx, rx) = mpsc::channel::<T>();
    std::thread::spawn(move || {
        let res = work();
        let _ = tx.send(res);
    });

    let mut on_done = Some(on_done);
    glib::timeout_add_local(Duration::from_millis(40), move || match rx.try_recv() {
        Ok(val) => {
            if let Some(cb) = on_done.take() {
                cb(val);
            }
            glib::ControlFlow::Break
        }
        Err(mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
        Err(mpsc::TryRecvError::Disconnected) => glib::ControlFlow::Break,
    });
}

pub fn spawn_bg_progress<T, F, P, C>(work: F, mut on_progress: P, on_done: C)
where
    T: Send + 'static,
    F: FnOnce(mpsc::Sender<BgMsg<T>>) -> T + Send + 'static,
    P: FnMut(Option<f64>, String) + 'static,
    C: FnOnce(T) + 'static,
{
    let (tx, rx) = mpsc::channel::<BgMsg<T>>();
    std::thread::spawn(move || {
        let res = work(tx.clone());
        let _ = tx.send(BgMsg::Done(res));
    });

    let mut on_done = Some(on_done);
    glib::timeout_add_local(Duration::from_millis(40), move || {
        while let Ok(msg) = rx.try_recv() {
            match msg {
                BgMsg::Progress(frac, text) => on_progress(frac, text),
                BgMsg::Done(val) => {
                    if let Some(cb) = on_done.take() {
                        cb(val);
                    }
                    return glib::ControlFlow::Break;
                }
            }
        }
        glib::ControlFlow::Continue
    });
}

pub fn make_framed_preview(_width: i32, height: i32) -> (gtk::Frame, gtk::Picture) {
    let pic = gtk::Picture::builder()
        .can_shrink(false)
        .content_fit(gtk::ContentFit::Fill)
        .hexpand(false)
        .vexpand(false)
        .build();
    let frame = gtk::Frame::builder()
        .halign(gtk::Align::Start)
        .valign(gtk::Align::Start)
        .height_request(height)
        .child(&pic)
        .build();
    frame.set_overflow(gtk::Overflow::Hidden);
    frame.set_visible(false);
    (frame, pic)
}

pub fn set_preview_bytes(
    frame: &gtk::Frame,
    pic: &gtk::Picture,
    bytes: &[u8],
    max_w: i32,
    max_h: i32,
) {
    use gtk::gdk_pixbuf::{prelude::PixbufLoaderExt, InterpType, PixbufLoader};

    let loader = PixbufLoader::new();
    if loader.write(bytes).is_ok() && loader.close().is_ok() {
        if let Some(pb) = loader.pixbuf() {
            let w = pb.width().max(1) as f64;
            let h = pb.height().max(1) as f64;
            let scale = (max_w as f64 / w).min(max_h as f64 / h);
            let target_w = (w * scale).round().max(1.0) as i32;
            let target_h = (h * scale).round().max(1.0) as i32;
            if let Some(scaled) = pb.scale_simple(target_w, target_h, InterpType::Bilinear) {
                let tex = gtk::gdk::Texture::for_pixbuf(&scaled);
                pic.set_size_request(target_w, target_h);
                frame.set_size_request(target_w, target_h);
                pic.set_paintable(Some(&tex));
                frame.set_visible(true);
                return;
            }
        }
    }

    let gbytes = glib::Bytes::from(bytes);
    if let Ok(tex) = gtk::gdk::Texture::from_bytes(&gbytes) {
        let w = tex.width().max(1) as f64;
        let h = tex.height().max(1) as f64;
        let scale = (max_w as f64 / w).min(max_h as f64 / h);
        let target_w = (w * scale).round().max(1.0) as i32;
        let target_h = (h * scale).round().max(1.0) as i32;
        pic.set_size_request(target_w, target_h);
        frame.set_size_request(target_w, target_h);
        pic.set_paintable(Some(&tex));
        frame.set_visible(true);
    }
}

#[derive(Clone)]
pub struct SmoothProgress {
    bar: gtk::ProgressBar,
    target: Rc<std::cell::Cell<f64>>,
    active: Rc<std::cell::Cell<bool>>,
}

impl SmoothProgress {
    pub fn new() -> Self {
        let bar = gtk::ProgressBar::builder().show_text(false).build();
        bar.set_visible(false);
        Self {
            bar,
            target: Rc::new(std::cell::Cell::new(0.0)),
            active: Rc::new(std::cell::Cell::new(false)),
        }
    }

    pub fn widget(&self) -> &gtk::ProgressBar {
        &self.bar
    }

    pub fn start(&self) {
        self.target.set(0.05);
        self.bar.set_fraction(0.0);
        self.bar.set_visible(true);
        if self.active.replace(true) {
            return;
        }
        let bar = self.bar.clone();
        let target = Rc::clone(&self.target);
        let active = Rc::clone(&self.active);
        glib::timeout_add_local(Duration::from_millis(16), move || {
            if !active.get() {
                return glib::ControlFlow::Break;
            }
            let cur = bar.fraction();
            let tgt = target.get().clamp(0.0, 1.0);
            let next = if (tgt - cur).abs() < 0.004 {
                tgt
            } else {
                cur + (tgt - cur) * 0.16
            };
            bar.set_fraction(next);
            glib::ControlFlow::Continue
        });
    }

    pub fn set_target(&self, frac: Option<f64>) {
        if let Some(f) = frac {
            self.target.set(f.clamp(0.0, 1.0));
        } else {
            let next = (self.target.get() + 0.06).min(0.92);
            self.target.set(next);
        }
    }

    pub fn finish(&self) {
        self.active.set(false);
        self.bar.set_fraction(1.0);
        self.bar.set_visible(false);
    }
}

impl Default for SmoothProgress {
    fn default() -> Self {
        Self::new()
    }
}
