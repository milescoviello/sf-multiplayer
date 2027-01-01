use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::actions::LOGITS;
use crate::file;
use crate::network::{Network, Shape};
use crate::settings::Settings;
use crate::sight::FEATURES;

const KIND: &str = "sf-bot 5";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shapes {
    pub mover: Shape,
    pub judge: Shape,
}

impl Shapes {
    pub fn of(settings: &Settings) -> Self {
        Self {
            mover: Shape { inputs: FEATURES, hidden: settings.hidden, outputs: LOGITS },
            judge: Shape { inputs: FEATURES, hidden: settings.hidden_of_the_judge, outputs: 1 },
        }
    }

    pub fn count_of_weights(self) -> usize {
        self.mover.count_of_weights() + self.judge.count_of_weights()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Brain {
    pub mover: Network,
    pub judge: Network,
}

impl Brain {
    pub fn new(shapes: Shapes, random: &mut fastrand::Rng) -> Self {
        Self { mover: Network::new(shapes.mover, random), judge: Network::new(shapes.judge, random) }
    }

    pub fn from_weights(shapes: Shapes, mut weights: Vec<f32>) -> Option<Self> {
        let Shapes { mover, judge } = shapes;
        let of_the_judge =
            (weights.len() == shapes.count_of_weights()).then(|| weights.split_off(mover.count_of_weights()));
        Some(Self { judge: Network { shape: judge, weights: of_the_judge? }, mover: Network { shape: mover, weights } })
    }

    pub fn shapes(&self) -> Shapes {
        Shapes { mover: self.mover.shape, judge: self.judge.shape }
    }

    pub fn weights(&self) -> [&[f32]; 2] {
        [&self.mover.weights, &self.judge.weights]
    }

    pub fn move_toward(&mut self, other: &Self, share: f32) {
        self.mover.move_toward(&other.mover, share);
        self.judge.move_toward(&other.judge, share);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct About {
    pub shapes: Shapes,
    pub settings: Settings,
    pub round: u64,
    pub decisions: u64,
    pub rating: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bot {
    pub about: About,
    pub brain: Brain,
}

impl Bot {
    pub fn save(path: &Path, about: &About, brain: &Brain) -> Result<(), String> {
        file::save(path, KIND, about, &brain.weights())
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let (about, weights): (About, _) = file::load(path, KIND)?;
        let wanted = Shapes::of(&about.settings);
        let brain = Brain::from_weights(wanted, weights).filter(|_| about.shapes == wanted);
        let brain = brain
            .ok_or_else(|| format!("{}: this bot sees or presses other things than today's bots", path.display()))?;
        Ok(Self { about, brain })
    }
}

#[cfg(test)]
mod tests {
    use super::{About, Bot, Brain, Shapes};
    use crate::settings::Settings;

    #[test]
    fn a_bot_comes_back_as_it_was_saved_and_a_cut_file_is_refused() {
        let folder = std::env::temp_dir().join(format!("sf-bot-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let path = folder.join("one.bot");
        let settings = Settings { hidden: [4, 3], hidden_of_the_judge: [5, 2], ..Settings::default() };
        let shapes = Shapes::of(&settings);
        let brain = Brain::new(shapes, &mut fastrand::Rng::with_seed(5));
        let about = About { shapes, settings, round: 7, decisions: 900, rating: 1012.5 };
        Bot::save(&path, &about, &brain).expect("saved");
        assert_eq!(Bot::load(&path), Ok(Bot { about, brain }));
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
