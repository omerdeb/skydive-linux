//! Its own arrow, which leaves the cloud, goes to where it acts and comes back; and a hand-drawn red mark around what the person is
//! shown or asked about. Nothing there takes the mouse.
use crate::{
    agent::Mark,
    desktop::kwin::Frame,
    shell::{self, Place},
};
use gtk::prelude::*;
use std::{
    cell::{Cell, RefCell},
    f64::consts::{FRAC_PI_2, PI},
    rc::Rc,
    time::Duration,
};

const RED: (f64, f64, f64) = (0xe5 as f64 / 255.0, 0x39 as f64 / 255.0, 0x35 as f64 / 255.0);

#[derive(Clone)]
pub struct Overlay(Rc<Inner>);

struct Inner {
    window: gtk::Window,
    screen: Cell<Frame>,
    mark: RefCell<Option<Mark>>,
    /// Where the arrow is now, on its way to the mark.
    arrow: Cell<Option<(f64, f64)>>,
    pointer: Option<gdk_pixbuf::Pixbuf>,
    /// The cloud: how far from the middle of the screen, and from its top.
    home: Cell<(f64, f64)>,
    /// It has finished, and is on its way there.
    returns: Cell<bool>,
    moves: Cell<bool>,
    hidden: Cell<bool>,
}

fn picture(bytes: &'static [u8]) -> Option<gdk_pixbuf::Pixbuf> {
    let loader = gdk_pixbuf::PixbufLoader::new();
    loader.write(bytes).ok()?;
    loader.close().ok()?;
    loader.pixbuf()
}

impl Overlay {
    pub fn new() -> Self {
        // On X11 no window manager has a say in it: it would leave room for the panels, or draw a frame.
        let window = gtk::Window::new(if shell::is_layered() { gtk::WindowType::Toplevel } else { gtk::WindowType::Popup });
        window.set_accept_focus(false);
        window.set_focus_on_map(false);
        shell::prepare(&window, c"skydive-linux-marks", Place::Whole);
        let let_through = |w: &gtk::Window| w.input_shape_combine_region(Some(&cairo::Region::create()));
        let_through(&window);
        window.connect_realize(let_through);
        window.connect_size_allocate(move |w, _| let_through(w));
        let inner = Rc::new(Inner {
            window: window.clone(),
            screen: Cell::default(),
            mark: RefCell::default(),
            arrow: Cell::new(None),
            pointer: picture(include_bytes!("../assets/pointer.png")),
            home: Cell::new((0.0, 34.0)),
            returns: Cell::new(false),
            moves: Cell::new(false),
            hidden: Cell::new(false),
        });
        let drawn = Rc::downgrade(&inner);
        window.connect_draw(move |_, c| {
            c.set_operator(cairo::Operator::Source);
            c.set_source_rgba(0.0, 0.0, 0.0, 0.0);
            let _ = c.paint();
            c.set_operator(cairo::Operator::Over);
            if let Some(inner) = drawn.upgrade().filter(|i| !i.hidden.get()) {
                let _ = inner.draw(c);
            }
            glib::Propagation::Stop
        });
        Self(inner)
    }

    pub fn show(&self, mark: Option<Mark>) {
        let inner = &self.0;
        let Some(mark) = mark else {
            if inner.arrow.get().is_none() {
                return inner.leave();
            }
            inner.returns.set(true);
            inner.mark.replace(Some(Mark { pointer: Some(inner.home()), ..Mark::default() }));
            return inner.go();
        };
        let mark = Mark {
            pointer: mark.pointer.map(shell::to_gtk),
            frame: mark.frame.map(|f| {
                let ((x, y), (w, h)) = (shell::to_gtk((f.0, f.1)), shell::to_gtk((f.2, f.3)));
                Frame(x, y, w, h)
            }),
            ..mark
        };
        inner.returns.set(false);
        let at = mark.pointer.or(mark.frame.map(|f| (f.0 + f.2 / 2.0, f.1 + f.3 / 2.0)));
        if let Some(monitor) = shell::monitor_at(at) {
            let screen = shell::frame_of(&monitor);
            if screen != inner.screen.get() {
                inner.screen.set(screen);
                inner.window.hide();
                shell::set_monitor(&inner.window, &monitor, Place::Whole);
                inner.arrow.set(None);
            }
        }
        if mark.pointer.is_none() {
            inner.arrow.set(None);
        } else if inner.arrow.get().is_none() {
            inner.arrow.set(Some(inner.home()));
        }
        inner.mark.replace(Some(mark));
        inner.window.show();
        inner.go();
    }

