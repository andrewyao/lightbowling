//! What the players are told, on the screen and on each phone, and which
//! buttons a phone has.

use game::{Game, Mark, Phase, Shot};

use crate::lobby::{Hand, Lobby, MOST, Refused};
use crate::phone::Hint;
use crate::session::Session;

/// A button on a phone's page.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Button {
    Start,
    /// A game of five frames, or of ten.
    Five,
    Ten,
    /// Share the phone with another player, whose name the page asks for.
    Add,
    /// Give up the seat of the player at this place.
    Remove(usize),
    /// Put up, or down, what keeps the ball of the player at this place out
    /// of the gutters.
    Bumpers(usize),
    /// The bowler has been handed the phone they share.
    Mine,
    /// Pass over a bowler whose phone has gone quiet.
    Skip,
    Again,
    /// Back to the lobby, for others to join.
    Lobby,
    /// Record how the phone is moved.
    Record,
}

impl Button {
    /// What the phone's page calls it: a word, and whose it is if that
    /// matters.
    pub fn id(self) -> String {
        let word = match self {
            Button::Start => "start",
            Button::Five => "five",
            Button::Ten => "ten",
            Button::Add => "add",
            Button::Remove(place) => return format!("remove {place}"),
            Button::Bumpers(place) => return format!("bumpers {place}"),
            Button::Mine => "mine",
            Button::Skip => "skip",
            Button::Again => "again",
            Button::Lobby => "lobby",
            Button::Record => "record",
        };
        word.to_owned()
    }

    /// The one the page calls `id`.
    pub fn named(id: &str) -> Option<Button> {
        let (word, place) = match id.split_once(' ') {
            Some((word, place)) => (word, Some(place.parse().ok()?)),
            None => (id, None),
        };
        Some(match (word, place) {
            ("start", None) => Button::Start,
            ("five", None) => Button::Five,
            ("ten", None) => Button::Ten,
            ("add", None) => Button::Add,
            ("remove", Some(place)) => Button::Remove(place),
            ("bumpers", Some(place)) => Button::Bumpers(place),
            ("mine", None) => Button::Mine,
            ("skip", None) => Button::Skip,
            ("again", None) => Button::Again,
            ("lobby", None) => Button::Lobby,
            ("record", None) => Button::Record,
            _ => return None,
        })
    }
}

/// What to tell someone: a headline, and what to do about it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Words {
    pub title: String,
    pub line: String,
}

impl Words {
    fn new(title: impl Into<String>, line: impl Into<String>) -> Words {
        Words {
            title: title.into(),
            line: line.into(),
        }
    }
}

/// What a seated phone shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Page {
    pub words: Words,
    pub buttons: Vec<Button>,
    /// Whether it is to say how it moves.
    pub moves: bool,
}

/// Who bowls, and with what.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Bowler {
    Phone(Hint),
    /// By a phone they share, and have yet to be handed.
    Awaiting,
    /// A phone that has stopped answering, and whether for long enough that
    /// they may be passed over.
    Quiet(bool),
    Keys,
}

fn plural(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

fn streak(run: usize) -> &'static str {
    match run {
        0 | 1 => "Strike!",
        2 => "Double!",
        3 => "Turkey!",
        _ => "On fire!",
    }
}

fn mark(mark: Mark) -> Words {
    match mark {
        Mark::Strike(run) if run > 3 => Words::new(streak(run), format!("{run} strikes in a row")),
        Mark::Strike(run) => Words::new(streak(run), ""),
        Mark::Spare => Words::new("Spare!", ""),
    }
}

fn shot(shot: &Shot) -> Words {
    match (shot.fell, shot.gutter) {
        (0, true) => Words::new("Gutter ball", ""),
        (0, false) => Words::new("Missed", ""),
        (n, _) => Words::new(plural(usize::from(n), "pin"), ""),
    }
}

fn result(g: &Game) -> Words {
    let players = g.players();
    let most = players.iter().map(|p| p.card.total()).max().unwrap_or(0);
    match g.winners()[..] {
        _ if players.len() == 1 => Words::new(format!("{most} points"), ""),
        [one] => Words::new(
            format!("{} wins!", players[one].name),
            format!("{most} points"),
        ),
        ref many => {
            let names: Vec<&str> = many.iter().map(|&i| &*players[i].name).collect();
            Words::new(
                format!("{} tie", names.join(" and ")),
                format!("{most} points each"),
            )
        }
    }
}

