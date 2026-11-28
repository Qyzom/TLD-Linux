use adw::prelude::*;
use gtk::gio;

fn main() -> glib::ExitCode {
    let app = adw::Application::builder()
        .application_id("io.github.qyzom.TldLinux")
        .flags(gio::ApplicationFlags::FLAGS_NONE)
        .build();

    app.connect_activate(|app| {
        tld_linux::ui::window::build_ui(app);
    });

    app.run()
}
