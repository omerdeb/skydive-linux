//! What the person sees, as in Versailles: the bar where one speaks or types, the pill that says what is being done, and the
//! answer. The pages in `ui/` only draw it; everything is decided here.
use crate::{
    agent::{self, AgentCommand, AgentEvent, AgentRuntime, Runs, Told, Word},
    config::{AgentMode, Config, Provider, SafetyMode, VoiceInputMode, PRESET_MODELS},
    chatgpt,
    desktop::{
        kwin::Cover,
        shortcuts::{ShortcutEvent, Shortcuts},
        DesktopController,
    },
    outside,
    overlay::Overlay,
    person::{self, Deed, Watch},
    secrets,
    shell::{self, Keyboard, Place},
    tray,
    tts::TtsPlayer,
    voice::{self, VoiceChunk, VoiceEvent},
};
use gtk::prelude::*;
use javascriptcore::ValueExt as _;
use serde_json::{json, Value};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::{Rc, Weak},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, RwLock,
    },
    time::{Duration, Instant},
};
use tokio::sync::{mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender}, oneshot};
use webkit2gtk::{SettingsExt, UserContentManager, UserContentManagerExt, WebView, WebViewExt};

/// It never changes size: only what is drawn inside does.
const PANEL: (i32, i32) = (720, 620);
/// The time a thing takes to leave (`panel.html`).
const LEAVING: u64 = 180;
/// Longer than this, the shortcut is held to speak; shorter, it opens the bar.
const HOLD: u64 = 280;
const TO_APPROVE: u32 = 60;

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Done,
    Listening,
    Thinking,
    Acting,
    Asking,
    Interrupted,
    Failed,
}