    /// Between two steps the arrow stays where it was.
    pub fn rest(&self) {
        if self.0.returns.get() {
            return;
        }
        let at = self.0.mark.borrow().as_ref().and_then(|m| m.pointer);
        match at {
            Some(at) => {
                self.0.mark.replace(Some(Mark { pointer: Some(at), ..Mark::default() }));
                self.0.redraw();
            }
            None => self.show(None),
        }
    }

    pub fn set_home(&self, home: (f64, f64)) {
        self.0.home.set(home);
    }

    /// The cloud: how far from the middle of its screen, and from the top.
    pub fn offset(&self) -> (f64, f64) {
        self.0.home.get()
    }

    /// Whether the arrow is out of the cloud.
    pub fn is_out(&self) -> bool {
        self.0.arrow.get().is_some() && !self.0.returns.get()
    }

    pub fn is_shown(&self) -> bool {
        self.0.window.is_visible()
    }

    /// It shows the person where to press, rather than where it does.
    pub fn is_guiding(&self) -> bool {
        self.0.mark.borrow().as_ref().is_some_and(|m| m.label.is_some())
    }

    /// Out of the picture the model gets.
    pub fn set_hidden(&self, hidden: bool) {
        self.0.hidden.set(hidden);
        self.0.redraw();
    }
}

impl Inner {
    fn home(&self) -> (f64, f64) {
        let (s, (x, y)) = (self.screen.get(), self.home.get());
        (s.0 + s.2 / 2.0 + x, s.1 + y)
    }

    fn leave(&self) {
        self.returns.set(false);
        self.mark.replace(None);
        self.arrow.set(None);
        self.window.hide();
    }

    /// Without a compositor what is not drawn would be black, so the window has just the shape of what is.
    fn redraw(&self) {
        let screen = self.screen.get();
        let shape = if shell::is_composited(&self.window) {
            None
        } else {
            let drawn = cairo::ImageSurface::create(cairo::Format::A1, screen.2.max(1.0) as i32, screen.3.max(1.0) as i32);
            drawn.ok().map(|drawn| {
                if !self.hidden.get() {
                    let _ = cairo::Context::new(&drawn).and_then(|c| self.draw(&c));
                }
                drawn.flush();
                unsafe { glib::translate::from_glib_full(gdk::ffi::gdk_cairo_region_create_from_surface(drawn.to_raw_none())) }
            })
        };
        self.window.shape_combine_region(shape.as_ref());
        self.window.queue_draw();
    }

    fn go(self: &Rc<Self>) {
        self.redraw();
        if !self.moves.replace(true) {
            let moving = self.clone();
            glib::timeout_add_local(Duration::from_millis(16), move || moving.step());
        }
    }

