//! Windows over all others, through layer-shell. X11 and GNOME have no such thing: there they are windows of X11 that stay above, which
//! GNOME shows too. The library is opened by hand, so that the program also runs without it.
use crate::desktop::kwin::Frame;
use gtk::prelude::*;
use std::{cell::RefCell, ffi::c_void, sync::OnceLock};
use wayland_client::{
    backend::{Backend, ObjectId},
    globals::{registry_queue_init, GlobalListContents},
    protocol::{
        wl_compositor::WlCompositor,
        wl_region::WlRegion,
        wl_registry,
        wl_surface::WlSurface,
    },
    Connection, Dispatch, EventQueue, Proxy, QueueHandle,
};
use wayland_protocols_plasma::blur::client::{
    org_kde_kwin_blur::OrgKdeKwinBlur,
    org_kde_kwin_blur_manager::OrgKdeKwinBlurManager,
};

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

/// Before GTK starts. A compositor without layers decides itself where a window goes; one of X11 may still say it.
pub fn choose_backend() {
    let is_unsaid = std::env::var_os("GDK_BACKEND").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_some() && std::env::var_os("DISPLAY").is_some();
    if is_unsaid && !crate::desktop::wlr::has_layers() {
        std::env::set_var("GDK_BACKEND", "x11");
    }
}

pub fn is_layered() -> bool {
    library().is_some()
}

/// Whether what is transparent in a window can be seen through. Without a compositor it would be black.
pub fn is_composited(window: &gtk::Window) -> bool {
    is_layered() || gtk::prelude::WidgetExt::screen(window).is_none_or(|s| s.is_composited())
}

/// From the points of the desktop to those of GTK, which are larger on an X11 screen with small pixels.
pub fn to_gtk((x, y): (f64, f64)) -> (f64, f64) {
    let scale = match gdk::Display::default().and_then(|d| d.monitor(0)) {
        Some(monitor) if !is_layered() && !crate::desktop::is_wayland() => monitor.scale_factor().max(1) as f64,
        _ => 1.0,
    };
    (x / scale, y / scale)
}

/// The number X11 knows a window by, and what time it is for X11: it gives the keyboard only to who asks with a time.
fn on_x11(window: &gtk::Window) -> Option<(u32, u32)> {
    let gdk_window = window.window()?;
    if !gdk_window.display().backend().is_x11() {
        return None;
    }
    unsafe {
        let library = libloading::os::unix::Library::this();
        let id = *library.get::<unsafe extern "C" fn(*mut gdk::ffi::GdkWindow) -> std::ffi::c_ulong>(b"gdk_x11_window_get_xid\0").ok()?;
        let time = *library.get::<unsafe extern "C" fn(*mut gdk::ffi::GdkWindow) -> u32>(b"gdk_x11_get_server_time\0").ok()?;
        Some((id(gdk_window.as_ptr()) as u32, time(gdk_window.as_ptr())))
    }
}

/// It is shown, and what is typed goes to it.
pub fn present(window: &gtk::Window) {
    window.show();
    match on_x11(window) {
        Some((id, time)) => {
            window.present_with_time(time);
            crate::desktop::x11::take_keyboard(id, time, false);
            // A window manager may not know the window yet, or give the keyboard only to who it wants.
            for (wait, by_force) in [(90, false), (220, true)] {
                let window = window.downgrade();
                glib::timeout_add_local_once(std::time::Duration::from_millis(wait), move || {
                    let waits = window.upgrade().filter(|w| w.is_visible() && w.accepts_focus() && !w.is_active());
                    if let Some((id, time)) = waits.as_ref().and_then(on_x11) {
                        crate::desktop::x11::take_keyboard(id, time, by_force);
                    }
                });
            }
        }
        None => window.present(),
    }
}

