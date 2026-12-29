use sf_characters::HealthOptions;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WeaponsSpawn {
    #[default]
    Normal,
    Often,
    Never,
    Seldom,
}

impl WeaponsSpawn {
    pub fn first(self) -> Option<[f32; 2]> {
        match self {
            Self::Normal => Some([2.0, 4.0]),
            Self::Often => Some([0.5, 1.0]),
            Self::Never => None,
            Self::Seldom => Some([4.0, 8.0]),
        }
    }

    pub fn next(self) -> Option<[f32; 2]> {
        match self {
            Self::Normal => Some([5.0, 8.0]),
            Self::Often => Some([3.0, 5.0]),
            Self::Never => None,
            Self::Seldom => Some([8.0, 12.0]),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct OptionsHolder {
    pub weapons_spawn: WeaponsSpawn,
    pub health: HealthOptions,
}
