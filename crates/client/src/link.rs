//! The game's end of bowling with phones: a room on the pairing relay
//! (`relay/`), the link the QR code carries to the phones (`ball.html`), and
//! what each says through it. Once a phone is there it and the game try to
//! talk straight to each other, over the network they share: far quicker
//! than by way of the relay, which carries on if they can't.

use std::cell::RefCell;
use std::rc::Rc;

use client::lobby::Hand;
use client::phone::Reading;
use client::say::Button;
use js_sys::{Array, JSON, Reflect};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    MessageEvent, RtcDataChannel, RtcDataChannelInit, RtcDataChannelState, RtcIceGatheringState,
    RtcPeerConnection, RtcSdpType, RtcSessionDescriptionInit, WebSocket,
};

/// Something a phone, or the relay of it, said.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    /// How the phone was held and moved, oldest first.
    Readings(Vec<Reading>),
    /// The answer to a ping.
    Pong,
    /// The phone's answer to an offer to talk straight to it.
    Answer(String),
    /// Who holds it, and which loading of its page this is: another has
    /// another clock and may measure its turns from elsewhere.
    Here {
        page: f64,
        name: String,
        hand: Hand,
    },
    /// A button on the phone was tapped.
    Tapped(Button),
    /// Another player is to share the phone, by this name, and bowls with
    /// this hand.
    Adds(String, Hand),
    Joined,
    Left,
}

/// What came by way of the relay.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    /// The phone with this id said something.
    From(String, Said),
    /// The relay was lost, and every phone with it.
    Lost,
}

/// The longest wait between tries to reach the relay, in seconds.
const MOST_WAIT: f64 = 8.0;
/// How long between offers to talk straight to a phone, in seconds, and
/// how many it is worth making.
const OFFER_EVERY: f64 = 10.0;
const OFFERS: u32 = 3;

type Inbox = Rc<RefCell<Vec<Heard>>>;

fn location() -> Option<web_sys::Location> {
    web_sys::window().map(|w| w.location())
}

/// The page's folder: its address up to the last slash.
fn folder() -> String {
    let href = location().and_then(|l| l.href().ok()).unwrap_or_default();
    let bare = href.split(['?', '#']).next().unwrap_or_default();
    match bare.rfind('/') {
        Some(i) => bare[..=i].to_owned(),
        None => bare.to_owned(),
    }
}

