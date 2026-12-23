//! The pin, the balls, and the bowler's hand and arms, installed into
//! lightrender before anything draws. Native builds embed them; the web
//! client fetches them apart from the wasm.

use lightrender::assets::{self, Assets, Installed};
use lightrender::figure::{BadAsset, Character};
use lightrender::{ModelId, ModelInfo};

/// The body the arms are taken from, second in the figures file.
pub const BOWLER: Character = Character::Woman;

const NAMES: [&str; 5] = ["pin", "hand", "ball-pink", "ball-blue", "ball-gold"];

/// Stands on its origin.
pub const PIN: ModelId = ModelId(0);
/// A right hand, modelled round a ball at its origin that is about to be
/// bowled toward +Z.
pub const HAND: ModelId = ModelId(1);
/// Where the wrist goes into the hand, in its frame.
pub const WRIST: [f32; 3] = [-0.128, -0.074, -0.172];
/// Each player's, their middles at the origin.
pub const BALLS: [ModelId; 3] = [ModelId(2), ModelId(3), ModelId(4)];

/// Where the web client fetches the arms and the models, relative to the
/// page.
pub const URLS: [&str; 2] = [env!("BOWLING_URL_FIGURES"), env!("BOWLING_URL_MODELS")];

/// An animals file with none: the game draws no animals.
const NO_BEASTS: &[u8] = b"LSBS\0";

/// Starts the web client's downloads, as the page opens.
#[cfg(target_arch = "wasm32")]
pub fn fetch() {
    lightrender::web::start(&URLS);
}

/// The fetched assets, installed: what a web `Gpu` waits on.
#[cfg(target_arch = "wasm32")]
pub async fn ready() -> Result<Installed, lightrender::web::LoadError> {
    lightrender::web::ready(URLS, |[figures, models]| install(figures, models)).await
}

/// Parses the assets into lightrender, once.
pub fn install(figures: &[u8], models: &[u8]) -> Result<Installed, BadAsset> {
    assets::install(Assets {
        figures,
        beasts: NO_BEASTS,
        models: &[models],
        info: &NAMES.map(ModelInfo::plain),
        surfaces: None,
    })
}

/// The embedded assets, installed on the first call.
#[cfg(not(target_arch = "wasm32"))]
pub fn installed() -> Installed {
    install(
        include_bytes!("../assets/figures.bin"),
        include_bytes!("../assets/models.bin"),
    )
    .expect("the embedded assets parse: `the_embedded_assets_install` checks them")
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_embedded_assets_install() {
        super::installed();
    }
}
