use sf_maps::{MapPack, UnityRandom, Weapon};

#[derive(Clone, Debug)]
pub struct WeaponSelectionHandler {
    pub weapons: Vec<Weapon>,
    weapon_rarities: Vec<u8>,
}

impl WeaponSelectionHandler {
    pub fn new(pack: &MapPack) -> Self {
        let mut handler = Self { weapons: pack.weapons.clone(), weapon_rarities: vec![] };
        handler.generate_weapon_rarities();
        handler
    }

    pub fn generate_weapon_rarities(&mut self) {
        let chosen = self.weapons.iter().filter(|weapon| weapon.selected);
        self.weapon_rarities =
            chosen.flat_map(|weapon| std::iter::repeat_n(weapon.id, usize::from(weapon.rarity))).collect();
    }

    pub fn get_random_weapon_index(&mut self, random: &mut UnityRandom) -> Option<u8> {
        if self.weapon_rarities.is_empty() {
            self.generate_weapon_rarities();
        }
        if self.weapon_rarities.is_empty() {
            return None;
        }
        let index = random.range(0, self.weapon_rarities.len() as i32) as usize;
        Some(self.weapon_rarities.remove(index))
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::{MapPack, UnityRandom, Weapon};

    use super::WeaponSelectionHandler;

    #[test]
    fn every_weapon_comes_as_often_as_its_rarity_before_one_comes_again() {
        let weapon = |id, rarity, selected| Weapon { id, rarity, selected, ..Weapon::default() };
        let weapons = vec![weapon(0, 2, true), weapon(7, 1, true), weapon(31, 5, false)];
        let mut handler = WeaponSelectionHandler::new(&MapPack { weapons, ..MapPack::default() });
        let mut random = UnityRandom::new(3);
        for _ in 0..3 {
            let mut drawn: Vec<u8> = (0..3).filter_map(|_| handler.get_random_weapon_index(&mut random)).collect();
            drawn.sort_unstable();
            assert_eq!(drawn, [0, 0, 7]);
        }
        handler.weapons.iter_mut().for_each(|weapon| weapon.selected = false);
        handler.generate_weapon_rarities();
        assert_eq!(handler.get_random_weapon_index(&mut random), None);
    }
}
