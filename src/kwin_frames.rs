// Plasma only: KWin draws the title bars of Switchcraft's windows and dialogs.
// Ported from AppManager's KwinFrames. The request goes through a C helper
// (src/kwin_decoration.c), because libadwaita windows always draw their own.
// Dialogs are shown as separate windows, because KWin cannot frame a sheet
// inside a window.

use adw::prelude::*;
use gtk::glib::translate::*;
use gtk::{gdk, glib};
use std::cell::{Cell, RefCell};
use std::ffi::c_uint;

use crate::constants_window::ConstantsWindow;

type ModeFunc = unsafe extern "C" fn(*mut gtk::ffi::GtkWindow, glib::ffi::gboolean);

unsafe extern "C" {
    fn sc_kwin_decoration_init(
        display: *mut gdk::ffi::GdkDisplay,
        func: ModeFunc,
    ) -> glib::ffi::gboolean;
    fn sc_kwin_decoration_request(window: *mut gtk::ffi::GtkWindow);
}

// Set on header bars whose title this module hid
const HID_TITLE: &str = "kwin-hid-title";

thread_local! {
    // Windows created now get KWin frames
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
    // Whether KWin answered the first enable, None before it
    static KWIN: Cell<Option<bool>> = const { Cell::new(None) };
    static DIALOG_PARENT: RefCell<Option<gtk::Window>> = const { RefCell::new(None) };
}

// Call while no window is open: frames cannot be taken off open windows.
// True while frames are on, false when off or KWin is not there.
pub fn set_enabled(enabled: bool) -> bool {
    if enabled && KWIN.get().is_none() {
        KWIN.set(Some(init()));
    }
    ACTIVE.set(enabled && KWIN.get() == Some(true));
    ACTIVE.get()
}

fn init() -> bool {
    let Some(display) = gdk::Display::default() else {
        return false;
    };
    // SAFETY: a live display and a callback of the helper's type
    if unsafe { sc_kwin_decoration_init(display.to_glib_none().0, on_mode) } == glib::ffi::GFALSE {
        return false;
    }
    // Windows are listed as they are created, before they are shown
    gtk::Window::toplevels().connect_items_changed(|list, position, _, added| {
        if !ACTIVE.get() {
            return;
        }
        for i in position..position + added {
            if let Some(window) = list.item(i).and_downcast::<gtk::Window>() {
                watch(&window);
            }
        }
    });
    add_map_hook();
    true
}

// Presents a dialog over parent: pass its present or choose call. On Plasma
// the dialog gets no parent, so libadwaita shows it as its own window, which
// on_realize makes transient for and modal to parent's window.
pub fn present(parent: &impl IsA<gtk::Widget>, present: impl FnOnce(Option<&gtk::Widget>)) {
    if !ACTIVE.get() {
        present(Some(parent.upcast_ref()));
        return;
    }
    DIALOG_PARENT.set(parent.root().and_downcast::<gtk::Window>());
    present(None);
    DIALOG_PARENT.set(None);
}

fn watch(window: &gtk::Window) {
    // KWin shows maximize on every resizable window, GNOME hides it on modal ones
    if window.is::<ConstantsWindow>() {
        window.set_resizable(false);
    }
    window.connect_realize(on_realize);
    // SAFETY: a live window
    window.connect_map(|window| unsafe { sc_kwin_decoration_request(window.to_glib_none().0) });
    window.connect_title_notify(|window| {
        update_header_bars(window.upcast_ref(), window.has_css_class("kwin-frame"));
    });
}

fn on_realize(window: &gtk::Window) {
    let Some(parent) = DIALOG_PARENT.with_borrow(Clone::clone) else {
        return;
    };
    if !window.has_css_class("dialog-window") {
        return;
    }
    window.set_transient_for(Some(&parent));
    window.set_modal(true);
    // libadwaita titles an alert with its heading, which the alert shows too
    if window.child().is_some_and(|child| child.is::<adw::AlertDialog>()) {
        let mut top = parent;
        while let Some(next) = top.transient_for() {
            top = next;
        }
        window.set_title(top.title().as_deref());
    }
}

