//! The lane: what a ball does on it, and to the pins.
//!
//! Metres. Y is up, +Z runs from the foul line to the pins, and the
//! bowler's right is -X, as the renderer sees it. The lane's surface is
//! y = 0.

use std::fmt;

use glam::{Quat, Vec3};
use rapier3d::prelude as r;

/// Half the lane's width, and the foul line to the head pin's middle.
pub const HALF: f32 = 0.527;
pub const HEAD: f32 = 18.288;
/// Where the lane ends and the pit begins.
pub const END: f32 = HEAD + 0.98;
/// How wide a gutter is, and how deep.
pub const GUTTER: f32 = 0.24;
pub const GUTTER_DEEP: f32 = 0.10;
/// How far down and back the pit goes.
pub const PIT_DEEP: f32 = 0.55;
pub const PIT_BACK: f32 = END + 1.0;
pub const BALL: f32 = 0.108;
/// The rails that keep a ball out of the gutters, for whoever wants them:
/// how far from the lane's middle, how thick, and where they end.
pub const RAIL: f32 = HALF + 0.02;
pub const RAIL_THICK: f32 = 0.06;
pub const RAIL_END: f32 = HEAD - 0.3;
pub const PIN_TALL: f32 = 0.381;
/// Where the ball leaves the hand.
pub const RELEASE: f32 = 0.35;
/// The slowest and quickest a ball is bowled, in metres a second.
pub const SPEEDS: [f32; 2] = [5.5, 9.0];
/// The widest a ball can be aimed, in radians: well into the gutter.
pub const WIDEST: f32 = 0.05;

/// Between one pin and the next.
const SPACING: f32 = 0.3048;
const BALL_KG: f32 = 6.6;
const PIN_KG: f32 = 1.55;
/// A pin's outline: how thick it is at each height, base to crown.
pub const PIN: [[f32; 2]; 14] = [
    [0.0258, 0.0],
    [0.0290, 0.012],
    [0.0405, 0.045],
    [0.0540, 0.080],
    [0.0605, 0.114],
    [0.0565, 0.150],
    [0.0440, 0.190],
    [0.0300, 0.222],
    [0.0233, 0.254],
    [0.0262, 0.290],
    [0.0318, 0.330],
    [0.0300, 0.352],
    [0.0200, 0.373],
    [0.0060, PIN_TALL],
];
/// Which of `PIN` is the neck, where the outline bends inward.
const NECK: usize = 8;

const STEP: f32 = 1.0 / 240.0;
/// Steps to a kept moment, and moments worked out ahead for each asked for.
const KEEP: u32 = 4;
const EVERY: f32 = STEP * KEEP as f32;
const AHEAD: usize = 5;
/// How tightly a fully spun ball curves once it bites, in radians for each
/// metre it goes: as much at any speed, so that it can be learnt.
const CURVE: f32 = 0.0100;
/// The ball skids on the oil up to the first of these, in metres down the
/// lane, and bites fully by the second. Any later or more sudden, and the
/// hook looks like a swerve nobody asked for.
const BITES: [f32; 2] = [5.0, 10.0];
/// Leaning past this, by the cosine, a pin is down.
const LEANS: f32 = 0.94;
/// Seconds pins have to come to rest once the ball is in the pit, and the
/// longest a roll can last.
const RESTS: f32 = 3.2;
const LONGEST: f32 = 11.0;

/// A ball as it leaves the hand.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Throw {
    /// Which way, in radians: 0 down the middle, + to the right.
    angle: f32,
    /// How fast, from 0, a gentle roll, to 1.
    power: f32,
    /// -1 hooks hard to the left, 1 hard to the right.
    spin: f32,
}

impl Throw {
    /// What is out of range is brought within it, and what is no number
    /// at all is taken as 0.
    pub fn new(angle: f32, power: f32, spin: f32) -> Throw {
        let within = |x: f32, lo: f32, hi: f32| {
            if x.is_finite() { x.clamp(lo, hi) } else { 0.0 }
        };
        Throw {
            angle: within(angle, -WIDEST, WIDEST),
            power: within(power, 0.0, 1.0),
            spin: within(spin, -1.0, 1.0),
        }
    }

    pub fn angle(self) -> f32 {
        self.angle
    }

