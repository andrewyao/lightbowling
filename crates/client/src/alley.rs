//! The alley by night: the lanes and all that is built round them.
//!
//! The lanes shine. What stands over them is drawn a second time, upside
//! down beneath them, and the boards are laid over that, half seen through.
//! The renderer's ground lies flat at its y = 0, so the alley is built `UP`
//! above it, to leave room beneath.

use game::lane::{
    BALL, Body, END, GUTTER, GUTTER_DEEP, HALF, HEAD, PIT_BACK, PIT_DEEP, RAIL, RAIL_END,
    RAIL_THICK,
};
use glam::{Mat4, Quat, Vec3};
use lightrender::{Environment, Grade, Instance, Material, Placed, PointLight, Shape, Veil};

use crate::party::{Party, dim, mix};
use crate::quality::Quality;
use crate::sign;

/// How far up the alley is built.
pub const UP: f32 = 5.0;
/// From the middle of one lane to the next.
const APART: f32 = 2.0 * (HALF + GUTTER) + 0.30;
/// The walls, the ceiling, and how far back the floor goes.
const WALL: f32 = APART * 1.5 + 0.35;
const TALL: f32 = 3.1;
const BACK: f32 = -5.0;
/// Where the front over the pins is, and how high its opening.
const FRONT: f32 = HEAD - 0.75;
const OPENS: f32 = 0.92;
const ARCHES: usize = 9;

const NIGHT: [f32; 3] = [0.075, 0.055, 0.135];
const STEEL: [f32; 3] = [0.34, 0.35, 0.42];
const PANEL: [f32; 3] = [0.24, 0.19, 0.38];

fn at(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y + UP, z)
}

/// A box from one corner to the other.
fn block(lo: [f32; 3], hi: [f32; 3], color: [f32; 3]) -> Instance {
    let (lo, hi) = (Vec3::from(lo), Vec3::from(hi));
    let middle = (lo + hi) / 2.0;
    Instance::new(
        Shape::Box,
        at(middle.x, middle.y, middle.z),
        (hi - lo).abs(),
        0.0,
        color,
    )
}

pub fn environment(party: &Party) -> Environment {
    Environment {
        sky: [0.34, 0.30, 0.52],
        ground: [0.20, 0.14, 0.32],
        sun: Vec3::new(0.25, 1.0, -0.75),
        sun_color: [0.34, 0.33, 0.44],
        haze: [0.02, 0.01, 0.04, 0.8],
        ground_material: Material::Plain,
        fog: [26.0, 95.0],
        grade: Grade {
            contrast: 1.08,
            saturation: 1.1,
            vignette: 0.35,
            bloom: if party.mark().is_some() { 0.12 } else { 0.07 },
            ..Grade::NONE
        },
        metres_per_unit: 1.0,
    }
}

pub fn lights(party: &Party, seconds: f32) -> Vec<PointLight> {
    let light = |pos, radius, color, intensity| PointLight {
        pos,
        radius,
        color,
        intensity,
    };
    let (near, n) = party.arch(0.1, seconds);
    let (far, f) = party.arch(0.8, seconds);
    vec![
        light(at(0.0, 1.15, HEAD - 1.0), 4.0, [1.0, 0.95, 0.9], 3.0),
        light(
            at(0.0, 2.6, -1.4),
            5.0,
            mix(near, [1.0; 3], 0.6),
            1.2 * n + 0.5,
        ),
        light(at(0.0, 2.4, 6.0), 7.0, near, 1.5 * n),
        light(at(0.0, 2.4, 13.0), 7.0, far, 1.5 * f),
    ]
}