impl State {
    fn name(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Listening => "listening",
            Self::Thinking => "thinking",
            Self::Acting => "acting",
            Self::Asking => "asking",
            Self::Interrupted => "interrupted",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Waiting {
    Nothing,
    Approval,
    Answer,
}

struct Model {
    cfg: Config,
    dark: bool,
    run: u64,
    running: bool,
    waiting: Waiting,
    left: u32,
    pill: Option<(State, String, String)>,
    answer: Option<String>,
    bar: bool,
    status: String,
    listening: bool,
    voice: u64,
    stop_voice: Arc<AtomicBool>,
    drop_voice: Arc<AtomicBool>,
}

struct App {
    app: gtk::Application,
    window: gtk::Window,
    view: WebView,
    overlay: Overlay,
    settings: RefCell<Option<(gtk::Window, WebView)>>,
    model: RefCell<Model>,
    timers: RefCell<HashMap<&'static str, glib::SourceId>>,
    /// Of the shortcut: when it was last pressed, while it is held.
    held: Cell<Option<Instant>>,
    speaks_held: Cell<bool>,
    /// When the person last clicked on something of ours.
    own_click: Cell<Option<Instant>>,
    lets_through: Cell<bool>,
    hidden: Cell<bool>,
    places: RefCell<Vec<cairo::RectangleInt>>,
    commands: UnboundedSender<AgentCommand>,
    words: UnboundedSender<Word>,
    runs: Runs,
    desktop: DesktopController,
    watch: Watch,
    shortcuts: Option<Shortcuts>,
    refused_shortcut: RefCell<Option<String>>,
    /// The browser is open for the person to sign in.
    signing: RefCell<Option<tokio::task::AbortHandle>>,
    tts: TtsPlayer,
    voice_out: voice::Out,
    voice_work: std::sync::mpsc::Sender<VoiceChunk>,
    language: Arc<RwLock<String>>,
    rt: tokio::runtime::Handle,
}

/// Gives what comes through a channel to the program, in the thread that draws.
fn listen<T: 'static>(app: &Rc<App>, mut receiver: UnboundedReceiver<T>, work: impl Fn(&Rc<App>, T) + 'static) {
    let app: Weak<App> = Rc::downgrade(app);
    glib::MainContext::default().spawn_local(async move {
        while let Some(event) = receiver.recv().await {
            let Some(app) = app.upgrade() else { return };
            work(&app, event);
        }
    });
}

/// A page that may only talk to us: it loads nothing from anywhere.
fn page(html: &str) -> (WebView, UnboundedReceiver<Value>) {
    let (tell, told) = unbounded_channel();
    let content = UserContentManager::new();
    content.connect_script_message_received(Some("skydive"), move |_, result| {
        if let Some(message) = result.js_value().and_then(|v| serde_json::from_str(&v.to_str()).ok()) {
            let _ = tell.send(message);
        }
    });
    content.register_script_message_handler("skydive");
    let view = WebView::with_user_content_manager(&content);
    view.set_background_color(&gdk::RGBA::new(0.0, 0.0, 0.0, 0.0));
    if let Some(settings) = WebViewExt::settings(&view) {
        settings.set_enable_developer_extras(false);
        settings.set_enable_page_cache(false);
        settings.set_enable_webgl(false);
        settings.set_enable_media(false);
    }
    view.connect_context_menu(|_, _, _, _| true);
    view.load_html(html, None);
    (view, told)
}

fn run_script(view: &WebView, function: &str, value: &Value) {
    // What `</script>` or a line separator would mean in a page means nothing here: it is only a value.
    view.evaluate_javascript(&format!("window.{function}&&window.{function}({value})"), None, None, gio::Cancellable::NONE, |_| {});
}

pub fn open(gtk_app: &gtk::Application, demo: bool) {
    let cfg = Config::load();
    let (told_sender, told) = unbounded_channel::<Told>();
    let (words, words_receiver) = unbounded_channel::<Word>();
    let (commands, command_receiver) = unbounded_channel::<AgentCommand>();
    let (deed_sender, deeds) = unbounded_channel::<Deed>();
    let (cover_sender, covers) = unbounded_channel::<(Cover, oneshot::Sender<()>)>();
    let (voice_sender, voices) = unbounded_channel::<VoiceEvent>();
    let (key_sender, keys) = unbounded_channel::<ShortcutEvent>();
    let (tray_sender, tray_orders) = unbounded_channel::<tray::Order>();
    let (dark_sender, darks) = unbounded_channel::<bool>();

    let token_cfg = Arc::new(|token: String| {
        let mut cfg = Config::load();
        cfg.portal_restore_token = Some(token);
        let _ = cfg.save();
    });
    let desktop = DesktopController::new(cfg.portal_restore_token.clone(), token_cfg);
    if let Some(kwin) = desktop.kwin() {
        kwin.set_curtain(Arc::new(move |cover| {
            let (done, wait) = oneshot::channel();
            let _ = cover_sender.send((cover, done));
            wait
        }));
    }

    let runs = Runs::default();
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("threads");
    let rt = runtime.handle().clone();
    let agent = AgentRuntime::new(desktop.clone(), told_sender.clone(), words_receiver, runs.clone());
    std::thread::Builder::new().name("skydive-agent".into()).spawn(move || runtime.block_on(agent.serve(command_receiver))).expect("agent thread");

    let is_turkish = !cfg.language.eq_ignore_ascii_case("en");
    let icon = tray::icon();
    if !demo {
        rt.spawn(tray::run(is_turkish, icon, Arc::new(move |order| { let _ = tray_sender.send(order); })));
    }
    rt.spawn(crate::access::wake());
    rt.spawn(crate::theme::follow(move |dark| { let _ = dark_sender.send(dark); }));

    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_title("Skydive Linux");
    window.set_size_request(PANEL.0, PANEL.1);
    shell::prepare(&window, c"skydive-linux", Place::Top);
    let (view, messages) = page(&include_str!("../ui/panel.html").replace("@MARK@", include_str!("../assets/skydive-linux.svg")));
    window.add(&view);
    view.show();
    gtk_app.add_window(&window);

    let language = Arc::new(RwLock::new(cfg.language.clone()));
    let voice_out = voice::Out(Arc::new(move |event| { let _ = voice_sender.send(event); }));
    let app = Rc::new(App {
        app: gtk_app.clone(),
        overlay: Overlay::new(),
        settings: RefCell::default(),
        timers: RefCell::default(),
        held: Cell::default(),
        speaks_held: Cell::default(),
        own_click: Cell::default(),
        lets_through: Cell::default(),
        hidden: Cell::default(),
        places: RefCell::default(),
        commands,
        words,
        runs,
        desktop,
        watch: Watch::new(move |deed| { let _ = deed_sender.send(deed); }),
        shortcuts: (!demo).then(|| Shortcuts::spawn(key_sender, cfg.global_shortcut.clone())),
        refused_shortcut: RefCell::default(),
        signing: RefCell::default(),
        tts: TtsPlayer::new(),
        voice_work: voice::spawn_worker(voice_out.clone(), language.clone()),
        voice_out,
        language,
        rt,
        window,
        view,
        model: RefCell::new(Model {
            cfg,
            dark: true,
            run: 0,
            running: false,
            waiting: Waiting::Nothing,
            left: 0,
            pill: None,
            answer: None,
            bar: false,
            status: String::new(),
            listening: false,
            voice: 0,
            stop_voice: Arc::default(),
            drop_voice: Arc::default(),
        }),
    });
    CURRENT.set(Rc::downgrade(&app));
    app.connect_window();
    listen(&app, told, |app, (run, event)| app.told(run, event));
    listen(&app, deeds, |app, deed| app.did(deed));
    listen(&app, covers, |app, (cover, done)| app.cover(cover, done));
    listen(&app, voices, |app, event| app.heard(event));
    listen(&app, keys, |app, event| app.key(event));
    listen(&app, tray_orders, |app, order| app.tray(order));
    listen(&app, messages, |app, message| app.message(&message));
    listen(&app, darks, |app, dark| {
        app.model.borrow_mut().dark = dark;
        app.draw();
        app.draw_settings();
    });

    // It has no window most of the time.
    let hold = gtk_app.hold();
    let kept = app.clone();
    gtk_app.connect_shutdown(move |_| {
        let _ = (&hold, kept.watch.stop());
        kept.tts.stop();
    });

    if demo {
        let run = app.runs.next();
        app.begin(run);
        let screen = shell::monitor_at(None).map(|m| shell::frame_of(&m)).unwrap_or_default();
        agent::spawn_demo(told_sender, run, screen);
    } else {
        app.welcome();
    }
}

impl App {
    fn say(&self, turkish: &str, english: &str) -> String {
        if self.model.borrow().cfg.language.eq_ignore_ascii_case("en") { english } else { turkish }.to_owned()
    }

    /// One timer of each kind: a new one takes the place of the last.
    fn after(self: &Rc<Self>, name: &'static str, ms: u64, work: impl FnOnce(&Rc<App>) + 'static) {
        self.cancel(name);
        let app = Rc::downgrade(self);
        let timer = glib::timeout_add_local_once(Duration::from_millis(ms), move || {
            if let Some(app) = app.upgrade() {
                app.timers.borrow_mut().remove(name);
                work(&app);
            }
        });
        self.timers.borrow_mut().insert(name, timer);
    }

    fn cancel(&self, name: &str) {
        if let Some(timer) = self.timers.borrow_mut().remove(name) {
            timer.remove();
        }
    }

    // MARK: The window

