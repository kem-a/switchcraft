// Application entry point for Switchcraft
//
// Copyright (c) 2021-2026 kem-a
// SPDX-License-Identifier: GPL-3.0-or-later

mod application;
mod builtins;
mod bundle;
mod command_dialog;
mod config;
mod constants_window;
mod i18n;
mod json;
mod kde;
mod kwin_frames;
mod monitor;
mod plasma_look;
mod preferences;
mod runner;
mod schedule;
mod spawn;
mod store;
mod util;
mod widgets;
mod window;

#[cfg(test)]
mod regression_tests;

use gtk::prelude::*;
use gtk::{gio, glib};

// AppManager's sandbox moves the XDG dirs to private storage even when the real
// home is granted. Switchcraft edits the user's desktop config, so use the real ones.
fn use_real_xdg_dirs() {
    if std::env::var("XDG_CONFIG_HOME").is_ok_and(|v| v.starts_with("/run/app-manager-home/")) {
        for key in ["XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_STATE_HOME"] {
            // SAFETY: first call in main, no other threads yet
            unsafe { std::env::remove_var(key) };
        }
        glib::g_log!(
            glib::LogLevel::Message,
            "AppManager sandbox: using the real XDG config, data and state dirs"
        );
    }
}

fn main() -> glib::ExitCode {
    use_real_xdg_dirs();
    i18n::init_i18n();
    gio::resources_register_include!("switchcraft.gresource").expect("registering the GResource");

    let app = application::Application::new();
    app.run()
}
