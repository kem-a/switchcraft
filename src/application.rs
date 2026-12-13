// Main application class: command line, background monitor and window

use adw::prelude::*;
use adw::subclass::prelude::*;
use gtk::{gio, glib};
use std::cell::{Cell, OnceCell, RefCell};
use std::ops::ControlFlow;
use std::rc::Rc;

use crate::config::{APP_ID, VERSION};
use crate::i18n::gettext;
use crate::kde;
use crate::kwin_frames;
use crate::monitor;
use crate::plasma_look;
use crate::runner;
use crate::schedule::ThemeSchedule;
use crate::store;
use crate::window::MainWindow;

// Commands that switch the style back, like a dark command setting
// prefer-light, would run the commands of both styles in a loop. Switches
// closer together than LOOP_GAP count as a loop, and the commands stop after
// LOOP_MAX_RUNS of them in a row.
const LOOP_GAP: i64 = 2 * 1_000_000;
const LOOP_MAX_RUNS: i32 = 4;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Application {
        pub settings: OnceCell<gio::Settings>,
        pub schedule: RefCell<Option<Rc<ThemeSchedule>>>,
        pub hold: RefCell<Option<gio::ApplicationHoldGuard>>,
        pub dark_handler: RefCell<Option<glib::SignalHandlerId>>,
        pub last_switch_time: Cell<i64>,
        pub quick_switches: Cell<i32>,
        // The style whose commands ran last
        pub last_theme: Cell<Option<&'static str>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Application {
        const NAME: &'static str = "SwitchcraftApplication";
        type Type = super::Application;
        type ParentType = adw::Application;
    }

    impl ObjectImpl for Application {}

    impl ApplicationImpl for Application {
        fn activate(&self) {
            let obj = self.obj();
            let settings = obj.settings();
            monitor::migrate_legacy_monitor(&settings);

            // Repair the autostart path (e.g. a moved AppImage) and make sure
            // the monitor runs when it is enabled
            if obj.get_monitoring_enabled() {
                monitor::create_autostart_entry();
                obj.start_monitoring();
            }

            // A second launch shows the open window instead of a new one
            let win = obj.active_window().unwrap_or_else(|| {
                obj.update_plasma_look();
                MainWindow::new(&obj).upcast()
            });
            win.present();
        }

        // Runs in the calling process, so the output reaches its terminal
        fn handle_local_options(&self, options: &glib::VariantDict) -> ControlFlow<glib::ExitCode> {
            if options.contains("version") {
                glib::g_print!("Switchcraft {}\n", VERSION);
                return ControlFlow::Break(glib::ExitCode::SUCCESS);
            }
            // After an update the old instance keeps running and launches
            // would reach its old code, so take over its bus name instead
            if other_version_running() {
                let obj = self.obj();
                obj.set_flags(obj.flags() | gio::ApplicationFlags::REPLACE);
            }
            ControlFlow::Continue(())
        }

        fn command_line(&self, command_line: &gio::ApplicationCommandLine) -> glib::ExitCode {
            let obj = self.obj();
            let options = command_line.options_dict();

            if options.contains("background") {
                obj.start_monitoring();

                // Keep running. -1 in the Vala version, the same exit status.
                return glib::ExitCode::from(255);
            }

            obj.activate();
            glib::ExitCode::SUCCESS
        }
    }

    impl GtkApplicationImpl for Application {}
    impl AdwApplicationImpl for Application {}
}

glib::wrapper! {
    pub struct Application(ObjectSubclass<imp::Application>)
        @extends adw::Application, gtk::Application, gio::Application,
        @implements gio::ActionGroup, gio::ActionMap;
}

impl Application {
    pub fn new() -> Self {
        let obj: Self = glib::Object::builder()
            .property("application-id", APP_ID)
            .property(
                "flags",
                gio::ApplicationFlags::HANDLES_COMMAND_LINE
                    | gio::ApplicationFlags::ALLOW_REPLACEMENT,
            )
            .build();

        obj.imp().settings.set(gio::Settings::new(APP_ID)).unwrap();

        // Read over D-Bus by later launches, see other_version_running
        let version_action =
            gio::SimpleAction::new_stateful("version", None, &VERSION.to_variant());
        version_action.set_enabled(false);
        obj.add_action(&version_action);

        store::migrate_config_files();
        store::migrate_theme_settings();

        obj.add_main_option(
            "version",
            glib::Char::from(b'v'),
            glib::OptionFlags::NONE,
            glib::OptionArg::None,
            &gettext("Show version information"),
            None,
        );
        obj.add_main_option(
            "background",
            glib::Char::from(b'b'),
            glib::OptionFlags::NONE,
            glib::OptionArg::None,
            &gettext("Run in background for theme monitoring"),
            None,
        );

        obj.set_resource_base_path(Some("/com/github/Switchcraft/"));
        obj.set_accels_for_action("win.add-command", &["<Primary>N"]);
        obj.set_accels_for_action("app.quit", &["<Primary>Q"]);
        obj.set_accels_for_action("win.show-preferences", &["<Primary>comma"]);

        // Add quit action. While the monitor holds the app it only removes
        // the windows, so the monitor keeps going.
        let quit_action = gio::SimpleAction::new("quit", None);
        quit_action.connect_activate(glib::clone!(
            #[weak]
            obj,
            move |_, _| {
                if obj.imp().hold.borrow().is_none() {
                    obj.quit();
                    return;
                }
                for window in obj.windows() {
                    window.destroy();
                }
            }
        ));
        obj.add_action(&quit_action);

        obj
    }

