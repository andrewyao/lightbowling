//! What the players are told, on the screen and on each phone, and which
//! buttons a phone has.

use game::{Game, Mark, Phase, Shot};

use crate::lobby::{Lobby, MOST, Refused};
use crate::phone::Hint;
use crate::session::Session;

/// A button on a phone's page.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Button {
    Start,
    /// A game of five frames, or of ten.
    Five,
    Ten,
    /// Pass over a bowler whose phone has gone quiet.
    Skip,
    Again,
    /// Back to the lobby, for others to join.
    Lobby,
    /// Record how the phone is moved.
    Record,
}

impl Button {
    pub const ALL: [Button; 7] = [
        Button::Start,
        Button::Five,
        Button::Ten,
        Button::Skip,
        Button::Again,
        Button::Lobby,
        Button::Record,
    ];

    /// What the phone's page calls it.
    pub fn id(self) -> &'static str {
        match self {
            Button::Start => "start",
            Button::Five => "five",
            Button::Ten => "ten",
            Button::Skip => "skip",
            Button::Again => "again",
            Button::Lobby => "lobby",
            Button::Record => "record",
        }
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
                Bowler::Phone(Hint::Settle) => "Point the phone at the screen, and hold it still",
                Bowler::Phone(Hint::Steady) => "Hold steady",
                Bowler::Phone(Hint::Ready) => "Aim, then swing to bowl",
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

/// What the phone at `place` shows.
pub fn phone(s: &Session, lobby: &Lobby, place: usize, bowler: Bowler) -> Page {
    let Some(g) = &s.game else {
        let mut buttons = Vec::new();
        let line = if place == 0 {
            buttons.extend([Button::Five, Button::Ten]);
            "Choose how long to play. Start when everyone has joined".to_owned()
        } else {
            let host = lobby.seats().first().map_or("", |h| &*h.name);
            format!("{host} chooses how long to play. Anyone can start")
        };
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
    if g.bowler() != place {
        let name = &g.players()[g.bowler()].name;
        let skips = quiet && matches!(g.phase, Phase::Aiming);
        let line = if skips {
            "Their phone has gone quiet"
        } else {
            "Hold tight until your turn"
        };
        return Page {
            words: Words::new(format!("{name} is bowling"), line),
            buttons: if skips {
                vec![Button::Skip, Button::Lobby]
            } else {
                vec![Button::Lobby]
            },
            moves: false,
        };
    }
    let words = match &g.phase {
        Phase::Aiming => match bowler {
            Bowler::Phone(Hint::Ready) => Words::new(
                "Swing!",
                "Keep a firm grip. Turn your wrist to spin the ball",
            ),
            Bowler::Phone(Hint::Steady) => {
                Words::new("Hold steady", "Small movements aim the arrow")
            }
            Bowler::Phone(Hint::Gentle) => {
                Words::new("Too gentle", "Hold still, then swing a little faster")
            }
            _ => Words::new(
                "Your turn",
                "Point the top of the phone at the screen, and hold it still",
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
            lobby.join(id, name, false).unwrap();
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
        let [host, guest] = [0, 1].map(|p| phone(&s, &lobby, p, READY).buttons);
        assert!(host.contains(&Button::Five) && host.contains(&Button::Start));
        assert!(!guest.contains(&Button::Five) && guest.contains(&Button::Start));
    }

    #[test]
    fn only_the_bowlers_phone_says_how_it_moves_and_only_to_bowl() {
        let (mut s, lobby) = table(3);
        let moves = |s: &Session| [0, 1, 2].map(|p| phone(s, &lobby, p, READY).moves);
        assert_eq!(moves(&s), [true, false, false]);
        s.throw(Throw::new(0.0, 0.5, 0.0));
        assert_eq!(moves(&s), [false; 3]);
    }

    #[test]
    fn a_quiet_bowler_may_be_skipped_by_the_others_after_a_while() {
        let (s, lobby) = table(2);
        let skips = |b| phone(&s, &lobby, 1, b).buttons.contains(&Button::Skip);
        assert!(!skips(READY) && !skips(Bowler::Quiet(false)) && skips(Bowler::Quiet(true)));
        assert!(screen(&s, Bowler::Quiet(true)).line.contains("skip"));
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
        for (i, a) in Button::ALL.iter().enumerate() {
            assert_eq!(Button::ALL.iter().position(|b| b.id() == a.id()), Some(i));
        }
    }
}