/// What stands on or over the lanes, and is seen in them.
pub fn standing(party: &Party, seconds: f32, out: &mut Vec<Instance>) {
    for side in [-1.0f32, 1.0] {
        let x = side * WALL;
        out.push(
            block([x, 0.0, BACK], [x + side * 0.1, TALL, PIT_BACK], PANEL)
                .with_material(Material::Plaster),
        );
        for (bottom, top, depth, color) in [
            (0.0, 0.68, 0.065, NIGHT),
            (0.68, 0.72, 0.085, STEEL),
            (2.42, 2.47, 0.06, STEEL),
        ] {
            out.push(
                block([x, bottom, BACK], [x - side * depth, top, FRONT], color)
                    .with_material(Material::Metal),
            );
        }
    }
    // Lit, though barely, so that it casts no shadow on all below.
    out.push(
        block([-WALL, TALL, BACK], [WALL, TALL + 0.1, PIT_BACK], NIGHT)
            .with_material(Material::Glow),
    );
    for i in 0..ARCHES {
        let share = i as f32 / (ARCHES - 1) as f32;
        let z = 1.2 + share * (FRONT - 2.4);
        let (color, bright) = party.arch(share, seconds);
        let color = dim(color, bright);
        let (w, h, cut) = (WALL - 0.115, TALL - 0.06, 0.55);
        // Recessed wall panels and paired ceiling luminaires between arches.
        if i > 0 {
            let bay = (FRONT - 2.4) / (ARCHES - 1) as f32;
            let mid = z - bay * 0.5;
            for side in [-1.0, 1.0] {
                let x = side * WALL;
                out.push(
                    block(
                        [x, 0.78, z - bay + 0.09],
                        [x - side * 0.035, 2.36, z - 0.09],
                        [0.16, 0.14, 0.26],
                    )
                    .with_material(Material::Fabric),
                );
                let lamp = side * 1.46;
                out.push(
                    block(
                        [lamp - 0.115, TALL - 0.065, mid - 0.64],
                        [lamp + 0.115, TALL, mid + 0.64],
                        NIGHT,
                    )
                    .with_material(Material::Glow),
                );
                out.push(
                    block(
                        [lamp - 0.075, TALL - 0.074, mid - 0.58],
                        [lamp + 0.075, TALL - 0.065, mid + 0.58],
                        mix(color, [0.56, 0.54, 0.50], 0.82),
                    )
                    .with_material(Material::Glow),
                );
            }
        }
        let points = [
            at(w, 0.02, z),
            at(w, h - cut, z),
            at(w - cut, h, z),
            at(cut - w, h, z),
            at(-w, h - cut, z),
            at(-w, 0.02, z),
        ];
        out.extend(
            points
                .windows(2)
                .map(|p| sign::tube(p[0], p[1], 0.045, color)),
        );
    }
    // The front over the pins, and its sign.
    out.push(block(
        [-WALL, OPENS, FRONT],
        [WALL, TALL, FRONT + 0.08],
        [0.17, 0.12, 0.30],
    ));
    let (word, color) = party.sign(seconds);
    let (high, y) = if word.len() > 8 {
        (0.34, 1.95)
    } else {
        (0.62, 1.62)
    };
    sign::write(word, at(0.0, y, FRONT - 0.05), high, color, out);
    let trim = party.arch(1.0, seconds);
    let trim = dim(trim.0, trim.1);
    for y in [OPENS + 0.02, TALL - 0.35] {
        out.push(sign::tube(
            at(-WALL, y, FRONT - 0.02),
            at(WALL, y, FRONT - 0.02),
            0.03,
            trim,
        ));
    }
    for lane in [-1.0, 0.0, 1.0] {
        let x = lane * APART;
        // Numbered masking panels and the rubber curtain behind the rack.
        out.push(
            block(
                [x - APART * 0.49, OPENS + 0.05, FRONT - 0.035],
                [x + APART * 0.49, OPENS + 0.36, FRONT],
                NIGHT,
            )
            .with_material(Material::Metal),
        );
        let number = if lane > 0.0 {
            "1"
        } else if lane < 0.0 {
            "3"
        } else {
            "2"
        };
        sign::write(
            number,
            at(x, OPENS + 0.205, FRONT - 0.065),
            0.21,
            [0.85, 0.82, 0.72],
            out,
        );
        for i in -4..=4 {
            let centre = x + i as f32 * 0.17;
            out.push(
                block(
                    [centre - 0.083, 0.04, PIT_BACK - 0.21],
                    [centre + 0.083, OPENS, PIT_BACK - 0.15],
                    [0.045, 0.04, 0.065],
                )
                .with_material(Material::Fabric),
            );
        }
        // A lamp behind the front, over the pins.
        out.push(
            block(
                [x - HALF, OPENS + 0.06, FRONT + 0.1],
                [x + HALF, OPENS + 0.10, FRONT + 0.2],
                [0.85, 0.82, 0.9],
            )
            .with_material(Material::Glow),
        );
        out.push(block(
            [x - 1.0, 0.0, PIT_BACK - 0.15],
            [x + 1.0, 1.6, PIT_BACK],
            [0.10, 0.08, 0.20],
        ));
        for side in [-1.0f32, 1.0] {
            let wall = x + side * (HALF + GUTTER);
            out.push(block(
                [wall, 0.02, HEAD - 0.6],
                [wall + side * 0.15, 1.6, PIT_BACK],
                [0.20, 0.17, 0.32],
            ));
        }
    }
}

