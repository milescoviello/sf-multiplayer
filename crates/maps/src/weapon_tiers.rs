use serde::{Deserialize, Serialize};

const NO_SUCH_WEAPON: u8 = u8::MAX;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeaponTiers {
    pub weapons: Vec<String>,
    pub weapons_t2: Vec<String>,
    pub weapons_t3: Vec<String>,
    pub special_tier: Vec<String>,
}

fn without_its_ending(name: &str) -> &str {
    name.split('(').next().unwrap_or_default()
}

impl WeaponTiers {
    fn in_a_row(&self) -> impl Iterator<Item = &String> {
        [&self.weapons, &self.weapons_t2, &self.weapons_t3, &self.special_tier].into_iter().flatten()
    }

    pub fn find_weapon_by_index(&self, weapon_index: i32) -> Option<&str> {
        let number = |name: &str| without_its_ending(name).replace("Gun", "").trim().parse::<i32>().ok();
        self.in_a_row().find(|name| number(name) == Some(weapon_index)).map(String::as_str)
    }

    pub fn weapon_with(name: &str) -> Option<usize> {
        without_its_ending(name).trim().to_ascii_lowercase().strip_prefix("gun")?.parse().ok()
    }

    /// The game counts the third list without the first, so a newcomer gets another gun than the one that lies there.
    pub fn find_weapon_id_by_name(&self, weapon_name: &str) -> u8 {
        let lists =
            [(&self.weapons, 0), (&self.weapons_t2, self.weapons.len()), (&self.weapons_t3, self.weapons_t2.len())];
        let name = without_its_ending(weapon_name);
        let found = lists.into_iter().find_map(|(list, before)| {
            list.iter().position(|own| own.eq_ignore_ascii_case(name)).map(|place| (place + before) as u8)
        });
        found.unwrap_or(NO_SUCH_WEAPON)
    }

    pub fn number_of(&self, weapon_name: &str) -> Option<u8> {
        let name = without_its_ending(weapon_name);
        self.in_a_row().position(|own| own.eq_ignore_ascii_case(name)).and_then(|place| u8::try_from(place).ok())
    }

    pub fn get_weapon_with_index_and_over_flow(&self, weapon_id: u8) -> Option<&str> {
        self.in_a_row().nth(usize::from(weapon_id)).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::WeaponTiers;

    #[test]
    fn a_weapon_to_pick_up_is_named_after_the_gun_in_the_hand() {
        let weapons = ["Gun5", "gun57", "Gun26 (3)", "Shield"].map(WeaponTiers::weapon_with);
        assert_eq!(weapons, [Some(5), Some(57), Some(26), None]);
    }

    #[test]
    fn a_gun_has_its_place_in_the_four_lists_as_its_number() {
        let list = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
        let tiers = WeaponTiers {
            weapons: list(&["Gun0", "Gun5"]),
            weapons_t2: list(&["Gun24"]),
            weapons_t3: list(&["Gun26", "Gun25"]),
            special_tier: list(&["gun57"]),
        };
        let numbers = ["Gun5", "Gun24(Clone)", "Gun25", "Gun57", "Gun14"].map(|gun| tiers.number_of(gun));
        assert_eq!(numbers, [Some(1), Some(2), Some(4), Some(5), None]);
        let guns = [1, 2, 4, 5, 6].map(|number| tiers.get_weapon_with_index_and_over_flow(number));
        assert_eq!(guns, [Some("Gun5"), Some("Gun24"), Some("Gun25"), Some("gun57"), None]);
    }
}