    fn connect_window(self: &Rc<Self>) {
        let app = Rc::downgrade(self);
        self.window.connect_draw(move |_, c| {
            c.set_operator(cairo::Operator::Source);
            c.set_source_rgba(0.0, 0.0, 0.0, 0.0);
            let _ = c.paint();
            // Out of the picture the model gets: nothing more is drawn.
            if app.upgrade().is_some_and(|a| a.hidden.get()) { glib::Propagation::Stop } else { glib::Propagation::Proceed }
        });
        let app = Rc::downgrade(self);
        self.window.connect_size_allocate(move |_, _| {
            if let Some(app) = app.upgrade() {
                app.apply_region();
            }
        });
        let app = Rc::downgrade(self);
        self.view.connect_button_press_event(move |_, _| {
            if let Some(app) = app.upgrade() {
                app.own_click.set(Some(Instant::now()));
            }
            glib::Propagation::Proceed
        });
        let app = Rc::downgrade(self);
        self.window.connect_focus_out_event(move |_, _| {
            // A click elsewhere closes the bar.
            if let Some(app) = app.upgrade().filter(|a| a.model.borrow().bar) {
                app.after("focus", 60, |app| {
                    if !app.window.is_active() && app.model.borrow().waiting != Waiting::Answer {
                        app.close_bar();
                    }
                });
            }
            glib::Propagation::Proceed
        });
        let app = Rc::downgrade(self);
        self.window.connect_delete_event(move |_, _| {
            if let Some(app) = app.upgrade() {
                app.window.hide();
            }
            glib::Propagation::Stop
        });
    }

    fn is_shown(&self) -> bool {
        let m = self.model.borrow();
        m.bar || m.pill.is_some() || m.answer.is_some()
    }

    fn draw(self: &Rc<Self>) {
        let state = {
            let m = self.model.borrow();
            let (state, title, detail) = m.pill.as_ref().map(|(s, t, d)| (s.name(), t.as_str(), d.as_str())).unwrap_or_default();
            json!({
                "dark": match m.cfg.theme.as_str() { "light" => false, "dark" => true, _ => m.dark },
                "turkish": !m.cfg.language.eq_ignore_ascii_case("en"),
                "bar": m.bar, "status": m.status, "listening": m.listening,
                "pill": m.pill.is_some(), "state": state, "title": title, "detail": detail,
                "running": m.running, "left": m.left,
                "answer": m.answer,
            })
        };
        run_script(&self.view, "draw", &state);
        if self.is_shown() {
            self.cancel("leaving");
            if !self.window.is_visible() {
                self.window.show();
            }
        } else if self.window.is_visible() {
            shell::set_keyboard(&self.window, Keyboard::None);
            self.after("leaving", LEAVING, |app| app.window.hide());
        }
    }

    fn apply_region(&self) {
        // Nothing would mean everything.
        let region = if self.lets_through.get() { cairo::Region::create() } else { cairo::Region::create_rectangles(&self.places.borrow()) };
        self.window.input_shape_combine_region(Some(&region));
        self.window.queue_draw();
    }

    /// Lets the agent see and touch what is behind.
    fn cover(self: &Rc<Self>, cover: Cover, done: oneshot::Sender<()>) {
        self.hidden.set(cover == Cover::Hidden);
        self.lets_through.set(cover == Cover::Through);
        self.overlay.set_hidden(cover == Cover::Hidden);
        self.apply_region();
        let is_there = self.window.is_visible() || self.overlay.is_shown();
        if cover == Cover::Back || !is_there {
            let _ = done.send(());
            return;
        }
        // The next frame, and KWin's after it.
        glib::timeout_add_local_once(Duration::from_millis(45), move || { let _ = done.send(()); });
    }

    /// Where the person is, before anything is shown.
    fn go_to_person(&self) {
        if self.window.is_visible() {
            return;
        }
        let pointer = gdk::Display::default().and_then(|d| d.default_seat()).and_then(|s| s.pointer()).map(|p| {
            let (_, x, y) = p.position();
            (x as f64, y as f64)
        });
        // Wayland tells the place of the mouse only over our own windows: with KWin it is asked.
        let place = match self.desktop.kwin() {
            Some(kwin) => {
                let kwin = kwin.clone();
                let (done, wait) = std::sync::mpsc::channel();
                self.rt.spawn(async move {
                    let desktop = kwin.desktop().await.ok();
                    let _ = done.send(desktop.and_then(|d| d.screen().map(|s| (s.frame.0 + 1.0, s.frame.1 + 1.0))));
                });
                wait.recv_timeout(Duration::from_millis(150)).ok().flatten()
            }
            None => pointer,
        };
        if let Some(monitor) = shell::monitor_at(place) {
            shell::set_monitor(&self.window, &monitor, Place::Top);
        }
    }

    // MARK: The bar

    fn open_bar(self: &Rc<Self>) {
        self.go_to_person();
        self.cancel("pill");
        {
            let mut m = self.model.borrow_mut();
            m.bar = true;
            if !m.running {
                m.pill = None;
                m.answer = None;
            }
        }
        let status = self.say("Hazır. Konuşun veya yazın.", "Ready. Speak or type.");
        self.model.borrow_mut().status = status;
        // It has to take the keyboard to open; from then on, a click elsewhere takes it away.
        shell::set_keyboard(&self.window, Keyboard::Exclusive);
        self.draw();
        self.window.present();
        self.view.grab_focus();
        run_script(&self.view, "focusBar", &json!(null));
        self.after("keyboard", 250, |app| {
            if app.model.borrow().bar {
                shell::set_keyboard(&app.window, Keyboard::OnDemand);
            }
        });
    }

    fn close_bar(self: &Rc<Self>) {
        self.cancel("keyboard");
        self.end_voice();
        self.model.borrow_mut().bar = false;
        // At once: what is asked must not be typed into us.
        shell::set_keyboard(&self.window, Keyboard::None);
        self.draw();
        if let Some(kwin) = self.desktop.kwin().filter(|_| self.window.is_active()) {
            let kwin = kwin.clone();
            self.rt.spawn(async move { kwin.return_focus().await });
        }
    }

    // MARK: Voice

