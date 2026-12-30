use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Levels {
    pub forest: Vec<u32>,
    pub desert: Vec<u32>,
    pub factory: Vec<u32>,
    pub castle: Vec<u32>,
    pub winter: Vec<u32>,
    pub western: Vec<u32>,
    pub laser: Vec<u32>,
    pub lava: Vec<u32>,
    pub xmas: Vec<u32>,
    pub halloween: Vec<u32>,
    pub rare: Vec<u32>,
    pub god: Vec<u32>,
    pub multiplayer_black_list: Vec<u32>,
}

impl Levels {
    pub fn of_the_worlds(&self) -> [(&'static str, &Vec<u32>); 10] {
        [
            ("Woods", &self.forest),
            ("Desert", &self.desert),
            ("Factory", &self.factory),
            ("Castle", &self.castle),
            ("Winter", &self.winter),
            ("Western", &self.western),
            ("Laser", &self.laser),
            ("Lava", &self.lava),
            ("Xmas", &self.xmas),
            ("Halloween", &self.halloween),
        ]
    }
}
