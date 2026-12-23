//! Plays back a recording made with "Record moves" on the phone, and says
//! what the game makes of each movement next to what was asked for.
//!
//! cargo run -p client --example swings -- lightbowling-moves.csv

use client::phone::{Phone, Reading};

fn main() {
    let path = std::env::args().nth(1).expect("a recording to play");
    let text = std::fs::read_to_string(&path).expect("the recording reads");
    let mut asked: Vec<(f64, &str, Vec<String>, f32)> = Vec::new();
    let mut phone = Phone::default();
    for line in text.lines() {
        let mut parts = line.split(',');
        match parts.next() {
            Some("asked") => {
                let at = parts.next().and_then(|t| t.parse().ok()).expect("a time");
                asked.push((at, parts.next().unwrap_or(""), Vec::new(), 0.0));
            }
            Some("read") => {
                let n: Vec<f64> = parts.map(|p| p.parse().expect("a number")).collect();
                let Some(now) = asked.iter_mut().rfind(|a| a.0 <= n[0]) else {
                    continue;
                };
                if phone.is_idle() {
                    phone.begin();
                }
                let f = |i: usize| n[i] as f32;
                let bowled = phone.read(Reading {
                    at: n[1],
                    turned: [f(2), f(3), f(4)],
                    pushed: [f(5), f(6), f(7)],
                });
                now.3 = now.3.max(phone.held().angle.abs());
                if let Some(t) = bowled {
                    now.2.push(format!(
                        "aim {:+.3} power {:.2} spin {:+.2}",
                        t.angle(),
                        t.power(),
                        t.spin()
                    ));
                }
            }
            _ => {}
        }
    }
    for (_, what, bowled, widest) in asked {
        let bowled = if bowled.is_empty() {
            "nothing".to_owned()
        } else {
            bowled.join("; ")
        };
        println!("{what:12} widest aim {widest:.3}, bowled: {bowled}");
    }
}