    pub fn power(self) -> f32 {
        self.power
    }

    pub fn spin(self) -> f32 {
        self.spin
    }

    /// Metres a second.
    pub fn speed(self) -> f32 {
        SPEEDS[0] + (SPEEDS[1] - SPEEDS[0]) * self.power
    }
}

/// How much of its curve a ball has `z` metres down the lane, from 0, still
/// skidding, to 1.
fn bite(z: f32) -> f32 {
    let t = ((z - BITES[0]) / (BITES[1] - BITES[0])).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Which way is `angle` to the right of straight down the lane.
pub fn way(angle: f32) -> Vec3 {
    Vec3::new(-angle.sin(), 0.0, angle.cos())
}

/// Where each pin of a full rack stands, the head pin first, then row by
/// row from the left.
pub fn rack() -> [Vec3; 10] {
    let mut spots = [Vec3::ZERO; 10];
    let mut i = 0;
    for row in 0..4 {
        for n in 0..=row {
            let right = (n as f32 - row as f32 / 2.0) * SPACING;
            let back = row as f32 * SPACING * 0.866;
            spots[i] = Vec3::new(-right, 0.0, HEAD + back);
            i += 1;
        }
    }
    spots
}

/// Where something is and how it is turned. A pin's place is its base's.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Body {
    pub at: Vec3,
    pub turn: Quat,
}

impl Body {
    pub fn standing(at: Vec3) -> Body {
        Body {
            at,
            turn: Quat::IDENTITY,
        }
    }

    fn between(self, to: Body, share: f32) -> Body {
        Body {
            at: self.at.lerp(to.at, share),
            turn: self.turn.slerp(to.turn, share),
        }
    }

    /// Whether a pin here is up, on the lane.
    pub fn stands(self) -> bool {
        (self.turn * Vec3::Y).y > LEANS && self.at.y > -0.05
    }
}

/// The ball and the pins at one moment, the pins in the order they were
/// given.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub ball: Body,
    pub pins: Vec<Body>,
}

/// What a roll came to.
#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    /// The pins left standing, and where: some slide and stay up.
    pub left: Vec<Vec3>,
    pub fell: u8,
    /// Whether it went in the gutter before it reached the pins.
    pub gutter: bool,
}

/// Something heard, at so many seconds into the roll.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Hit {
    /// The ball first meets the pins.
    Pins,
    /// Another pin goes over.
    Pin,
    Gutter,
    /// The ball comes off a rail.
    Rail,
    /// The ball drops into the pit.
    Pit,
}

/// A ball on its way. Its physics is worked out some way ahead of the
/// moment shown, so what it will come to is known before it gets there.
pub struct Roll {
    world: r::PhysicsWorld,
    ball: r::RigidBodyHandle,
    pins: Vec<r::RigidBodyHandle>,
    throw: Throw,
    kept: Vec<Snapshot>,
    hits: Vec<(f32, Hit)>,
    told: usize,
    down: Vec<bool>,
    struck: Option<f32>,
    gutter: bool,
    /// Whether there are rails, whether the ball is against one, and whether
    /// it has been.
    rails: bool,
    against: bool,
    railed: bool,
    pitted: Option<f32>,
    shot: Option<Shot>,
    clock: f32,
}

impl fmt::Debug for Roll {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Roll")
            .field("throw", &self.throw)
            .field("clock", &self.clock)
            .field("shot", &self.shot)
            .finish_non_exhaustive()
    }
}

fn to(v: Vec3) -> r::Vector {
    r::Vector::new(v.x, v.y, v.z)
}

fn from(v: r::Vector) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

/// The part of a pin from one of `PIN`'s heights to another, as a solid.
fn part(from: usize, to: usize) -> r::ColliderBuilder {
    const SIDES: usize = 14;
    let points: Vec<r::Vector> = PIN[from..=to]
        .iter()
        .flat_map(|&[radius, y]| {
            (0..SIDES).map(move |i| {
                let a = i as f32 / SIDES as f32 * std::f32::consts::TAU;
                r::Vector::new(a.cos() * radius, y, a.sin() * radius)
            })
        })
        .collect();
    r::ColliderBuilder::convex_hull(&points).expect("a pin's outline is a solid")
}

