//! A sitting at the bowling: the game, and all that moves round it and has
//! no part in the score: the eye, the arm, the lights, the slow motion.

use game::game::SWEEP_LASTS;
use game::lane::{Body, HEAD};
use game::{Event, Game, Hit, Mark, Phase, Shot, Sweep, Throw};
use glam::Vec3;

use crate::camera::Camera;
use crate::lobby::Hand;
use crate::party::Party;
use crate::quality::Quality;

/// Something to be heard or felt, on the screen and on the phone.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Cue {
    Turn,
    /// The line is ready: a swing will bowl.
    Ready,
    Release,
    Gutter,
    Rail,
    Pins,
    Pin,
    Pit,
    Fell,
    /// How many in a row.
    Strike(usize),
    Spare,
    Sweep,
    Over,
}

/// How the bowler has the ball, by the phone or by the keys.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Held {
    /// Which way it is aimed, as `Throw` has it.
    pub angle: f32,
    /// How far back it is drawn, 0 to 1.
    pub back: f32,
    /// How the wrist is turned, in radians, + clockwise.
    pub roll: f32,
    /// Whether a swing now would bowl.
    pub ready: bool,
}

/// The pins and the ball where they are drawn, and the bar if it is out:
/// its front, and how far up it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub pins: Vec<Body>,
    pub ball: Option<Body>,
    pub bar: Option<[f32; 2]>,
}

/// How slowly a strike or a spare is shown, and for how long before and
/// after the ball meets the pins, in seconds of the roll.
const SLOWED: f32 = 0.27;
const SLOW: [f32; 2] = [0.10, 0.62];

#[derive(Debug)]
pub struct Session {
    pub game: Option<Game>,
    pub held: Held,
    /// Which hand each player bowls with, by their place.
    pub hands: Vec<Hand>,
    pub quality: Quality,
    pub seconds: f64,
    pub party: Party,
    pub camera: Camera,
    /// How sure the arrow is, easing to 1 as the line is ready.
    pub sure: f32,
    /// How the ball is drawn back, easing after `held`.
    pub back: f32,
    /// How far up the bumpers are, from 0 to 1.
    pub rails: f32,
    was_ready: bool,
}