/// What lies level with the lanes or below, seen in nothing.
pub fn lying(party: &Party, seconds: f32, out: &mut Vec<Instance>) {
    let edge = party.arch(0.35, seconds);
    let edge = dim(edge.0, 0.25 + 0.5 * edge.1);
    for lane in [-1.0, 0.0, 1.0] {
        let x = lane * APART;
        for side in [-1.0f32, 1.0] {
            let (inner, outer) = (x + side * HALF, x + side * (HALF + GUTTER));
            // Form the trough from overlapping strips tangent to a half ellipse.
            let rim = |i: usize| {
                let angle = std::f32::consts::PI * i as f32 / 8.0;
                at(
                    inner + side * GUTTER * 0.5 * (1.0 - angle.cos()),
                    -0.006 - GUTTER_DEEP * angle.sin(),
                    END * 0.5,
                )
            };
            for i in 0..8 {
                let (a, b) = (rim(i), rim(i + 1));
                let d = b - a;
                let mut strip = Instance::new(
                    Shape::Box,
                    Vec3::ZERO,
                    Vec3::new(d.length() + 0.002, 0.009, END),
                    0.0,
                    STEEL,
                )
                .with_material(Material::Metal);
                strip.model = Mat4::from_translation((a + b) * 0.5)
                    * Mat4::from_rotation_z((d.y * side).atan2(d.x.abs()))
                    * strip.model;
                out.push(strip);
            }
            out.push(
                block(
                    [inner, -GUTTER_DEEP, 0.0],
                    [inner - side * 0.005, 0.0, END],
                    [0.32, 0.18, 0.09],
                )
                .with_material(Material::Wood),
            );
            // The strip of wood between one lane's gutter and the next's.
            out.push(block(
                [outer, -GUTTER_DEEP, 0.0],
                [outer + side * 0.15, 0.015, HEAD - 0.6],
                [0.16, 0.13, 0.25],
            ));
            out.push(sign::tube(
                at(outer, 0.012, 0.05),
                at(outer, 0.012, HEAD - 0.6),
                0.014,
                edge,
            ));
        }
        out.push(block(
            [x - HALF - GUTTER, -PIT_DEEP, END],
            [x + HALF + GUTTER, -0.004, END + 0.02],
            [0.02, 0.018, 0.04],
        ));
        out.push(block(
            [x - 1.0, -PIT_DEEP - 0.05, END],
            [x + 1.0, -PIT_DEEP, PIT_BACK],
            [0.03, 0.028, 0.05],
        ));
    }
    // The return, where the others' balls wait.
    let x = APART / 2.0;
    out.push(block([x - 0.13, 0.0, 1.35], [x + 0.13, 0.28, 2.35], PANEL));
    out.push(block(
        [x - 0.10, 0.28, 1.40],
        [x + 0.10, 0.31, 2.30],
        [0.02, 0.02, 0.03],
    ));
    for side in [-1.0f32, 1.0] {
        let x = side * (APART * 1.5);
        out.push(block(
            [x, -0.1, 0.0],
            [side * WALL, 0.015, HEAD],
            [0.13, 0.11, 0.21],
        ));
    }
}

