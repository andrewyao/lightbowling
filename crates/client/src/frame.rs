//! A frame of the game: what is where, and the eye that sees it.

use game::Phase;
use lightrender::figure::Figure;
use lightrender::{Environment, Instance, Placed, PointLight, SceneDraw, Veil, View};

use crate::party::COLORS;
use crate::quality::Quality;
use crate::session::Session;
use crate::{alley, bowler};

/// Everything a frame draws.
#[derive(Clone, Debug)]
pub struct Scene {
    instances: Vec<Instance>,
    models: Vec<Placed>,
    figures: Vec<Figure>,
    veils: Vec<Veil>,
    lights: Vec<PointLight>,
    env: Environment,
    seconds: f32,
}

impl Scene {
    pub fn draw(&self) -> SceneDraw<'_> {
        SceneDraw {
            instances: &self.instances,
            models: &self.models,
            figures: &self.figures,
            wedges: &[],
            veils: &self.veils,
            lights: &self.lights,
            env: self.env,
            seconds: self.seconds,
        }
    }
}

/// `s` as seen on a screen `size` pixels across and down.
pub fn build(s: &Session, size: [u32; 2]) -> (View, Scene) {
    let seconds = s.seconds as f32;
    let whose = s.bowler();
    let shown = s.shown();
    let (mut instances, mut models) = (Vec::new(), Vec::new());
    let mut veils = Vec::new();

    alley::standing(&s.party, seconds, &mut instances);
    if let Some([z, up]) = shown.bar {
        alley::bar(z, up, &mut instances);
    }
    models.extend(shown.pins.iter().map(|&p| alley::pin(p)));
    let ball = shown.ball.map(|b| alley::ball(whose, b));
    models.extend(ball);
    if s.quality == Quality::High {
        models.extend(alley::neighbours());
    }
    if s.quality != Quality::Low {
        // In the pit there is no lane to be seen in.
        let seen = |p: &&Placed| p.at.y > alley::UP - 0.05 && p.at.z < game::lane::END;
        let below: Vec<Placed> = models
            .iter()
            .filter(seen)
            .map(alley::mirrored_model)
            .collect();
        models.extend(below);
        let below: Vec<Instance> = instances.iter().map(alley::mirrored).collect();
        instances.extend(below);
    }
    if s.quality != Quality::High {
        models.extend(alley::neighbours());
    }
    alley::lying(&s.party, seconds, &mut instances);
    alley::rails(s.rails, COLORS[whose], &mut instances);
    alley::boards(&s.party, seconds, s.quality, &mut veils);
    for pin in shown.pins.iter().filter(|p| p.stands()) {
        alley::shadow(pin.at, 0.10, pin.at.y.max(0.0), &mut veils);
    }
    if let Some(b) = shown.ball.filter(|b| b.at.y > 0.09) {
        alley::shadow(b.at, 0.19, 0.0, &mut veils);
    }

    let mut figures = Vec::new();
    if let Some(game) = &s.game {
        models.extend(alley::waiting(game.players().len(), whose, seconds));
        let hand = match &game.phase {
            Phase::Aiming => {
                let held = &s.held;
                alley::arrow(
                    held.angle,
                    s.sure * (1.0 - s.back),
                    COLORS[whose],
                    seconds,
                    &mut veils,
                );
                let ball = bowler::held(s.hand(), s.back, held.angle, held.roll, seconds);
                models.push(alley::ball(whose, ball));
                Some(ball)
            }
            Phase::Rolling(roll) => bowler::follows(s.hand(), roll.clock()),
            _ => None,
        };
        if let Some(at) = hand {
            let (hand, arm) = bowler::arm(s.hand(), at, COLORS[whose]);
            models.push(hand);
            figures.push(arm);
        }
    }
    let pins = glam::Vec3::new(0.0, 0.0, game::lane::HEAD - 0.9);
    s.party.draw(pins, alley::UP, &mut instances);

    let scene = Scene {
        instances,
        models,
        figures,
        veils,
        lights: alley::lights(&s.party, seconds),
        env: alley::environment(&s.party),
        seconds,
    };
    (s.camera.view(size), scene)
}