    /// Only while the arrow is on its way: the rest of the time nothing is drawn again.
    fn step(&self) -> glib::ControlFlow {
        let to = self.mark.borrow().as_ref().and_then(|m| m.pointer);
        let (Some(to), Some(at)) = (to, self.arrow.get()) else {
            self.moves.set(false);
            return glib::ControlFlow::Break;
        };
        let left = (to.0 - at.0, to.1 - at.1);
        let has_come = left.0.hypot(left.1) < 0.6;
        self.arrow.set(Some(if has_come { to } else { (at.0 + left.0 * 0.28, at.1 + left.1 * 0.28) }));
        self.redraw();
        // The last points of the way back are inside the cloud.
        if self.returns.get() && left.0.hypot(left.1) < 6.0 {
            self.leave();
            self.moves.set(false);
            return glib::ControlFlow::Break;
        }
        if has_come {
            self.moves.set(false);
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    }

    fn draw(&self, c: &cairo::Context) -> Result<(), cairo::Error> {
        let mark = self.mark.borrow();
        let Some(mark) = mark.as_ref() else { return Ok(()) };
        let screen = self.screen.get();
        if let Some(f) = mark.frame {
            let (x, y) = (f.0 - screen.0, f.1 - screen.1);
            let (_, pad_y) = sketch_padding(f.2, f.3);
            draw_sketch(c, x, y, f.2, f.3)?;
            if let Some(label) = mark.label.as_deref().filter(|l| !l.is_empty()) {
                c.select_font_face("Inter", cairo::FontSlant::Normal, cairo::FontWeight::Bold);
                c.set_font_size(14.0);
                let width = c.text_extents(label)?.x_advance() + 28.0;
                let left = (x + f.2 / 2.0 - width / 2.0).clamp(8.0, (screen.2 - width - 8.0).max(8.0));
                let top = if y + f.3 + pad_y + 48.0 < screen.3 {
                    y + f.3 + pad_y + 10.0
                } else {
                    (y - pad_y - 44.0).max(8.0)
                };
                c.set_source_rgba(8.0 / 255.0, 9.0 / 255.0, 12.0 / 255.0, 0.94);
                round(c, left, top, width, 34.0, 17.0);
                c.fill()?;
                c.set_source_rgb(1.0, 1.0, 1.0);
                c.move_to(left + 14.0, top + 22.0);
                c.show_text(label)?;
            }
        }
        if let Some((x, y)) = self.arrow.get() {
            let (px, py) = (x - screen.0, y - screen.1);
            if mark.picture == "click" {
                c.new_path();
                c.arc(px, py, 11.0, 0.0, 2.0 * PI);
                c.set_source_rgba(1.0, 1.0, 1.0, 0.28);
                c.set_line_width(4.0);
                c.stroke_preserve()?;
                c.set_source_rgba(RED.0, RED.1, RED.2, 0.78);
                c.set_line_width(2.4);
                c.stroke()?;
            }
            if let Some(pointer) = &self.pointer {
                // The tip of the arrow, in the picture (48pt @2x, tip at 16, 14).
                c.save()?;
                c.translate(px - 16.0, py - 14.0);
                c.scale(0.5, 0.5);
                c.set_source_pixbuf(pointer, 0.0, 0.0);
                c.paint()?;
                c.restore()?;
            }
        }
        Ok(())
    }
}

fn sketch_padding(w: f64, h: f64) -> (f64, f64) {
    ((w * 0.07).clamp(5.0, 12.0), (h * 0.14).clamp(5.0, 11.0))
}

/// Deterministic hand-drawn loop around a rectangle with a gentle overlap.
pub(crate) fn sketch_points(x: f64, y: f64, w: f64, h: f64) -> Vec<(f64, f64)> {
    let (pad_x, pad_y) = sketch_padding(w, h);
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let (rx, ry) = (w / 2.0 + pad_x, h / 2.0 + pad_y);
    let seed = (x * 0.13 + y * 0.29 + w * 0.07 + h * 0.19).sin() * 100.0;
    let ratio = (w / h.max(1.0)).max(h / w.max(1.0));
    let p = 2.3 + ((ratio - 2.0) / 2.0).clamp(0.0, 1.0) * 1.7;
    let amp = (w.min(h) / 40.0).clamp(0.45, 1.0);
    let steps = 72usize;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let u = i as f64 / steps as f64;
        let t = -0.35 + u * 2.0 * PI * 1.16;
        let (ct, st) = (t.cos(), t.sin());
        let bx = ct.signum() * ct.abs().powf(2.0 / p) * rx;
        let by = st.signum() * st.abs().powf(2.0 / p) * ry;
        let drift = (u - 0.5) * 2.4;
        let norm = bx.hypot(by).max(1.0);
        let wx = amp * (1.5 * (2.0 * t + seed).sin() + 0.8 * (3.0 * t - seed * 0.7).cos());
        let wy = amp * (1.4 * (2.0 * t - seed * 0.5).cos() + 0.7 * (5.0 * t + seed).sin());
        pts.push((cx + bx + bx / norm * drift + wx, cy + by + by / norm * drift + wy));
    }
    pts
}