/// `i` as it is seen in the lanes. Every shape here is the same upside
/// down.
pub fn mirrored(i: &Instance) -> Instance {
    let over = Mat4::from_translation(Vec3::Y * 2.0 * UP) * flip();
    Instance {
        model: over * i.model * flip(),
        ..*i
    }
}

fn flip() -> Mat4 {
    Mat4::from_scale(Vec3::new(1.0, -1.0, 1.0))
}

/// A pin or a ball as it is seen in the lanes: turned over, as each is the
/// same all round.
pub fn mirrored_model(p: &Placed) -> Placed {
    let [x, y, z, w] = p.turn.to_array();
    Placed {
        at: Vec3::new(p.at.x, 2.0 * UP - p.at.y, p.at.z),
        turn: Quat::from_xyzw(-x, y, -z, w) * Quat::from_rotation_x(std::f32::consts::PI),
        ..*p
    }
}

fn quad(corners: [Vec3; 4], color: [f32; 4], out: &mut Vec<Veil>) {
    for t in [[0, 1, 2], [0, 2, 3]] {
        out.push(Veil {
            corners: t.map(|k| corners[k]),
            color,
        });
    }
}

/// A level patch, `y` over the lanes.
fn patch(x: [f32; 2], z: [f32; 2], y: f32, color: [f32; 4], out: &mut Vec<Veil>) {
    let corners = [
        at(x[0], y, z[0]),
        at(x[1], y, z[0]),
        at(x[1], y, z[1]),
        at(x[0], y, z[1]),
    ];
    quad(corners, color, out);
}

/// The boards of the lanes and of the floor before them, laid over what
/// they mirror.
pub fn boards(party: &Party, seconds: f32, quality: Quality, out: &mut Vec<Veil>) {
    const LENGTHS: usize = 26;
    let through = if quality == Quality::Low { 1.0 } else { 0.80 };
    let count = if quality == Quality::High { 39 } else { 20 };
    let vary = |i: usize, j: usize| {
        let seed = (i as u32 * 7 + j as u32 * 131 + 5).wrapping_mul(2_654_435_761);
        let n = (seed ^ (seed >> 16)).wrapping_mul(0x85eb_ca6b);
        f32::from((n >> 24) as u8) / 255.0
    };
    // The floor the bowler stands on.
    for i in 0..26 {
        let x = [i, i + 1].map(|n| -WALL + n as f32 / 26.0 * 2.0 * WALL);
        let shade = 0.75 + 0.35 * vary(i, 3);
        let [r, g, b] = dim([0.15, 0.10, 0.115], shade);
        patch(x, [BACK, 0.0], 0.0, [r, g, b, through], out);
    }
    for lane in [-1.0, 0.0, 1.0] {
        let own = lane == 0.0;
        let count = if own { count } else { 16 };
        let lit = if own { 1.0 } else { 0.58 };
        for j in 0..LENGTHS {
            let share = |n: usize| n as f32 / LENGTHS as f32;
            let depth = share(j + 1) * END;
            // The arches overhead tint it, and the lamp over the pins
            // lights its end.
            let (tint, bright) = party.arch(share(j), seconds);
            let lamp = ((depth - (HEAD - 5.0)) / 5.0).clamp(0.0, 1.0);
            let lamp = lamp * lamp;
            for i in 0..count {
                let x =
                    [i, i + 1].map(|n| lane * APART - HALF + n as f32 / count as f32 * 2.0 * HALF);
                // Offset cross-board transitions to avoid bands across the lane.
                let z = [j, j + 1].map(|n| {
                    if n == 0 || n == LENGTHS {
                        share(n) * END
                    } else {
                        (share(n) + (vary(i, 5) - 0.5) / LENGTHS as f32) * END
                    }
                });
                let joint = (j + i % 4) / 4;
                let edge = if i == 0 || i + 1 == count { 0.78 } else { 1.0 };
                let shade = lit * edge * (0.76 + 0.26 * vary(i, 0) + 0.20 * vary(i, joint + 9));
                let wood = mix([0.49, 0.295, 0.145], [0.69, 0.49, 0.29], lamp);
                let glow = dim(tint, 0.12 * bright);
                let c = [0, 1, 2].map(|k| (wood[k] * shade + glow[k]).min(1.0));
                patch(x, z, 0.0, [c[0], c[1], c[2], through], out);
            }
        }
        // Tapered grain follows the boards beneath the aiming inlays.
        if own && quality == Quality::High {
            let width = 2.0 * HALF / count as f32;
            for i in 0..count {
                for j in 0..22 {
                    let x = -HALF + width * (i as f32 + 0.14 + 0.70 * vary(i, j + 40));
                    let z = (j as f32 + vary(i, j + 70)) * END / 22.0;
                    let end = (z + 0.35 + vary(i, j + 100)).min(END);
                    out.push(Veil {
                        corners: [
                            at(x - 0.002, 0.0005, z),
                            at(x + 0.002, 0.0005, z),
                            at(x + 0.005 * vary(i, j), 0.0005, end),
                        ],
                        color: [0.13, 0.055, 0.02, 0.13],
                    });
                }
            }
        }
        marks(lane * APART, lit, out);
    }
    let foul = party.arch(0.0, seconds);
    let [r, g, b] = mix(foul.0, [1.0; 3], 0.35);
    patch([-WALL, WALL], [-0.015, 0.015], 0.002, [r, g, b, 0.9], out);
}