pub fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Session {
    pub fn new(seed: u64, quality: Quality) -> Session {
        Session {
            game: None,
            held: Held::default(),
            hands: Vec::new(),
            quality,
            seconds: 0.0,
            party: Party::new(seed),
            camera: Camera::idle(0.0),
            sure: 0.0,
            back: 0.0,
            rails: 0.0,
            was_ready: false,
        }
    }

    pub fn start(&mut self, game: Game) {
        self.game = Some(game);
        self.camera = Camera::BOWLER;
        self.held = Held::default();
        self.party.end();
    }

    /// Back to the lobby.
    pub fn stop(&mut self) {
        self.game = None;
        self.party.end();
    }

    /// Whether a ball could be bowled now.
    pub fn aiming(&self) -> bool {
        self.game
            .as_ref()
            .is_some_and(|g| matches!(g.phase, Phase::Aiming))
    }

    /// Bowls, if the line is ready.
    pub fn throw(&mut self, throw: Throw) -> bool {
        self.aiming() && self.game.as_mut().is_some_and(|g| g.throw(throw))
    }

    /// Passes the bowler over.
    pub fn skip(&mut self) -> Vec<Cue> {
        let events = self.game.as_mut().map(Game::skip).unwrap_or_default();
        events
            .into_iter()
            .filter_map(|e| self.happened(e))
            .collect()
    }

    /// How fast time goes: slower as pins fly that will all go down.
    fn pace(&self) -> f32 {
        let Some(Phase::Rolling(roll)) = self.game.as_ref().map(|g| &g.phase) else {
            return 1.0;
        };
        let all = |shot: &Shot| shot.left.is_empty() && shot.fell > 0;
        match (roll.struck(), roll.foreseen()) {
            (Some(at), Some(shot)) if all(shot) => {
                let t = roll.clock() - at;
                if t > -SLOW[0] && t < SLOW[1] {
                    SLOWED
                } else {
                    1.0
                }
            }
            _ => 1.0,
        }
    }

    /// Runs `dt` seconds on.
    pub fn tick(&mut self, dt: f32) -> Vec<Cue> {
        self.seconds += f64::from(dt);
        self.party.step(dt);
        let mut cues = Vec::new();
        let pace = self.pace();
        let events = self.game.as_mut().map(|g| g.advance(dt * pace));
        for event in events.into_iter().flatten() {
            cues.extend(self.happened(event));
        }
        let ease = |over: f32| 1.0 - (-dt / over).exp();
        let aiming = self.aiming();
        let ready = aiming && self.held.ready;
        // Said once a ball: aiming quickly unreadies the line for a moment.
        if ready && !self.was_ready {
            cues.push(Cue::Ready);
        }
        self.was_ready = aiming && (ready || self.was_ready);
        self.sure += (f32::from(ready) - self.sure) * ease(0.14);
        let back = if aiming { self.held.back } else { 0.0 };
        self.back += (back - self.back) * ease(0.035);
        let rails = self
            .game
            .as_ref()
            .is_some_and(|g| g.players()[g.bowler()].rails);
        self.rails += (f32::from(rails) - self.rails) * ease(0.18);
        match &self.game {
            None => self.camera = Camera::idle(self.seconds as f32),
            Some(game) => {
                let ball = match &game.phase {
                    Phase::Rolling(roll) => Some(roll.now().ball.at),
                    _ => None,
                };
                self.camera.follow(&game.phase, game.since, ball, dt);
            }
        }
        cues
    }

    fn happened(&mut self, event: Event) -> Option<Cue> {
        Some(match event {
            Event::Released => Cue::Release,
            Event::Hit(Hit::Pins) => Cue::Pins,
            Event::Hit(Hit::Pin) => Cue::Pin,
            Event::Hit(Hit::Gutter) => Cue::Gutter,
            Event::Hit(Hit::Rail) => Cue::Rail,
            Event::Hit(Hit::Pit) => Cue::Pit,
            Event::Fell(_) => Cue::Fell,
            Event::Marked(mark) => {
                let whose = self.game.as_ref().map_or(0, Game::bowler);
                self.party
                    .begin(mark, whose, Vec3::new(0.0, 0.4, HEAD - 1.5));
                match mark {
                    Mark::Strike(run) => Cue::Strike(run),
                    Mark::Spare => Cue::Spare,
                }
            }
            Event::Sweeping => {
                self.party.end();
                Cue::Sweep
            }
            Event::Turn(_) => {
                self.held = Held::default();
                Cue::Turn
            }
            Event::Over => Cue::Over,
        })
    }

    /// Seconds into the phase the game is in.
    pub fn since(&self) -> f32 {
        self.game.as_ref().map_or(0.0, |g| g.since)
    }

    /// Whose ball is out.
    pub fn bowler(&self) -> usize {
        self.game.as_ref().map_or(0, Game::bowler)
    }

    /// The hand of whose ball is out.
    pub fn hand(&self) -> Hand {
        self.hands.get(self.bowler()).copied().unwrap_or_default()
    }

    /// The ball and the pins now. A ball in the hand is not among them.
    pub fn shown(&self) -> Shown {
        let rack = |pins: &[Vec3]| pins.iter().map(|&p| Body::standing(p)).collect();
        match self.game.as_ref().map(|g| (&g.phase, g.since, g.pins())) {
            None => Shown {
                pins: rack(&game::lane::rack()),
                ball: None,
                bar: None,
            },
            Some((Phase::Aiming | Phase::Over, _, pins)) => Shown {
                pins: rack(pins),
                ball: None,
                bar: None,
            },
            Some((Phase::Rolling(roll), ..)) => {
                let now = roll.now();
                Shown {
                    pins: now.pins,
                    ball: Some(now.ball),
                    bar: None,
                }
            }
            Some((Phase::Celebrating(sweep), ..)) => swept(sweep, 0.0),
            Some((Phase::Settling(sweep), since, _)) => swept(sweep, since),
        }
    }
}