/// Whether whoever bowls has yet to bowl a ball of this game.
fn first(g: &Game) -> bool {
    g.players()[g.bowler()].card.marks(0).is_empty()
}

/// How good bowlers with this `hand` do it.
fn hook(hand: Hand) -> String {
    let [aim, turn] = [hand.id(), hand.other().id()];
    format!("To hook it, aim a little {aim} and turn your wrist {turn} as you swing")
}

/// Whether the screen shows how to stand: as someone lines up their first
/// ball, until they swing.
pub fn stance(s: &Session, bowler: Bowler) -> bool {
    let lining = matches!(bowler, Bowler::Phone(_)) && s.aiming() && s.held.back < 0.1;
    lining && s.game.as_ref().is_some_and(first)
}

/// What the screen says over the lanes.
pub fn screen(s: &Session, bowler: Bowler) -> Words {
    let Some(g) = &s.game else {
        return Words::default();
    };
    let name = &g.players()[g.bowler()].name;
    match &g.phase {
        Phase::Aiming => {
            let hint = match bowler {
                Bowler::Keys => "Arrows aim, Q and E spin. Hold Space, and let go to bowl",
                Bowler::Quiet(false) => {
                    return Words::new(
                        name,
                        "Their phone has gone quiet. Wake it, and keep its page open",
                    );
                }
                Bowler::Quiet(true) => {
                    return Words::new(
                        name,
                        "Their phone has gone quiet. Another player can skip them",
                    );
                }
                Bowler::Awaiting => "Take the phone, and tap the button on it",
                Bowler::Phone(Hint::Settle) => {
                    "Stand in the middle, arm straight, phone at the centre pin. Hold still"
                }
                Bowler::Phone(Hint::Steady) => "Hold steady",
                Bowler::Phone(Hint::Ready) if first(g) => {
                    "Where you held still is dead centre. Point off it to bowl at an angle, then swing"
                }
                Bowler::Phone(Hint::Ready) => return Words::new(name, hook(s.hand())),
                Bowler::Phone(Hint::Gentle) => "Too gentle. Hold still, then swing a little faster",
            };
            Words::new(name, hint)
        }
        Phase::Rolling(_) => Words::default(),
        Phase::Celebrating(sweep) => match sweep.mark {
            // The alley's own sign says the rest.
            Some(Mark::Strike(0 | 1) | Mark::Spare) | None => Words::default(),
            Some(m) => mark(m),
        },
        // Named only while they are looked at: a mark has been already.
        Phase::Settling(sweep) if sweep.mark.is_none() && s.since() < 0.6 => shot(&sweep.shot),
        Phase::Settling(_) => Words::default(),
        Phase::Over => result(g),
    }
}

/// What the lobby says under its code.
pub fn waiting(lobby: &Lobby) -> String {
    match lobby.seats().len() {
        0 => "Scan with your phone's camera".to_owned(),
        MOST => "Everyone's in. Tap Start on a phone".to_owned(),
        n => format!("Tap Start on a phone, or {} more can join", MOST - n),
    }
}

