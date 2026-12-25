//! The page: draws the game, hears the phones and the keys, and shows what
//! the players need to know.

use std::cell::RefCell;
use std::rc::Rc;

use client::frame;
use client::lobby::{Hand, Lobby, Refused};
use client::pace::Pace;
use client::phone::{self, Phone};
use client::quality::Quality;
use client::record::Recording;
use client::say::{self, Bowler, Button};
use client::session::{Cue, Held, Session};
use client::sound;
use game::lane::WIDEST;
use game::{Game, Length, Phase, Throw};
use lightaudio::web::Mixer;
use lightrender::Gpu;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;
use web_sys::{Document, Element, HtmlCanvasElement, HtmlElement, KeyboardEvent, Window};

use crate::link::{Heard, Relay, Said, Way, quoted};

/// Seconds between pings of a phone, and pings unanswered before it is
/// taken to be asleep or put away.
const PING_EVERY: f64 = 1.0;
const QUIET: u32 = 3;
/// Seconds a phone is quiet before it loses its seat in the lobby, and
/// before its bowler may be passed over.
const LEAVES: f64 = 15.0;
const SKIPS: f64 = 10.0;
/// Seconds a shared phone is let alone once it is taken: the hand that tapped
/// it has yet to hold it out.
const TAKES: f64 = 1.0;
/// Seconds Space is held for the hardest ball the keys bowl.
const WINDS: f32 = 1.1;

/// A phone that has scanned the code, whether or not it may play.
struct Conn {
    way: Way,
    phone: Phone,
    /// Whether it is on the other end.
    joined: bool,
    /// Which loading of its page it is on.
    page: f64,
    /// The name it asked to play by.
    name: Option<String>,
    /// The hand it says bowls.
    hand: Hand,
    refused: Option<Refused>,
    pinged: f64,
    unanswered: u32,
    /// When it last answered.
    answered: f64,
    /// When one of those who share it last took it.
    taken: f64,
    /// What it was last told to show.
    told: String,
}

impl Conn {
    fn new(id: String, now: f64) -> Conn {
        Conn {
            way: Way::new(id),
            phone: Phone::default(),
            joined: true,
            page: 0.0,
            name: None,
            hand: Hand::default(),
            refused: None,
            pinged: f64::NEG_INFINITY,
            unanswered: 0,
            answered: now,
            taken: f64::NEG_INFINITY,
            told: String::new(),
        }
    }

    /// Whether it is on the other end and answers.
    fn there(&self) -> bool {
        self.joined && self.unanswered < QUIET
    }
}

/// The keys held down, for playing without a phone.
#[derive(Copy, Clone, Debug, Default)]
struct Keys {
    left: bool,
    right: bool,
    /// Spins it to the left, and to the right.
    q: bool,
    e: bool,
    /// How far the ball has been wound up, while Space is held.
    wound: Option<f32>,
    angle: f32,
    spin: f32,
}

