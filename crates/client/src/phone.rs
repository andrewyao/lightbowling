//! The phone as a bowling ball: held in the palm like a torch, its top
//! toward the screen, and swung underarm.
//!
//! Held still, where it points is straight down the lane. Small movements
//! then steer the line. A swing, back and through or only through, bowls
//! along the line as it was before the swing began, or to the side of it
//! that the swing goes; how fast it comes through is how fast the ball
//! goes, and how far the wrist turns meanwhile is how it spins.
//!
//! In a swing the phone points at the floor and past it, where the compass
//! and the tilt of its top say nothing sure. So a swing is followed by how
//! the phone turns from one reading to the next, about two axes: the one
//! across the bowler, for the swing, and its own length, for the wrist.
//!
//! Everything is told by the phone's own clock, so it does not matter how
//! long a reading took to come.

use std::collections::VecDeque;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use game::Throw;
use game::lane::WIDEST;
use glam::{Quat, Vec3};

use crate::session::Held;

/// What the phone said of itself at one moment.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Reading {
    /// Seconds on the phone's clock.
    pub at: f64,
    /// Its orientation in degrees, as `deviceorientation` gives it: alpha,
    /// beta, gamma.
    pub turned: [f32; 3],
    /// How its own axes are being pushed, gravity left out, in metres a
    /// second squared: `devicemotion`'s `acceleration`.
    pub pushed: [f32; 3],
}

impl Reading {
    /// How it is held: x east, y north, z up. Its top is its own y.
    fn held(&self) -> Quat {
        let [alpha, beta, gamma] = self.turned.map(f32::to_radians);
        Quat::from_rotation_z(alpha) * Quat::from_rotation_x(beta) * Quat::from_rotation_y(gamma)
    }
}

/// Seconds a turning speed is taken over. One reading to the next jumps.
const STEADY: f64 = 0.045;
/// Turning slower than this, in radians a second, it is held still; and
/// turning aside slower than this, its line is steady. An arm drawn back
/// says nothing of the line, however fast.
const STILL: f32 = 0.55;
const CALM: f32 = 0.85;
/// Seconds it must be still for straight ahead to be taken, and calm for
/// the line to be ready.
const SETTLES: f64 = 0.5;
const READIES: f64 = 0.3;
/// How far up or down its top may point, in radians, for its way to be
/// told at all.
const STEEPEST: f32 = 1.05;
/// Tipped this far from where it was lined up, in radians, the line no
/// longer follows it, and farther, a swing has begun. So has one that
/// swings this fast.
const HOLDS: f32 = 0.2;
const TIPPED: f32 = 0.45;
const SWINGS: f32 = 2.0;
/// Seconds before a swing shows that the line is taken from.
const BEFORE: f64 = 0.12;
/// The longest a swing can stir before it is seen to be one, in seconds.
const STIRS: f64 = 0.25;
/// The least a swing comes through, in radians, and its slowest and
/// fastest, in radians a second. An arm let fall from halfway back comes
/// through at about 4, and from level at about 5.5. Nobody should have to
/// swing hard enough to lose hold of the phone, so little more is needed.
const LEAST: f32 = 0.65;
const QUICK: f32 = 2.6;
const HARD: f32 = 6.2;
/// The ball is let go once the swing slows to this share of its fastest,
/// or is this far past where it was lined up.
const SLOWS: f32 = 0.72;
const PAST: f32 = 0.55;
/// Left still this long part way through a swing, it was none: the arm is
/// being rested.
const RESTS: f64 = 1.5;
/// A wrist turned less than this in a swing meant nothing by it, and one
/// turned this much spins the ball all it can, in radians.
const STRAY: f32 = 0.26;
const SPUN: f32 = 1.2;
/// Pointed this far aside, in radians, the ball goes as wide as it can.
const ASIDE: f32 = 0.40;
/// Seconds the line is smoothed over.
const SMOOTH: f32 = 0.10;
/// Drawn back this far, in radians, the arm is right back.
const RIGHT_BACK: f32 = 1.5;
/// A gap in the readings this long may have missed anything, in seconds.
const GAP: f64 = 0.35;

/// One reading, worked out.
#[derive(Copy, Clone, Debug, PartialEq)]
struct Point {
    at: f64,
    held: Quat,
}

