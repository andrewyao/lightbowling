//! Stills of the game to PNGs, headless: each state it can be in.
//!
//! cargo run --release -p client --example scenes -- target/scenes [low|medium|high] [NAME]

use std::path::PathBuf;

use client::frame;
use client::lobby::Hand;
use client::quality::Quality;
use client::session::Session;
use game::lane::{Roll, rack};
use game::{Game, Length, Phase, Throw};
use lightrender::{Offscreen, write_png};

const FRAME: f32 = 1.0 / 60.0;

fn run(s: &mut Session, secs: f32) {
    for _ in 0..(secs / FRAME) as usize {
        s.tick(FRAME);
    }
}

fn until(s: &mut Session, done: impl Fn(&Phase) -> bool) {
    for _ in 0..60 * 40 {
        if s.game.as_ref().is_some_and(|g| done(&g.phase)) {
            return;
        }
        s.tick(FRAME);
    }
}

/// Runs until the ball is `z` down the lane.
fn rolled(s: &mut Session, z: f32) {
    until(s, |p| match p {
        Phase::Rolling(r) => r.now().ball.at.z > z,
        _ => true,
    });
}

fn main() {
    let mut args = std::env::args().skip(1);
    let out = PathBuf::from(args.next().unwrap_or_else(|| "target/scenes".into()));
    let quality = match args.next().as_deref() {
        Some("low") => Quality::Low,
        Some("medium") => Quality::Medium,
        _ => Quality::High,
    };
    let only = args.next();
    std::fs::create_dir_all(&out).expect("the output directory can be made");
    let size = [1280, 720];
    let mut off = Offscreen::new(art::installed(), size).expect("a GPU adapter");
    let mut shoot = |name: &str, s: &Session| {
        if only.as_ref().is_some_and(|o| !name.contains(o.as_str())) {
            return;
        }
        let (view, scene) = frame::build(s, size);
        let rgba = off.render(&view, &scene.draw());
        let path = out.join(format!("{name}.png"));
        write_png(&path, size, &rgba).expect("the PNG writes");
        println!("{}: {} triangles", path.display(), off.triangles());
    };
    let fresh = |players: usize| {
        let mut s = Session::new(4, quality);
        let names = ["Ana", "Ben", "Cy"][..players].iter();
        let names = names.map(|n| (*n).to_owned()).collect();
        s.start(Game::new(names, Length::Ten).expect("there are players"));
        s
    };

    let mut s = Session::new(4, quality);
    run(&mut s, 3.0);
    shoot("0-lobby", &s);

    let mut s = fresh(3);
    s.held.angle = 0.006;
    run(&mut s, 0.5);
    shoot("1-unsure", &s);
    s.held.ready = true;
    run(&mut s, 1.0);
    shoot("2-ready", &s);
    for (name, back) in [("2-swing-a", 0.2), ("2-swing-b", 0.4), ("2-swing-c", 0.8)] {
        s.held.back = back;
        run(&mut s, 0.4);
        shoot(name, &s);
    }

    let strike = (0..90)
        .map(|i| Throw::new(0.001 + i as f32 * 0.0001, 0.6, 0.0))
        .find(|t| Roll::new(*t, &rack(), false).finish().fell == 10)
        .expect("the pocket strikes");
    s.throw(strike);
    run(&mut s, 0.25);
    shoot("3-released", &s);
    run(&mut s, 0.25);
    shoot("3-released-b", &s);
    rolled(&mut s, 9.0);
    shoot("4-rolling", &s);
    rolled(&mut s, 18.35);
    shoot("5-struck", &s);
    run(&mut s, 1.0);
    shoot("5-struck-b", &s);
    until(&mut s, |p| matches!(p, Phase::Celebrating(_)));
    run(&mut s, 0.6);
    shoot("6-strike", &s);
    run(&mut s, 1.1);
    shoot("6-strike-b", &s);

    let mut s = fresh(2);
    if let Some(g) = &mut s.game {
        g.set_rails(0, true);
    }
    s.held.ready = true;
    run(&mut s, 1.5);
    shoot("9-bumpers", &s);
    s.throw(Throw::new(0.05, 0.6, 0.0));
    rolled(&mut s, 8.7);
    shoot("9-bumpers-b", &s);

    let mut s = fresh(2);
    s.hands = vec![Hand::Left; 2];
    s.held.ready = true;
    run(&mut s, 1.0);
    shoot("10-left", &s);
    for (name, back) in [("10-left-a", 0.2), ("10-left-b", 0.4)] {
        s.held.back = back;
        run(&mut s, 0.4);
        shoot(name, &s);
    }
    // A hook from the left, back to the pins.
    s.throw(Throw::new(-0.036, 0.6, 1.0));
    run(&mut s, 0.25);
    shoot("10-left-c", &s);
    for (name, z) in [("10-hook-a", 5.0), ("10-hook-b", 11.0), ("10-hook-c", 16.0)] {
        rolled(&mut s, z);
        shoot(name, &s);
    }

    // Some pins left, cleared round, and picked off.
    let mut s = fresh(1);
    s.throw(Throw::new(0.021, 0.6, 0.0));
    until(&mut s, |p| matches!(p, Phase::Settling(_)));
    shoot("7-left", &s);
    run(&mut s, game::game::LOOKS + 0.85);
    shoot("7-sweeping", &s);
    run(&mut s, 1.0);
    shoot("7-setting", &s);
    until(&mut s, |p| matches!(p, Phase::Aiming));
    let left = s.game.as_ref().map(|g| g.pins().to_vec()).expect("a game");
    let spare = (-200..200)
        .map(|i| Throw::new(i as f32 * 0.0002, 0.6, 0.0))
        .find(|t| Roll::new(*t, &left, false).finish().left.is_empty())
        .expect("it can be picked up");
    s.throw(spare);
    until(&mut s, |p| matches!(p, Phase::Celebrating(_)));
    run(&mut s, 0.7);
    shoot("8-spare", &s);
}
