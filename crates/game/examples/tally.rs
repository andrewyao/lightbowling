//! What made-up throws come to, to tune the lane by.
//!
//! cargo run --release -p game --example tally

use std::thread;

use game::lane::{Roll, Throw, WIDEST, rack};
use lightmath::rng::Rng;

const EACH: usize = 200;

fn main() {
    // How they aim: the angle, the spin, and how far they miss by.
    let ways = [
        ("dead centre", 0.0, 0.0, 0.0005),
        ("straight, pocket", 0.004, 0.0, 0.0008),
        ("straight, off", 0.012, 0.0, 0.0008),
        ("light hook, pocket", 0.0195, -0.5, 0.0010),
        ("full hook, pocket", 0.0360, -1.0, 0.0012),
        ("a fair player", 0.004, 0.0, 0.006),
        ("anyhow", 0.0, 0.0, WIDEST * 0.6),
    ];
    let rows = thread::scope(|s| {
        let all: Vec<_> = ways
            .iter()
            .enumerate()
            .map(|(i, way)| s.spawn(move || tally(i as u64, way)))
            .collect();
        all.into_iter()
            .map(|t| t.join().expect("a tally ends"))
            .collect::<Vec<_>>()
    });
    println!("{:20} strike  spare   mean  gutter", "");
    for row in rows {
        println!("{row}");
    }
    println!();
    // The angle swept, at a middling speed.
    for spin in [0.0, -0.5, -1.0] {
        let fell: Vec<String> = (-2..=46)
            .map(|i| {
                let throw = Throw::new(i as f32 * 0.001, 0.6, spin);
                format!("{:X}", Roll::new(throw, &rack(), false).finish().fell)
            })
            .collect();
        println!("spin {spin:4}: {}", fell.join(" "));
    }
}

fn tally(seed: u64, &(name, angle, spin, miss): &(&str, f32, f32, f32)) -> String {
    let mut rng = Rng::new(seed + 11);
    let (mut strikes, mut spares, mut pins, mut gutters) = (0, 0, 0, 0);
    for _ in 0..EACH {
        let mut off = |by: f32| (rng.unit() + rng.unit() + rng.unit() - 1.5) * by * 1.5;
        let throw = Throw::new(angle + off(miss), 0.6 + off(0.3), spin + off(0.15));
        let shot = Roll::new(throw, &rack(), false).finish();
        strikes += usize::from(shot.fell == 10);
        gutters += usize::from(shot.gutter);
        pins += usize::from(shot.fell);
        if !shot.left.is_empty() {
            // Straight at the middle of what is left.
            let middle: glam::Vec3 = shot.left.iter().sum::<glam::Vec3>() / shot.left.len() as f32;
            let at = (-middle.x / middle.z).atan() + off(miss.max(0.002));
            let again = Roll::new(Throw::new(at, 0.6, 0.0), &shot.left, false).finish();
            spares += usize::from(again.left.is_empty());
        }
    }
    let share = |n: usize, of: usize| 100.0 * n as f32 / of.max(1) as f32;
    format!(
        "{name:20} {:5.0}% {:5.0}% {:6.1} {:6.0}%",
        share(strikes, EACH),
        share(spares, EACH - strikes),
        pins as f32 / EACH as f32,
        share(gutters, EACH)
    )
}