/// A pin as the ball meets it: its body and its crown, on a round foot. A
/// many-sided foot rocks by itself until it topples.
fn pin() -> [r::ColliderBuilder; 3] {
    let [[_, _], [foot, high], ..] = PIN;
    [
        r::ColliderBuilder::cylinder(high / 2.0, foot).translation(r::Vector::new(
            0.0,
            high / 2.0,
            0.0,
        )),
        part(1, NECK),
        part(NECK, PIN.len() - 1),
    ]
    // Together they are 1.94 litres.
    .map(|c| {
        c.density(PIN_KG / 0.001_94)
            .friction(0.32)
            .restitution(0.62)
    })
}

impl Roll {
    /// `throw` bowled at pins standing at `pins`, with or without `rails`.
    pub fn new(throw: Throw, pins: &[Vec3], rails: bool) -> Roll {
        let mut world = r::PhysicsWorld::new();
        world.gravity = r::Vector::new(0.0, -9.81, 0.0);
        world.integration_parameters.dt = STEP;
        Roll::lay(&mut world);
        if rails {
            Roll::rail(&mut world);
        }

        let pins: Vec<_> = pins
            .iter()
            .map(|&at| {
                let body = world
                    .bodies
                    .insert(r::RigidBodyBuilder::dynamic().translation(to(at)));
                for one in pin() {
                    world
                        .colliders
                        .insert_with_parent(one, body, &mut world.bodies);
                }
                body
            })
            .collect();

        let ahead = way(throw.angle);
        let speed = throw.speed();
        // Rolling forward, and turning about the way it goes as it was spun.
        let turning = Vec3::Y.cross(ahead) * (speed / BALL) + ahead * (throw.spin * 14.0);
        let ball = world.bodies.insert(
            r::RigidBodyBuilder::dynamic()
                .translation(to(Vec3::new(0.0, BALL + 0.02, RELEASE)))
                .linvel(to(ahead * speed))
                .angvel(to(turning))
                .ccd_enabled(true)
                .can_sleep(false),
        );
        let solid = r::ColliderBuilder::ball(BALL)
            .mass(BALL_KG)
            // Rubbing against the lane would steer it as it rolls: only its
            // aim and `CURVE` do.
            .friction(0.0)
            .friction_combine_rule(r::CoefficientCombineRule::Min)
            .restitution(0.3);
        world
            .colliders
            .insert_with_parent(solid, ball, &mut world.bodies);

        let mut roll = Roll {
            world,
            ball,
            down: vec![false; pins.len()],
            pins,
            throw,
            kept: Vec::new(),
            hits: Vec::new(),
            told: 0,
            struck: None,
            gutter: false,
            rails,
            against: false,
            railed: false,
            pitted: None,
            shot: None,
            clock: 0.0,
        };
        roll.keep();
        roll
    }

    /// Lays the lane, its gutters, the walls round the pins, and the pit.
    fn lay(world: &mut r::PhysicsWorld) {
        // From one corner to the other.
        let mut solid = |lo: [f32; 3], hi: [f32; 3], friction: f32, bounce: f32| {
            let (lo, hi) = (Vec3::from(lo), Vec3::from(hi));
            let half = (hi - lo) / 2.0;
            world.colliders.insert(
                r::ColliderBuilder::cuboid(half.x, half.y, half.z)
                    .translation(to((lo + hi) / 2.0))
                    .friction(friction)
                    .restitution(bounce),
            );
        };
        let wall = HALF + GUTTER;
        solid([-HALF, -0.6, -1.0], [HALF, 0.0, END], 0.3, 0.15);
        for side in [-1.0f32, 1.0] {
            let across = |a: f32, b: f32| [(side * a).min(side * b), (side * a).max(side * b)];
            let [lo, hi] = across(HALF, wall);
            solid([lo, -0.6, -1.0], [hi, -GUTTER_DEEP, END], 0.3, 0.05);
            let [lo, hi] = across(wall, wall + 0.3);
            solid([lo, -0.7, -1.0], [hi, 0.02, HEAD - 0.6], 0.2, 0.05);
            solid([lo, -0.7, HEAD - 0.6], [hi, 1.6, PIT_BACK], 0.2, 0.45);
        }
        solid(
            [-2.0, -PIT_DEEP - 0.3, END - 0.1],
            [2.0, -PIT_DEEP, PIT_BACK + 0.3],
            0.9,
            0.0,
        );
        // The curtain at the back takes the bounce out of everything.
        solid([-2.0, -1.0, PIT_BACK], [2.0, 2.0, PIT_BACK + 0.3], 0.8, 0.0);
    }

