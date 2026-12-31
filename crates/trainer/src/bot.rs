use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::actions::LOGITS;
use crate::file;
use crate::network::{Network, Shape};
use crate::settings::Settings;
use crate::sight::FEATURES;

const KIND: &str = "sf-bot 4";

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct About {
    pub shape: Shape,
    pub settings: Settings,
    pub round: u64,
    pub decisions: u64,
    pub rating: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bot {
    pub about: About,
    pub network: Network,
}

pub fn shape(settings: &Settings) -> Shape {
    Shape { inputs: FEATURES, hidden: settings.hidden, outputs: LOGITS + 1 }
}

impl Bot {
    pub fn save(path: &Path, about: &About, network: &Network) -> Result<(), String> {
        file::save(path, KIND, about, &[&network.weights])
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let (about, weights): (About, _) = file::load(path, KIND)?;
        let wanted = shape(&about.settings);
        if about.shape != wanted || weights.len() != wanted.count_of_weights() {
            return Err(format!("{}: this bot sees or presses other things than today's bots", path.display()));
        }
        Ok(Self { about, network: Network { shape: wanted, weights } })
    }
}

#[cfg(test)]
mod tests {
    use super::{About, Bot, shape};
    use crate::network::Network;
    use crate::settings::Settings;

    #[test]
    fn a_bot_comes_back_as_it_was_saved_and_a_cut_file_is_refused() {
        let folder = std::env::temp_dir().join(format!("sf-bot-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let path = folder.join("one.bot");
        let settings = Settings { hidden: [4, 3], ..Settings::default() };
        let network = Network::new(shape(&settings), &mut fastrand::Rng::with_seed(5));
        let about = About { shape: shape(&settings), settings, round: 7, decisions: 900, rating: 1012.5 };
        Bot::save(&path, &about, &network).expect("saved");
        assert_eq!(Bot::load(&path), Ok(Bot { about, network }));
        let bytes = std::fs::read(&path).expect("bytes");
        let known = br#""settings":{"#;
        let place = bytes.windows(known.len()).position(|part| part == known).expect("settings") + known.len();
        let from_later = [&bytes[..place], br#""a_later_setting":1,"#, &bytes[place..]].concat();
        std::fs::write(&path, from_later).expect("written");
        assert!(Bot::load(&path).is_ok(), "an older window plays a newer bot");
        std::fs::write(&path, &bytes[..bytes.len() - 4]).expect("written");
        assert!(Bot::load(&path).is_err());
        std::fs::write(&path, "something else").expect("written");
        assert!(Bot::load(&path).is_err());
        std::fs::remove_dir_all(&folder).expect("removed");
    }
}
