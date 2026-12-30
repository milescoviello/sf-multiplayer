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

impl CharacterStats {
    pub fn set_random_stats(&mut self, mut range: impl FnMut(i32, i32) -> i32) {
        let mut count = || range(0, 10) as u32;
        self.wins = count();
        self.kills = count();
        self.deaths = count();
        self.suicides = count();
        self.crown_steals = count();
    }

    pub fn get_string(&self) -> String {
        let rows = [
            ("Wins", self.wins),
            ("Kills", self.kills),
            ("Deaths", self.deaths),
            ("Suicides", self.suicides),
            ("Falls", self.falls),
            ("CrownSteals", self.crown_steals),
            ("BulletsHit", self.bullets_hit),
            ("BulletsMissed", self.bullets_missed),
            ("BulletsShot", self.bullets_shot),
            ("Blocks", self.blocks),
            ("PunchesLanded", self.punches_landed),
            ("WeaponsPickedUp", self.weapons_picked_up),
            ("WeaponsThrown", self.weapons_thrown),
        ];
        rows.map(|(name, count)| format!("{name}: {count}")).join("\n")
    }
}