    /// Puts up the rails.
    fn rail(world: &mut r::PhysicsWorld) {
        for side in [-1.0, 1.0] {
            let middle = Vec3::new(side * (RAIL + RAIL_THICK / 2.0), 0.0, RAIL_END / 2.0);
            world.colliders.insert(
                r::ColliderBuilder::cuboid(RAIL_THICK / 2.0, 0.3, RAIL_END / 2.0 + 0.5)
                    .translation(to(middle))
                    .friction(0.0)
                    // Lively, so that the widest ball still finds the pins.
                    .restitution(0.85)
                    .restitution_combine_rule(r::CoefficientCombineRule::Max),
            );
        }
    }

    fn body(&self, handle: r::RigidBodyHandle) -> Body {
        let b = &self.world.bodies[handle];
        let q = b.rotation();
        Body {
            at: from(b.translation()),
            turn: Quat::from_xyzw(q.x, q.y, q.z, q.w).normalize(),
        }
    }

    fn keep(&mut self) {
        self.kept.push(Snapshot {
            ball: self.body(self.ball),
            pins: self.pins.iter().map(|&p| self.body(p)).collect(),
        });
    }

    /// Seconds worked out so far.
    fn worked(&self) -> f32 {
        (self.kept.len() - 1) as f32 * EVERY
    }

    /// Works out the next moment, unless it is over.
    fn work(&mut self) {
        if self.shot.is_some() {
            return;
        }
        for _ in 0..KEEP {
            let ball = &mut self.world.bodies[self.ball];
            let at = from(ball.translation());
            let on_lane = at.x.abs() < HALF && at.y > BALL * 0.8;
            // Off a rail it goes straight, or it would only curve back in.
            let hook = if on_lane && self.struck.is_none() && !self.railed {
                self.throw.spin * CURVE * bite(at.z) * self.throw.speed().powi(2)
            } else {
                0.0
            };
            ball.reset_forces(true);
            ball.add_force(to(Vec3::NEG_X * hook * BALL_KG), true);
            self.world.step();
        }
        self.keep();
        self.notice();
    }

    /// Notes what has just happened.
    fn notice(&mut self) {
        let t = self.worked();
        let now = self.kept.last().expect("the first is kept at the start");
        let ball = now.ball.at;
        if !self.gutter && self.struck.is_none() && ball.y < BALL * 0.6 && ball.z < HEAD {
            self.gutter = true;
            self.hits.push((t, Hit::Gutter));
        }
        let against = self.rails && ball.z < RAIL_END && ball.x.abs() > RAIL - BALL - 0.004;
        if against && !self.against {
            self.railed = true;
            self.hits.push((t, Hit::Rail));
        }
        self.against = against;
        for (i, (pin, first)) in now.pins.iter().zip(&self.kept[0].pins).enumerate() {
            if self.struck.is_none() && pin.at.distance(first.at) > 0.012 {
                self.struck = Some(t);
                self.hits.push((t, Hit::Pins));
            }
            if !self.down[i] && !pin.stands() {
                self.down[i] = true;
                self.hits.push((t, Hit::Pin));
            }
        }
        if self.pitted.is_none() && ball.z > END {
            self.pitted = Some(t);
            self.hits.push((t, Hit::Pit));
        }
        // A pin that rocked and came back is up again.
        let waited = self.pitted.map_or(0.0, |p| t - p);
        let still = self.pins.iter().all(|&p| {
            let b = &self.world.bodies[p];
            b.is_sleeping() || (b.linvel().length() < 0.03 && b.angvel().length() < 0.15)
        });
        if (waited > 0.7 && still) || waited > RESTS || t > LONGEST {
            let left: Vec<Vec3> = now
                .pins
                .iter()
                .filter(|p| p.stands())
                .map(|p| Vec3::new(p.at.x, 0.0, p.at.z))
                .collect();
            self.shot = Some(Shot {
                fell: (now.pins.len() - left.len()) as u8,
                left,
                gutter: self.gutter,
            });
        }
    }

