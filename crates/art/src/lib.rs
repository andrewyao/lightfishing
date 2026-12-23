//! The boat, the tackle, the fish, and the angler's arms, installed into
//! lightrender before anything draws. Native builds embed them; the web
//! client fetches them apart from the wasm.

use lightrender::assets::{self, Assets, Installed};
use lightrender::figure::{BadAsset, Character};
use lightrender::{ModelId, ModelInfo};

/// The body the arms are taken from, second in the figures file: it has no
/// hands of its own, so `HANDS` close round the rod.
pub const ANGLER: Character = Character::Woman;

const NAMES: [&str; 12] = [
    "boat",
    "rod-handle",
    "reel",
    "reel-crank",
    "hand-l",
    "hand-r",
    "mackerel",
    "bass",
    "mahi",
    "tuna",
    "island-a",
    "island-b",
];

/// Its bow toward +Z, its origin amidships on the waterline.
pub const BOAT: ModelId = ModelId(0);
/// Along +Y to the tip, from the hand that holds it; and the reel, in its
/// frame, hanging to -Z.
pub const ROD_HANDLE: ModelId = ModelId(1);
pub const REEL: ModelId = ModelId(2);
/// Turns about its own X.
pub const CRANK: ModelId = ModelId(3);
/// Where the crank goes, in the rod's frame, and how far out its knob is.
pub const CRANK_AT: [f32; 3] = [0.026, -0.097, -0.078];
pub const KNOB: f32 = 0.053;
/// The left fist, then the right, each round a handle along Y through its
/// origin, its wrist toward +Z.
pub const HANDS: [ModelId; 2] = [ModelId(4), ModelId(5)];
/// A metre from nose (+Z) to the fork of the tail, in the order of
/// `game::SpeciesKind::ALL`.
pub const FISH: [ModelId; 4] = [ModelId(6), ModelId(7), ModelId(8), ModelId(9)];
pub const ISLANDS: [ModelId; 2] = [ModelId(10), ModelId(11)];

/// Where the web client fetches the arms and the models, relative to the
/// page.
pub const URLS: [&str; 2] = [env!("FISHING_URL_FIGURES"), env!("FISHING_URL_MODELS")];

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
