#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum MapWorldsEnum {
    Woods,
    Desert,
    Factory,
    Castle,
    Winter,
    Laser,
    Western,
    Lava,
    Xmas,
    Halloween,
    CustomLocal,
    CustomOnline,
    Max,
}

impl MapWorldsEnum {
    pub const ALL: [Self; 13] = [
        Self::Woods,
        Self::Desert,
        Self::Factory,
        Self::Castle,
        Self::Winter,
        Self::Laser,
        Self::Western,
        Self::Lava,
        Self::Xmas,
        Self::Halloween,
        Self::CustomLocal,
        Self::CustomOnline,
        Self::Max,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Woods => "Woods",
            Self::Desert => "Desert",
            Self::Factory => "Factory",
            Self::Castle => "Castle",
            Self::Winter => "Winter",
            Self::Laser => "Laser",
            Self::Western => "Western",
            Self::Lava => "Lava",
            Self::Xmas => "Xmas",
            Self::Halloween => "Halloween",
            Self::CustomLocal => "CustomLocal",
            Self::CustomOnline => "CustomOnline",
            Self::Max => "Max",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|world| world.name() == name)
    }
}
