//! The rules of ten-pin bowling and the physics of its lane, with no
//! drawing, browser, or clock: the same throws give the same game.

pub mod game;
pub mod lane;
pub mod score;

pub use game::{Event, Game, Mark, Phase, Player, Sweep};
pub use lane::{Body, Hit, Roll, Shot, Snapshot, Throw};
pub use score::{Card, Length};
