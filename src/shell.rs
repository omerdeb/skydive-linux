//! Windows over all others, through layer-shell. The library is opened by hand: without it the program still runs, on X11.
use crate::desktop::kwin::Frame;
use gtk::prelude::*;
use std::sync::OnceLock;

type Window = *mut gtk::ffi::GtkWindow;

#[derive(Clone, Copy)]
pub enum Keyboard {
    None = 0,
    /// It takes the keyboard to itself.
    Exclusive = 1,
    /// It has it like any window: a click elsewhere takes it away.
    OnDemand = 2,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Place {
    /// In the middle of the top, under the panels.
    Top,
    /// All of the screen, over the panels too.
    Whole,
}

struct Library(libloading::Library);

fn library() -> Option<&'static Library> {
    static LIBRARY: OnceLock<Option<Library>> = OnceLock::new();
    LIBRARY
        .get_or_init(|| unsafe {
            let library = libloading::Library::new(crate::runtime().join("libgtk-layer-shell.so.0")).or_else(|_| libloading::Library::new("libgtk-layer-shell.so.0")).ok()?;
            let is_supported = library.get::<unsafe extern "C" fn() -> i32>(b"gtk_layer_is_supported").ok()?() != 0;
            is_supported.then_some(Library(library))
        })
        .as_ref()
}

impl Library {
    unsafe fn call<A>(&self, name: &str, call: impl FnOnce(A))
    where
        A: Copy,
    {
        match self.0.get::<A>(name.as_bytes()) {
            Ok(symbol) => call(*symbol),
            Err(e) => eprintln!("layer-shell: {e}"),
        }
    }
}

fn raw(window: &gtk::Window) -> Window {
    window.as_ptr()
}

/// Before the window is shown for the first time.
pub fn prepare(window: &gtk::Window, name: &std::ffi::CStr, place: Place) {
    window.set_decorated(false);
    window.set_resizable(false);
    window.set_app_paintable(true);
    window.set_skip_taskbar_hint(true);
    window.set_skip_pager_hint(true);
    if let Some(screen) = gtk::prelude::WidgetExt::screen(window) {
        window.set_visual(screen.rgba_visual().as_ref());
    }
    let Some(library) = library() else {
        window.set_keep_above(true);
        window.set_type_hint(gdk::WindowTypeHint::Dock);
        return;
    };
    let w = raw(window);
    unsafe {
        library.call::<unsafe extern "C" fn(Window)>("gtk_layer_init_for_window", |f| f(w));
        library.call::<unsafe extern "C" fn(Window, *const std::ffi::c_char)>("gtk_layer_set_namespace", |f| f(w, name.as_ptr()));
        library.call::<unsafe extern "C" fn(Window, i32)>("gtk_layer_set_layer", |f| f(w, 3));
        library.call::<unsafe extern "C" fn(Window, i32)>("gtk_layer_set_exclusive_zone", |f| f(w, if place == Place::Whole { -1 } else { 0 }));
        // Left, right, top, bottom.
        library.call::<unsafe extern "C" fn(Window, i32, i32)>("gtk_layer_set_anchor", |f| {
            for edge in 0..4 {
                f(w, edge, (place == Place::Whole || edge == 2) as i32);
            }
        });
        if place == Place::Top {
            library.call::<unsafe extern "C" fn(Window, i32, i32)>("gtk_layer_set_margin", |f| f(w, 2, 4));
        }
    }
    set_keyboard(window, Keyboard::None);
}

pub fn set_keyboard(window: &gtk::Window, keyboard: Keyboard) {
    match library() {
        Some(library) => unsafe { library.call::<unsafe extern "C" fn(Window, i32)>("gtk_layer_set_keyboard_mode", |f| f(raw(window), keyboard as i32)) },
        None => window.set_accept_focus(!matches!(keyboard, Keyboard::None)),
    }
}

pub fn set_monitor(window: &gtk::Window, monitor: &gdk::Monitor, place: Place) {
    if let Some(library) = library() {
        unsafe { library.call::<unsafe extern "C" fn(Window, *mut gdk::ffi::GdkMonitor)>("gtk_layer_set_monitor", |f| f(raw(window), monitor.as_ptr())) };
        return;
    }
    let area = if place == Place::Whole { monitor.geometry() } else { monitor.workarea() };
    if place == Place::Whole {
        window.set_size_request(area.width(), area.height());
        window.move_(area.x(), area.y());
    } else {
        window.move_(area.x() + (area.width() - window.width_request()) / 2, area.y() + 4);
    }
}

/// The monitor a point is on, or else the main one.
pub fn monitor_at(point: Option<(f64, f64)>) -> Option<gdk::Monitor> {
    let display = gdk::Display::default()?;
    let all: Vec<_> = (0..display.n_monitors()).filter_map(|i| display.monitor(i)).collect();
    point
        .and_then(|(x, y)| all.iter().find(|m| frame_of(m).holds(x, y)).cloned())
        .or_else(|| display.primary_monitor())
        // A screen on its side is seldom where one works.
        .or_else(|| all.iter().max_by_key(|m| (m.geometry().width() >= m.geometry().height(), m.geometry().width() * m.geometry().height())).cloned())
}

pub fn frame_of(monitor: &gdk::Monitor) -> Frame {
    let g = monitor.geometry();
    Frame(g.x() as f64, g.y() as f64, g.width() as f64, g.height() as f64)
}