    fn start_voice(self: &Rc<Self>, held: bool) {
        self.end_voice();
        self.tts.stop();
        let status = self.say("Dinliyorum. Konuşun veya yazın.", "Listening. Speak or type.");
        let (id, stop, dropped, direct) = {
            let mut m = self.model.borrow_mut();
            m.voice += 1;
            m.stop_voice = Arc::default();
            m.drop_voice = Arc::default();
            m.listening = true;
            m.status = status;
            let direct = m.cfg.voice_input == VoiceInputMode::DirectAudio && m.cfg.model_supports_audio();
            (m.voice, m.stop_voice.clone(), m.drop_voice.clone(), direct)
        };
        self.speaks_held.set(held);
        voice::listen(id, self.voice_out.clone(), self.voice_work.clone(), stop, dropped, direct);
        if held {
            self.go_to_person();
            self.model.borrow_mut().answer = None;
            let title = self.say("Dinliyorum", "Listening");
            self.pill(State::Listening, title, String::new());
        } else {
            self.draw();
        }
    }

    /// What was being said is forgotten.
    fn end_voice(&self) {
        let mut m = self.model.borrow_mut();
        m.voice += 1;
        m.listening = false;
        m.drop_voice.store(true, Ordering::Relaxed);
        m.stop_voice.store(true, Ordering::Relaxed);
        self.speaks_held.set(false);
    }

    fn heard(self: &Rc<Self>, event: VoiceEvent) {
        let current = self.model.borrow().voice;
        match event {
            VoiceEvent::Level(id, level) if id == current => run_script(&self.view, "level", &json!(level)),
            VoiceEvent::Draft(id, text) if id == current => {
                let mut m = self.model.borrow_mut();
                match &mut m.pill {
                    Some((State::Listening, _, detail)) => *detail = text,
                    _ => m.status = text,
                }
                drop(m);
                self.draw();
            }
            VoiceEvent::Finishing(id) if id == current => {
                let text = self.say("Yazıya dökülüyor…", "Writing it down…");
                self.model.borrow_mut().listening = false;
                if self.speaks_held.get() {
                    self.pill(State::Thinking, text, String::new());
                } else {
                    self.model.borrow_mut().status = text;
                    self.draw();
                }
            }
            VoiceEvent::Done { id, transcript, wav_bytes } if id == current => {
                let held = self.speaks_held.replace(false);
                self.model.borrow_mut().listening = false;
                let direct = {
                    let m = self.model.borrow();
                    m.cfg.voice_input == VoiceInputMode::DirectAudio && m.cfg.model_supports_audio() && !wav_bytes.is_empty()
                };
                match transcript {
                    _ if direct => self.ask(String::new(), Some(wav_bytes)),
                    Ok(text) if !text.trim().is_empty() => self.submit(text),
                    other => {
                        let title = self.say("Duyamadım", "I did not hear you");
                        let detail = other.err().unwrap_or_default();
                        if held {
                            self.pill(State::Failed, title, detail);
                            self.hide_pill_after(4000);
                        } else {
                            self.model.borrow_mut().status = if detail.is_empty() { title } else { detail };
                            self.draw();
                        }
                    }
                }
            }
            _ => {}
        }
    }

    // MARK: Requests

    fn submit(self: &Rc<Self>, text: String) {
        let text = text.trim().to_owned();
        if text.is_empty() {
            return;
        }
        if self.model.borrow().waiting == Waiting::Answer {
            self.model.borrow_mut().waiting = Waiting::Nothing;
            self.model.borrow_mut().answer = None;
            self.close_bar();
            let _ = self.words.send(Word::Answer(text));
            return;
        }
        self.ask(text, None);
    }

    fn ask(self: &Rc<Self>, prompt: String, audio_wav: Option<Vec<u8>>) {
        self.close_bar();
        let run = self.runs.next();
        self.begin(run);
        let cfg = Box::new(self.model.borrow().cfg.clone());
        let _ = self.commands.send(AgentCommand::Start { run, prompt, audio_wav, cfg });
    }

    fn begin(self: &Rc<Self>, run: u64) {
        self.go_to_person();
        self.tts.stop();
        self.cancel("answer");
        self.cancel("guide");
        self.overlay.show(None);
        {
            let mut m = self.model.borrow_mut();
            m.run = run;
            m.running = true;
            m.waiting = Waiting::Nothing;
            m.answer = None;
        }
        self.watch.start();
        if let Some(shortcuts) = self.shortcuts.as_ref().filter(|_| !person::is_seen()) {
            shortcuts.take_escape(true);
        }
        let title = self.say("Düşünüyorum", "Thinking");
        self.pill(State::Thinking, title, String::new());
    }

    /// Whatever the end was.
    fn end(self: &Rc<Self>, keeps_mark: bool) {
        self.watch.stop();
        if let Some(shortcuts) = &self.shortcuts {
            shortcuts.take_escape(false);
        }
        self.cancel("approval");
        self.cancel("guide");
        if !keeps_mark {
            self.overlay.show(None);
        }
        self.overlay.set_hidden(false);
        self.hidden.set(false);
        self.lets_through.set(false);
        self.apply_region();
        let mut m = self.model.borrow_mut();
        m.running = false;
        m.waiting = Waiting::Nothing;
    }

    fn interrupt(self: &Rc<Self>, by: &str) {
        self.runs.next();
        self.end_voice();
        self.tts.stop();
        let had_bar = self.model.borrow().bar;
        self.end(false);
        if had_bar {
            self.close_bar();
        }
        self.model.borrow_mut().answer = None;
        let title = self.say("Durduruldu", "Interrupted");
        self.pill(State::Interrupted, title, by.to_owned());
        self.hide_pill_after(3000);
    }

    fn pill(self: &Rc<Self>, state: State, title: String, detail: String) {
        self.cancel("pill");
        self.model.borrow_mut().pill = Some((state, title, detail));
        self.draw();
    }

    fn hide_pill_after(self: &Rc<Self>, ms: u64) {
        self.after("pill", ms, |app| {
            app.model.borrow_mut().pill = None;
            app.draw();
        });
    }