    /// Goes on `dt` seconds, and says what is heard in them.
    pub fn advance(&mut self, dt: f32) -> Vec<Hit> {
        self.clock += dt;
        for _ in 0..AHEAD {
            self.work();
        }
        while self.shot.is_none() && self.worked() < self.clock {
            self.work();
        }
        let due = self.hits.partition_point(|h| h.0 <= self.clock);
        let new = self.hits[self.told..due].iter().map(|h| h.1).collect();
        self.told = due;
        new
    }

    /// Works it all out, and says what it came to.
    pub fn finish(&mut self) -> Shot {
        loop {
            if let Some(shot) = &self.shot {
                return shot.clone();
            }
            self.work();
        }
    }

    /// The ball and pins as they are shown now.
    pub fn now(&self) -> Snapshot {
        let x = self.clock / EVERY;
        let i = (x as usize).min(self.kept.len() - 1);
        let (a, b) = (&self.kept[i], &self.kept[(i + 1).min(self.kept.len() - 1)]);
        let share = (x - i as f32).clamp(0.0, 1.0);
        Snapshot {
            ball: a.ball.between(b.ball, share),
            pins: a
                .pins
                .iter()
                .zip(&b.pins)
                .map(|(a, b)| a.between(*b, share))
                .collect(),
        }
    }

    pub fn throw(&self) -> Throw {
        self.throw
    }

    /// Seconds since the ball left the hand.
    pub fn clock(&self) -> f32 {
        self.clock
    }

    /// When the ball first meets the pins, once that is worked out.
    pub fn struck(&self) -> Option<f32> {
        self.struck
    }

    /// What it will come to, once that is worked out.
    pub fn foreseen(&self) -> Option<&Shot> {
        self.shot.as_ref()
    }