/// Gives the keyboard back. A layer only has to be told; a window of X11 has it until it is gone.
pub fn let_go(window: &gtk::Window, stays: bool) {
    set_keyboard(window, Keyboard::None);
    if !is_layered() && window.is_visible() {
        window.hide();
        if stays {
            window.show();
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
        window.stick();
        window.set_type_hint(gdk::WindowTypeHint::Utility);
        // Where it says, not where the window manager finds room.
        window.set_geometry_hints(None::<&gtk::Widget>, None, gdk::WindowHints::USER_POS);
        set_keyboard(window, Keyboard::None);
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
        None => {
            if !matches!(keyboard, Keyboard::None) && !window.accepts_focus() && window.is_visible() {
                // Until now the window manager did not know of it; it is told when it is shown again.
                window.hide();
            }
            window.set_accept_focus(!matches!(keyboard, Keyboard::None));
            window.set_focus_on_map(!matches!(keyboard, Keyboard::None));
            // Without the keyboard it is none of the window manager's business, like a tip or a notification: it stays above, a tiling
            // one does not move the others for it, and GNOME does not put its own question behind the window in front. From when it
            // is next shown.
            window.realize();
            if let Some(own) = window.window().filter(|w| w.display().backend().is_x11()) {
                own.set_override_redirect(matches!(keyboard, Keyboard::None));
            }
        }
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

type GetWlDisplay = unsafe extern "C" fn(*mut gdk::ffi::GdkDisplay) -> *mut c_void;
type GetWlSurface = unsafe extern "C" fn(*mut gdk::ffi::GdkWindow) -> *mut c_void;

struct GdkWayland {
    _library: libloading::os::unix::Library,
    get_display: GetWlDisplay,
    get_surface: GetWlSurface,
}

fn gdk_wayland() -> Option<&'static GdkWayland> {
    static SYMS: OnceLock<Option<GdkWayland>> = OnceLock::new();
    SYMS.get_or_init(|| unsafe {
        let library = libloading::os::unix::Library::this();
        let get_display = *library.get::<GetWlDisplay>(b"gdk_wayland_display_get_wl_display\0").ok()?;
        let get_surface = *library.get::<GetWlSurface>(b"gdk_wayland_window_get_wl_surface\0").ok()?;
        Some(GdkWayland { _library: library, get_display, get_surface })
    })
    .as_ref()
}

struct BlurState;

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for BlurState {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

wayland_client::delegate_noop!(BlurState: ignore WlCompositor);
wayland_client::delegate_noop!(BlurState: ignore WlRegion);
wayland_client::delegate_noop!(BlurState: ignore OrgKdeKwinBlurManager);
wayland_client::delegate_noop!(BlurState: ignore OrgKdeKwinBlur);

/// KWin background blur attached to the foreign GDK Wayland surface.
pub struct Blur {
    conn: Connection,
    q: QueueHandle<BlurState>,
    _queue: EventQueue<BlurState>,
    compositor: WlCompositor,
    manager: OrgKdeKwinBlurManager,
    active: RefCell<Option<(*mut c_void, OrgKdeKwinBlur)>>,
    last: RefCell<Option<(*mut c_void, Vec<(i32, i32, i32, i32, i32)>)>>,
}

impl Blur {
    pub fn new() -> Option<Self> {
        let display = gdk::Display::default()?;
        if !display.backend().is_wayland() {
            return None;
        }
        let syms = gdk_wayland()?;
        let raw_display = unsafe { (syms.get_display)(display.as_ptr()) };
        if raw_display.is_null() {
            return None;
        }
        let backend = unsafe { Backend::from_foreign_display(raw_display.cast()) };
        let conn = Connection::from_backend(backend);
        let (globals, queue) = registry_queue_init::<BlurState>(&conn).ok()?;
        let q = queue.handle();
        let compositor: WlCompositor = globals.bind(&q, 1..=6, ()).ok()?;
        let manager: OrgKdeKwinBlurManager = globals.bind(&q, 1..=1, ()).ok()?;
        Some(Self { conn, q, _queue: queue, compositor, manager, active: RefCell::new(None), last: RefCell::new(None) })
    }

    pub fn set(&self, window: &gtk::Window, regions: &[(cairo::RectangleInt, i32)]) {
        let Some(syms) = gdk_wayland() else { return };
        let Some(gdk_window) = window.window() else {
            self.clear();
            return;
        };
        let ptr = unsafe { (syms.get_surface)(gdk_window.as_ptr()) };
        if ptr.is_null() {
            self.clear();
            return;
        }
        let Ok(id) = (unsafe { ObjectId::from_ptr(WlSurface::interface(), ptr.cast()) }) else {
            self.clear();
            return;
        };
        let Ok(surface) = WlSurface::from_id(&self.conn, id) else {
            self.clear();
            return;
        };

        let key: Vec<(i32, i32, i32, i32, i32)> = regions
            .iter()
            .map(|(rect, radius)| (rect.x(), rect.y(), rect.width(), rect.height(), *radius))
            .collect();
        if self.last.borrow().as_ref().is_some_and(|(prev_ptr, prev_key)| *prev_ptr == ptr && *prev_key == key) {
            return;
        }

        // Recreate on every change: KWin 6 can keep the first region when reusing one blur object.
        if let Some((prev_ptr, old)) = self.active.borrow_mut().take() {
            if regions.is_empty() && prev_ptr == ptr {
                self.manager.unset(&surface);
            }
            old.release();
        }
        if regions.is_empty() {
            self.last.borrow_mut().take();
            surface.commit();
            let _ = self.conn.flush();
            return;
        }
        let blur = self.manager.create(&surface, &self.q, ());
        let wl_region = self.compositor.create_region(&self.q, ());
        for (rect, radius) in regions {
            for (rx, ry, rw, rh) in rounded_spans(rect.x(), rect.y(), rect.width(), rect.height(), *radius) {
                wl_region.add(rx, ry, rw, rh);
            }
        }
        blur.set_region(Some(&wl_region));
        blur.commit();
        wl_region.destroy();
        surface.commit();
        let _ = self.conn.flush();
        *self.active.borrow_mut() = Some((ptr, blur));
        *self.last.borrow_mut() = Some((ptr, key));
    }

    pub fn clear(&self) {
        self.last.borrow_mut().take();
        if let Some((_, old)) = self.active.borrow_mut().take() {
            old.release();
            let _ = self.conn.flush();
        }
    }
}

impl Drop for Blur {
    fn drop(&mut self) {
        self.clear();
    }
}

/// Horizontal pixel strips strictly inside a rounded rectangle so blur never bleeds outside corners.
pub(crate) fn rounded_spans(x: i32, y: i32, w: i32, h: i32, radius: i32) -> Vec<(i32, i32, i32, i32)> {
    if w <= 0 || h <= 0 {
        return Vec::new();
    }
    let r = radius.clamp(0, w.min(h) / 2);
    if r == 0 {
        return vec![(x, y, w, h)];
    }
    let mut spans = Vec::with_capacity((r as usize) * 2 + 1);
    let rf = r as f64;
    for dy in 0..r {
        let d = rf - (dy as f64 + 0.5);
        let inset = (rf - (rf * rf - d * d).max(0.0).sqrt()).ceil() as i32;
        let span = w - 2 * inset;
        if span > 0 {
            spans.push((x + inset, y + dy, span, 1));
        }
    }
    if h > 2 * r {
        spans.push((x, y + r, w, h - 2 * r));
    }
    for dy in (0..r).rev() {
        let d = rf - (dy as f64 + 0.5);
        let inset = (rf - (rf * rf - d * d).max(0.0).sqrt()).ceil() as i32;
        let span = w - 2 * inset;
        if span > 0 {
            spans.push((x + inset, y + h - 1 - dy, span, 1));
        }
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::rounded_spans;

    #[test]
    fn rounded_spans_empty_and_square() {
        assert!(rounded_spans(0, 0, 0, 10, 4).is_empty());
        assert!(rounded_spans(0, 0, 10, -1, 4).is_empty());
        assert_eq!(rounded_spans(5, 6, 40, 20, 0), vec![(5, 6, 40, 20)]);
    }

    #[test]
    fn rounded_spans_stays_inside_corners() {
        let (x, y, w, h, r) = (10, 20, 100, 44, 22);
        let spans = rounded_spans(x, y, w, h, r);
        assert_eq!(spans.len(), 44);
        assert!(spans[0].2 < w && spans[0].0 > x);
        assert_eq!(spans[0].2, spans[43].2);
        for (sx, sy, sw, sh) in spans {
            assert_eq!(sh, 1);
            assert!(sx >= x && sx + sw <= x + w);
            assert!(sy >= y && sy < y + h);
            let cy = if sy < y + r {
                (y + r) as f64 - (sy as f64 + 0.5)
            } else {
                (sy as f64 + 0.5) - (y + h - r) as f64
            };
            let cx_left = (x + r) as f64 - sx as f64;
            assert!(cx_left * cx_left + cy * cy <= (r as f64) * (r as f64) + 1e-6);
        }
    }

    #[test]
    fn rounded_spans_clamps_large_radius_and_has_middle() {
        let spans = rounded_spans(0, 0, 120, 50, 999);
        assert_eq!(spans.len(), 50);
        let with_mid = rounded_spans(0, 0, 120, 50, 10);
        assert_eq!(with_mid.len(), 21);
        assert_eq!(with_mid[10], (0, 10, 120, 30));
    }
}