/// The dots and arrows let into a lane, to aim by.
fn marks(x: f32, lit: f32, out: &mut Vec<Veil>) {
    let dark = [0.95, 0.85, 0.95, 0.42 * lit];
    for i in -3i32..=3 {
        let across = x + i as f32 * HALF / 4.0;
        let z = 4.75 - 0.28 * i.abs() as f32;
        out.push(Veil {
            corners: [
                at(across - 0.026, 0.002, z - 0.15),
                at(across + 0.026, 0.002, z - 0.15),
                at(across, 0.002, z),
            ],
            color: dark,
        });
        if i != 0 {
            patch(
                [across - 0.008, across + 0.008],
                [2.10, 2.13],
                0.002,
                dark,
                out,
            );
        }
    }
}

/// The dark under something round, `size` across, whose underside is `up`
/// off the lane.
pub fn shadow(under: Vec3, size: f32, up: f32, out: &mut Vec<Veil>) {
    const SIDES: usize = 14;
    for ring in 0..3 {
        let r = size * (0.42 + 0.16 * ring as f32) * (1.0 + up * 3.0);
        let color = [0.0, 0.0, 0.02, 0.26 / (1.0 + up * 14.0)];
        let middle = Vec3::new(under.x, 0.003, under.z);
        let round = |i: usize| {
            let a = i as f32 / SIDES as f32 * std::f32::consts::TAU;
            middle + Vec3::new(a.cos(), 0.0, a.sin()) * r
        };
        for i in 0..SIDES {
            out.push(Veil {
                corners: [middle, round(i), round(i + 1)].map(|p| p + Vec3::Y * UP),
                color,
            });
        }
    }
}