/// 16 random bytes, in hex: a room nobody guesses.
fn room() -> String {
    let mut bytes = [0u8; 16];
    let filled = web_sys::window()
        .and_then(|w| w.crypto().ok())
        .is_some_and(|c| c.get_random_values_with_u8_array(&mut bytes).is_ok());
    if !filled {
        for b in &mut bytes {
            *b = (js_sys::Math::random() * 256.0) as u8;
        }
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// `?relay=` on the page's address, for a relay run by hand.
fn relay_given() -> Option<String> {
    let search = location()?.search().ok()?;
    let params = web_sys::UrlSearchParams::new_with_str(&search).ok()?;
    params.get("relay").filter(|r| !r.is_empty())
}

fn number(v: &JsValue, key: &str) -> Option<f64> {
    Reflect::get(v, &key.into()).ok()?.as_f64()
}

fn text_of(v: &JsValue, key: &str) -> Option<String> {
    Reflect::get(v, &key.into()).ok()?.as_string()
}

/// What `text` says, if it says anything this end understands.
fn parse(text: &str) -> Option<Said> {
    let v = JSON::parse(text).ok()?;
    let hand = || Hand::named(text_of(&v, "hand").as_deref());
    if let Some(r) = Reflect::get(&v, &"r".into()).ok().filter(|r| r.is_array()) {
        let readings = Array::from(&r)
            .iter()
            .filter_map(|one| {
                let one = Array::from(&one);
                let of = |i| one.get(i).as_f64().filter(|a| a.is_finite());
                let axis = |i| of(i).map(|a| a as f32);
                Some(Reading {
                    at: of(0)?,
                    turned: [axis(1)?, axis(2)?, axis(3)?],
                    // A browser may leave these out.
                    pushed: [4, 5, 6].map(|i| axis(i).unwrap_or(0.0)),
                })
            })
            .collect();
        return Some(Said::Readings(readings));
    }
    if number(&v, "pong").is_some() {
        return Some(Said::Pong);
    }
    if let Some(answer) = text_of(&v, "answer") {
        return Some(Said::Answer(answer));
    }
    if let Some(page) = number(&v, "page") {
        let name = text_of(&v, "name").unwrap_or_default();
        return Some(Said::Here {
            page,
            name,
            hand: hand(),
        });
    }
    if let Some(id) = text_of(&v, "do") {
        return Button::named(&id).map(Said::Tapped);
    }
    if let Some(name) = text_of(&v, "add") {
        return Some(Said::Adds(name, hand()));
    }
    match text_of(&v, "peer")?.as_str() {
        "joined" => Some(Said::Joined),
        "left" => Some(Said::Left),
        _ => None,
    }
}

/// Puts what comes in `inbox`: from the phone `from`, or if none is given,
/// from the one each message begins with.
fn hearing(inbox: &Inbox, from: Option<String>) -> Closure<dyn FnMut(MessageEvent)> {
    let inbox = inbox.clone();
    Closure::new(move |e: MessageEvent| {
        let Some(text) = e.data().as_string() else {
            return;
        };
        let (id, said) = match &from {
            Some(id) => (&**id, &*text),
            None => match text.split_once(':') {
                Some(parts) => parts,
                None => return,
            },
        };
        if let Some(said) = parse(said) {
            inbox.borrow_mut().push(Heard::From(id.to_owned(), said));
        }
    })
}

/// The way to the relay.
pub struct Relay {
    room: String,
    /// The relay's address, given on the page's, if not beside the page.
    given: Option<String>,
    socket: Option<WebSocket>,
    inbox: Inbox,
    /// When to try the relay again, once the socket is closed.
    retry_at: f64,
    tries: u32,
    /// What hears the socket, kept as long as it is.
    heard: Option<Closure<dyn FnMut(MessageEvent)>>,
}

impl Relay {
    pub fn new() -> Relay {
        Relay {
            room: room(),
            given: relay_given(),
            socket: None,
            inbox: Rc::default(),
            retry_at: f64::NEG_INFINITY,
            tries: 0,
            heard: None,
        }
    }

    /// Its folder of rooms, as a WebSocket address.
    fn rooms(&self) -> String {
        let given = self.given.clone();
        let base = given.unwrap_or_else(|| format!("{}pair/", folder()));
        let base = base.trim_end_matches('/').replacen("http", "ws", 1);
        format!("{base}/")
    }

    /// What the QR code takes a phone to.
    pub fn ball_url(&self) -> String {
        let mut url = format!("{}ball.html#room={}", folder(), self.room);
        if let Some(relay) = &self.given {
            url.push_str("&relay=");
            url.push_str(&String::from(js_sys::encode_uri_component(relay)));
        }
        url
    }

    /// Whether it is reached.
    pub fn open(&self) -> bool {
        self.socket
            .as_ref()
            .is_some_and(|s| s.ready_state() == WebSocket::OPEN)
    }

    /// Whether it has been reached for and not found.
    pub fn lost(&self) -> bool {
        self.tries > 0
    }

    /// Reaches for it, if it isn't reached and it's time; and says what has
    /// been said since, at page time `now`.
    pub fn poll(&mut self, now: f64) -> Vec<Heard> {
        let closed = self
            .socket
            .as_ref()
            .is_none_or(|s| s.ready_state() == WebSocket::CLOSED);
        if closed && now >= self.retry_at {
            if self.socket.is_some() {
                self.tries += 1;
                self.inbox.borrow_mut().push(Heard::Lost);
            }
            let wait = (0.5 * 2f64.powi(self.tries.min(5) as i32)).min(MOST_WAIT);
            self.retry_at = now + wait;
            self.connect();
        }
        if self.open() {
            self.tries = 0;
        }
        std::mem::take(&mut *self.inbox.borrow_mut())
    }

    fn connect(&mut self) {
        let url = format!("{}{}?role=game", self.rooms(), self.room);
        let Ok(socket) = WebSocket::new(&url) else {
            return;
        };
        let heard = hearing(&self.inbox, None);
        socket.set_onmessage(Some(heard.as_ref().unchecked_ref()));
        self.socket = Some(socket);
        self.heard = Some(heard);
    }

    /// Tells the phone `id` `message`, a line of JSON, if it can be told.
    pub fn send(&self, id: &str, message: &str) {
        if let Some(s) = self.socket.as_ref().filter(|_| self.open()) {
            let _ = s.send_with_str(&format!("{id}:{message}"));
        }
    }
}

/// A way straight to the phone, once it has opened.
struct Direct {
    peer: RtcPeerConnection,
    channel: RtcDataChannel,
    _heard: Closure<dyn FnMut(MessageEvent)>,
    _gathered: Closure<dyn FnMut()>,
}

impl Drop for Direct {
    fn drop(&mut self) {
        self.channel.set_onmessage(None);
        self.peer.set_onicegatheringstatechange(None);
        self.peer.close();
    }
}

/// The way to one phone.
pub struct Way {
    id: String,
    direct: Option<Direct>,
    offered_at: f64,
    offers: u32,
}

impl Way {
    pub fn new(id: String) -> Way {
        Way {
            id,
            direct: None,
            offered_at: f64::NEG_INFINITY,
            offers: 0,
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    /// Whether the phone is talked to straight.
    pub fn direct(&self) -> bool {
        self.direct
            .as_ref()
            .is_some_and(|d| d.channel.ready_state() == RtcDataChannelState::Open)
    }

    /// Offers, at page time `now`, to talk straight to the phone, if they
    /// don't and it is worth another try. No server beyond the relay is
    /// asked, so it only opens on a network they share.
    pub fn offer(&mut self, relay: &Relay, now: f64) {
        if self.direct() {
            // It can be done, so it is worth doing again if it is lost.
            self.offers = 0;
            return;
        }
        if self.offers >= OFFERS || now < self.offered_at + OFFER_EVERY {
            return;
        }
        self.offered_at = now;
        self.offers += 1;
        self.direct = None;
        let (Some(socket), Ok(peer)) = (relay.socket.clone(), RtcPeerConnection::new()) else {
            return;
        };
        // A reading lost is not worth waiting for: the next is on its way.
        let how = RtcDataChannelInit::new();
        how.set_ordered(false);
        how.set_max_retransmits(0);
        let channel = peer.create_data_channel_with_data_channel_dict("ball", &how);
        let heard = hearing(&relay.inbox, Some(self.id.clone()));
        channel.set_onmessage(Some(heard.as_ref().unchecked_ref()));
        // The offer goes once it says every way here.
        let (found, id) = (peer.clone(), self.id.clone());
        let gathered = Closure::<dyn FnMut()>::new(move || {
            if found.ice_gathering_state() == RtcIceGatheringState::Complete
                && let Some(offer) = found.local_description()
            {
                let offer = quoted(&offer.sdp());
                let _ = socket.send_with_str(&format!(r#"{id}:{{"offer":{offer}}}"#));
            }
        });
        peer.set_onicegatheringstatechange(Some(gathered.as_ref().unchecked_ref()));
        let offering = peer.clone();
        spawn_local(async move {
            if let Ok(offer) = JsFuture::from(offering.create_offer()).await {
                let _ = JsFuture::from(offering.set_local_description(offer.unchecked_ref())).await;
            }
        });
        self.direct = Some(Direct {
            peer,
            channel,
            _heard: heard,
            _gathered: gathered,
        });
    }

    /// Takes the phone's `answer` to an offer.
    pub fn answered(&self, answer: &str) {
        let Some(d) = &self.direct else { return };
        let answer_is = RtcSessionDescriptionInit::new(RtcSdpType::Answer);
        answer_is.set_sdp(answer);
        let set = d.peer.set_remote_description(&answer_is);
        spawn_local(async move {
            let _ = JsFuture::from(set).await;
        });
    }

    /// Goes back to the relay: the phone's page has gone or changed, or the
    /// straight way has fallen silent.
    pub fn undirect(&mut self, relay: &Relay) {
        if self.direct.take().is_some() {
            relay.send(&self.id, r#"{"undirect":1}"#);
        }
    }

    /// Lets a phone's new page be offered to afresh.
    pub fn renew(&mut self, relay: &Relay) {
        self.undirect(relay);
        self.offered_at = f64::NEG_INFINITY;
        self.offers = 0;
    }

    /// Pings the phone at page time `now`, the quickest way there is.
    pub fn ping(&self, relay: &Relay, now: f64) {
        let message = format!(r#"{{"ping":{now}}}"#);
        match self.direct.as_ref().filter(|_| self.direct()) {
            Some(d) => {
                let _ = d.channel.send_with_str(&message);
            }
            None => relay.send(&self.id, &message),
        }
    }
}

/// `text` as a JSON string, quotes and all.
pub fn quoted(text: &str) -> String {
    JSON::stringify(&text.into())
        .ok()
        .and_then(|s| s.as_string())
        .unwrap_or_else(|| "\"\"".to_owned())
}