    fn told(self: &Rc<Self>, run: u64, event: AgentEvent) {
        if let AgentEvent::Connected = event {
            self.draw_settings();
            return;
        }
        // Of one that was stopped.
        if run != self.model.borrow().run || !self.model.borrow().running {
            return;
        }
        match event {
            AgentEvent::Connected => {}
            AgentEvent::Thinking => {
                // What it shows the person stays until they have seen it.
                if !self.overlay.is_guiding() {
                    self.overlay.show(None);
                }
                let title = self.say("Düşünüyorum", "Thinking");
                self.pill(State::Thinking, title, String::new());
            }
            AgentEvent::Doing { title, dry } => {
                let detail = if dry { self.say("Önizleme: hiçbir şey yapılmıyor", "Preview: nothing is done") } else { String::new() };
                self.pill(State::Acting, title, detail);
            }
            AgentEvent::Mark(mark) => {
                let shows = self.model.borrow().cfg.show_marks || mark.as_ref().is_some_and(|m| m.label.is_some());
                self.overlay.show(mark.filter(|_| shows));
            }
            AgentEvent::NeedApproval { summary, reason } => {
                {
                    let mut m = self.model.borrow_mut();
                    m.waiting = Waiting::Approval;
                    m.left = TO_APPROVE;
                }
                self.pill(State::Asking, summary, reason);
                self.count_down();
            }
            AgentEvent::NeedAnswer { question } => {
                self.overlay.show(None);
                {
                    let mut m = self.model.borrow_mut();
                    m.waiting = Waiting::Answer;
                    m.answer = Some(question.clone());
                    m.pill = None;
                }
                self.speak(&question);
                self.open_bar();
                let status = self.say("Yanıtınızı yazın veya söyleyin.", "Type or say your answer.");
                self.model.borrow_mut().status = status;
                self.draw();
            }
            AgentEvent::Reply { text } => {
                self.speak(&text);
                let ms = 7000 + 55 * text.chars().count().min(1000) as u64;
                self.model.borrow_mut().answer = Some(text);
                self.after("answer", ms, |app| {
                    app.model.borrow_mut().answer = None;
                    app.draw();
                });
            }
            AgentEvent::Failed { message } => {
                self.end(false);
                let title = self.say("Olmadı", "It did not work");
                self.pill(State::Failed, title, message);
                self.hide_pill_after(9000);
            }
            AgentEvent::Done { summary } => {
                let guides = self.overlay.is_guiding();
                self.end(guides);
                if guides {
                    self.after("guide", 12_000, |app| app.overlay.show(None));
                }
                if self.model.borrow().answer.is_some() {
                    self.cancel("pill");
                    self.model.borrow_mut().pill = None;
                    self.draw();
                } else {
                    self.pill(State::Done, summary, String::new());
                    self.hide_pill_after(2600);
                }
            }
        }
    }

    fn speak(&self, text: &str) {
        let m = self.model.borrow();
        if m.cfg.voice_reply {
            self.tts.speak(text, &m.cfg.language);
        }
    }

    /// Nobody there is a no.
    fn count_down(self: &Rc<Self>) {
        self.after("approval", 1000, |app| {
            let left = {
                let mut m = app.model.borrow_mut();
                if m.waiting != Waiting::Approval {
                    return;
                }
                m.left -= 1;
                m.left
            };
            if left == 0 {
                app.approve(false);
            } else {
                app.draw();
                app.count_down();
            }
        });
    }

    fn approve(self: &Rc<Self>, yes: bool) {
        if self.model.borrow().waiting != Waiting::Approval {
            return;
        }
        self.model.borrow_mut().waiting = Waiting::Nothing;
        self.cancel("approval");
        let _ = self.words.send(Word::Approve(yes));
        let title = self.say("Düşünüyorum", "Thinking");
        self.pill(State::Thinking, title, String::new());
    }

    // MARK: The person

    fn did(self: &Rc<Self>, deed: Deed) {
        if !self.model.borrow().running {
            return;
        }
        let is_waiting = self.model.borrow().waiting != Waiting::Nothing;
        match deed {
            Deed::Escape => self.interrupt("Esc"),
            _ if is_waiting => {}
            Deed::Key => {
                let by = self.say("Klavyeyi kullandınız", "You used the keyboard");
                self.interrupt(&by);
            }
            // Our own buttons are told of it a little later.
            Deed::Click => self.after("click", 90, |app| {
                let is_own = app.own_click.get().is_some_and(|t| t.elapsed() < Duration::from_millis(400));
                if !is_own && app.model.borrow().running && app.model.borrow().waiting == Waiting::Nothing {
                    let by = app.say("Fareyi kullandınız", "You used the mouse");
                    app.interrupt(&by);
                }
            }),
        }
    }

    fn key(self: &Rc<Self>, event: ShortcutEvent) {
        match event {
            ShortcutEvent::Escape => self.did(Deed::Escape),
            ShortcutEvent::Refused(why) => {
                eprintln!("{why}");
                self.refused_shortcut.replace(Some(why.clone()));
                self.draw_settings();
                let title = self.say("Kısayol", "Shortcut");
                self.pill(State::Failed, title, why);
                self.hide_pill_after(8000);
            }
            ShortcutEvent::Pressed => {
                // A key that is held is pressed again and again.
                let is_repeat = self.held.get().is_some_and(|t| t.elapsed() < Duration::from_millis(700));
                self.held.set(Some(Instant::now()));
                if is_repeat {
                    return;
                }
                let (running, bar) = (self.model.borrow().running, self.model.borrow().bar);
                if running {
                    let by = self.say("Kısayol", "Shortcut");
                    self.interrupt(&by);
                } else if bar {
                    self.close_bar();
                } else {
                    self.after("hold", HOLD, |app| app.start_voice(true));
                }
            }
            ShortcutEvent::Released => {
                self.held.set(None);
                let was_short = self.timers.borrow().contains_key("hold");
                self.cancel("hold");
                if was_short {
                    self.open_bar();
                } else if self.speaks_held.get() {
                    self.model.borrow().stop_voice.store(true, Ordering::Relaxed);
                }
            }
        }
    }