/// What the phone `id`, which has joined, shows.
pub fn phone(s: &Session, lobby: &Lobby, id: &str, bowler: Bowler) -> Page {
    let bumpers = || lobby.places(id).map(Button::Bumpers);
    let Some(g) = &s.game else {
        let mut buttons = Vec::new();
        let line = if lobby.hosts(id) {
            buttons.extend([Button::Five, Button::Ten]);
            "Choose how long to play. Start when everyone has joined".to_owned()
        } else {
            let host = lobby.seats().first().map_or("", |h| &*h.name);
            format!("{host} chooses how long to play. Anyone can start")
        };
        for (nth, place) in lobby.places(id).enumerate() {
            buttons.push(Button::Bumpers(place));
            // Whoever joined with it leaves by closing the page.
            if nth > 0 {
                buttons.push(Button::Remove(place));
            }
        }
        if lobby.seats().len() < MOST {
            buttons.push(Button::Add);
        }
        buttons.extend([Button::Start, Button::Record]);
        return Page {
            words: Words::new("You're in!", line),
            buttons,
            moves: false,
        };
    };
    if matches!(g.phase, Phase::Over) {
        return Page {
            words: result(g),
            buttons: vec![Button::Again, Button::Lobby],
            moves: false,
        };
    }
    let quiet = bowler == Bowler::Quiet(true);
    let name = &g.players()[g.bowler()].name;
    if !lobby.owns(id, g.bowler()) {
        let skips = quiet && matches!(g.phase, Phase::Aiming);
        let line = if skips {
            "Their phone has gone quiet"
        } else {
            "Hold tight until your turn"
        };
        // Not on their own turn, when a hand is about to close on the phone.
        let mut buttons = Vec::new();
        if skips {
            buttons.push(Button::Skip);
        }
        buttons.extend(bumpers());
        buttons.push(Button::Lobby);
        return Page {
            words: Words::new(format!("{name} is bowling"), line),
            buttons,
            moves: false,
        };
    }
    if bowler == Bowler::Awaiting && matches!(g.phase, Phase::Aiming) {
        return Page {
            words: Words::new(
                format!("{name}'s turn"),
                format!("Pass the phone to {name}. It won't bowl until they tap"),
            ),
            buttons: vec![Button::Mine, Button::Bumpers(g.bowler()), Button::Lobby],
            moves: false,
        };
    }
    let words = match &g.phase {
        Phase::Aiming => match bowler {
            Bowler::Phone(Hint::Ready) => {
                Words::new("Swing!", format!("Grip firmly. {}", hook(s.hand())))
            }
            Bowler::Phone(Hint::Steady) => Words::new(
                "Hold steady",
                "Point left or right of dead centre to bowl at an angle",
            ),
            Bowler::Phone(Hint::Gentle) => {
                Words::new("Too gentle", "Hold still, then swing a little faster")
            }
            _ => Words::new(
                "Your turn",
                "Stand as if in the middle of the lane. Arm straight, phone pointed at the centre pin. Hold still: that is dead centre",
            ),
        },
        Phase::Celebrating(sweep) | Phase::Settling(sweep) => match sweep.mark {
            Some(m) => mark(m),
            None => shot(&sweep.shot),
        },
        _ => Words::new("Rolling…", ""),
    };
    Page {
        words,
        buttons: vec![Button::Lobby],
        moves: matches!(g.phase, Phase::Aiming),
    }
}

