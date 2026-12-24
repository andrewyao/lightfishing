//! The page: draws the game, hears the phone and the keys, and shows what
//! the angler needs to know.

use std::cell::RefCell;
use std::rc::Rc;

use client::frame;
use client::pace::Pace;
use client::phone::{self, Phone, Wants};
use client::record::Recording;
use client::sea::Quality;
use client::session::{Cue, Session};
use client::sound;
use game::fight::WIDEST;
use game::{Controls, Flick, Phase, RodKind};
use lightaudio::web::Mixer;
use lightrender::Gpu;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;
use web_sys::{Document, HtmlCanvasElement, HtmlElement, KeyboardEvent, Window};

use crate::link::{Button, Link, Said, quoted};

/// Seconds between pings of the phone, and pings unanswered before it is
/// taken to be asleep or put away.
const PING_EVERY: f64 = 1.0;
const QUIET: u32 = 3;
/// Seconds between tellings of how the line strains.
const STRAIN_EVERY: f64 = 0.2;
/// The farthest the gauge of depth goes, in metres.
const DEEPEST: f32 = 20.0;

/// A phone for a rod, and the way to it.
struct Paired {
    link: Link,
    phone: Phone,
    /// Whether the phone is on the other end.
    joined: bool,
    /// Which loading of its page the phone is on.
    page: f64,
    pinged: f64,
    unanswered: u32,
    /// What the phone was last told to show.
    told: String,
    strain_told: f64,
}

impl Paired {
    fn new() -> Paired {
        Paired {
            link: Link::new(),
            phone: Phone::default(),
            joined: false,
            page: 0.0,
            pinged: f64::NEG_INFINITY,
            unanswered: 0,
            told: String::new(),
            strain_told: 0.0,
        }
    }

    /// Whether the phone is on the other end and answers.
    fn there(&self) -> bool {
        self.joined && self.unanswered < QUIET
    }

    fn ready(&self) -> bool {
        self.there() && self.phone.aimed()
    }

    fn status(&self) -> &'static str {
        match (self.link.open(), self.joined) {
            (false, _) if self.link.lost() => "Can't reach the pairing relay. Trying again…",
            (false, _) => "Getting a code ready…",
            (true, false) => "Scan with your iPhone's camera",
            (true, true) if !self.there() => {
                "The phone has gone quiet. Wake it and keep its page open"
            }
            (true, true) if !self.phone.aimed() => {
                "Connected. Point the phone at the screen and tap Aim"
            }
            (true, true) => "Ready. Tap Go fishing on the phone",
        }
    }
}

/// The keys held down, for playing without a phone.
#[derive(Copy, Clone, Debug, Default)]
struct Keys {
    left: bool,
    right: bool,
    reel: bool,
}

/// Which way the fishing is being done.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum By {
    Phone,
    Keys,
}

