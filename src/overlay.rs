//! Where it acts: a line around what will be pressed, and its own arrow. Nothing there takes the mouse.
use crate::{
    agent::Mark,
    desktop::kwin::Frame,
    shell::{self, Place},
};
use gtk::prelude::*;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    f64::consts::{FRAC_PI_2, PI},
    rc::Rc,
    time::Duration,
};

const BLUE: (f64, f64, f64) = (0x3a as f64 / 255.0, 0x8b as f64 / 255.0, 1.0);

#[derive(Clone)]
pub struct Overlay(Rc<Inner>);

struct Inner {
    window: gtk::Window,
    screen: Cell<Frame>,
    mark: RefCell<Option<Mark>>,
    /// Where the arrow is now, on its way to the mark.
    arrow: Cell<Option<(f64, f64)>>,
    pictures: HashMap<&'static str, gdk_pixbuf::Pixbuf>,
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
        let window = gtk::Window::new(gtk::WindowType::Toplevel);
        window.set_accept_focus(false);
        window.set_focus_on_map(false);
        shell::prepare(&window, c"skydive-linux-marks", Place::Whole);
        let let_through = |w: &gtk::Window| w.input_shape_combine_region(Some(&cairo::Region::create()));
        window.connect_realize(let_through);
        window.connect_size_allocate(move |w, _| let_through(w));
        let pictures: [(&'static str, &'static [u8]); 4] = [
            ("idle", include_bytes!("../pointer/idle@2x.png")),
            ("moving", include_bytes!("../pointer/moving@2x.png")),
            ("click", include_bytes!("../pointer/click@2x.png")),
            ("typing", include_bytes!("../pointer/typing@2x.png")),
        ];
        let inner = Rc::new(Inner {
            window: window.clone(),
            screen: Cell::default(),
            mark: RefCell::default(),
            arrow: Cell::new(None),
            pictures: pictures.into_iter().filter_map(|(name, bytes)| Some((name, picture(bytes)?))).collect(),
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
            inner.mark.replace(None);
            inner.arrow.set(None);
            inner.window.hide();
            return;
        };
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
        if inner.arrow.get().is_none() {
            // It comes from the middle of the screen the first time.
            let s = inner.screen.get();
            inner.arrow.set(mark.pointer.map(|_| (s.0 + s.2 / 2.0, s.1 + s.3 / 2.0)));
        }
        inner.mark.replace(Some(mark));
        inner.window.show();
        inner.window.queue_draw();
        if !inner.moves.replace(true) {
            let moving = inner.clone();
            glib::timeout_add_local(Duration::from_millis(16), move || moving.step());
        }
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
        self.0.window.queue_draw();
    }
}

impl Inner {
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
        self.window.queue_draw();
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
            c.set_source_rgb(BLUE.0, BLUE.1, BLUE.2);
            c.set_line_width(3.0);
            round(c, x, y, f.2, f.3, 8.0);
            c.stroke()?;
            if let Some(label) = mark.label.as_deref().filter(|l| !l.is_empty()) {
                c.select_font_face("Inter", cairo::FontSlant::Normal, cairo::FontWeight::Bold);
                c.set_font_size(14.0);
                let width = c.text_extents(label)?.x_advance() + 28.0;
                let left = (x + f.2 / 2.0 - width / 2.0).clamp(8.0, (screen.2 - width - 8.0).max(8.0));
                let top = if y + f.3 + 48.0 < screen.3 { y + f.3 + 10.0 } else { (y - 44.0).max(8.0) };
                c.set_source_rgba(28.0 / 255.0, 28.0 / 255.0, 32.0 / 255.0, 0.96);
                round(c, left, top, width, 34.0, 17.0);
                c.fill()?;
                c.set_source_rgb(1.0, 1.0, 1.0);
                c.move_to(left + 14.0, top + 22.0);
                c.show_text(label)?;
            }
        }
        if let (Some((x, y)), Some(picture)) = (self.arrow.get(), self.pictures.get(mark.picture)) {
            // The tip of the arrow, in the picture.
            c.translate(x - screen.0 - 16.0, y - screen.1 - 14.0);
            c.scale(0.5, 0.5);
            c.set_source_pixbuf(picture, 0.0, 0.0);
            c.paint()?;
        }
        Ok(())
    }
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
