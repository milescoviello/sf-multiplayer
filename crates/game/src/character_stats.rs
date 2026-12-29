#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CharacterStats {
    pub wins: u32,
    pub kills: u32,
    pub deaths: u32,
    pub suicides: u32,
    pub crown_steals: u32,
}