/// The faint arrow that shows which way the ball will go: `angle` to the
/// right, `sure` from 0, still being lined up, to 1, ready to bowl.
pub fn arrow(angle: f32, sure: f32, color: [f32; 3], seconds: f32, out: &mut Vec<Veil>) {
    const FROM: f32 = 0.9;
    const TO: f32 = 9.5;
    const COUNT: usize = 11;
    let ahead = game::lane::way(angle);
    let side = Vec3::new(ahead.z, 0.0, -ahead.x);
    let place = |z: f32, x: f32| ahead * z + side * x + Vec3::Y * (UP + 0.004);
    let color = mix(color, [1.0; 3], 0.25 + 0.3 * sure);
    let strong = 0.14 + 0.34 * sure;
    // It flows the way the ball will.
    let flow = (seconds * (0.35 + 0.55 * sure)).fract();
    for i in 0..COUNT {
        let s = (i as f32 + flow) / COUNT as f32;
        let z = FROM + s * (TO - FROM);
        let fade = (s * 6.0).min(1.0) * ((1.0 - s) * 2.2).min(1.0);
        let [w, deep, thick] = [0.085 + 0.05 * s, 0.14 + 0.16 * s, 0.10 + 0.13 * s];
        for way in [-1.0, 1.0] {
            quad(
                [
                    place(z, 0.0),
                    place(z - deep, w * way),
                    place(z - deep - thick, w * way),
                    place(z - thick, 0.0),
                ],
                [color[0], color[1], color[2], strong * fade],
                out,
            );
        }
    }
    // A thin line carries on from it to the pins.
    let thin = 0.007;
    quad(
        [
            place(FROM, -thin),
            place(FROM, thin),
            place(HEAD - 0.4, thin * 1.6),
            place(HEAD - 0.4, -thin * 1.6),
        ],
        [color[0], color[1], color[2], strong * 0.45],
        out,
    );
}

/// The bumpers, `up` from 0, down in the gutters, to 1.
pub fn rails(up: f32, color: [f32; 3], out: &mut Vec<Instance>) {
    const HIGH: f32 = 0.17;
    if up < 0.02 {
        return;
    }
    let top = HIGH * up - GUTTER_DEEP * (1.0 - up);
    for side in [-1.0f32, 1.0] {
        let (inner, outer) = (side * RAIL, side * (RAIL + RAIL_THICK));
        out.push(block(
            [inner, -GUTTER_DEEP, 0.1],
            [outer, top, RAIL_END],
            mix(PANEL, color, 0.25),
        ));
        let middle = (inner + outer) / 2.0;
        out.push(sign::tube(
            at(middle, top, 0.1),
            at(middle, top, RAIL_END),
            RAIL_THICK * 0.8,
            dim(color, 0.75),
        ));
    }
}

/// The bar that clears the pins, its front at `z`, `up` off the lane.
pub fn bar(z: f32, up: f32, out: &mut Vec<Instance>) {
    let wide = HALF + GUTTER - 0.02;
    out.push(block(
        [-wide, up + 0.01, z],
        [wide, up + 0.24, z + 0.05],
        [0.16, 0.14, 0.24],
    ));
    out.push(sign::tube(
        at(-wide, up + 0.13, z - 0.01),
        at(wide, up + 0.13, z - 0.01),
        0.02,
        [0.2, 0.8, 0.75],
    ));
}

pub fn pin(b: Body) -> Placed {
    Placed::held(art::PIN, b.at + Vec3::Y * UP, b.turn)
}

pub fn ball(whose: usize, b: Body) -> Placed {
    Placed::held(art::BALLS[whose], b.at + Vec3::Y * UP, b.turn)
}

/// The pins of the lanes either side, which nobody bowls at.
pub fn neighbours() -> impl Iterator<Item = Placed> {
    [-APART, APART].into_iter().flat_map(|x| {
        game::lane::rack()
            .into_iter()
            .map(move |p| pin(Body::standing(p + Vec3::X * x)))
    })
}

/// Balls waiting on the return, to the bowler's left.
pub fn waiting(players: usize, bowler: usize, seconds: f32) -> Vec<Placed> {
    (0..players)
        .filter(|&i| i != bowler)
        .enumerate()
        .map(|(n, i)| {
            let at = Vec3::new(APART / 2.0, 0.30 + BALL, 1.6 + 0.27 * n as f32);
            let turn = Quat::from_rotation_y(i as f32 * 2.0 + seconds * 0.05);
            ball(i, Body { at, turn })
        })
        .collect()
}
