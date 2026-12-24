//! Neon lettering: words bent out of glowing tube.

use glam::Vec3;
use lightrender::scene::along;
use lightrender::{Instance, Material, Shape};

/// The strokes of a letter, on a grid 4 across and 6 up. Each is the
/// points its tube passes through.
fn strokes(letter: char) -> &'static [&'static [[u8; 2]]] {
    match letter {
        '1' => &[&[[0, 4], [2, 6], [2, 0]], &[[0, 0], [4, 0]]],
        '2' => &[&[[0, 5], [1, 6], [3, 6], [4, 5], [4, 4], [0, 0], [4, 0]]],
        '3' => &[&[
            [0, 6],
            [4, 6],
            [2, 3],
            [3, 3],
            [4, 2],
            [4, 1],
            [3, 0],
            [0, 0],
        ]],
        'A' => &[&[[0, 0], [2, 6], [4, 0]], &[[1, 2], [3, 2]]],
        'B' => &[
            &[[0, 0], [0, 6], [3, 6], [4, 5], [3, 3], [0, 3]],
            &[[3, 3], [4, 1], [3, 0], [0, 0]],
        ],
        'E' => &[&[[4, 6], [0, 6], [0, 0], [4, 0]], &[[0, 3], [3, 3]]],
        'G' => &[&[
            [4, 5],
            [3, 6],
            [1, 6],
            [0, 5],
            [0, 1],
            [1, 0],
            [3, 0],
            [4, 1],
            [4, 3],
            [2, 3],
        ]],
        'H' => &[&[[0, 0], [0, 6]], &[[4, 0], [4, 6]], &[[0, 3], [4, 3]]],
        'I' => &[&[[2, 0], [2, 6]]],
        'K' => &[&[[0, 0], [0, 6]], &[[4, 6], [0, 3], [4, 0]]],
        'L' => &[&[[0, 6], [0, 0], [4, 0]]],
        'N' => &[&[[0, 0], [0, 6], [4, 0], [4, 6]]],
        'O' => &[&[
            [1, 0],
            [0, 1],
            [0, 5],
            [1, 6],
            [3, 6],
            [4, 5],
            [4, 1],
            [3, 0],
            [1, 0],
        ]],
        'P' => &[&[[0, 0], [0, 6], [3, 6], [4, 5], [4, 4], [3, 3], [0, 3]]],
        'R' => &[
            &[[0, 0], [0, 6], [3, 6], [4, 5], [4, 4], [3, 3], [0, 3]],
            &[[2, 3], [4, 0]],
        ],
        'S' => &[&[
            [4, 5],
            [3, 6],
            [1, 6],
            [0, 5],
            [0, 4],
            [1, 3],
            [3, 3],
            [4, 2],
            [4, 1],
            [3, 0],
            [1, 0],
            [0, 1],
        ]],
        'T' => &[&[[0, 6], [4, 6]], &[[2, 0], [2, 6]]],
        'U' => &[&[[0, 6], [0, 1], [1, 0], [3, 0], [4, 1], [4, 6]]],
        'W' => &[&[[0, 6], [1, 0], [2, 4], [3, 0], [4, 6]]],
        'Y' => &[&[[0, 6], [2, 3], [4, 6]], &[[2, 3], [2, 0]]],
        _ => &[],
    }
}

/// `word` in tubes `high` tall, its middle at `at`, read by someone who
/// looks along +Z.
pub fn write(word: &str, at: Vec3, high: f32, color: [f32; 3], out: &mut Vec<Instance>) {
    let grid = high / 6.0;
    let wide = word.chars().count() as f32 * 5.6 - 1.6;
    for (i, letter) in word.chars().enumerate() {
        let left = i as f32 * 5.6 - wide / 2.0;
        let place = |p: [u8; 2]| {
            let (x, y) = (left + f32::from(p[0]), f32::from(p[1]) - 3.0);
            at + Vec3::new(-x, y, 0.0) * grid
        };
        for stroke in strokes(letter) {
            for ends in stroke.windows(2) {
                let (a, b) = (place(ends[0]), place(ends[1]));
                out.push(tube(
                    a,
                    b,
                    high * if letter.is_ascii_digit() { 0.10 } else { 0.055 },
                    color,
                ));
            }
        }
    }
}

/// A length of lit tube.
pub fn tube(a: Vec3, b: Vec3, thick: f32, color: [f32; 3]) -> Instance {
    let over = (b - a).normalize_or_zero() * (thick * 0.25);
    along(
        Shape::Cylinder,
        a - over,
        b + over,
        thick,
        color,
        Material::Glow,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_the_alley_writes_has_all_its_letters() {
        for word in ["123", "LIGHT BOWLING", "STRIKE", "SPARE"] {
            for letter in word.chars().filter(|c| *c != ' ') {
                assert!(!strokes(letter).is_empty(), "{letter}");
            }
        }
    }
}
