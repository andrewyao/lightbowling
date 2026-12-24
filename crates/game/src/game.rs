//! A game between one to three players: whose turn it is, the pins that
//! stand, and what each ball comes to.

use glam::Vec3;

use crate::lane::{Body, Hit, Roll, Shot, Throw, rack};
use crate::score::{Card, Length};

/// Seconds a strike and a spare are made a fuss of, a ball that is neither
/// is looked at, and the pins take to be cleared and set.
pub const STRIKE_LASTS: f32 = 4.2;
pub const SPARE_LASTS: f32 = 3.0;
pub const LOOKS: f32 = 1.1;
pub const SWEEP_LASTS: f32 = 2.6;

#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub name: String,
    pub card: Card,
    /// Whether the rails are up when they bowl.
    pub rails: bool,
}

/// What is worth a fuss.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Mark {
    /// So many in a row, this one with them.
    Strike(usize),
    Spare,
}

/// The pins as a ball left them, being cleared, and those set for the next.
#[derive(Clone, Debug, PartialEq)]
pub struct Sweep {
    pub ball: Body,
    pub pins: Vec<Body>,
    pub shot: Shot,
    pub mark: Option<Mark>,
    /// Pins that go on standing, or a new rack.
    pub next: Vec<Vec3>,
}

#[derive(Debug)]
pub enum Phase {
    /// The bowler lines the ball up.
    Aiming,
    Rolling(Box<Roll>),
    /// A strike or a spare.
    Celebrating(Sweep),
    /// The pins are cleared and set.
    Settling(Sweep),
    Over,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Event {
    Released,
    Hit(Hit),
    /// It came to so many pins, and was neither a strike nor a spare.
    Fell(u8),
    Marked(Mark),
    Sweeping,
    /// It is a player's turn to bowl.
    Turn(usize),
    Over,
}

#[derive(Debug)]
pub struct Game {
    players: Vec<Player>,
    length: Length,
    bowler: usize,
    pins: Vec<Vec3>,
    pub phase: Phase,
    /// Seconds since the phase began.
    pub since: f32,
}

impl Game {
    /// `None` without a player to bowl.
    pub fn new(names: Vec<String>, length: Length) -> Option<Game> {
        if names.is_empty() {
            return None;
        }
        let players = names
            .into_iter()
            .map(|name| Player {
                name,
                card: Card::new(length),
                rails: false,
            })
            .collect();
        Some(Game {
            players,
            length,
            bowler: 0,
            pins: rack().to_vec(),
            phase: Phase::Aiming,
            since: 0.0,
        })
    }

    pub fn players(&self) -> &[Player] {
        &self.players
    }

    pub fn length(&self) -> Length {
        self.length
    }

    /// Whose turn it is, by their place.
    pub fn bowler(&self) -> usize {
        self.bowler
    }

    /// Puts the rails up, or down, for the player at `place`, from their
    /// next ball on.
    pub fn set_rails(&mut self, place: usize, up: bool) {
        if let Some(p) = self.players.get_mut(place) {
            p.rails = up;
        }
    }

    /// The pins that stand for the next ball.
    pub fn pins(&self) -> &[Vec3] {
        &self.pins
    }

    /// Bowls, if a ball is to be bowled. Says whether it was.
    pub fn throw(&mut self, throw: Throw) -> bool {
        let aiming = matches!(self.phase, Phase::Aiming);
        if aiming {
            let rails = self.players[self.bowler].rails;
            let roll = Roll::new(throw, &self.pins, rails);
            self.enter(Phase::Rolling(Box::new(roll)));
        }
        aiming
    }

    /// Passes the bowler over for this frame, if they are yet to bowl.
    pub fn skip(&mut self) -> Vec<Event> {
        if !matches!(self.phase, Phase::Aiming) {
            return Vec::new();
        }
        self.players[self.bowler].card.skip();
        self.pins = rack().to_vec();
        vec![self.go_on(true)]
    }

