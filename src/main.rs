mod auth;
mod i18n;
mod ping;
mod settings;
mod subscription;
mod system_proxy;
mod tray;
mod types;
mod ui;
mod xray;

use adw::prelude::*;
use log::info;
use std::sync::OnceLock;

pub static TOKIO_RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();

pub fn tokio_rt() -> &'static tokio::runtime::Runtime {
    TOKIO_RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("Failed to initialize Tokio runtime")
    })
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    info!("Starting HiroVPN GTK4 / Libadwaita client...");

    // Initialize tokio runtime
    let _ = tokio_rt();

    let app = adw::Application::builder()
        .application_id("app.hirovpn.client")
        .build();

    app.connect_activate(ui::build_ui);
    app.run();
}