unsafe extern "C" fn on_mode(window: *mut gtk::ffi::GtkWindow, kwin_draws: glib::ffi::gboolean) {
    // SAFETY: the helper passes a live window
    let window: gtk::Window = unsafe { from_glib_none(window) };
    // KWin also hides its bar on maximized windows (BorderlessMaximizedWindows).
    // The window buttons are then in a panel applet, so a framed window stays
    // as it is.
    if kwin_draws == glib::ffi::GFALSE {
        return;
    }
    // Undecorated drops GTK's 12px resize margin, which would lie over KWin's bar
    window.set_decorated(false);
    window.add_css_class("kwin-frame");
    update_header_bars(window.upcast_ref(), true);
}

// Header bars shown after KWin answered, such as the About dialog's pages
fn add_map_hook() {
    let widget_type = gtk::Widget::static_type().into_glib();
    // SAFETY: plain GObject calls. The class is loaded first, because at
    // startup no widget may exist yet to register the signal.
    unsafe {
        glib::gobject_ffi::g_type_class_ref(widget_type);
        let signal = glib::gobject_ffi::g_signal_lookup(c"map".as_ptr(), widget_type);
        glib::gobject_ffi::g_signal_add_emission_hook(
            signal,
            0,
            Some(on_widget_map),
            std::ptr::null_mut(),
            None,
        );
    }
}

unsafe extern "C" fn on_widget_map(
    _hint: *mut glib::gobject_ffi::GSignalInvocationHint,
    _n_values: c_uint,
    values: *const glib::gobject_ffi::GValue,
    _data: glib::ffi::gpointer,
) -> glib::ffi::gboolean {
    // SAFETY: the first value is the widget being mapped
    let value = unsafe { &*(values as *const glib::Value) };
    if let Some(bar) = value.get::<gtk::Widget>().ok().and_downcast::<adw::HeaderBar>() {
        let framed = bar.root().is_some_and(|root| root.has_css_class("kwin-frame"));
        update_header_bar(&bar, framed);
    }
    glib::ffi::GTRUE
}

fn update_header_bars(widget: &gtk::Widget, framed: bool) {
    if let Some(bar) = widget.downcast_ref::<adw::HeaderBar>() {
        update_header_bar(bar, framed);
    }
    let mut child = widget.first_child();
    while let Some(widget) = child {
        update_header_bars(&widget, framed);
        child = widget.next_sibling();
    }
}

// While KWin draws its bar, a header bar shows neither window buttons nor the
// title KWin's bar already shows
fn update_header_bar(bar: &adw::HeaderBar, framed: bool) {
    bar.set_decoration_layout(framed.then_some(":"));
    let caption = bar
        .root()
        .and_downcast::<gtk::Window>()
        .filter(|_| framed)
        .and_then(|window| window.title());
    let repeats =
        caption.is_some() && bar.title_widget().is_none() && header_title(bar) == caption;
    // SAFETY: HID_TITLE only ever holds a bool
    unsafe {
        if repeats && bar.shows_title() {
            bar.set_show_title(false);
            bar.set_data(HID_TITLE, true);
        } else if !repeats && bar.steal_data::<bool>(HID_TITLE).is_some() {
            bar.set_show_title(true);
        }
    }
    // A title widget can hold more than the title (Preferences: search)
    if let Some(title_widget) = bar.title_widget() {
        fade_window_titles(&title_widget, caption.as_deref());
    }
}

fn fade_window_titles(widget: &gtk::Widget, caption: Option<&str>) {
    if let Some(title) = widget.downcast_ref::<adw::WindowTitle>() {
        let repeats = caption.is_some_and(|c| title.title() == c && title.subtitle().is_empty());
        title.set_opacity(if repeats { 0.0 } else { 1.0 });
    }
    let mut child = widget.first_child();
    while let Some(widget) = child {
        fade_window_titles(&widget, caption);
        child = widget.next_sibling();
    }
}

// The title libadwaita shows in a header bar without a title widget
fn header_title(bar: &adw::HeaderBar) -> Option<glib::GString> {
    if let Some(page) = bar
        .ancestor(adw::NavigationPage::static_type())
        .and_downcast::<adw::NavigationPage>()
    {
        return Some(page.title());
    }
    if let Some(dialog) = bar.ancestor(adw::Dialog::static_type()).and_downcast::<adw::Dialog>() {
        return Some(dialog.title());
    }
    bar.root().and_downcast::<gtk::Window>().and_then(|window| window.title())
}