    /// The same players from the start.
    pub fn again(&mut self) {
        for p in &mut self.players {
            p.card = Card::new(self.length);
        }
        self.bowler = 0;
        self.pins = rack().to_vec();
        self.enter(Phase::Aiming);
    }

    /// The places of those with the most, once it is over.
    pub fn winners(&self) -> Vec<usize> {
        let most = self.players.iter().map(|p| p.card.total()).max();
        (0..self.players.len())
            .filter(|&i| Some(self.players[i].card.total()) == most)
            .collect()
    }

    fn enter(&mut self, phase: Phase) {
        self.phase = phase;
        self.since = 0.0;
    }

    /// Runs `dt` seconds on.
    pub fn advance(&mut self, dt: f32) -> Vec<Event> {
        let fresh = self.since == 0.0;
        self.since += dt;
        let mut events = Vec::new();
        match &mut self.phase {
            Phase::Aiming | Phase::Over => {}
            Phase::Rolling(roll) => {
                if fresh {
                    events.push(Event::Released);
                }
                events.extend(roll.advance(dt).into_iter().map(Event::Hit));
                if let Some(shot) = roll.over().cloned() {
                    let now = roll.now();
                    let (mark, frame_over) = self.mark_down(&shot);
                    let sweep = Sweep {
                        ball: now.ball,
                        pins: now.pins,
                        next: if frame_over || shot.left.is_empty() {
                            rack().to_vec()
                        } else {
                            shot.left.clone()
                        },
                        shot,
                        mark,
                    };
                    match mark {
                        Some(mark) => {
                            events.push(Event::Marked(mark));
                            self.enter(Phase::Celebrating(sweep));
                        }
                        None => {
                            events.push(Event::Fell(sweep.shot.fell));
                            self.enter(Phase::Settling(sweep));
                            // It is looked at first.
                            self.since = -LOOKS;
                        }
                    }
                }
            }
            Phase::Celebrating(sweep) => {
                let lasts = match sweep.mark {
                    Some(Mark::Strike(_)) => STRIKE_LASTS,
                    _ => SPARE_LASTS,
                };
                if self.since >= lasts {
                    let sweep = sweep.clone();
                    self.enter(Phase::Settling(sweep));
                    events.push(Event::Sweeping);
                }
            }
            Phase::Settling(sweep) => {
                if self.since >= 0.0 && self.since - dt < 0.0 {
                    events.push(Event::Sweeping);
                }
                if self.since >= SWEEP_LASTS {
                    self.pins = std::mem::take(&mut sweep.next);
                    let card = &self.players[self.bowler].card;
                    let started = card.frames().len() > card.frame();
                    events.push(self.go_on(!started));
                }
            }
        }
        events
    }

    /// Writes `shot` on the bowler's card. Says if it was a strike or a
    /// spare, and whether that was their frame.
    fn mark_down(&mut self, shot: &Shot) -> (Option<Mark>, bool) {
        let card = &mut self.players[self.bowler].card;
        let frame = card.frame();
        card.roll(shot.fell);
        let mark = match card.marks(frame).last().map(String::as_str) {
            Some("X") => Some(Mark::Strike(card.streak())),
            Some("/") => Some(Mark::Spare),
            _ => None,
        };
        (mark, card.frame() != frame)
    }

