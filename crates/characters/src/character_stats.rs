#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CharacterStats {
    pub wins: u32,
    pub kills: u32,
    pub deaths: u32,
    pub suicides: u32,
    pub falls: u32,
    pub crown_steals: u32,
    pub bullets_hit: u32,
    pub bullets_missed: u32,
    pub bullets_shot: u32,
    pub blocks: u32,
    pub punches_landed: u32,
    pub weapons_picked_up: u32,
    pub weapons_thrown: u32,
}
