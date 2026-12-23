//! The fuss made of a strike or a spare: lights that race down the alley,
//! a sign, and paper thrown in the air.

use game::Mark;
use glam::{Quat, Vec3};
use lightmath::rng::Rng;
use lightrender::{Instance, Material, Shape};

use crate::sign;

/// How a player's things are lit, by their place.
pub const COLORS: [[f32; 3]; 3] = [[1.0, 0.16, 0.5], [0.1, 0.62, 1.0], [1.0, 0.68, 0.1]];
/// The alley's own two colours.
const PINK: [f32; 3] = [0.95, 0.08, 0.5];
const BLUE: [f32; 3] = [0.06, 0.4, 1.0];
/// Bands of light pass a place this often, in times a second: slow enough
/// for anyone who flashing lights make ill.
const PASSES: f32 = 1.6;

pub fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

pub fn dim(c: [f32; 3], by: f32) -> [f32; 3] {
    c.map(|x| x * by)
}

#[derive(Copy, Clone, Debug, PartialEq)]
struct Paper {
    at: Vec3,
    going: Vec3,
    axis: Vec3,
    turn: f32,
    spin: f32,
    color: [f32; 3],
}

#[derive(Clone, Debug)]
pub struct Party {
    on: Option<(Mark, f32)>,
    /// The bowler's place, whose colour it is in.
    whose: usize,
    papers: Vec<Paper>,
    rng: Rng,
    /// Whether to spare someone who would rather things did not move much.
    pub calm: bool,
}

impl Party {
    pub fn new(seed: u64) -> Party {
        Party {
            on: None,
            whose: 0,
            papers: Vec::new(),
            rng: Rng::new(seed),
            calm: false,
        }
    }

    pub fn mark(&self) -> Option<Mark> {
        self.on.map(|o| o.0)
    }

    /// Begins, thrown for the player at place `whose`, about `near`.
    pub fn begin(&mut self, mark: Mark, whose: usize, near: Vec3) {
        self.on = Some((mark, 0.0));
        self.whose = whose;
        let Mark::Strike(run) = mark else { return };
        if self.calm {
            return;
        }
        for side in [-1.0f32, 1.0] {
            for _ in 0..(70 + 30 * run.min(4)) {
                let mut r = |lo, hi| self.rng.range(lo, hi);
                let paper = Paper {
                    at: near + Vec3::new(side * 0.95, -0.2, r(-0.2, 0.4)),
                    going: Vec3::new(-side * r(0.1, 1.9), r(2.4, 5.4), r(-1.1, 0.7)),
                    axis: Vec3::new(r(-1.0, 1.0), r(-1.0, 1.0), r(-1.0, 1.0)).normalize_or(Vec3::X),
                    turn: r(0.0, 6.0),
                    spin: r(3.0, 11.0),
                    color: match self.rng.below(5) {
                        0 => [1.0, 0.95, 0.9],
                        n => [PINK, BLUE, COLORS[2], COLORS[self.whose]][n - 1],
                    },
                };
                self.papers.push(paper);
            }
        }
    }

    pub fn end(&mut self) {
        self.on = None;
    }

    pub fn step(&mut self, dt: f32) {
        if let Some((_, age)) = &mut self.on {
            *age += dt;
        }
        for p in &mut self.papers {
            p.going.y -= 5.0 * dt;
            // Paper soon stops being thrown, and flutters.
            p.going *= (-1.7 * dt).exp();
            p.at += p.going * dt;
            p.turn += p.spin * dt;
        }
        self.papers.retain(|p| p.at.y > 0.01);
    }

    /// The light of the arch `share` of the way down the alley: its colour,
    /// and how bright.
    pub fn arch(&self, share: f32, seconds: f32) -> ([f32; 3], f32) {
        let own = mix(PINK, BLUE, share);
        // At rest, one slow breath goes down the alley.
        let breath = 0.5 + 0.5 * (seconds * 0.9 - share * 5.0).sin();
        let rest = (own, 0.42 + 0.2 * breath);
        let Some((mark, age)) = self.on else {
            return rest;
        };
        let begins = (age * 5.0).min(1.0);
        let mine = COLORS[self.whose];
        let (color, bright) = match mark {
            _ if self.calm => (mine, 0.95),
            Mark::Strike(_) => {
                // Bands race from the pins back toward the bowler.
                let band = ((share * 2.0 + age * PASSES).fract() * 2.0 - 1.0).abs();
                (mix(mine, [1.0, 0.9, 0.95], band * band), 0.35 + 1.1 * band)
            }
            Mark::Spare => {
                // One colour wipes the other away, down and back.
                let edge = (age / 1.1).min(2.0);
                let past = if edge < 1.0 {
                    share < edge
                } else {
                    1.0 - share < edge - 1.0
                };
                (if past { mine } else { [0.1, 0.9, 0.7] }, 0.95)
            }
        };
        (
            mix(rest.0, color, begins),
            rest.1 + (bright - rest.1) * begins,
        )
    }