impl Point {
    fn tip(&self) -> Vec3 {
        self.held * Vec3::Y
    }

    /// Which way round its top points, in radians, + to the right, from
    /// north; `None` where it points too steeply to tell.
    fn round(&self) -> Option<f32> {
        let tip = self.tip();
        (self.up().abs() < STEEPEST).then(|| tip.x.atan2(tip.y))
    }

    fn up(&self) -> f32 {
        self.tip().z.clamp(-1.0, 1.0).asin()
    }

    /// The turn from `from` to this: about which axis, and how far.
    fn turn(&self, from: &Point) -> Vec3 {
        let turn = self.held * from.held.inverse();
        // The short way round.
        let turn = if turn.w < 0.0 { -turn } else { turn };
        turn.to_scaled_axis()
    }
}

/// A line held, ready to be bowled along.
#[derive(Copy, Clone, Debug, PartialEq)]
struct Line {
    /// Which way it points, in radians to the right of straight ahead.
    round: f32,
    /// The way across the bowler, to their right.
    across: Vec3,
}

impl Line {
    /// How far to the right of the line a swing goes that takes the phone's
    /// top from `from` to `to`, in radians. Turning the wrist leaves its top
    /// where it is, so counts for nothing.
    ///
    /// Some aim with their whole body and swing along the line; others turn
    /// only the phone, and swing straight ahead. Either has swung true, and so
    /// has any swing between: only what goes past both counts.
    fn aside(&self, from: Vec3, to: Vec3) -> f32 {
        let went = to - from;
        let past = |across: Vec3| {
            // From the floor to level its top goes 1 ahead. One that only goes
            // up from level goes hardly any way ahead, so is taken as that too.
            let ahead = went.dot(Vec3::Z.cross(across)).max(1.0);
            went.dot(across).atan2(ahead)
        };
        let line = past(self.across);
        let straight = past(Quat::from_rotation_z(self.round) * self.across);
        line.min(straight).max(0.0) + line.max(straight).min(0.0)
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
struct Swing {
    line: Line,
    /// How far through it is, in radians from where it was lined up: back
    /// is less than 0.
    through: f32,
    /// Where its top pointed when it was farthest back.
    from: Vec3,
    /// How far it has come forward since then.
    forward: f32,
    /// The fastest it has come through.
    peak: f32,
    /// How far the wrist has turned on the way through, + clockwise.
    wrist: f32,
    /// When it last moved.
    moved: f64,
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
enum Doing {
    /// Nothing is wanted of it, or it has bowled.
    #[default]
    Idle,
    /// It is to be held still, pointed at the screen.
    Settling,
    Aiming,
    Swinging(Swing),
}

/// What the bowler should be told.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Hint {
    /// Point it at the screen, and hold it still.
    Settle,
    /// Hold steady: the line is not ready.
    Steady,
    /// Swing.
    Ready,
    /// The last swing was too gentle to bowl.
    Gentle,
}

/// The way it points, now and then.
#[derive(Copy, Clone, Debug, PartialEq)]
struct Aimed {
    at: f64,
    round: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Phone {
    doing: Doing,
    been: VecDeque<Point>,
    /// Since when it has been still, and calm.
    still: Option<f64>,
    calm: Option<f64>,
    /// Since when it was last calm, and until when.
    stirred: Option<(f64, f64)>,
    /// Which way round the screen is, and how far up it was held when that
    /// was taken.
    straight: f32,
    level: f32,
    /// The ways it has pointed lately, smoothed.
    aims: VecDeque<Aimed>,
    /// When a swing last came to nothing.
    gentle: Option<f64>,
}

/// `angle` the short way round.
fn short(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

/// The way the ball goes for a phone pointed `round` to the right: finer
/// near the middle, where the pins are.
fn aim(round: f32) -> f32 {
    let share = (round.abs() / ASIDE).min(1.0);
    WIDEST * share.powf(1.3).copysign(round)
}

impl Phone {
    /// A ball is to be bowled: takes straight ahead afresh.
    pub fn begin(&mut self) {
        self.doing = Doing::Settling;
        self.still = None;
        self.calm = None;
        self.stirred = None;
        self.gentle = None;
        self.aims.clear();
    }

    /// Nothing more is wanted of it.
    pub fn idle(&mut self) {
        *self = Phone::default();
    }

    pub fn is_idle(&self) -> bool {
        self.doing == Doing::Idle
    }

    fn now(&self) -> f64 {
        self.been.back().map_or(0.0, |p| p.at)
    }

    fn ready(&self) -> bool {
        match self.doing {
            Doing::Aiming => self.calm.is_some_and(|c| self.now() - c >= READIES),
            Doing::Swinging(_) => true,
            _ => false,
        }
    }

    pub fn hint(&self) -> Hint {
        if self.gentle.is_some_and(|g| self.now() - g < 2.5) && !self.swinging() {
            return Hint::Gentle;
        }
        match self.doing {
            Doing::Idle | Doing::Settling => Hint::Settle,
            _ if self.ready() => Hint::Ready,
            _ => Hint::Steady,
        }
    }

    fn swinging(&self) -> bool {
        matches!(self.doing, Doing::Swinging(_))
    }

    /// The way it points now, right of straight ahead, once that is taken.
    fn pointed(&self) -> f32 {
        self.aims
            .back()
            .map_or(0.0, |a| short(a.round - self.straight))
    }

    /// How the ball is held now.
    pub fn held(&self) -> Held {
        let across = self.been.back().map_or(Vec3::X, |p| p.held * Vec3::X);
        let roll = -across.z.clamp(-1.0, 1.0).asin();
        match self.doing {
            Doing::Idle | Doing::Settling => Held {
                roll,
                ..Held::default()
            },
            Doing::Aiming => Held {
                angle: aim(self.pointed()),
                back: 0.0,
                roll,
                ready: self.ready(),
            },
            Doing::Swinging(s) => Held {
                angle: aim(s.line.round),
                back: (-s.through / RIGHT_BACK).clamp(0.0, 1.0),
                roll: s.wrist.clamp(-FRAC_PI_2, FRAC_PI_2),
                ready: true,
            },
        }
    }

    /// Takes a reading, and says if it finished a swing that bowls.
    pub fn read(&mut self, r: Reading) -> Option<Throw> {
        let p = Point {
            at: r.at,
            held: r.held(),
        };
        let last = self.been.back().copied();
        if !p.held.is_finite() || last.is_some_and(|l| p.at <= l.at) {
            return None;
        }
        if last.is_some_and(|l| p.at - l.at > GAP) {
            self.been.clear();
            if self.doing != Doing::Idle {
                self.begin();
            }
        }
        let last = self.been.back().copied();
        self.been.push_back(p);
        while self.been.front().is_some_and(|q| q.at < p.at - 0.3) {
            self.been.pop_front();
        }
        let last = last?;
        // How it turns, steadied.
        let from = self.been.iter().rev().find(|q| q.at <= p.at - STEADY)?;
        let turning = p.turn(from) / (p.at - from.at) as f32;
        let since = |was: Option<f64>, so: bool| so.then(|| was.unwrap_or(p.at));
        self.still = since(self.still, turning.length() < STILL);
        let calm = since(self.calm, turning.z.abs() < CALM);
        if let (Some(was), None) = (self.calm, calm) {
            self.stirred = Some((was, p.at));
        }
        self.calm = calm;

        match self.doing {
            Doing::Idle => None,
            Doing::Settling => {
                self.settle(p);
                None
            }
            Doing::Aiming => {
                self.line_up(p, last, turning);
                None
            }
            Doing::Swinging(swing) => self.swing(swing, p, last, turning),
        }
    }

    fn settle(&mut self, p: Point) {
        let Some(round) = p.round() else {
            self.still = None;
            return;
        };
        if self.still.is_some_and(|s| p.at - s >= SETTLES) {
            self.straight = round;
            self.level = p.up();
            self.aims.clear();
            self.aims.push_back(Aimed { at: p.at, round });
            self.calm = Some(p.at);
            self.doing = Doing::Aiming;
        }
    }

    fn line_up(&mut self, p: Point, last: Point, turning: Vec3) {
        let dt = (p.at - last.at) as f32;
        let aimed = self.aims.back().map_or(self.straight, |a| a.round);
        let tipped = (p.up() - self.level).abs();
        let mut round = aimed;
        if let Some(now) = p.round().filter(|_| tipped < HOLDS) {
            round += short(now - aimed) * (1.0 - (-dt / SMOOTH).exp());
            // An arm settles a little as it is held out.
            let sinks = 1.0 - (-dt / 1.5f32).exp();
            self.level += (p.up() - self.level) * sinks;
        }
        self.aims.push_back(Aimed { at: p.at, round });
        while self.aims.len() > 1 && self.aims[1].at <= p.at - BEFORE {
            self.aims.pop_front();
        }
        let ahead = Vec3::new(aimed.sin(), aimed.cos(), 0.0);
        let across = ahead.cross(Vec3::Z);
        let swings = turning.dot(across);
        if tipped < TIPPED && swings.abs() < SWINGS {
            return;
        }
        if !self.was_ready(p.at) {
            return;
        }
        let line = Line {
            round: short(self.aims[0].round - self.straight),
            across,
        };
        self.doing = Doing::Swinging(Swing {
            line,
            through: p.up() - self.level,
            from: ahead * self.level.cos() + Vec3::Z * self.level.sin(),
            forward: 0.0,
            peak: 0.0,
            wrist: 0.0,
            moved: p.at,
        });
    }

    /// Whether the line is ready, or was until a moment ago: a swing stirs
    /// it before it is seen to be one.
    fn was_ready(&self, now: f64) -> bool {
        let stirred = self
            .stirred
            .is_some_and(|(from, to)| to - from >= READIES && now - to <= STIRS);
        self.ready() || stirred
    }

    fn swing(&mut self, mut s: Swing, p: Point, last: Point, turning: Vec3) -> Option<Throw> {
        let turned = p.turn(&last);
        let step = turned.dot(s.line.across);
        let speed = turning.dot(s.line.across);
        s.through += step;
        if speed < 0.0 && s.peak < QUICK {
            // Still going back, or back again: the way through starts over.
            (s.from, s.forward, s.peak, s.wrist) = (p.tip(), 0.0, 0.0, 0.0);
        } else {
            s.forward += step.max(0.0);
            s.peak = s.peak.max(speed);
            s.wrist += turned.dot(p.tip());
        }
        if turning.length() > STILL {
            s.moved = p.at;
        }
        self.doing = Doing::Swinging(s);

        if s.peak >= QUICK && s.forward >= LEAST {
            if speed > s.peak * SLOWS && s.through < PAST {
                return None;
            }
            self.doing = Doing::Idle;
            let power = (s.peak - QUICK) / (HARD - QUICK);
            let spin = ((s.wrist.abs() - STRAY) / (SPUN - STRAY)).max(0.0);
            let angle = aim(s.line.round + s.line.aside(s.from, p.tip()));
            return Some(Throw::new(angle, power, spin.copysign(s.wrist)));
        }
        // It came through too gently, or was no swing.
        let through = s.forward >= LEAST && s.through > -HOLDS && speed < STILL;
        if through || p.at - s.moved > RESTS {
            let gentle = s.forward >= LEAST;
            self.begin();
            self.gentle = gentle.then_some(p.at);
        }
        None
    }
}

/// `text` as a QR code, drawn in SVG: dark squares on a light ground with
/// the quiet border round it that a camera needs.
pub fn qr_svg(text: &str) -> Option<String> {
    use qrcodegen::{QrCode, QrCodeEcc};
    let qr = QrCode::encode_text(text, QrCodeEcc::Medium).ok()?;
    let (n, quiet) = (qr.size(), 4);
    let mut path = String::new();
    for y in 0..n {
        for x in 0..n {
            if qr.get_module(x, y) {
                path.push_str(&format!("M{},{}h1v1h-1z", x + quiet, y + quiet));
            }
        }
    }
    let all = n + 2 * quiet;
    Some(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {all} {all}\" \
         shape-rendering=\"crispEdges\"><rect width=\"100%\" height=\"100%\" \
         fill=\"#fff\"/><path d=\"{path}\" fill=\"#000\"/></svg>"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f64 = 1.0 / 60.0;

    /// How a made-up hand has the phone at a moment, in radians: to the
    /// right of the screen, up from level, and the wrist clockwise.
    #[derive(Copy, Clone, Debug, Default)]
    struct At {
        round: f32,
        up: f32,
        wrist: f32,
    }

    struct Hand {
        phone: Phone,
        t: f64,
        /// The way the compass has the screen, in degrees.
        screen: f32,
        throws: Vec<Throw>,
        jitter: u32,
    }

    impl Hand {
        fn new() -> Hand {
            let mut h = Hand {
                phone: Phone::default(),
                t: 5.0,
                screen: 170.0,
                throws: Vec::new(),
                jitter: 1,
            };
            h.phone.begin();
            h
        }

        /// Lined up `round` to the right, and ready.
        fn lined_up(round: f32) -> Hand {
            let mut h = Hand::new();
            h.moves(1.0, |_| held(0.0));
            h.moves(0.6, |t| held(round * ease(t / 0.4)));
            h.moves(0.6, |_| held(round));
            assert_eq!(h.phone.hint(), Hint::Ready);
            h
        }

        /// A little shake, as every hand has.
        fn shake(&mut self) -> f32 {
            self.jitter = self
                .jitter
                .wrapping_mul(1_664_525)
                .wrapping_add(1_013_904_223);
            (self.jitter >> 16) as f32 / 65536.0 - 0.5
        }

        /// Moves as `path` says for `secs`, given the seconds since.
        fn moves(&mut self, secs: f64, path: impl Fn(f32) -> At) {
            let start = self.t;
            while self.t - start < secs {
                let a = path((self.t - start) as f32);
                let shake = [(); 3].map(|()| self.shake() * 0.25);
                let r = Reading {
                    at: self.t,
                    turned: [
                        (-a.round.to_degrees() - self.screen).rem_euclid(360.0) + shake[0],
                        a.up.to_degrees() + shake[1],
                        a.wrist.to_degrees() + shake[2],
                    ],
                    pushed: [0.0; 3],
                };
                self.throws.extend(self.phone.read(r));
                self.t += FRAME;
            }
        }

        /// The one ball it bowled.
        fn bowled(&self) -> Throw {
            match self.throws[..] {
                [one] => one,
                ref all => panic!("{all:?}"),
            }
        }
    }

    const UP: f32 = 0.15;

    fn held(round: f32) -> At {
        At {
            round,
            up: UP,
            wrist: 0.0,
        }
    }

    fn ease(t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    /// Drawn back by `back` radians, brought through in `secs` to well up
    /// in front, the wrist turned by `wrist`, then lowered.
    fn swung(round: f32, back: f32, secs: f32, wrist: f32) -> impl Fn(f32) -> At {
        move |t| {
            let through = ease((t - 0.62) / secs);
            At {
                round,
                up: UP - back * ease(t / 0.6) + (back + 0.9) * through
                    - 0.9 * ease((t - 0.75 - secs) / 0.5),
                wrist: wrist * through,
            }
        }
    }

    #[test]
    fn one_swing_bowls_one_ball_along_the_line_it_was_held_on() {
        for round in [-0.2, 0.0, 0.1, 0.25] {
            // As far back as pointing at the floor, and well past it.
            for back in [0.9, 1.5, 2.2] {
                let mut h = Hand::lined_up(round);
                h.moves(3.0, swung(round, back, 0.4, 0.0));
                let t = h.bowled();
                assert!(
                    (t.angle() - aim(round)).abs() < 0.0025,
                    "{round} {back}: {t:?}"
                );
                assert_eq!(t.spin(), 0.0, "{round} {back}");
            }
        }
    }

    /// Bowled from a line `round` to the right, swinging `aside` more to the
    /// right on the way through, the wrist turned by `wrist`.
    fn swung_aside(round: f32, back: f32, aside: f32, wrist: f32) -> Throw {
        let mut h = Hand::lined_up(round);
        let swing = swung(round, back, 0.4, wrist);
        h.moves(3.0, |t| At {
            round: round + aside * ease((t - 0.62) / 0.4),
            ..swing(t)
        });
        h.bowled()
    }

    #[test]
    fn a_swing_to_one_side_bowls_to_that_side_of_the_line() {
        for back in [0.9, 1.5, 2.2] {
            let bowled = |round, aside| swung_aside(round, back, aside, 0.0).angle();
            let all = [-0.3, -0.15, 0.0, 0.15, 0.3].map(|aside| bowled(0.0, aside));
            assert!(
                all.windows(2).all(|w| w[1] - w[0] > 0.004),
                "{back}: {all:?}"
            );
            for round in [-0.1, 0.1] {
                let [left, along, right] = [-0.3, 0.0, 0.3].map(|aside| bowled(round, aside));
                assert!(
                    along - left > 0.004 && right - along > 0.004,
                    "{round} {back}: {left} {along} {right}"
                );
            }
        }
    }

    #[test]
    fn a_line_aimed_by_the_wrist_alone_is_kept_by_a_straight_swing() {
        for aimed in [-0.2f32, 0.1, 0.2] {
            for back in [0.9, 1.5, 2.2] {
                let mut h = Hand::lined_up(aimed);
                // The arm swings straight at the screen, the phone askew in it.
                let arm = swung(0.0, back, 0.4, 0.0);
                h.moves(3.0, |t| {
                    let (up, askew) = (arm(t).up, aimed);
                    At {
                        round: askew.sin().atan2(askew.cos() * up.cos()),
                        up: (askew.cos() * up.sin()).asin(),
                        wrist: 0.0,
                    }
                });
                let t = h.bowled();
                assert!(
                    (t.angle() - aim(aimed)).abs() < 0.003,
                    "{aimed} {back}: {t:?} not {}",
                    aim(aimed)
                );
            }
        }
    }

    #[test]
    fn a_turned_wrist_does_not_steer_nor_a_swing_aside_spin() {
        for wrist in [-1.0, 1.0] {
            let t = swung_aside(0.0, 1.5, 0.0, wrist);
            assert!(t.angle().abs() < 0.0025 && t.spin() * wrist > 0.3, "{t:?}");
        }
        for aside in [-0.3, 0.3] {
            assert_eq!(swung_aside(0.0, 1.5, aside, 0.0).spin(), 0.0, "{aside}");
        }
    }

    #[test]
    fn a_faster_swing_bowls_a_faster_ball() {
        let power = |secs| {
            let mut h = Hand::lined_up(0.0);
            h.moves(3.0, swung(0.0, 1.4, secs, 0.0));
            h.bowled().power()
        };
        // Peaks of 3, 4, 5 and 6.4 radians a second.
        let all = [1.1, 0.83, 0.66, 0.52].map(power);
        assert!(all.is_sorted(), "{all:?}");
        assert!(all[0] < 0.25 && all[1] > 0.3 && all[3] > 0.95, "{all:?}");
    }

    #[test]
    fn a_turn_of_the_wrist_spins_it_that_way_and_more_spins_it_more() {
        let spin = |wrist| {
            let mut h = Hand::lined_up(0.0);
            h.moves(3.0, swung(0.0, 1.4, 0.4, wrist));
            h.bowled().spin()
        };
        assert_eq!(spin(0.15), 0.0, "a stray turn");
        let (some, more, most) = (spin(0.6), spin(1.0), spin(1.5));
        assert!(
            some > 0.1 && more > some + 0.15 && most > 0.95,
            "{some} {more} {most}"
        );
        assert!((spin(-0.6) + some).abs() < 0.08, "the same each way");
        assert!(spin(-1.5) < -0.95);
    }

    #[test]
    fn the_arm_may_be_drawn_back_slowly_or_fast_and_held_there() {
        for back in [0.35, 0.8, 1.6, 3.0] {
            let mut h = Hand::lined_up(0.1);
            h.moves(back + 2.0, |t| {
                let back = back as f32;
                let through = ease((t - back - 0.4) / 0.4);
                At {
                    up: UP - 1.5 * ease(t / back) + 2.3 * through,
                    ..held(0.1)
                }
            });
            let t = h.bowled();
            assert!((t.angle() - aim(0.1)).abs() < 0.0025, "{back}: {t:?}");
        }
    }

    #[test]
    fn it_can_be_swung_with_no_backswing() {
        let mut h = Hand::lined_up(0.0);
        h.moves(1.5, |t| At {
            up: UP + 1.2 * ease(t / 0.28) - 1.2 * ease((t - 0.4) / 0.6),
            ..held(0.0)
        });
        h.bowled();
    }

    #[test]
    fn aiming_wobbling_and_turning_the_wrist_bowl_nothing() {
        let mut h = Hand::new();
        h.moves(1.0, |_| held(0.0));
        h.moves(12.0, |t| At {
            round: 0.3 * (t * 1.9).sin(),
            up: UP + 0.12 * (t * 2.7).sin(),
            wrist: 0.5 * (t * 1.3).sin(),
        });
        assert_eq!(h.throws, []);
        assert!(!h.phone.swinging());
    }

    #[test]
    fn small_movements_steer_the_line_the_way_they_go() {
        let mut h = Hand::lined_up(0.15);
        let right = h.phone.held().angle;
        assert!((right - aim(0.15)).abs() < 0.002, "{right}");
        h.moves(1.2, |t| held(0.15 - 0.3 * ease(t / 0.5)));
        let left = h.phone.held().angle;
        assert!((left + right).abs() < 0.003, "{left}");
        // And across north, where the compass starts again.
        let mut h = Hand::new();
        h.screen = 359.5;
        h.moves(1.0, |_| held(0.0));
        h.moves(1.2, |t| held(0.15 * ease(t / 0.5)));
        assert!((h.phone.held().angle - right).abs() < 0.002);
    }

    #[test]
    fn nothing_is_bowled_before_the_line_is_ready() {
        // Swung about from the first, never still.
        let mut h = Hand::new();
        h.moves(3.0, swung(0.0, 1.5, 0.4, 0.0));
        assert_eq!(h.throws, []);
        // Straight ahead is taken, but it is swept aside as it is swung.
        let mut h = Hand::new();
        h.moves(1.0, |_| held(0.0));
        h.moves(0.3, |t| held(1.0 * t));
        assert_eq!(h.phone.hint(), Hint::Steady);
        h.moves(0.35, |t| At {
            round: 0.3 + 2.0 * t,
            up: UP + 1.2 * ease(t / 0.3),
            wrist: 0.0,
        });
        assert_eq!(h.throws, []);
    }

    #[test]
    fn it_wants_nothing_until_a_turn_begins_nor_after_a_ball() {
        let mut h = Hand::new();
        h.phone.idle();
        h.moves(1.5, |_| held(0.0));
        h.moves(3.0, swung(0.0, 1.5, 0.4, 0.0));
        assert_eq!(h.throws, []);
        let mut h = Hand::lined_up(0.0);
        for _ in 0..3 {
            h.moves(1.5, |_| held(0.0));
            h.moves(3.0, swung(0.0, 1.5, 0.4, 0.0));
        }
        h.bowled();
        assert!(h.phone.is_idle());
        h.phone.begin();
        h.moves(1.5, |_| held(0.0));
        h.moves(3.0, swung(0.0, 1.5, 0.4, 0.0));
        assert_eq!(h.throws.len(), 2);
    }

    #[test]
    fn a_gentle_swing_is_said_to_be_too_gentle() {
        let mut h = Hand::lined_up(0.0);
        h.moves(2.0, |t| At {
            up: UP - 0.9 * ease(t / 0.6) + 0.95 * ease((t - 0.7) / 0.9),
            ..held(0.0)
        });
        assert_eq!(h.throws, []);
        assert_eq!(h.phone.hint(), Hint::Gentle);
        h.moves(3.5, |_| held(0.0));
        assert_eq!(h.phone.hint(), Hint::Ready, "and may be tried again");
    }

    #[test]
    fn an_arm_rested_and_lifted_again_bowls_nothing() {
        let mut h = Hand::lined_up(0.0);
        h.moves(2.5, |t| At {
            up: UP - 1.4 * ease(t / 0.5),
            ..held(0.0)
        });
        h.moves(1.0, |t| At {
            up: UP - 1.4 * (1.0 - ease(t / 0.35)),
            ..held(0.0)
        });
        assert_eq!(h.throws, []);
    }

    #[test]
    fn a_dropped_connection_bowls_nothing_and_starts_over() {
        let mut h = Hand::lined_up(0.0);
        h.t += 2.0;
        h.moves(0.2, |_| At {
            up: 1.0,
            ..At::default()
        });
        assert_eq!(h.throws, []);
        assert_eq!(h.phone.hint(), Hint::Settle);
    }
}