/// The pins `t` seconds into being cleared: those that stand are lifted
/// out of the way, the bar pushes the rest into the pit, and the next are
/// set down.
fn swept(sweep: &Sweep, t: f32) -> Shown {
    const UP: f32 = 1.2;
    let t = (t / SWEEP_LASTS).clamp(0.0, 1.0);
    let part = |from: f32, to: f32| smooth((t - from) / (to - from));
    let front = HEAD - 0.42 + 1.5 * (part(0.24, 0.46) - part(0.50, 0.66));
    let high = 1.0 - part(0.0, 0.14) + part(0.86, 1.0);
    let mut pins = Vec::new();
    if t < 0.5 {
        let lifted = Vec3::Y * UP * part(0.08, 0.24);
        for pin in &sweep.pins {
            if pin.stands() {
                pins.push(Body::standing(Vec3::new(pin.at.x, 0.0, pin.at.z) + lifted));
            } else if t < 0.46 {
                let z = pin.at.z.max(front + 0.12);
                pins.push(Body {
                    at: Vec3::new(pin.at.x, pin.at.y, z),
                    turn: pin.turn,
                });
            }
        }
    } else {
        let above = Vec3::Y * UP * (1.0 - part(0.60, 0.84));
        pins.extend(sweep.next.iter().map(|&p| Body::standing(p + above)));
    }
    Shown {
        pins,
        ball: (t < 0.1).then_some(sweep.ball),
        bar: (t > 0.0 && t < 1.0).then_some([front, high]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game::Length;
    use game::lane::{Roll, rack};

    fn session() -> Session {
        let mut s = Session::new(4, Quality::Low);
        s.start(Game::new(vec!["Ana".into()], Length::Five).unwrap());
        s
    }

    fn striking() -> Throw {
        (0..60)
            .map(|i| Throw::new(0.002 + i as f32 * 0.0001, 0.6, 0.0))
            .find(|t| Roll::new(*t, &rack(), false).finish().fell == 10)
            .expect("the pocket strikes")
    }

    #[test]
    fn a_strike_is_heard_slowed_and_celebrated() {
        let mut s = session();
        assert!(s.throw(striking()));
        let (mut slow, mut partied) = (0, 0);
        let mut cues = Vec::new();
        while !s.aiming() {
            slow += usize::from(s.pace() < 1.0);
            partied += usize::from(s.party.mark().is_some());
            cues.extend(s.tick(1.0 / 60.0));
        }
        let heard = |c| cues.iter().position(|x| *x == c);
        let order = [
            Cue::Release,
            Cue::Pins,
            Cue::Pit,
            Cue::Strike(1),
            Cue::Sweep,
            Cue::Turn,
        ];
        let order = order.map(heard);
        assert!(
            order.iter().all(Option::is_some) && order.is_sorted(),
            "{order:?}"
        );
        assert!((120..240).contains(&slow), "{slow}");
        assert!(partied > 200, "{partied}");
    }

    #[test]
    fn a_ball_that_leaves_pins_is_not_slowed() {
        let mut s = session();
        assert!(s.throw(Throw::new(0.021, 0.6, 0.0)));
        while !s.aiming() {
            assert_eq!(s.pace(), 1.0);
            s.tick(1.0 / 60.0);
        }
    }

    #[test]
    fn the_line_is_said_to_be_ready_once() {
        let mut s = session();
        s.held.ready = true;
        let cues: Vec<Cue> = (0..30).flat_map(|_| s.tick(1.0 / 60.0)).collect();
        assert_eq!(cues, [Cue::Ready]);
        assert!(s.sure > 0.9);
    }

    #[test]
    fn the_pins_that_stand_come_back_where_they_were() {
        let mut s = session();
        s.throw(Throw::new(0.021, 0.6, 0.0));
        while !s.aiming() {
            s.tick(1.0 / 60.0);
        }
        let last = s.shown().pins;
        let g = s.game.as_ref().unwrap();
        assert!(last.len() < 10);
        assert_eq!(last.len(), g.pins().len());
    }
}