struct App {
    gpu: Gpu,
    session: Session,
    paired: Paired,
    mixer: Mixer,
    by: By,
    keys: Keys,
    /// Whether the fishing has begun, though it may be paused.
    begun: bool,
    last: f64,
    recording: Option<Recording>,
    /// What each element last showed, to touch the page only on a change.
    shown: Vec<(&'static str, String)>,
    pace: Pace,
    /// Whether the page's address says how much to draw.
    fixed: bool,
    /// Whether a key or a click has let the page make sound.
    woken: bool,
    breaths: (u32, f64),
    /// Whether how fast it draws is shown.
    perf: bool,
}

fn window() -> Window {
    web_sys::window().expect("a page has a window")
}

fn document() -> Document {
    window().document().expect("a window has a document")
}

/// Seconds on the page's clock.
fn wall() -> f64 {
    window().performance().map_or(0.0, |p| p.now() / 1000.0)
}

fn element(id: &str) -> Option<HtmlElement> {
    document()
        .get_element_by_id(id)
        .and_then(|e| e.dyn_into().ok())
}

/// `?name=` on the page's address.
fn asked(name: &str) -> Option<String> {
    let search = window().location().search().ok()?;
    web_sys::UrlSearchParams::new_with_str(&search)
        .ok()?
        .get(name)
}

/// Moves the loading bar to `share` of its length. `loading.mjs` moves it up
/// to a half, as the game itself downloads.
fn loaded(share: f32) {
    if let Some(e) = element("loading-bar") {
        let _ = e.style().set_property("--loaded", &share.to_string());
    }
}

pub fn start() {
    console_error_panic_hook::set_once();
    art::fetch();
    spawn_local(async {
        if let Err(why) = run().await
            && let Some(e) = element("loading-text")
        {
            e.set_text_content(Some(&format!("This browser can't run the game: {why}")));
        }
    });
}

async fn run() -> Result<(), String> {
    let canvas: HtmlCanvasElement = document()
        .get_element_by_id("stage")
        .ok_or("no canvas")?
        .dyn_into()
        .map_err(|_| "the stage is not a canvas")?;
    let quality = match asked("quality").as_deref() {
        Some("low") => Quality::Low,
        Some("medium") => Quality::Medium,
        Some("high") => Quality::High,
        Some("ultra") => Quality::Ultra,
        // A browser with only WebGL2 is likely a television's.
        _ if js_sys::Reflect::has(&window().navigator(), &"gpu".into()).unwrap_or(false) => {
            Quality::High
        }
        _ => Quality::Medium,
    };
    fit(&canvas, quality);
    loaded(0.6);
    let installed = art::ready().await.map_err(|e| e.to_string())?;
    loaded(0.85);
    let gpu = Gpu::from_canvas(canvas.clone(), installed)
        .await
        .map_err(|e| e.to_string())?;
    let seed = (js_sys::Math::random() * 1e15) as u64;
    let paired = Paired::new();
    if let Some(e) = element("qr") {
        e.set_inner_html(&phone::qr_svg(&paired.link.rod_url()).unwrap_or_default());
    }
    let app = Rc::new(RefCell::new(App {
        gpu,
        session: Session::new(RodKind::default(), seed, quality),
        paired,
        mixer: Mixer::new("lightfishing"),
        by: By::Phone,
        keys: Keys::default(),
        begun: false,
        last: wall(),
        recording: None,
        shown: Vec::new(),
        pace: Pace::default(),
        fixed: asked("quality").is_some(),
        woken: false,
        breaths: (0, 0.0),
        perf: asked("perf").is_some(),
    }));
    listen(&app);
    animate(app, canvas);
    if let Some(e) = element("loading") {
        let _ = e.class_list().add_1("hidden");
    }
    Ok(())
}

/// Sizes the canvas to the screen, or to as much as `quality` draws. Says
/// whether that changed it.
fn fit(canvas: &HtmlCanvasElement, quality: Quality) -> bool {
    let dpr = window().device_pixel_ratio().min(2.0);
    let (w, h) = (
        f64::from(canvas.client_width()) * dpr,
        f64::from(canvas.client_height()) * dpr,
    );
    let shrink = (quality.pixels() / (w * h).max(1.0)).sqrt().min(1.0);
    let (w, h) = ((w * shrink) as u32, (h * shrink) as u32);
    let changed = w > 0 && h > 0 && (canvas.width() != w || canvas.height() != h);
    if changed {
        canvas.set_width(w);
        canvas.set_height(h);
    }
    changed
}

type Frame = Closure<dyn FnMut()>;

fn animate(app: Rc<RefCell<App>>, canvas: HtmlCanvasElement) {
    let tick: Rc<RefCell<Option<Frame>>> = Rc::new(RefCell::new(None));
    let again = tick.clone();
    *tick.borrow_mut() = Some(Closure::new(move || {
        app.borrow_mut().frame(&canvas);
        if let Some(f) = again.borrow().as_ref() {
            let _ = window().request_animation_frame(f.as_ref().unchecked_ref());
        }
    }));
    if let Some(f) = tick.borrow().as_ref() {
        let _ = window().request_animation_frame(f.as_ref().unchecked_ref());
    }
}

fn listen(app: &Rc<RefCell<App>>) {
    fn on<E: JsCast + 'static>(
        app: &Rc<RefCell<App>>,
        event: &str,
        act: impl Fn(&mut App, E) + 'static,
    ) {
        let app = app.clone();
        let heard = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
            act(&mut app.borrow_mut(), e.unchecked_into());
        });
        let _ = window().add_event_listener_with_callback(event, heard.as_ref().unchecked_ref());
        // The page keeps listening as long as it lasts.
        heard.forget();
    }
    on(app, "keydown", |app, e: KeyboardEvent| {
        app.wake();
        if app.key(&e.code(), true, e.repeat()) {
            e.prevent_default();
        }
    });
    on(app, "keyup", |app, e: KeyboardEvent| {
        app.key(&e.code(), false, false);
    });
    on(app, "blur", |app, _: web_sys::Event| {
        app.keys = Keys::default();
    });
    on(app, "click", |app, e: web_sys::Event| {
        app.wake();
        let on = e
            .target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            .and_then(|t| t.closest("[data-do]").ok().flatten())
            .and_then(|t| t.get_attribute("data-do"));
        if on.as_deref() == Some("keys") {
            app.start(By::Keys);
        }
    });
}