fn trace_smooth(c: &cairo::Context, pts: &[(f64, f64)], dx: f64, dy: f64) {
    if pts.len() < 3 {
        return;
    }
    c.new_path();
    c.move_to(pts[0].0 + dx, pts[0].1 + dy);
    for i in 1..pts.len() - 1 {
        let (px, py) = (pts[i].0 + dx, pts[i].1 + dy);
        let (mx, my) = ((pts[i].0 + pts[i + 1].0) * 0.5 + dx, (pts[i].1 + pts[i + 1].1) * 0.5 + dy);
        // Quadratic curve to midpoint promoted to cubic Bezier.
        let (cx, cy) = match c.current_point() {
            Ok(curr) => curr,
            Err(_) => (px, py),
        };
        c.curve_to(
            cx + (2.0 / 3.0) * (px - cx),
            cy + (2.0 / 3.0) * (py - cy),
            mx + (2.0 / 3.0) * (px - mx),
            my + (2.0 / 3.0) * (py - my),
            mx,
            my,
        );
    }
    let last = pts[pts.len() - 1];
    c.line_to(last.0 + dx, last.1 + dy);
}

fn draw_sketch(c: &cairo::Context, x: f64, y: f64, w: f64, h: f64) -> Result<(), cairo::Error> {
    let pts = sketch_points(x, y, w, h);
    c.set_line_cap(cairo::LineCap::Round);
    c.set_line_join(cairo::LineJoin::Round);
    trace_smooth(c, &pts, 0.5, 1.2);
    c.set_source_rgba(0.0, 0.0, 0.0, 0.20);
    c.set_line_width(5.0);
    c.stroke()?;
    trace_smooth(c, &pts, 0.0, 0.0);
    c.set_source_rgba(RED.0, RED.1, RED.2, 0.95);
    c.set_line_width(3.2);
    c.stroke()
}

fn round(c: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    c.new_sub_path();
    c.arc(x + w - r, y + r, r, -FRAC_PI_2, 0.0);
    c.arc(x + w - r, y + h - r, r, 0.0, FRAC_PI_2);
    c.arc(x + r, y + h - r, r, FRAC_PI_2, PI);
    c.arc(x + r, y + r, r, PI, 3.0 * FRAC_PI_2);
    c.close_path();
}

#[cfg(test)]
mod tests {
    use super::sketch_points;

    #[test]
    fn sketch_points_is_deterministic_and_wraps_box() {
        let a = sketch_points(100.0, 200.0, 180.0, 44.0);
        let b = sketch_points(100.0, 200.0, 180.0, 44.0);
        assert_eq!(a.len(), 73);
        assert_eq!(a, b);
        let min_x = a.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
        let max_x = a.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
        let min_y = a.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
        let max_y = a.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
        assert!(min_x < 100.0 && max_x > 280.0);
        assert!(min_y < 200.0 && max_y > 244.0);
        assert!(a.iter().all(|(px, py)| px.is_finite() && py.is_finite()));
    }

    #[test]
    fn sketch_points_does_not_overlap_identical_endpoints() {
        let pts = sketch_points(20.0, 30.0, 60.0, 60.0);
        let (fx, fy) = pts[0];
        let (lx, ly) = pts[pts.len() - 1];
        assert!((lx - fx).hypot(ly - fy) > 1.0);
    }
}