    fn tray(self: &Rc<Self>, order: tray::Order) {
        match order {
            tray::Order::Talk => self.open_bar(),
            tray::Order::Settings => self.open_settings(None),
            tray::Order::Stop if self.model.borrow().running => self.interrupt(""),
            tray::Order::Stop => self.tts.stop(),
            tray::Order::Quit => self.quit(),
        }
    }

    pub fn quit(&self) {
        self.runs.next();
        self.end_voice();
        self.app.quit();
    }

    fn message(self: &Rc<Self>, message: &Value) {
        match message["type"].as_str().unwrap_or("") {
            "ready" => self.draw(),
            "places" => {
                let number = |v: &Value| v.as_f64().unwrap_or(0.0).round() as i32;
                let places = message["places"].as_array().into_iter().flatten().map(|p| cairo::RectangleInt::new(number(&p[0]), number(&p[1]), number(&p[2]), number(&p[3])));
                self.places.replace(places.collect());
                self.apply_region();
            }
            "submit" => self.submit(message["text"].as_str().unwrap_or("").to_owned()),
            "typed" if self.model.borrow().listening => {
                self.end_voice();
                self.model.borrow_mut().status.clear();
                self.draw();
            }
            "speak" => {
                if self.model.borrow().listening {
                    self.model.borrow().stop_voice.store(true, Ordering::Relaxed);
                } else {
                    self.start_voice(false);
                }
            }
            "close_bar" => {
                if self.model.borrow().waiting == Waiting::Answer {
                    self.interrupt("");
                } else {
                    self.close_bar();
                }
            }
            "stop" => {
                if self.model.borrow().running {
                    self.interrupt("");
                } else {
                    self.end_voice();
                    self.cancel("pill");
                    self.model.borrow_mut().pill = None;
                    self.draw();
                }
            }
            "approve" => self.approve(true),
            "deny" => self.approve(false),
            // It is being read.
            "reading" => self.cancel("answer"),
            "close_answer" => {
                self.cancel("answer");
                if self.overlay.is_guiding() && !self.model.borrow().running {
                    self.overlay.show(None);
                }
                self.tts.stop();
                self.model.borrow_mut().answer = None;
                self.draw();
            }
            _ => {}
        }
    }

    // MARK: Settings

    /// The first time, there is nobody to think yet.
    fn welcome(self: &Rc<Self>) {
        let provider = self.model.borrow().cfg.provider;
        if std::env::args().any(|a| a == "--settings") {
            self.open_settings(None);
        }
        let app = Rc::downgrade(self);
        let (done, wait) = oneshot::channel();
        self.rt.spawn(async move {
            secrets::load(provider.id()).await;
            let _ = done.send(());
        });
        glib::MainContext::default().spawn_local(async move {
            let _ = wait.await;
            let Some(app) = app.upgrade() else { return };
            let is_ready = app.model.borrow().cfg.is_ready();
            if !is_ready {
                app.open_settings(Some("provider"));
            } else {
                app.draw_settings();
            }
        });
    }

    pub fn open_settings(self: &Rc<Self>, section: Option<&str>) {
        if let Some((window, view)) = self.settings.borrow().as_ref() {
            window.present();
            if let Some(section) = section {
                run_script(view, "go", &json!(section));
            }
            return;
        }
        self.load_models();
        let window = gtk::Window::new(gtk::WindowType::Toplevel);
        window.set_title(&self.say("Skydive Linux Ayarları", "Skydive Linux Settings"));
        // The page has its own title; with one of ours, though empty, the system adds none, and the edges still resize it.
        let title = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        title.show();
        window.set_titlebar(Some(&title));
        window.set_default_size(860, 640);
        window.set_size_request(640, 460);
        if let Some(screen) = gtk::prelude::WidgetExt::screen(&window) {
            window.set_visual(screen.rgba_visual().as_ref());
        }
        let look = gtk::CssProvider::new();
        let _ = look.load_from_data(b"window.skydive { background: transparent; } window.skydive decoration { background: transparent; border: 0; border-radius: 14px; }");
        window.style_context().add_class("skydive");
        if let Some(screen) = gtk::prelude::WidgetExt::screen(&window) {
            gtk::StyleContext::add_provider_for_screen(&screen, &look, gtk::STYLE_PROVIDER_PRIORITY_USER);
        }
        let (view, messages) = page(include_str!("../ui/settings.html"));
        window.add(&view);
        self.app.add_window(&window);
        listen(self, messages, |app, message| app.set(&message));
        let app = Rc::downgrade(self);
        window.connect_destroy(move |_| {
            if let Some(app) = app.upgrade() {
                app.settings.replace(None);
            }
        });
        let first = section.unwrap_or("provider").to_owned();
        self.settings.replace(Some((window.clone(), view)));
        window.show_all();
        window.present();
        self.after("section", 400, move |app| {
            if let Some((_, view)) = app.settings.borrow().as_ref() {
                run_script(view, "go", &json!(first));
            }
        });
    }