/// What a phone that may not play is told.
pub fn refused(why: Refused) -> Words {
    match why {
        Refused::Nameless => Words::new("What's your name?", "Type a name to join"),
        Refused::Full => Words::new("The game is full", "Three are playing already"),
        Refused::Started => Words::new("They've started", "Join once this game is over"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quality::Quality;
    use game::{Length, Throw};

    fn table(players: usize) -> (Session, Lobby) {
        let mut lobby = Lobby::default();
        for (id, name) in [("a", "Ana"), ("b", "Ben"), ("c", "Cy")]
            .into_iter()
            .take(players)
        {
            lobby.join(id, name, Hand::Right, false).unwrap();
        }
        let mut s = Session::new(1, Quality::Low);
        s.start(Game::new(lobby.names(), Length::Five).unwrap());
        (s, lobby)
    }

    const READY: Bowler = Bowler::Phone(Hint::Ready);

    #[test]
    fn only_the_host_chooses_the_length_and_anyone_may_start() {
        let (_, lobby) = table(2);
        let s = Session::new(1, Quality::Low);
        let [host, guest] = ["a", "b"].map(|id| phone(&s, &lobby, id, READY).buttons);
        assert!(host.contains(&Button::Five) && host.contains(&Button::Start));
        assert!(!guest.contains(&Button::Five) && guest.contains(&Button::Start));
    }

    #[test]
    fn only_the_bowlers_phone_says_how_it_moves_and_only_to_bowl() {
        let (mut s, lobby) = table(3);
        let moves = |s: &Session| ["a", "b", "c"].map(|id| phone(s, &lobby, id, READY).moves);
        assert_eq!(moves(&s), [true, false, false]);
        s.throw(Throw::new(0.0, 0.5, 0.0));
        assert_eq!(moves(&s), [false; 3]);
    }

    #[test]
    fn anyone_may_have_bumpers_but_not_change_them_as_they_bowl() {
        let (s, lobby) = table(2);
        let has = |s: &Session, place: usize| {
            let page = phone(s, &lobby, ["a", "b"][place], READY);
            page.buttons.contains(&Button::Bumpers(place))
        };
        assert!(!has(&s, 0) && has(&s, 1));
        let lobbying = Session::new(1, Quality::Low);
        assert!(has(&lobbying, 0) && has(&lobbying, 1));
    }

    #[test]
    fn a_quiet_bowler_may_be_skipped_by_the_others_after_a_while() {
        let (s, lobby) = table(2);
        let skips = |b| phone(&s, &lobby, "b", b).buttons.contains(&Button::Skip);
        assert!(!skips(READY) && !skips(Bowler::Quiet(false)) && skips(Bowler::Quiet(true)));
        assert!(screen(&s, Bowler::Quiet(true)).line.contains("skip"));
    }

    #[test]
    fn a_hook_starts_on_the_side_of_the_hand_that_bowls_it() {
        let (mut s, lobby) = table(2);
        for (hand, told) in [
            (Hand::Right, "aim a little right and turn your wrist left"),
            (Hand::Left, "aim a little left and turn your wrist right"),
        ] {
            s.hands = vec![hand, hand.other()];
            assert!(phone(&s, &lobby, "a", READY).words.line.contains(told));
        }
    }

    #[test]
    fn how_to_stand_is_shown_until_a_players_first_swing() {
        let (mut s, _) = table(1);
        let settling = Bowler::Phone(Hint::Settle);
        assert!(stance(&s, settling) && stance(&s, READY));
        assert!(!stance(&s, Bowler::Keys) && !stance(&s, Bowler::Awaiting));
        s.held.back = 0.5;
        assert!(!stance(&s, READY), "they have begun to swing");
        s.held.back = 0.0;
        s.throw(Throw::new(0.05, 0.5, 0.0));
        while !s.aiming() {
            assert!(!stance(&s, settling));
            s.tick(0.1);
        }
        assert!(!stance(&s, settling), "they have bowled");
    }

    #[test]
    fn a_tie_names_everyone_who_shares_it() {
        let (mut s, _) = table(2);
        while !matches!(s.game.as_ref().unwrap().phase, Phase::Over) {
            s.skip();
        }
        assert_eq!(screen(&s, READY).title, "Ana and Ben tie");
    }

    #[test]
    fn every_button_has_its_own_name() {
        use Button::*;
        let all = [
            Start,
            Five,
            Ten,
            Add,
            Remove(2),
            Bumpers(0),
            Bumpers(1),
            Mine,
            Skip,
            Again,
            Lobby,
            Record,
        ];
        for b in all {
            assert_eq!(Button::named(&b.id()), Some(b));
        }
        for not in ["", "bumpers", "bumpers x", "start 1", "jump"] {
            assert_eq!(Button::named(not), None, "{not}");
        }
    }

    #[test]
    fn a_shared_phone_has_only_its_own_players_buttons() {
        let (_, mut lobby) = table(2);
        lobby.add("a", "Kim", Hand::Right);
        let s = Session::new(1, Quality::Low);
        let [a, b] = ["a", "b"].map(|id| phone(&s, &lobby, id, READY).buttons);
        let theirs = [Button::Bumpers(0), Button::Bumpers(2), Button::Remove(2)];
        assert!(theirs.iter().all(|t| a.contains(t) && !b.contains(t)));
        assert!(!a.contains(&Button::Remove(0)));
        assert!(!a.contains(&Button::Add), "there is no room");
        lobby.remove(2);
        assert!(phone(&s, &lobby, "b", READY).buttons.contains(&Button::Add));
    }

    #[test]
    fn a_phone_being_passed_does_not_bowl_until_it_is_taken() {
        let (_, mut lobby) = table(1);
        lobby.add("a", "Kim", Hand::Right);
        let mut s = Session::new(1, Quality::Low);
        s.start(Game::new(lobby.names(), Length::Five).unwrap());
        s.skip();
        while !s.aiming() {
            s.tick(0.1);
        }
        let passing = phone(&s, &lobby, "a", Bowler::Awaiting);
        assert!(!passing.moves && passing.words.title.contains("Kim"));
        assert!(passing.buttons.contains(&Button::Mine));
        assert!(passing.buttons.contains(&Button::Bumpers(1)));
        let taken = phone(&s, &lobby, "a", READY);
        assert!(taken.moves && !taken.buttons.contains(&Button::Mine));
    }
}