    /// On to the next ball: another player's, if the bowler's frame is over.
    fn go_on(&mut self, frame_over: bool) -> Event {
        if frame_over {
            self.bowler = (self.bowler + 1) % self.players.len();
        }
        if self.players.iter().all(|p| p.card.done()) {
            self.enter(Phase::Over);
            return Event::Over;
        }
        self.enter(Phase::Aiming);
        Event::Turn(self.bowler)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lane::WIDEST;

    fn game(players: usize, length: Length) -> Game {
        let names = ["Ana", "Ben", "Cy"][..players].iter();
        Game::new(names.map(|n| (*n).to_owned()).collect(), length).unwrap()
    }

    /// Bowls and waits for the next ball, or the end.
    fn bowl(g: &mut Game, throw: Throw) -> Vec<Event> {
        assert!(g.throw(throw));
        let mut events = Vec::new();
        while !matches!(g.phase, Phase::Aiming | Phase::Over) {
            events.extend(g.advance(1.0 / 30.0));
        }
        events
    }

    fn gutter() -> Throw {
        Throw::new(WIDEST, 1.0, 0.0)
    }

    #[test]
    fn nobody_makes_no_game() {
        assert!(Game::new(Vec::new(), Length::Ten).is_none());
    }

    #[test]
    fn players_take_turns_a_frame_each_to_the_end() {
        let mut g = game(3, Length::Five);
        let mut turns = Vec::new();
        let mut last = Vec::new();
        while !matches!(g.phase, Phase::Over) {
            turns.push(g.bowler());
            last = bowl(&mut g, gutter());
        }
        assert_eq!(turns, [0, 0, 1, 1, 2, 2].repeat(5));
        assert_eq!(last.last(), Some(&Event::Over));
        assert_eq!(g.winners(), [0, 1, 2]);
        assert!(!g.throw(gutter()));
        g.again();
        assert!(matches!(g.phase, Phase::Aiming));
        assert_eq!(g.players()[2].card.frames().len(), 0);
    }

    #[test]
    fn pins_left_stand_for_the_second_ball_and_a_new_rack_for_the_next_frame() {
        let mut g = game(1, Length::Ten);
        let events = bowl(&mut g, Throw::new(0.021, 0.6, 0.0));
        let fell = g.players()[0].card.frames()[0][0];
        assert!((1..10).contains(&fell), "{fell}");
        assert!(events.contains(&Event::Fell(fell)));
        assert_eq!(g.pins().len(), usize::from(10 - fell));
        bowl(&mut g, gutter());
        assert_eq!(g.pins().len(), 10);
        assert_eq!(g.players()[0].card.frame(), 1);
    }

    #[test]
    fn nothing_is_bowled_while_a_ball_is_on_its_way() {
        let mut g = game(1, Length::Ten);
        assert!(g.throw(gutter()));
        g.advance(0.1);
        assert!(!g.throw(gutter()));
        assert_eq!(g.skip(), []);
    }

    #[test]
    fn a_strike_is_the_whole_frame_and_a_fuss_is_made() {
        // Whichever throw it takes, one of these is a strike.
        let throw = (0..60)
            .map(|i| Throw::new(0.002 + i as f32 * 0.0001, 0.6, 0.0))
            .find(|t| Roll::new(*t, &rack(), false).finish().fell == 10)
            .expect("the pocket strikes");
        let mut g = game(2, Length::Ten);
        let events = bowl(&mut g, throw);
        assert!(events.contains(&Event::Marked(Mark::Strike(1))));
        assert_eq!(g.bowler(), 1);
        bowl(&mut g, gutter());
        bowl(&mut g, gutter());
        let events = bowl(&mut g, throw);
        assert!(events.contains(&Event::Marked(Mark::Strike(2))));
    }

    #[test]
    fn rails_are_up_only_for_whoever_wants_them() {
        let mut g = game(2, Length::Five);
        g.set_rails(1, true);
        bowl(&mut g, gutter());
        bowl(&mut g, gutter());
        assert_eq!(g.players()[0].card.total(), 0);
        bowl(&mut g, gutter());
        assert!(g.players()[1].card.total() > 0);
        g.again();
        assert!(g.players()[1].rails, "and stay so for another game");
    }

    #[test]
    fn a_player_who_is_gone_is_passed_over() {
        let mut g = game(2, Length::Five);
        assert_eq!(g.skip(), [Event::Turn(1)]);
        assert_eq!(g.players()[0].card.frames(), [vec![0, 0]]);
        assert_eq!(g.pins().len(), 10);
    }
}