    fn draw_settings(&self) {
        let Some((_, view)) = &*self.settings.borrow() else { return };
        let m = self.model.borrow();
        let c = &m.cfg;
        let of_plan = chatgpt::models();
        let mut presets: Vec<_> = PRESET_MODELS
            .iter()
            .filter(|p| p.provider != Provider::ChatGpt || of_plan.is_empty())
            .map(|p| json!({"id": p.id, "label": p.label, "provider": p.provider.id()}))
            .collect();
        presets.extend(of_plan.iter().map(|(id, label)| json!({"id": id, "label": label, "provider": chatgpt::SLOT})));
        let of_program = outside::models(c.provider);
        presets.extend(of_program.iter().map(|(id, label)| json!({"id": id, "label": label, "provider": c.provider.id()})));
        let (signed_in, email) = chatgpt::who();
        let program = outside::program(c);
        let providers: Vec<_> = Provider::all().iter().map(|p| json!({"id": p.id(), "label": p.label(), "needsKey": p.env_key_name().is_some(), "isPlan": p.is_plan()})).collect();
        let state = json!({
            "dark": match c.theme.as_str() { "light" => false, "dark" => true, _ => m.dark },
            "turkish": !c.language.eq_ignore_ascii_case("en"),
            "providers": providers, "presets": presets,
            "provider": c.provider.id(), "model": c.wire_model(), "api_base": c.api_base, "default_base": Config { api_base: String::new(), ..c.clone() }.effective_api_base(),
            "has_key": c.resolve_api_key().is_some(),
            "plan": {"in": signed_in, "email": email, "waits": self.signing.borrow().is_some()},
            "program": program.map(|p| json!({"name": p.run.first(), "sign_in": p.sign_in, "is_there": outside::is_installed(c), "command": c.agent_command})),
            "mode": c.mode, "safety": c.safety, "voice_input": c.voice_input, "hears": c.model_supports_audio(),
            "voice_reply": c.voice_reply, "language": c.language, "max_steps": c.max_steps,
            "shortcut": c.global_shortcut, "refused": *self.refused_shortcut.borrow(),
            "theme": c.theme, "show_marks": c.show_marks,
            "way": self.desktop.name(), "connected": self.desktop.is_connected(), "sees_person": person::is_seen(),
            "has_voice": voice::path().is_file(), "has_microphone": glib::find_program_in_path("parec").is_some(),
            "autostart": autostart().is_some_and(|f| f.exists()), "version": env!("CARGO_PKG_VERSION"),
            "myself": std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default(),
        });
        run_script(view, "draw", &state);
    }

    fn notice(&self, about: &str, good: bool, text: &str) {
        if let Some((_, view)) = &*self.settings.borrow() {
            run_script(view, "notice", &json!({"about": about, "good": good, "text": text}));
        }
    }

    fn set(self: &Rc<Self>, message: &Value) {
        let text = message["value"].as_str().unwrap_or("").trim().to_owned();
        let on = message["value"].as_bool().unwrap_or(false);
        let kind = message["type"].as_str().unwrap_or("");
        match kind {
            "ready" => return self.draw_settings(),
            "close" => {
                let window = self.settings.borrow().as_ref().map(|s| s.0.clone());
                if let Some(window) = window {
                    window.close();
                }
                return;
            }
            "drag" => {
                if let Some((window, _)) = &*self.settings.borrow() {
                    let at = |i: usize| message["at"][i].as_f64().unwrap_or(0.0) as i32;
                    window.begin_move_drag(1, at(0), at(1), gtk::current_event_time());
                }
                return;
            }
            "connect" => return drop(self.commands.send(AgentCommand::Connect)),
            "reset" => {
                self.model.borrow_mut().cfg.portal_restore_token = None;
                let _ = self.commands.send(AgentCommand::Reset);
            }
            "forget" => {
                let _ = self.commands.send(AgentCommand::ClearHistory);
                let done = self.say("Konuşma geçmişi silindi.", "The conversation was forgotten.");
                return self.notice("forget", true, &done);
            }
            "quit" => return self.quit(),
            "key" => return self.save_key(text),
            "test" => return self.test(),
            "sign_in" => return self.sign_in(on),
            "sign_out" => return self.sign_out(),
            "usage" => return drop(crate::desktop::browse("https://chatgpt.com/settings/usage")),
            "stay_out" => {
                if let Some(attempt) = self.signing.take() {
                    attempt.abort();
                }
                return self.draw_settings();
            }
            "autostart" => {
                if let Err(e) = set_autostart(on) {
                    self.notice("autostart", false, &e);
                }
            }
            _ => {}
        }
        {
            let mut m = self.model.borrow_mut();
            let c = &mut m.cfg;
            let from_json = |v: &Value| v.clone();
            match kind {
                "provider" => {
                    if let Some(provider) = Provider::from_id(&text).filter(|p| *p != c.provider) {
                        c.provider = provider;
                        c.api_base.clear();
                        c.api_key_override = None;
                        c.model = PRESET_MODELS.iter().find(|p| p.provider == provider).map_or(String::new(), |p| p.id.into());
                    }
                }
                "model" => c.model = text.clone(),
                "api_base" => c.api_base = text.clone(),
                "agent_command" => c.agent_command = text.clone(),
                "mode" => c.mode = serde_json::from_value(from_json(&message["value"])).unwrap_or(AgentMode::Act),
                "safety" => c.safety = serde_json::from_value(from_json(&message["value"])).unwrap_or(SafetyMode::AskRisky),
                "voice_input" => c.voice_input = serde_json::from_value(from_json(&message["value"])).unwrap_or(VoiceInputMode::LocalWhisper),
                "voice_reply" => c.voice_reply = on,
                "show_marks" => c.show_marks = on,
                "theme" => c.theme = text.clone(),
                "max_steps" => c.max_steps = message["value"].as_u64().unwrap_or(25).clamp(1, 100) as usize,
                "language" => {
                    c.language = text.clone();
                    if let Ok(mut language) = self.language.write() {
                        *language = text.clone();
                    }
                }
                "shortcut" if crate::desktop::shortcuts::qt_key(&text).is_some() => {
                    c.global_shortcut = text.clone();
                    self.refused_shortcut.replace(None);
                    if let Some(shortcuts) = &self.shortcuts {
                        shortcuts.set(&text);
                    }
                }
                _ => {}
            }
        }
        let saved = self.model.borrow().cfg.save();
        if let Err(e) = saved {
            self.notice("save", false, &e);
        }
        if kind == "provider" {
            // It may already have a key in the keyring.
            let provider = self.model.borrow().cfg.provider;
            self.later(async move { secrets::load(provider.id()).await }, |app, ()| {
                app.draw_settings();
                app.load_models();
            });
        }
        self.draw_settings();
        self.draw();
    }