    /// What it came to, once all of it has been shown.
    pub fn over(&self) -> Option<&Shot> {
        self.shot.as_ref().filter(|_| self.clock >= self.worked())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bowl(angle: f32, power: f32, spin: f32, pins: &[Vec3]) -> Shot {
        Roll::new(Throw::new(angle, power, spin), pins, false).finish()
    }

    /// Where the ball crosses the head pin's row, + to the right.
    fn crosses(angle: f32, spin: f32) -> f32 {
        let mut roll = Roll::new(Throw::new(angle, 0.6, spin), &[], false);
        roll.finish();
        let at = roll.kept.iter().find(|s| s.ball.at.z > HEAD);
        -at.expect("it gets there").ball.at.x
    }

    #[test]
    fn a_ball_goes_where_it_is_aimed_and_spin_hooks_it_that_way() {
        assert!(crosses(0.0, 0.0).abs() < 0.01);
        let right = crosses(0.02, 0.0);
        assert!((right - 0.02 * HEAD).abs() < 0.04, "{right}");
        let (left, more) = (crosses(0.0, -0.5), crosses(0.0, -1.0));
        assert!(more < left - 0.1 && left < -0.1, "{left} {more}");
        assert!((crosses(0.0, 0.5) + left).abs() < 0.02, "the same each way");
    }

    #[test]
    fn a_spun_ball_skids_then_hooks_and_as_much_at_any_speed() {
        // How far aside it is, a third of the lane at a time.
        let path = |power| {
            let mut roll = Roll::new(Throw::new(0.0, power, 1.0), &[], false);
            roll.finish();
            [0.0, 6.0, 12.0, 18.0].map(|z| {
                let at = roll.kept.iter().find(|s| s.ball.at.z >= z);
                -at.expect("it gets there").ball.at.x
            })
        };
        let [slow, fast] = [0.0, 1.0].map(path);
        for (s, f) in slow.iter().zip(fast) {
            assert!((s - f).abs() < 0.03, "{slow:?} {fast:?}");
        }
        assert!(slow[1].abs() < 0.01, "it skids straight: {slow:?}");
        assert!(slow[2] > 0.05, "it is seen to turn by here: {slow:?}");
        let [middle, last] = [slow[2] - slow[1], slow[3] - slow[2]];
        assert!(last > middle * 2.0, "it hooks late: {slow:?}");
    }

    #[test]
    fn a_ball_aimed_right_and_spun_left_comes_back_to_the_pins() {
        let mut roll = Roll::new(Throw::new(0.036, 0.6, -1.0), &[], false);
        roll.finish();
        let lane = roll.kept.iter().filter(|s| s.ball.at.z < HEAD);
        let widest = lane.map(|s| -s.ball.at.x).fold(0.0, f32::max);
        // With bumpers up it must not reach the rail, or it would hook no more.
        assert!(widest > 0.2 && widest < RAIL - BALL - 0.02, "{widest}");
        assert!(crosses(0.036, -1.0).abs() < 0.12);
    }

    #[test]
    fn with_rails_no_ball_is_in_the_gutter_and_the_widest_finds_the_pins() {
        for angle in [WIDEST, 0.035, -0.04, -WIDEST] {
            for spin in [-1.0, 0.0, 1.0] {
                for power in [0.0, 1.0] {
                    let mut roll = Roll::new(Throw::new(angle, power, spin), &rack(), true);
                    let shot = roll.finish();
                    let what = format!("{angle} {power} {spin}: {}", shot.fell);
                    assert!(!shot.gutter && shot.fell > 0, "{what}");
                }
            }
        }
        let mut wide = Roll::new(Throw::new(WIDEST, 0.6, 0.0), &rack(), true);
        wide.finish();
        assert_eq!(wide.hits.iter().filter(|h| h.1 == Hit::Rail).count(), 1);
    }

    #[test]
    fn a_wide_ball_is_in_the_gutter_and_fells_nothing() {
        for angle in [WIDEST, -WIDEST] {
            let shot = bowl(angle, 0.5, 0.0, &rack());
            assert_eq!((shot.fell, shot.gutter), (0, true), "{angle}");
            assert_eq!(shot.left.len(), 10);
        }
    }

    #[test]
    fn a_ball_at_one_pin_fells_it_alone() {
        let spots = rack();
        for i in [0, 6, 9] {
            let at = spots[i];
            let angle = (-at.x / (at.z - RELEASE)).atan();
            assert_eq!(bowl(angle, 0.6, 0.0, &[at]).fell, 1, "pin {i}");
        }
        assert_eq!(bowl(0.0, 0.6, 0.0, &[spots[6], spots[9]]).fell, 0);
    }

    #[test]
    fn pins_left_alone_stand_still() {
        let mut roll = Roll::new(Throw::new(WIDEST, 0.0, 0.0), &rack(), false);
        roll.finish();
        for (pin, spot) in roll.kept.last().unwrap().pins.iter().zip(rack()) {
            assert!(pin.at.distance(spot) < 0.004, "{pin:?}");
        }
    }

    #[test]
    fn the_same_throw_does_the_same_however_it_is_watched() {
        let throw = Throw::new(0.009, 0.7, -0.2);
        let whole = Roll::new(throw, &rack(), false).finish();
        assert!(whole.fell > 4, "{}", whole.fell);
        for dt in [1.0 / 144.0, 1.0 / 20.0] {
            let mut roll = Roll::new(throw, &rack(), false);
            let mut heard = Vec::new();
            while roll.over().is_none() {
                heard.extend(roll.advance(dt));
            }
            assert_eq!(roll.over(), Some(&whole));
            let pins = heard.iter().filter(|h| **h == Hit::Pin).count();
            assert!(pins >= usize::from(whole.fell));
            assert_eq!(heard.iter().filter(|h| **h == Hit::Pins).count(), 1);
        }
    }

    #[test]
    fn how_it_ends_is_known_before_the_ball_gets_there() {
        let mut roll = Roll::new(Throw::new(0.0, 1.0, 0.0), &rack(), false);
        while roll.struck().is_none_or(|at| roll.clock() < at) {
            roll.advance(1.0 / 60.0);
        }
        assert!(roll.foreseen().is_some());
    }

    #[test]
    fn a_throw_that_is_no_number_is_a_gentle_straight_one() {
        let t = Throw::new(f32::NAN, f32::INFINITY, f32::NAN);
        assert_eq!((t.angle(), t.power(), t.spin()), (0.0, 0.0, 0.0));
    }
}
