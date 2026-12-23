//! The eye: the bowler's own, until the ball is away; then it goes after
//! it down the lane, as pins are small from sixty feet off.

use game::Phase;
use game::lane::HEAD;
use glam::camera::rh::{proj::directx, view};
use glam::{Vec2, Vec3};
use lightrender::View;
use lightrender::camera::NEAR;

use crate::alley::UP;

/// Where the bowler's eye is.
pub const EYE: Vec3 = Vec3::new(0.0, 1.56, -0.6);
/// How near the pins the eye comes.
const STOP: f32 = HEAD - 3.5;

/// Where it looks from and to, and its lens in degrees from top to bottom.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Camera {
    pub eye: Vec3,
    pub to: Vec3,
    pub lens: f32,
}

impl Camera {
    pub const BOWLER: Camera = Camera {
        eye: EYE,
        to: Vec3::new(0.0, 0.42, 9.0),
        lens: 40.0,
    };

    /// Drifting about, while nobody plays.
    pub fn idle(seconds: f32) -> Camera {
        let t = seconds * 0.12;
        Camera {
            eye: Vec3::new(
                t.sin() * 0.7,
                1.35 + 0.15 * (t * 0.7).cos(),
                7.5 + 2.0 * (t * 0.5).sin(),
            ),
            to: Vec3::new(1.1, 0.95, HEAD),
            lens: 44.0,
        }
    }

    /// Where it should be in `phase`, `since` seconds into it.
    fn wanted(phase: &Phase, since: f32, ball: Option<Vec3>) -> Camera {
        let pins = Camera {
            eye: Vec3::new(0.0, 1.05, STOP),
            to: Vec3::new(0.0, 0.34, HEAD),
            lens: 40.0,
        };
        match phase {
            Phase::Aiming | Phase::Over => Camera::BOWLER,
            Phase::Rolling(_) => {
                let z = ball.map_or(0.0, |b| b.z);
                let near = ((z - 2.0) / 12.0).clamp(0.0, 1.0);
                Camera {
                    eye: Vec3::new(0.0, 1.56 - 0.5 * near, (z - 2.9).clamp(EYE.z, STOP)),
                    to: Vec3::new(0.0, 0.30, (z + 4.5).min(HEAD)),
                    lens: 42.0,
                }
            }
            Phase::Celebrating(_) => Camera {
                eye: Vec3::new(0.0, 1.05, STOP - 1.3 - 0.12 * since),
                to: Vec3::new(0.0, 0.98, HEAD),
                lens: 50.0,
            },
            Phase::Settling(_) if since < game::game::SWEEP_LASTS - 1.0 => pins,
            Phase::Settling(_) => Camera::BOWLER,
        }
    }

    /// Goes on `dt` seconds toward where it should be.
    pub fn follow(&mut self, phase: &Phase, since: f32, ball: Option<Vec3>, dt: f32) {
        let to = Camera::wanted(phase, since, ball);
        let over = match phase {
            Phase::Rolling(_) => 0.16,
            Phase::Settling(_) | Phase::Aiming => 0.34,
            _ => 0.5,
        };
        let ease = 1.0 - (-dt / over).exp();
        self.eye += (to.eye - self.eye) * ease;
        self.to += (to.to - self.to) * ease;
        self.lens += (to.lens - self.lens) * ease;
    }

    pub fn view(&self, size: [u32; 2]) -> View {
        let [w, h] = size.map(|n| n.max(1) as f32);
        let eye = self.eye + Vec3::Y * UP;
        let look = (self.to - self.eye).normalize_or(Vec3::Z);
        View {
            eye,
            view: view::look_to_mat4(eye, look, Vec3::Y),
            proj: directx::perspective_infinite_reverse(self.lens.to_radians(), w / h, NEAR),
        }
    }

    /// Where `at` is on the screen, from -1 to 1 across and up.
    pub fn sees(&self, at: Vec3) -> Vec2 {
        let v = self.view([1600, 900]);
        let p = v.proj * v.view * (at + Vec3::Y * UP).extend(1.0);
        Vec2::new(p.x, p.y) / p.w
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game::lane::rack;

    #[test]
    fn the_right_of_the_lane_is_the_right_of_the_screen() {
        let right = game::lane::way(0.03) * 10.0;
        assert!(Camera::BOWLER.sees(right).x > 0.02);
        assert!(Camera::BOWLER.sees(rack()[9]).x > Camera::BOWLER.sees(rack()[6]).x);
    }

    #[test]
    fn the_bowler_sees_the_pins_and_the_lane_before_them() {
        for p in rack() {
            assert!(Camera::BOWLER.sees(p).abs().max_element() < 0.8);
        }
        assert!(Camera::BOWLER.sees(Vec3::Z * 4.0).y > -1.0);
    }
}