    /// Out of the thread that draws, and back.
    fn later<T: Send + 'static>(self: &Rc<Self>, work: impl std::future::Future<Output = T> + Send + 'static, then: impl FnOnce(&Rc<App>, T) + 'static) {
        let app = Rc::downgrade(self);
        let (done, wait) = oneshot::channel();
        self.rt.spawn(async move { drop(done.send(work.await)) });
        glib::MainContext::default().spawn_local(async move {
            if let (Ok(result), Some(app)) = (wait.await, app.upgrade()) {
                then(&app, result);
            }
        });
    }

    /// The models of the account that is signed in.
    fn load_models(self: &Rc<Self>) {
        if self.model.borrow().cfg.provider != Provider::ChatGpt || !chatgpt::who().0 || !chatgpt::models().is_empty() {
            return;
        }
        self.later(chatgpt_plan(|plan| async move { plan.load_models().await }), |app, loaded| {
            if let Err(e) = loaded {
                app.notice("key", false, &e);
            }
            // The one that was chosen may not be in this plan.
            let models = chatgpt::models();
            let chosen = app.model.borrow().cfg.wire_model();
            if !models.is_empty() && !models.iter().any(|m| m.0 == chosen) {
                let quick = models.iter().find(|m| m.0.contains("luna")).unwrap_or(&models[0]);
                app.model.borrow_mut().cfg.model = quick.0.clone();
                let _ = app.model.borrow().cfg.save();
            }
            app.draw_settings();
        });
    }

    /// The person signs in and agrees in the browser; nothing of it is seen here.
    fn sign_in(self: &Rc<Self>, other_account: bool) {
        let attempt = self.rt.spawn(chatgpt_plan(move |plan| async move { plan.sign_in(other_account, crate::desktop::browse).await }));
        if let Some(before) = self.signing.replace(Some(attempt.abort_handle())) {
            before.abort();
        }
        let waiting = self.say("Tarayıcıda onaylamanız bekleniyor…", "Waiting for you to agree in the browser…");
        self.notice("key", true, &waiting);
        self.draw_settings();
        self.later(attempt, |app, ended| {
            // Given up, or begun again.
            let Ok(ended) = ended else { return };
            app.signing.replace(None);
            match ended {
                Ok(_) => {
                    let text = app.say("İstekler artık ChatGPT planınızdan harcanır.", "Requests now use your ChatGPT plan.");
                    app.notice("key", true, &text);
                    app.load_models();
                }
                Err(e) => app.notice("key", false, &e),
            }
            app.draw_settings();
            if let Some((window, _)) = &*app.settings.borrow() {
                window.present();
            }
        });
    }

    fn sign_out(self: &Rc<Self>) {
        self.later(chatgpt_plan(|plan| async move { plan.sign_out().await }), |app, out| {
            match out {
                Ok(true) => app.notice("key", true, &app.say("Çıkış yapıldı.", "Signed out.")),
                Ok(false) => app.notice("key", false, &app.say("Çıkış yapıldı ama OpenAI onaylamadı. ChatGPT ayarlarından da kaldırabilirsiniz.", "Signed out here, but OpenAI did not confirm it. You can also remove it in the ChatGPT settings.")),
                Err(e) => app.notice("key", false, &e),
            }
            app.draw_settings();
        });
    }

    fn save_key(self: &Rc<Self>, key: String) {
        if key.is_empty() {
            return self.test();
        }
        let provider = self.model.borrow().cfg.provider;
        let kept = key.clone();
        self.later(async move { secrets::save(provider.id(), provider.label(), &key).await }, move |app, saved| {
            let mut m = app.model.borrow_mut();
            // Without a keyring it is kept in the file of the settings, which only this person can read.
            m.cfg.api_key_override = saved.is_err().then_some(kept);
            let stored = m.cfg.save();
            drop(m);
            if let Err(e) = stored {
                return app.notice("key", false, &e);
            }
            app.draw_settings();
            app.test();
        });
    }

    fn test(self: &Rc<Self>) {
        let cfg = self.model.borrow().cfg.clone();
        let trying = self.say("Deneniyor…", "Trying…");
        self.notice("key", true, &trying);
        let ask = async move {
            if cfg.provider.is_program() {
                return outside::try_it(&cfg).await.map(|_| cfg.short_model_name());
            }
            secrets::load(cfg.provider.id()).await;
            let message = crate::llm::Message::user_text("Reply with the single word: ok");
            crate::llm::LlmClient::new().chat(&cfg, &[message], &[]).await.map(|_| cfg.short_model_name())
        };
        self.later(ask, |app, answer| match answer {
            Ok(model) => {
                let text = app.say("çalışıyor. Hazırsınız.", "works. You are ready.");
                app.notice("key", true, &format!("{model} {text}"));
                app.draw_settings();
            }
            Err(e) => app.notice("key", false, &e),
        });
    }
}

async fn chatgpt_plan<F: std::future::Future>(work: impl FnOnce(chatgpt::Plan) -> F) -> F::Output {
    work(chatgpt::Plan::new(reqwest::Client::new())).await
}

thread_local! {
    static CURRENT: RefCell<Weak<App>> = const { RefCell::new(Weak::new()) };
}

pub fn show_settings() {
    if let Some(app) = CURRENT.with_borrow(Weak::upgrade) {
        app.open_settings(None);
    }
}

fn autostart() -> Option<std::path::PathBuf> {
    Some(glib::user_config_dir().join("autostart/skydive-linux.desktop"))
}

fn set_autostart(on: bool) -> Result<(), String> {
    let file = autostart().ok_or("HOME yok.")?;
    if !on {
        return match std::fs::remove_file(file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        };
    }
    std::fs::create_dir_all(file.parent().unwrap()).map_err(|e| e.to_string())?;
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    let entry = format!("[Desktop Entry]\nType=Application\nName=Skydive Linux\nExec=\"{}\"\nIcon=skydive-linux\n", program.display());
    std::fs::write(file, entry).map_err(|e| e.to_string())
}