    pub fn settings(&self) -> gio::Settings {
        self.imp().settings.get().unwrap().clone()
    }

    // Read when the main window opens, not once: KWin frames cannot be taken
    // off open windows, and the monitor keeps the process running between
    // windows
    fn update_plasma_look(&self) {
        let enabled = kde::get_desktop() == "kde" && self.settings().boolean("plasma-look");
        plasma_look::set_enabled(enabled);
        if !kwin_frames::set_enabled(enabled) {
            return;
        }
        // libadwaita's own app.shortcuts presents its dialog as a sheet
        let action = gio::SimpleAction::new("shortcuts", None);
        action.connect_activate(glib::clone!(
            #[weak(rename_to = obj)]
            self,
            move |_, _| {
                let Some(window) = obj.active_window() else {
                    return;
                };
                let builder =
                    gtk::Builder::from_resource("/com/github/Switchcraft/shortcuts-dialog.ui");
                let dialog: adw::Dialog = builder.object("shortcuts_dialog").unwrap();
                kwin_frames::present(&window, |parent| dialog.present(parent));
            }
        ));
        self.add_action(&action);
    }

    pub fn get_monitoring_enabled(&self) -> bool {
        monitor::get_monitoring_enabled(&self.settings())
    }

    pub fn set_monitoring_enabled(&self, enabled: bool) {
        monitor::set_monitoring_enabled(&self.settings(), enabled);
        if enabled {
            self.start_monitoring();
        } else {
            self.stop_monitoring();
        }
    }

    // The monitor runs in the app's single instance, held alive without a
    // window. Re-running $APPIMAGE for a separate monitor would make the
    // AppImage runtime extract itself inside a sandbox without FUSE, and
    // the unique bus name keeps a second monitor from starting anywhere.
    fn start_monitoring(&self) {
        let imp = self.imp();
        if imp.hold.borrow().is_some() {
            return;
        }
        *imp.hold.borrow_mut() = Some(self.hold());
        imp.last_theme.set(None);

        let style_manager = adw::StyleManager::default();
        let handler = style_manager.connect_dark_notify(glib::clone!(
            #[weak(rename_to = obj)]
            self,
            move |style_manager| obj.run_style_commands(style_theme(style_manager))
        ));
        *imp.dark_handler.borrow_mut() = Some(handler);

        // On KDE the schedule runs the scheduled style's commands right away.
        // Running the current style's commands first as well would race them.
        let weak = self.downgrade();
        let schedule = ThemeSchedule::new(&self.settings(), move |theme| {
            if let Some(obj) = weak.upgrade() {
                obj.run_style_commands(theme);
            }
        });
        *imp.schedule.borrow_mut() = Some(schedule);

        // Initial execution
        if imp.last_theme.get().is_none() {
            self.run_style_commands(style_theme(&style_manager));
        }
    }

    // Without the hold the app exits once its last window closes
    fn stop_monitoring(&self) {
        let imp = self.imp();
        if let Some(handler) = imp.dark_handler.take() {
            adw::StyleManager::default().disconnect(handler);
        }
        if let Some(schedule) = imp.schedule.take() {
            schedule.stop();
        }
        imp.hold.take();
    }

    // On KDE the schedule runs a style's commands, and a color scheme among
    // them then changes the style. Its commands must not run again for that.
    fn run_style_commands(&self, theme: &'static str) {
        let imp = self.imp();
        if imp.last_theme.get() == Some(theme) {
            return;
        }
        if self.execute_monitored_commands(theme) {
            imp.last_theme.set(Some(theme));
        }
    }

    // False when the loop guard skipped the commands
    fn execute_monitored_commands(&self, theme: &str) -> bool {
        let imp = self.imp();
        let now = glib::monotonic_time();
        let last = imp.last_switch_time.get();
        let quick = if last > 0 && now - last < LOOP_GAP {
            imp.quick_switches.get() + 1
        } else {
            0
        };
        imp.quick_switches.set(quick);
        imp.last_switch_time.set(now);
        if quick >= LOOP_MAX_RUNS {
            glib::g_log!(
                glib::LogLevel::Warning,
                "The style switched {} times in a row, skipping {} commands to stop a loop",
                quick + 1,
                theme
            );
            return false;
        }
        runner::execute_commands(theme);
        true
    }
}

fn style_theme(style_manager: &adw::StyleManager) -> &'static str {
    if style_manager.is_dark() {
        "dark"
    } else {
        "light"
    }
}

// True when the running instance reports another version. Older builds have
// no version action and do not allow replacement, so launches are forwarded
// to them as before.
fn other_version_running() -> bool {
    let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) else {
        return false;
    };
    let Ok(reply) = bus.call_sync(
        Some(APP_ID),
        "/com/github/Switchcraft",
        "org.gtk.Actions",
        "Describe",
        Some(&("version",).to_variant()),
        Some(glib::VariantTy::new("((bgav))").unwrap()),
        gio::DBusCallFlags::NO_AUTO_START,
        -1,
        gio::Cancellable::NONE,
    ) else {
        return false;
    };
    let state = reply.child_value(0).child_value(2);
    let running = state
        .iter()
        .next()
        .and_then(|v| v.as_variant())
        .and_then(|v| v.get::<String>());
    running.as_deref() != Some(VERSION)
}