    /// What the sign over the pins says, and its colour.
    pub fn sign(&self, seconds: f32) -> (&'static str, [f32; 3]) {
        match self.on {
            None => ("LIGHT BOWLING", dim(PINK, 0.8)),
            Some((Mark::Strike(_), _)) if self.calm => ("STRIKE", COLORS[self.whose]),
            Some((Mark::Strike(_), _)) => {
                let t = 0.5 + 0.5 * (seconds * PASSES * std::f32::consts::TAU).sin();
                ("STRIKE", mix(COLORS[self.whose], [1.0; 3], t * 0.6))
            }
            Some((Mark::Spare, _)) => ("SPARE", COLORS[self.whose]),
        }
    }

    /// The paper, and a spare's slash, `up` above the world's ground.
    /// `pins` is the middle of the pins.
    pub fn draw(&self, pins: Vec3, up: f32, out: &mut Vec<Instance>) {
        out.extend(self.papers.iter().map(|p| {
            Instance {
                model: glam::Mat4::from_scale_rotation_translation(
                    Vec3::new(0.034, 0.0015, 0.021),
                    Quat::from_axis_angle(p.axis, p.turn),
                    p.at + Vec3::Y * up,
                ),
                ..Instance::new(Shape::Box, Vec3::ZERO, Vec3::ONE, 0.0, p.color)
            }
            .with_material(Material::Glow)
        }));
        if let Some((Mark::Spare, age)) = self.on {
            // Struck through from the bottom left, held, and drawn away.
            let ends = [age / 0.22, (age - 1.7) / 0.5].map(|x| x.clamp(0.0, 1.0));
            if ends[0] > ends[1] {
                let along = |s: f32| pins + Vec3::new(0.8 - 1.6 * s, 0.05 + 1.0 * s, 0.0);
                let (a, b) = (along(ends[1]), along(ends[0]));
                let up = Vec3::Y * up;
                out.push(sign::tube(a + up, b + up, 0.05, COLORS[self.whose]));
                out.push(sign::tube(
                    a + up - Vec3::Z * 0.03,
                    b + up - Vec3::Z * 0.03,
                    0.018,
                    [1.0; 3],
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Times a second the light at one place swings from dark to bright.
    fn flashes(mark: Mark) -> f32 {
        let mut p = Party::new(1);
        p.begin(mark, 0, Vec3::ZERO);
        let (mut rises, mut low, mut up) = (0, f32::MAX, false);
        for i in 0..60 * 4 {
            p.step(1.0 / 60.0);
            let b = p.arch(0.5, i as f32 / 60.0).1;
            low = low.min(b);
            if !up && b > low + 0.3 {
                (rises, up) = (rises + 1, true);
            } else if up && b < 0.6 {
                (low, up) = (b, false);
            }
        }
        rises as f32 / 4.0
    }

    #[test]
    fn nothing_flashes_three_times_a_second() {
        for mark in [Mark::Strike(1), Mark::Strike(9), Mark::Spare] {
            assert!(flashes(mark) < 2.5, "{mark:?}: {}", flashes(mark));
        }
    }

    #[test]
    fn a_calm_party_keeps_its_lights_still() {
        let mut p = Party::new(1);
        p.calm = true;
        p.begin(Mark::Strike(3), 0, Vec3::ZERO);
        assert!(p.papers.is_empty());
        p.step(1.0);
        let then = p.arch(0.5, 1.0);
        p.step(0.3);
        let now = p.arch(0.5, 1.3);
        assert_eq!(now.0, then.0);
        assert!((now.1 - then.1).abs() < 0.001);
    }

    #[test]
    fn the_paper_comes_down_and_is_gone() {
        let mut p = Party::new(2);
        p.begin(Mark::Strike(3), 1, Vec3::Y);
        assert!(p.papers.len() > 200);
        for _ in 0..60 * 12 {
            p.step(1.0 / 60.0);
        }
        assert!(p.papers.is_empty());
    }
}