struct App {
    gpu: Gpu,
    session: Session,
    relay: Relay,
    conns: Vec<Conn>,
    lobby: Lobby,
    mixer: Mixer,
    /// The keys, when they bowl, and whether with bumpers.
    keys: Option<Keys>,
    keys_bumpers: bool,
    last: f64,
    /// The phone being recorded, and what of it.
    recording: Option<(String, Recording)>,
    /// What each element last showed, to touch the page only on a change.
    shown: Vec<(&'static str, String)>,
    pace: Pace,
    /// Whether the page's address says how much to draw.
    fixed: bool,
    /// Whether a key or a click has let the page make sound.
    woken: bool,
    hums: f64,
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
    let relay = Relay::new();
    if let Some(e) = element("qr") {
        e.set_inner_html(&phone::qr_svg(&relay.ball_url()).unwrap_or_default());
    }
    let mut session = Session::new(seed, quality);
    session.party.calm = window()
        .match_media("(prefers-reduced-motion: reduce)")
        .ok()
        .flatten()
        .is_some_and(|m| m.matches());
    let app = Rc::new(RefCell::new(App {
        gpu,
        session,
        relay,
        conns: Vec::new(),
        lobby: Lobby::default(),
        mixer: Mixer::new("lightbowling"),
        keys: None,
        keys_bumpers: false,
        last: wall(),
        recording: None,
        shown: Vec::new(),
        pace: Pace::default(),
        fixed: asked("quality").is_some(),
        woken: false,
        hums: 0.0,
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
        if let Some(keys) = &mut app.keys {
            *keys = Keys::default();
        }
    });
    on(app, "click", |app, e: web_sys::Event| {
        app.wake();
        let on = e
            .target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            .and_then(|t| t.closest("[data-do]").ok().flatten())
            .and_then(|t| t.get_attribute("data-do"));
        match on.as_deref() {
            Some("keys") => app.start_keys(),
            // Beside the code, for whoever plays by the keys.
            Some("five") if app.lobby.seats().is_empty() => app.lobby.length = Length::Five,
            Some("bumpers") => app.keys_bumpers = !app.keys_bumpers,
            Some("ten") if app.lobby.seats().is_empty() => app.lobby.length = Length::Ten,
            _ => {}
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
        self.seat(now);
        self.hold(dt, now);
        let bowled = self.session.bowler();
        for cue in self.session.tick(dt) {
            self.mixer.play(sound::tones(cue), 1.0);
            let whose = if cue == Cue::Turn {
                self.session.bowler()
            } else {
                bowled
            };
            self.cue(cue, whose);
        }
        if now >= self.hums {
            self.hums = now + sound::BREATH;
            self.mixer.play(sound::HUM, 1.0);
        }
        let size = self.gpu.size();
        let (view, scene) = frame::build(&self.session, size);
        self.gpu.draw(&view, &scene.draw());
        self.pace(now, took);
        self.hud(now);
        self.tell(now);
    }

    /// Lets the phone of the player at `whose` place feel `cue`; all of
    /// them, that it is over.
    fn cue(&self, cue: Cue, whose: usize) {
        let message = format!(r#"{{"cue":"{}"}}"#, name(cue));
        for id in self.conns.iter().map(|c| c.way.id()) {
            let over = cue == Cue::Over && self.lobby.place(id).is_some();
            if self.keys.is_none() && (over || self.lobby.owns(id, whose)) {
                self.relay.send(id, &message);
            }
        }
    }

    /// Draws more or less, as the frames come quickly or slowly.
    fn pace(&mut self, now: f64, took: f64) {
        let drawn = self.session.quality;
        if document().hidden() {
            // It is hardly drawn at all then, which says nothing.
            self.pace.restart();
        } else if let Some(q) = self.pace.frame(now, took, drawn)
            && !self.fixed
        {
            self.session.quality = q;
        }
        if self.perf && self.pace.each > 0.0 {
            let [w, h] = self.gpu.size();
            let (fps, triangles) = (1.0 / self.pace.each, self.gpu.triangles());
            self.text(
                "perf",
                format!("{fps:.0} fps · {drawn:?} · {w}×{h} · {triangles} triangles"),
            );
        }
    }

    /// Hears the phones, and bowls as the bowler's swings.
    fn hear(&mut self, now: f64) {
        let mut tapped = Vec::new();
        let mut added = Vec::new();
        for heard in self.relay.poll(now) {
            let (id, said) = match heard {
                Heard::From(id, said) => (id, said),
                Heard::Lost => {
                    for c in &mut self.conns {
                        c.joined = false;
                    }
                    continue;
                }
            };
            let known = self.conns.iter().position(|c| c.way.id() == id);
            let i = known.unwrap_or_else(|| {
                self.conns.push(Conn::new(id, now));
                self.conns.len() - 1
            });
            let relay = &self.relay;
            let conn = &mut self.conns[i];
            match said {
                Said::Joined => {
                    conn.joined = true;
                    conn.unanswered = 0;
                    conn.answered = now;
                    conn.told.clear();
                }
                Said::Left => {
                    conn.joined = false;
                    conn.way.undirect(relay);
                }
                Said::Here { page, name, hand } => {
                    if page != conn.page {
                        conn.page = page;
                        conn.phone.idle();
                        conn.way.renew(relay);
                    }
                    conn.name = Some(name);
                    conn.hand = hand;
                    conn.told.clear();
                }
                Said::Answer(answer) => conn.way.answered(&answer),
                Said::Pong => {
                    conn.unanswered = 0;
                    conn.answered = now;
                    conn.way.offer(relay, now);
                }
                Said::Readings(readings) => {
                    let recorded = self.recording.as_mut().filter(|r| r.0 == conn.way.id());
                    if let Some((_, recording)) = recorded {
                        for r in &readings {
                            recording.read(now, r);
                        }
                    }
                    for r in readings {
                        if let Some(throw) = conn.phone.read(r) {
                            self.session.throw(throw);
                        }
                    }
                }
                Said::Tapped(button) => tapped.push((i, button)),
                Said::Adds(name, hand) => added.push((i, name, hand)),
            }
        }
        for conn in &mut self.conns {
            if conn.joined && now >= conn.pinged + PING_EVERY {
                conn.pinged = now;
                conn.unanswered += 1;
                if conn.unanswered == QUIET {
                    // Try the relay before taking the phone to be asleep.
                    conn.way.undirect(&self.relay);
                }
                conn.way.ping(&self.relay, now);
            }
        }
        for (i, button) in tapped {
            self.tapped(i, button, now);
        }
        for (i, name, hand) in added {
            if self.has(i, Button::Add, now) {
                self.lobby.add(self.conns[i].way.id(), &name, hand);
            }
        }
        if self
            .recording
            .as_ref()
            .is_some_and(|(_, r)| r.asks(now).is_none())
            && let Some((_, r)) = self.recording.take()
        {
            download("lightbowling-moves.csv", r.text());
        }
    }

    /// Seats the phones that ask to play, and in the lobby frees the seats
    /// of those that have gone.
    fn seat(&mut self, now: f64) {
        let started = self.session.game.is_some();
        for conn in self.conns.iter_mut().filter(|c| c.there()) {
            if let Some(name) = &conn.name {
                conn.refused = self
                    .lobby
                    .join(conn.way.id(), name, conn.hand, started)
                    .err();
            }
        }
        let conns = &mut self.conns;
        if !started {
            self.lobby.keep(|id| {
                let conn = conns.iter().find(|c| c.way.id() == id);
                conn.is_some_and(|c| c.there() || now - c.answered < LEAVES)
            });
        }
        conns.retain(|c| c.joined || self.lobby.place(c.way.id()).is_some());
    }

    /// The bowler, as those who wait see them.
    fn bowler(&self, now: f64) -> Bowler {
        if self.keys.is_some() {
            return Bowler::Keys;
        }
        match self.bowling() {
            Some(c) if c.there() && self.lobby.awaits_phone(self.session.bowler()) => {
                Bowler::Awaiting
            }
            Some(c) if c.there() => Bowler::Phone(c.phone.hint()),
            Some(c) => Bowler::Quiet(now - c.answered > SKIPS),
            None => Bowler::Quiet(true),
        }
    }

    /// The phone whose turn it is.
    fn bowling(&self) -> Option<&Conn> {
        let seat = self.lobby.seats().get(self.session.bowler())?;
        self.conns.iter().find(|c| c.way.id() == seat.id)
    }

    /// Whether phone `i` has `button` now.
    fn has(&self, i: usize, button: Button, now: f64) -> bool {
        let id = self.conns[i].way.id();
        let page = || say::phone(&self.session, &self.lobby, id, self.bowler(now));
        self.lobby.place(id).is_some()
            && self.keys.is_none()
            && self.recording.is_none()
            && page().buttons.contains(&button)
    }

    /// Does what the button of phone `i` says, if it has that button now.
    fn tapped(&mut self, i: usize, button: Button, now: f64) {
        if !self.has(i, button, now) {
            return;
        }
        match button {
            Button::Start => {
                self.lobby.forget_phones();
                let bumpers = self.lobby.seats().iter().map(|s| s.bumpers).collect();
                self.start(self.lobby.names(), bumpers);
            }
            Button::Five => self.lobby.length = Length::Five,
            Button::Ten => self.lobby.length = Length::Ten,
            // It comes with a name, by `Said::Adds`.
            Button::Add => {}
            Button::Remove(place) => self.lobby.remove(place),
            Button::Mine => {
                self.lobby.take_phone(self.session.bowler());
                self.conns[i].taken = now;
            }
            Button::Bumpers(place) => {
                let up = self.lobby.switch_bumpers(place);
                if let Some(game) = &mut self.session.game {
                    game.set_rails(place, up);
                }
            }
            Button::Skip => {
                for cue in self.session.skip() {
                    self.mixer.play(sound::tones(cue), 1.0);
                    self.cue(cue, self.session.bowler());
                }
            }
            Button::Again => self.again(),
            Button::Lobby => self.session.stop(),
            Button::Record => {
                let id = self.conns[i].way.id().to_owned();
                self.recording = Some((id, Recording::new(now)));
            }
        }
    }

    fn start(&mut self, names: Vec<String>, bumpers: Vec<bool>) {
        if let Some(mut game) = Game::new(names, self.lobby.length) {
            for (place, up) in bumpers.into_iter().enumerate() {
                game.set_rails(place, up);
            }
            self.session.hands = self.lobby.hands();
            self.session.start(game);
        }
    }

    fn start_keys(&mut self) {
        if self.session.game.is_none() && self.lobby.seats().is_empty() {
            self.keys = Some(Keys::default());
            self.start(vec!["Player 1".to_owned()], vec![self.keys_bumpers]);
        }
    }

    fn again(&mut self) {
        if let Some(game) = &mut self.session.game {
            game.again();
        }
    }

    /// Holds the ball as the bowler's phone or the keys have it.
    fn hold(&mut self, dt: f32, now: f64) {
        let aiming = self.session.aiming();
        if let Some(keys) = &mut self.keys {
            if !aiming {
                (keys.wound, keys.angle, keys.spin) = (None, 0.0, 0.0);
                return;
            }
            let way = |more: bool, less: bool| f32::from(more) - f32::from(less);
            keys.angle += way(keys.right, keys.left) * 0.03 * dt;
            keys.angle = keys.angle.clamp(-WIDEST, WIDEST);
            keys.spin = (keys.spin + way(keys.e, keys.q) * 0.9 * dt).clamp(-1.0, 1.0);
            if let Some(wound) = &mut keys.wound {
                *wound = (*wound + dt / WINDS).min(1.0);
            }
            self.session.held = Held {
                angle: keys.angle,
                back: keys.wound.unwrap_or(0.0),
                roll: keys.spin * 1.2,
                ready: true,
            };
            return;
        }
        let now_bowls = self.bowler(now);
        let quiet = matches!(now_bowls, Bowler::Quiet(_));
        let aiming = aiming && now_bowls != Bowler::Awaiting;
        let bowler = self.lobby.seats().get(self.session.bowler());
        let id = bowler.map(|s| s.id.clone()).filter(|_| aiming);
        for conn in &mut self.conns {
            let bowls = Some(conn.way.id()) == id.as_deref() && now >= conn.taken + TAKES;
            if bowls && conn.phone.is_idle() {
                conn.phone.begin();
            } else if !bowls && !conn.phone.is_idle() {
                conn.phone.idle();
            }
            if bowls {
                self.session.held = if quiet {
                    Held::default()
                } else {
                    conn.phone.held()
                };
            }
        }
    }

    /// Takes a key going `down` or up. Says whether it does anything.
    fn key(&mut self, code: &str, down: bool, repeat: bool) -> bool {
        let over = matches!(
            self.session.game.as_ref().map(|g| &g.phase),
            Some(Phase::Over)
        );
        let Some(keys) = &mut self.keys else {
            if code == "KeyK" && down && !repeat {
                self.start_keys();
                return true;
            }
            return false;
        };
        match code {
            "ArrowLeft" => keys.left = down,
            "ArrowRight" => keys.right = down,
            "KeyQ" => keys.q = down,
            "KeyE" => keys.e = down,
            "Space" if down && !repeat && self.session.aiming() => keys.wound = Some(0.0),
            "Space" if !down => {
                if let Some(wound) = keys.wound.take() {
                    let throw = Throw::new(keys.angle, wound, keys.spin);
                    self.session.throw(throw);
                }
            }
            "Space" => {}
            "Enter" if down && !repeat && over => self.again(),
            "Escape" if down => {
                self.keys = None;
                self.session.stop();
            }
            _ => return false,
        }
        true
    }

    /// Tells each phone what to show.
    fn tell(&mut self, now: f64) {
        let bowler = self.bowler(now);
        let asks = self
            .recording
            .as_ref()
            .and_then(|(id, r)| Some((id, r.asks(now)?)));
        for conn in self
            .conns
            .iter_mut()
            .filter(|c| c.there() && c.name.is_some())
        {
            let id = conn.way.id();
            // In the colour of whoever bowls, if it is theirs.
            let bowls = Some(self.session.bowler())
                .filter(|&b| self.session.game.is_some() && self.lobby.owns(id, b));
            let place = bowls.or(self.lobby.place(id));
            let mut page = match (place, conn.refused) {
                (_, Some(why)) => say::Page {
                    words: say::refused(why),
                    ..Default::default()
                },
                (Some(_), None) if self.keys.is_some() => say::Page {
                    words: say::refused(Refused::Started),
                    ..Default::default()
                },
                (Some(_), None) => say::phone(&self.session, &self.lobby, id, bowler),
                (None, None) => continue,
            };
            if let Some((recorded, (what, n, of))) = asks {
                page.buttons.clear();
                if recorded == id {
                    page.words.title = what.to_owned();
                    page.words.line = format!("Recording {n} of {of}");
                    page.moves = true;
                }
            }
            let buttons: Vec<String> = page.buttons.iter().map(|b| quoted(&b.id())).collect();
            let seats = self.lobby.seats().iter();
            let players: Vec<String> = seats
                .map(|s| {
                    format!(
                        r#"{{"name":{},"bumpers":{},"hand":"{}"}}"#,
                        quoted(&s.name),
                        s.bumpers,
                        s.hand.id()
                    )
                })
                .collect();
            let show = format!(
                r#"{{"show":{{"title":{},"line":{},"buttons":[{}],"frames":{},"players":[{}],"shared":{},"moves":{},"place":{},"nameless":{},"over":{}}}}}"#,
                quoted(&page.words.title),
                quoted(&page.words.line),
                buttons.join(","),
                self.lobby.length.frames(),
                players.join(","),
                self.lobby.places(id).count() > 1,
                page.moves,
                place.map_or(-1, |p| p as i32),
                conn.refused == Some(Refused::Nameless),
                page.buttons.contains(&Button::Again),
            );
            if show != conn.told {
                self.relay.send(conn.way.id(), &show);
                conn.told = show;
            }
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

    fn hud(&mut self, now: f64) {
        let asks = self.recording.as_ref().and_then(|(_, r)| r.asks(now));
        let state = match self.session.game.as_ref().map(|g| &g.phase) {
            _ if asks.is_some() => "record",
            None => "menu",
            Some(Phase::Celebrating(_)) => "party",
            Some(Phase::Over) => "over",
            Some(_) => "play",
        };
        if self.changed("state", state)
            && let Some(b) = document().body()
        {
            let _ = b.set_attribute("data-state", state);
        }
        let stance = state == "play" && say::stance(&self.session, self.bowler(now));
        let hand = self.session.hand().id();
        if self.changed("stance", &format!("{stance} {hand}"))
            && let Some(b) = document().body()
        {
            let _ = b.set_attribute("data-stance", &stance.to_string());
            let _ = b.set_attribute("data-hand", hand);
        }
        if state == "menu" {
            let status = match self.relay.open() {
                true => say::waiting(&self.lobby),
                false if self.relay.lost() => "Can't reach the pairing relay. Trying again…".into(),
                false => "Getting a code ready…".into(),
            };
            self.text("status", status);
            let hush = if self.woken {
                ""
            } else {
                "Press OK or click once for sound"
            };
            self.text("hush", hush.to_owned());
            self.seats(now);
        }
        let words = match asks {
            Some((what, n, of)) => say::Words {
                title: what.to_owned(),
                line: format!("Recording {n} of {of}"),
            },
            None => say::screen(&self.session, self.bowler(now)),
        };
        let line = match (state, self.keys.is_some()) {
            ("over", true) => "Enter to play again, Escape to leave".to_owned(),
            ("over", false) => format!("{}. Tap Play again on a phone", words.line)
                .trim_start_matches(". ")
                .to_owned(),
            _ => words.line,
        };
        self.text("title", words.title);
        self.text("line", line);
        self.sheet();
    }

    /// Who has joined, and for how many frames.
    fn seats(&mut self, now: f64) {
        let frames = self.lobby.length.frames();
        let there = |id: &str| {
            let conn = self.conns.iter().find(|c| c.way.id() == id);
            conn.is_some_and(|c| c.there() && now - c.answered < SKIPS)
        };
        let seats = self.lobby.seats().iter();
        let seats: Vec<(String, bool, bool)> = seats
            .map(|s| (s.name.clone(), there(&s.id), s.bumpers))
            .collect();
        let bumpers = self.keys_bumpers;
        if self.changed("seats", &format!("{frames} {bumpers} {seats:?}"))
            && let Some(list) = element("seats")
        {
            list.set_text_content(None);
            for (place, (name, there, bumpers)) in seats.iter().enumerate() {
                let li = add(&list, "li", "", name);
                attribute(li.as_ref(), "data-place", &place.to_string());
                attribute(li.as_ref(), "data-there", &there.to_string());
                attribute(li.as_ref(), "data-bumpers", &bumpers.to_string());
            }
            for (id, on) in [
                ("five", frames == 5),
                ("ten", frames == 10),
                ("bumpers", bumpers),
            ] {
                let button = element(id).map(Element::from);
                attribute(button.as_ref(), "aria-pressed", &on.to_string());
            }
        }
    }

    /// The score sheet.
    fn sheet(&mut self) {
        let Some(g) = &self.session.game else { return };
        let bowler = (!matches!(g.phase, Phase::Over)).then(|| g.bowler());
        let players = g.players().to_vec();
        let frames = g.length().frames();
        if !self.changed("sheet", &format!("{bowler:?} {players:?}")) {
            return;
        }
        let Some(sheet) = element("sheet") else {
            return;
        };
        sheet.set_text_content(None);
        for (place, player) in players.iter().enumerate() {
            let Some(row) = add(&sheet, "tr", "", "") else {
                return;
            };
            attribute(Some(&row), "data-place", &place.to_string());
            attribute(
                Some(&row),
                "data-bowls",
                &(bowler == Some(place)).to_string(),
            );
            add(&row, "th", "", &player.name);
            let totals = player.card.totals();
            for frame in 0..frames {
                let now = bowler == Some(place) && player.card.frame() == frame;
                let Some(cell) = add(&row, "td", if now { "now" } else { "" }, "") else {
                    return;
                };
                add(&cell, "span", "", &player.card.marks(frame).join(" "));
                let total = totals.get(frame).copied().flatten();
                add(
                    &cell,
                    "b",
                    "",
                    &total.map_or(String::new(), |t| t.to_string()),
                );
            }
            add(&row, "td", "total", &player.card.total().to_string());
        }
    }
}

/// Adds an element that says `text`, as text and nothing more.
fn add(to: &Element, tag: &str, class: &str, text: &str) -> Option<Element> {
    let e = document().create_element(tag).ok()?;
    e.set_text_content(Some(text));
    e.set_class_name(class);
    to.append_child(&e).ok()?;
    Some(e)
}

fn attribute(of: Option<&Element>, name: &str, value: &str) {
    if let Some(e) = of {
        let _ = e.set_attribute(name, value);
    }
}

/// What the phone's page calls `cue`.
fn name(cue: Cue) -> &'static str {
    match cue {
        Cue::Turn => "turn",
        Cue::Ready => "ready",
        Cue::Release => "release",
        Cue::Gutter => "gutter",
        Cue::Rail => "rail",
        Cue::Pins => "pins",
        Cue::Pin => "pin",
        Cue::Pit => "pit",
        Cue::Fell => "fell",
        Cue::Strike(_) => "strike",
        Cue::Spare => "spare",
        Cue::Sweep => "sweep",
        Cue::Over => "over",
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
