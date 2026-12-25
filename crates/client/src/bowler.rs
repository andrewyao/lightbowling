//! The bowler's own arm and hand, and the ball in it.

use game::lane::{BALL, Body, RELEASE};
use glam::{Quat, Vec3};
use lightrender::Placed;
use lightrender::figure::{self, Cut, Figure, Hands, Joint, Outfit, Paint, Pose, Reach};

use crate::alley::UP;
use crate::lobby::Hand;

// All of this is of a right arm. A left one is the same in a mirror.

/// Longer in the arm than life, so that the shoulder can stay behind the eye.
const SCALE: f32 = 2.1;
/// The body is turned so that the other shoulder is out of sight, behind
/// this one, however far the bowler leans.
const TURNED: f32 = 2.4;
const SHOULDER: Vec3 = Vec3::new(-0.26, 1.20, -0.66);

/// Where the ball is held, lined up; drawn right back; let go; and where
/// the hand ends up.
const HELD: Vec3 = Vec3::new(-0.21, 1.25, 0.16);
const BACK: Vec3 = Vec3::new(-0.27, 0.95, -1.25);
const GONE: Vec3 = Vec3::new(-0.12, BALL + 0.12, RELEASE);
const HIGH: Vec3 = Vec3::new(-0.16, 1.42, 0.22);

/// Seconds from letting go to the top of the follow-through, and until the
/// hand is out of sight again.
const RISES: f32 = 0.34;
const FALLS: f32 = 1.0;

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// `v` as it is for `hand`: across the bowler, a left arm is a right one's
/// mirror image.
fn sided(hand: Hand, v: Vec3) -> Vec3 {
    match hand {
        Hand::Right => v,
        Hand::Left => Vec3::new(-v.x, v.y, v.z),
    }
}

/// The ball in the `hand`: `back`, 0 lined up to 1 right back, `angle` to
/// the right of straight, `roll` the wrist's turn.
pub fn held(hand: Hand, back: f32, angle: f32, roll: f32, seconds: f32) -> Body {
    let back = back.clamp(0.0, 1.0);
    // Down past the knee on its way, as an arm swings.
    let low = Vec3::new(0.0, -0.42 * (back * std::f32::consts::PI).sin(), 0.0);
    let breath = Vec3::Y * (seconds * 1.7).sin() * 0.004;
    let aside = Vec3::NEG_X * angle * 1.2;
    Body {
        at: sided(hand, HELD.lerp(BACK, back)) + low + breath + aside,
        turn: Quat::from_rotation_y(-angle * 4.0)
            * Quat::from_rotation_z(roll)
            * Quat::from_rotation_x(back * 1.6),
    }
}

/// The empty `hand`, `since` seconds after it let go, while it can be seen.
pub fn follows(hand: Hand, since: f32) -> Option<Body> {
    let (at, lift) = if since < RISES {
        let s = smooth(since / RISES);
        (
            GONE.lerp(HIGH, s) + Vec3::Z * 0.35 * (s * std::f32::consts::PI).sin(),
            s,
        )
    } else if since < FALLS {
        let s = smooth((since - RISES) / (FALLS - RISES));
        (HIGH - Vec3::Y * 0.9 * s, 1.0 - s * 0.5)
    } else {
        return None;
    };
    Some(Body {
        at: sided(hand, at),
        turn: Quat::from_rotation_x(-1.1 * lift),
    })
}

fn arms(turned: f32, hands: Hands, sleeve: [f32; 3]) -> Figure {
    Figure {
        character: art::BOWLER,
        outfit: Outfit::Arms,
        feet: Vec3::ZERO,
        yaw: turned,
        paint: Paint {
            skin: [0.80, 0.58, 0.45],
            top: sleeve,
            cut: Cut {
                sleeve: 0.75,
                ..Cut::default()
            },
            ..Paint::default()
        },
        pose: Pose {
            hands,
            ..Pose::default()
        },
        scale: SCALE,
    }
}

/// The `side` hand where `ball` is, and the arm that goes to it.
pub fn arm(side: Hand, ball: Body, sleeve: [f32; 3]) -> (Placed, Figure) {
    let mut hand = Placed::held(art::HAND, ball.at + Vec3::Y * UP, ball.turn);
    // The model is of a right hand, and is drawn from both its sides, so it
    // may be turned inside out.
    hand.scale = sided(side, hand.scale);
    let wrist = hand.at + hand.turn * sided(side, Vec3::from(art::WRIST));
    let turned = match side {
        Hand::Right => TURNED,
        Hand::Left => -TURNED,
    };
    let within = Quat::from_rotation_y(-turned);
    let elbow = within * sided(side, Vec3::new(-0.7, -0.9, -0.3));
    // The other arm hangs, out of sight.
    let hangs = sided(side, Vec3::new(0.3, -0.9, 0.0));
    let reach = |to: Option<Vec3>| {
        let (left, right) = match side {
            Hand::Right => (Some(hangs), to),
            Hand::Left => (to, Some(hangs)),
        };
        let mut reach = Reach {
            left,
            right,
            weight: 1.0,
            ..Reach::default()
        };
        match side {
            Hand::Right => reach.right_elbow = elbow,
            Hand::Left => reach.left_elbow = elbow,
        }
        Hands::Reach(reach)
    };
    let mut free = arms(turned, reach(None), sleeve);
    let joint = |j| figure::joint(&free, j).map_or(free.feet + Vec3::Y, |a| a.translation.into());
    let [s, e, h] = joints(side).map(joint);
    let long = (s.distance(e) + e.distance(h)).max(0.05);
    // The bowler leans to what is out of reach.
    let shoulder = sided(side, SHOULDER) + Vec3::Y * UP;
    let to = (wrist - shoulder).clamp_length_max(long * 0.93);
    free.feet += wrist - to - s;
    free.pose.hands = reach(Some(within * to / long));
    (hand, free)
}

/// The shoulder, the elbow and the wrist of an arm.
fn joints(side: Hand) -> [Joint; 3] {
    match side {
        Hand::Right => [Joint::RightShoulder, Joint::RightElbow, Joint::RightHand],
        Hand::Left => [Joint::LeftShoulder, Joint::LeftElbow, Joint::LeftHand],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::{Camera, EYE};

    const BOTH: [Hand; 2] = [Hand::Left, Hand::Right];

    #[test]
    fn the_ball_is_in_view_on_its_side_lined_up_and_out_of_it_drawn_back() {
        for (hand, side) in BOTH.into_iter().zip([-1.0, 1.0]) {
            let seen = Camera::BOWLER.sees(held(hand, 0.0, 0.0, 0.0, 0.0).at);
            let across = seen.x * side;
            assert!(across > 0.0 && across < 0.9, "{hand:?} {seen}");
            assert!(seen.y < 0.0 && seen.y > -1.0, "{hand:?} {seen}");
            let back = held(hand, 1.0, 0.0, 0.0, 0.0);
            assert!(back.at.z < EYE.z, "behind the eye");
        }
    }

    #[test]
    fn the_wrist_is_where_the_hand_begins() {
        art::installed();
        for side in BOTH {
            let ball = held(side, 0.0, 0.0, 0.0, 0.0);
            let (hand, figure) = arm(side, ball, [0.5; 3]);
            let wrist = hand.at + hand.turn * (hand.scale * Vec3::from(art::WRIST));
            let [.., end] = joints(side);
            let got: Vec3 = figure::joint(&figure, end).unwrap().translation.into();
            assert!(got.distance(wrist) < 0.06, "{side:?} {got} {wrist}");
        }
    }
}