impl App {
    /// Lets the speakers sound: a browser wants a key or a click first.
    fn wake(&mut self) {
        self.mixer.wake();
        self.woken = true;
    }

    fn frame(&mut self, canvas: &HtmlCanvasElement) {
        if fit(canvas, self.session.quality) {
            self.gpu.resize(canvas.width(), canvas.height());
        }
        let now = wall();
        let took = now - self.last;
        let dt = (took as f32).clamp(0.0, 0.25);
        self.last = now;
        self.hear(now);
        self.hold(dt);
        for cue in self.session.tick(dt) {
            self.mixer.play(sound::tones(cue), 1.0);
            self.paired
                .link
                .send(&format!(r#"{{"cue":"{}"}}"#, name(cue)));
        }
        if now >= self.breaths.1 {
            self.breaths = (self.breaths.0.wrapping_add(1), now + sound::BREATH);
            self.mixer.play(&sound::breath(self.breaths.0), 1.0);
        }
        let size = self.gpu.size();
        let (view, ocean, scene) = frame::build(&self.session, size);
        self.gpu.set_ocean(Some(ocean));
        self.gpu.draw(&view, &scene.draw());
        self.pace(now, took);
        self.hud(now);
        self.tell(now);
    }

    /// Draws more or less, as the frames come quickly or slowly.
    fn pace(&mut self, now: f64, took: f64) {
        let drawn = self.session.quality;
        let previous = self.pace.samples;
        if document().hidden() {
            // It is hardly drawn at all then, which says nothing.
            self.pace.restart();
        } else if let Some(q) = self.pace.frame(now, took, drawn)
            && !self.fixed
        {
            self.session.quality = q;
        }
        if self.perf && self.pace.samples != previous {
            let [w, h] = self.gpu.size();
            let (fps, triangles) = (1.0 / self.pace.each, self.gpu.triangles());
            self.text(
                "perf",
                format!(
                    "{fps:.0} fps · p95 {:.1} ms · {drawn:?} · {w}×{h} · {triangles} triangles",
                    self.pace.p95 * 1000.0
                ),
            );
        }
    }

    fn start(&mut self, by: By) {
        self.by = by;
        self.begun = true;
        self.session.playing = true;
    }

    /// Hears the phone, and moves the rod as it does.
    fn hear(&mut self, now: f64) {
        let fishing = self.by == By::Phone && self.session.playing;
        let paired = &mut self.paired;
        paired.phone.wants = match self.session.game.phase {
            Phase::Waiting { .. } | Phase::Hooked(_) | Phase::Casting { .. } => Wants::Either,
            Phase::Ready | Phase::Landed(_) | Phase::Broke(_) => Wants::Cast,
        };
        let mut tapped = Vec::new();
        for (said, _) in paired.link.poll(now) {
            match said {
                Said::Joined => {
                    paired.joined = true;
                    paired.unanswered = 0;
                    paired.told.clear();
                }
                Said::Left => {
                    paired.joined = false;
                    paired.phone.rest();
                    paired.link.undirect();
                }
                Said::Page(page) => {
                    if page != paired.page {
                        // Another loading of it measures its turns from
                        // elsewhere: it must be aimed again.
                        paired.page = page;
                        paired.phone = Phone::default();
                        paired.link.renew();
                    }
                    paired.told.clear();
                }
                Said::Answer(answer) => paired.link.answered(&answer),
                Said::Pong => {
                    paired.unanswered = 0;
                    paired.link.offer(now);
                }
                Said::Readings(readings) => {
                    for r in readings {
                        if let Some(rec) = &mut self.recording {
                            rec.read(now, &r);
                        }
                        let flick = paired.phone.read(r);
                        if let Some(flick) = flick.filter(|_| fishing) {
                            self.session.flick(flick);
                        }
                    }
                }
                Said::Tapped(button) => tapped.push(button),
            }
        }
        if paired.joined && now >= paired.pinged + PING_EVERY {
            paired.pinged = now;
            paired.unanswered += 1;
            if paired.unanswered == QUIET {
                // Try the relay before taking the phone to be asleep.
                paired.link.undirect();
            }
            paired.link.ping(now);
        }
        for button in tapped {
            self.tapped(button, now);
        }
        if self.by == By::Phone && self.begun && !self.paired.ready() {
            self.session.playing = false;
        }
        if self
            .recording
            .as_ref()
            .is_some_and(|r| r.asks(now).is_none())
            && let Some(r) = self.recording.take()
        {
            download("lightfishing-moves.csv", r.text());
        }
    }

    fn tapped(&mut self, button: Button, now: f64) {
        match button {
            Button::Aim => {
                self.paired.phone.aim();
                self.paired.told.clear();
            }
            Button::Start if self.paired.ready() => self.start(By::Phone),
            Button::Start => {}
            Button::Pause => self.session.playing = false,
            Button::Again => self.session.game.again(),
            Button::Rod(rod) => {
                self.session.game.choose(rod);
                self.paired.told.clear();
            }
            Button::Record if self.paired.ready() && !self.session.playing => {
                self.recording = Some(Recording::new(now));
            }
            Button::Record => {}
        }
    }

    /// Holds the rod as the phone or the keys have it.
    fn hold(&mut self, dt: f32) {
        let held = &mut self.session.held;
        match self.by {
            By::Phone => {
                let phone = &self.paired.phone;
                *held = Controls {
                    heading: phone.heading().clamp(-WIDEST * 1.15, WIDEST * 1.15),
                    reel: phone.reel(),
                };
                if phone.aimed() {
                    self.session.up = phone.up();
                }
            }
            By::Keys => {
                let way = f32::from(self.keys.right as u8) - f32::from(self.keys.left as u8);
                held.heading = (held.heading + way * 1.5 * dt).clamp(-WIDEST, WIDEST);
                held.reel = if self.keys.reel { 1.4 } else { 0.0 };
                self.session.up = 0.6;
            }
        }
    }

    /// Takes a key going `down` or up. Says whether it does anything.
    fn key(&mut self, code: &str, down: bool, repeat: bool) -> bool {
        match code {
            "ArrowLeft" | "KeyA" => self.keys.left = down,
            "ArrowRight" | "KeyD" => self.keys.right = down,
            "Space" | "KeyR" => self.keys.reel = down,
            _ if !down || repeat => return false,
            "Enter" if !self.session.playing && self.by == By::Keys => self.start(By::Keys),
            "KeyK" if !self.begun => self.start(By::Keys),
            "Enter" => self.session.game.again(),
            "Escape" | "KeyP" if self.by == By::Keys && self.begun => {
                self.session.playing = !self.session.playing;
            }
            "ArrowUp" | "KeyW" if self.by == By::Keys => self.session.flick(Flick::Forward(0.6)),
            "ArrowDown" | "KeyS" if self.by == By::Keys => self.session.flick(Flick::Back(0.6)),
            "Digit1" | "Digit2" | "Digit3" => {
                let n = usize::from(code.as_bytes()[5] - b'1');
                self.session.game.choose(RodKind::ALL[n]);
            }
            _ => return false,
        }
        true
    }

    /// Tells the phone what to show and how the line strains.
    fn tell(&mut self, now: f64) {
        let phase = match &self.session.game.phase {
            Phase::Ready => "ready",
            Phase::Casting { .. } => "casting",
            Phase::Waiting { .. } => "waiting",
            Phase::Hooked(_) => "hooked",
            Phase::Landed(_) => "landed",
            Phase::Broke(_) => "broke",
        };
        let [title, line] = self.words(now);
        let paired = &mut self.paired;
        if !paired.there() {
            return;
        }
        let show = format!(
            r#"{{"show":{{"aimed":{},"playing":{},"begun":{},"phase":"{phase}","rod":{},"title":{},"line":{}}}}}"#,
            paired.phone.aimed(),
            self.session.playing && self.by == By::Phone,
            self.begun && self.by == By::Phone,
            self.session.game.rod().index(),
            quoted(&title),
            quoted(&line),
        );
        if show != paired.told {
            paired.link.send(&show);
            paired.told = show;
        }
        if phase == "hooked" && now >= paired.strain_told + STRAIN_EVERY {
            paired.strain_told = now;
            let strain = self.session.game.strain();
            paired.link.send(&format!(r#"{{"strain":{strain:.2}}}"#));
        }
    }

    /// The headline, and what to do about it.
    fn words(&self, now: f64) -> [String; 2] {
        let phone = self.by == By::Phone;
        let either = |a: &str, b: &str| (if phone { a } else { b }).to_owned();
        if let Some((what, n, of)) = self.recording.as_ref().and_then(|r| r.asks(now)) {
            return [what.to_owned(), format!("Recording {n} of {of}")];
        }
        match &self.session.game.phase {
            Phase::Ready => [
                String::new(),
                either("Flick the phone forward to cast", "Up to cast"),
            ],
            Phase::Casting { .. } => [String::new(), String::new()],
            Phase::Waiting { .. } => [
                String::new(),
                either(
                    "Wait for a bite. Small circles reel in and tempt them",
                    "Wait for a bite. Space reels in",
                ),
            ],
            Phase::Hooked(f) => {
                let strain = self.session.game.strain();
                let line = if strain > 0.78 {
                    either(
                        "Too much force! Flick away to give line",
                        "Too much force! Up gives line",
                    )
                } else if f.off > 0.45 {
                    either(
                        "Point the phone where the fish goes",
                        "Left and Right follow the fish",
                    )
                } else if f.mood == game::Mood::Rest || strain < 0.35 {
                    either(
                        "Now! Flick toward you to pull it up",
                        "Now! Down pulls it up",
                    )
                } else {
                    either("Circle the phone to draw the line in", "Space reels it in")
                };
                let title = if f.age < 2.6 { "FISH ON!" } else { "" };
                [title.to_owned(), line]
            }
            Phase::Landed(c) => [
                format!("{} · {:.1} kg", c.species.species().name, c.kg),
                format!(
                    "{:.0} cm, landed in {:.0} seconds. {}",
                    c.length * 100.0,
                    c.fought,
                    either("Flick forward to cast again", "Enter to go again")
                ),
            ],
            Phase::Broke(c) => [
                "The line broke".to_owned(),
                format!(
                    "{:.0} N on a {} that bears {:.0}. A {:.1} kg {} got away. {}",
                    c.force,
                    self.session.game.rod().rod().name.to_lowercase(),
                    self.session.game.rod().rod().breaks,
                    c.kg,
                    c.species.species().name.to_lowercase(),
                    either("Flick forward to cast again", "Enter to go again")
                ),
            ],
        }
    }

    fn changed(&mut self, id: &'static str, to: &str) -> bool {
        match self.shown.iter_mut().find(|s| s.0 == id) {
            Some(s) if s.1 == to => false,
            Some(s) => {
                to.clone_into(&mut s.1);
                true
            }
            None => {
                self.shown.push((id, to.to_owned()));
                true
            }
        }
    }

    fn text(&mut self, id: &'static str, text: String) {
        if self.changed(id, &text)
            && let Some(e) = element(id)
        {
            e.set_text_content(Some(&text));
        }
    }

    /// Sets a custom property the page's styles place things by. `key` is
    /// "id property".
    fn set(&mut self, key: &'static str, value: f32) {
        let value = format!("{value:.3}");
        if self.changed(key, &value)
            && let Some((id, property)) = key.split_once(' ')
            && let Some(e) = element(id)
        {
            let _ = e.style().set_property(property, &value);
        }
    }

    fn hud(&mut self, now: f64) {
        let playing = self.session.playing;
        let recording = self.recording.is_some();
        let state = match (&self.session.game.phase, playing, self.begun) {
            _ if recording => "record",
            (_, false, false) => "menu",
            (_, false, true) => "paused",
            (Phase::Hooked(_), ..) => "hooked",
            (Phase::Landed(_), ..) => "landed",
            (Phase::Broke(_), ..) => "broke",
            _ => "fishing",
        };
        if self.changed("state", state)
            && let Some(b) = document().body()
        {
            let _ = b.set_attribute("data-state", state);
        }
        if !playing {
            let status = match self.by {
                By::Keys if self.begun => "Press Enter to go on",
                _ => self.paired.status(),
            };
            self.text("status", status.to_owned());
            let hush = if self.woken {
                ""
            } else {
                "Press OK or click once for sound"
            };
            self.text("hush", hush.to_owned());
        }
        let [title, line] = self.words(now);
        self.text("title", title);
        self.text("line", line);
        let rod = self.session.game.rod().rod();
        self.text(
            "rod",
            format!("{} · breaks at {:.0} N", rod.name, rod.breaks),
        );

        if let Some(f) = self.session.game.fight().cloned() {
            let strain = self.session.game.strain();
            self.text("newtons", format!("{:.0} N", f.force));
            self.text("metres", format!("{:.1} m", f.depth));
            self.set("force --at", strain.min(1.0));
            self.set("depth --at", (f.depth / DEEPEST).min(1.0));
            let across = |b: f32| (b / WIDEST).clamp(-1.0, 1.0);
            self.set("track --fish", across(f.bearing));
            self.set("track --rod", across(self.session.held.heading));
            let going = (f.going * 60.0).clamp(-14.0, 14.0);
            self.set(
                "track --going",
                going.signum() * f32::from(going.abs() > 4.0),
            );
            let way = if f.off < 0.2 { "on" } else { "off" };
            if self.changed("way", way)
                && let Some(e) = element("track")
            {
                let _ = e.set_attribute("data-way", way);
            }
        }
    }
}

/// What the phone's page calls `cue`.
fn name(cue: Cue) -> &'static str {
    match cue {
        Cue::Cast => "cast",
        Cue::Plop => "plop",
        Cue::Nibble => "nibble",
        Cue::Hooked => "hooked",
        Cue::Click => "click",
        Cue::Pull => "pull",
        Cue::Give => "give",
        Cue::Run => "run",
        Cue::Strain => "strain",
        Cue::Landed => "landed",
        Cue::Broke => "broke",
    }
}

/// Saves `text` as a file called `name`.
fn download(name: &str, text: &str) {
    let parts = js_sys::Array::of1(&text.into());
    let Ok(blob) = web_sys::Blob::new_with_str_sequence(&parts) else {
        return;
    };
    let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) else {
        return;
    };
    if let Ok(a) = document().create_element("a")
        && let Ok(a) = a.dyn_into::<web_sys::HtmlAnchorElement>()
    {
        a.set_href(&url);
        a.set_download(name);
        a.click();
    }
    let _ = web_sys::Url::revoke_object_url(&url);
}
