use serde::{Deserialize, Serialize};
use sf_maps::{MapPack, UnityRandom, Weapon};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct SavedWeapons {
    pub actives: Vec<bool>,
}

impl SavedWeapons {
    pub fn new() -> Self {
        Self::default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeaponCategoryUI {
    pub is_active: bool,
    pub category: String,
    pub index: u8,
}

impl WeaponCategoryUI {
    pub fn new(category: String, index: u8) -> Self {
        Self { is_active: true, category, index }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SingleWeaponUI {
    pub is_locally_active: bool,
    pub weapon_name: String,
    pub category: String,
    pub weapon_index: u8,
    pub rarity: u8,
}

impl SingleWeaponUI {
    pub fn new(weapon_name: String, category: String, weapon_index: u8, rarity: u8) -> Self {
        Self { is_locally_active: true, weapon_name, category, weapon_index, rarity }
    }
}

#[derive(Clone, Debug)]
pub struct SelectableWeapon {
    pub index: u8,
    pub name: String,
    pub weapon: Option<Weapon>,
}

impl SelectableWeapon {
    pub fn new(index: u8, name: String, weapon: Option<Weapon>) -> Self {
        Self { index, name, weapon }
    }

    pub fn index(&self) -> u8 {
        self.index
    }

    pub fn weapon_name(&self) -> &str {
        &self.name
    }

    pub fn weapon_object(&self) -> Option<&Weapon> {
        self.weapon.as_ref()
    }

    pub fn set_index(&mut self, index: u8) {
        self.index = index;
    }

    pub fn set_weapon_name(&mut self, name: String) {
        self.name = name;
    }

    pub fn set_weapon_object(&mut self, weapon: Option<Weapon>) {
        self.weapon = weapon;
    }
}

#[derive(Clone)]
pub struct WeaponSelectionHandler {
    pub categories: Vec<WeaponCategoryUI>,
    pub weapons: Vec<SingleWeaponUI>,
    selectable_weapons: Vec<SelectableWeapon>,
    weapon_objects: Vec<Option<Weapon>>,
    saved: SavedWeapons,
    has_saved_data: bool,
    weapon_rarities: Vec<u8>,
    selector_position: [f32; 3],
    selector_width: f32,
    active: bool,
}

impl WeaponSelectionHandler {
    pub fn new(pack: &MapPack) -> Self {
        let number_of_weapons = pack.weapons.iter().map(|weapon| usize::from(weapon.id) + 1).max().unwrap_or(0);
        let mut weapon_objects = vec![None; number_of_weapons];
        for weapon in &pack.weapons {
            if let Some(slot) = weapon_objects.get_mut(usize::from(weapon.id)) {
                *slot = Some(weapon.clone());
            }
        }
        let mut categories: Vec<WeaponCategoryUI> = Vec::new();
        for weapon in &pack.weapons {
            let index =
                categories.iter().position(|category| category.category == weapon.category).unwrap_or_else(|| {
                    categories.push(WeaponCategoryUI::new(weapon.category.clone(), categories.len() as u8));
                    categories.len() - 1
                });
            categories[index].is_active &= weapon.category_active;
        }
        let weapons = pack
            .weapons
            .iter()
            .map(|weapon| {
                let mut single =
                    SingleWeaponUI::new(weapon.name.clone(), weapon.category.clone(), weapon.id, weapon.rarity);
                single.is_locally_active = weapon.selected;
                single
            })
            .collect();
        let mut handler = Self {
            categories,
            weapons,
            selectable_weapons: Vec::new(),
            weapon_objects,
            saved: SavedWeapons::new(),
            has_saved_data: false,
            weapon_rarities: Vec::new(),
            selector_position: [0.0; 3],
            selector_width: 0.0,
            active: false,
        };
        handler.fill_selectable_weapons();
        handler.generate_weapon_rarities();
        handler
    }

    pub fn start(&mut self, saved_text: &str) -> Result<String, String> {
        self.get_saved_data(saved_text)?;
        self.init_weapon_list()?;
        let saved = self.update_saved_data();
        self.generate_weapon_rarities();
        self.fill_selectable_weapons();
        Ok(saved)
    }

    pub fn get_saved_data(&mut self, text: &str) -> Result<(), String> {
        if text.is_empty() {
            self.has_saved_data = false;
            self.saved = SavedWeapons::new();
            return Ok(());
        }
        self.saved = serde_json::from_str(text).map_err(|error| error.to_string())?;
        self.has_saved_data = true;
        Ok(())
    }

    pub fn init_weapon_list(&mut self) -> Result<(), String> {
        if self.has_saved_data {
            for weapon in &mut self.weapons {
                let index = usize::from(weapon.weapon_index);
                let Some(active) = self.saved.actives.get(index).copied() else {
                    return Err(format!("saved weapons have no entry for {}", weapon.weapon_name));
                };
                weapon.is_locally_active = active;
            }
            let weapon_count = self.weapon_objects.len();
            for category in &mut self.categories {
                let index = weapon_count + usize::from(category.index);
                category.is_active = self.saved.actives.get(index).copied().unwrap_or(true);
            }
        }
        Ok(())
    }

    pub fn update_saved_data(&mut self) -> String {
        let mut actives = vec![false; self.weapon_objects.len() + self.categories.len()];
        for weapon in &self.weapons {
            if let Some(active) = actives.get_mut(usize::from(weapon.weapon_index)) {
                *active = weapon.is_locally_active;
            }
        }
        let weapon_count = self.weapon_objects.len();
        for category in &self.categories {
            let index = weapon_count + usize::from(category.index);
            if let Some(active) = actives.get_mut(index) {
                *active = category.is_active;
            }
        }
        self.saved = SavedWeapons { actives };
        serde_json::to_string(&self.saved).expect("saved weapons serialize")
    }

    pub fn fill_selectable_weapons(&mut self) {
        self.selectable_weapons = self
            .weapons
            .iter()
            .map(|weapon| {
                SelectableWeapon::new(
                    weapon.weapon_index,
                    weapon.weapon_name.clone(),
                    self.weapon_objects.get(usize::from(weapon.weapon_index)).cloned().flatten(),
                )
            })
            .collect();
    }

    pub fn get_selectable_weapon_by_index(&self, index: usize) -> Option<&SelectableWeapon> {
        self.selectable_weapons.iter().find(|weapon| usize::from(weapon.index) == index)
    }

    pub fn get_weapon_by_index(&self, index: usize) -> Option<&Weapon> {
        self.weapon_objects.get(index)?.as_ref()
    }

    pub fn get_weapon_object_from_player(&self, name: &str) -> Option<(u8, &Weapon)> {
        let wanted = normal(name);
        self.weapon_objects.iter().enumerate().find_map(|(index, weapon)| {
            let weapon = weapon.as_ref()?;
            (normal(&weapon.name) == wanted).then_some((index as u8, weapon))
        })
    }

    pub fn find_category_by_name(&self, name: &str) -> Option<usize> {
        self.categories.iter().position(|category| category.category.eq_ignore_ascii_case(name))
    }

    pub fn find_weapon_by_name(&self, name: &str) -> Option<usize> {
        self.weapons.iter().position(|weapon| weapon.weapon_name.eq_ignore_ascii_case(name))
    }

    pub fn get_active_state_for_weapon(&self, index: usize) -> bool {
        let Some(weapon) = self.weapons.get(index) else { return false };
        let category_is_active =
            self.find_category_by_name(&weapon.category).is_some_and(|category| self.categories[category].is_active);
        category_is_active && weapon.is_locally_active
    }

    pub fn generate_weapon_rarities(&mut self) {
        let chosen: Vec<(u8, u8)> = self
            .weapons
            .iter()
            .enumerate()
            .filter(|(index, _)| self.get_active_state_for_weapon(*index))
            .map(|(_, weapon)| (weapon.weapon_index, weapon.rarity))
            .collect();
        self.weapon_rarities =
            chosen.into_iter().flat_map(|(index, rarity)| std::iter::repeat_n(index, usize::from(rarity))).collect();
    }

    pub fn get_random_weapon_index(&mut self, random: &mut UnityRandom) -> Option<u8> {
        if self.weapon_rarities.is_empty() {
            self.generate_weapon_rarities();
            if self.weapon_rarities.is_empty() {
                return None;
            }
        }
        let index = random.range(0, self.weapon_rarities.len() as i32) as usize;
        Some(self.weapon_rarities.remove(index))
    }

    pub fn get_random_weapon(&mut self, random: &mut UnityRandom) -> Option<(u8, Option<Weapon>)> {
        let index = self.get_random_weapon_index(random)?;
        let weapon = self.get_weapon_by_index(usize::from(index)).cloned();
        Some((index, weapon))
    }

    pub fn toggle_category_active(&mut self, name: &str, on: bool) -> bool {
        let Some(index) = self.find_category_by_name(name) else { return false };
        self.categories[index].is_active = on;
        true
    }

    pub fn toggle_weapon_active(&mut self, name: &str, on: bool) -> bool {
        let Some(index) = self.find_weapon_by_name(name) else { return false };
        self.weapons[index].is_locally_active = on;
        true
    }

    pub fn on_single_weapon_toggle(&mut self, index: u8, on: bool) -> String {
        if let Some(weapon) = self.weapons.iter_mut().find(|weapon| weapon.weapon_index == index) {
            weapon.is_locally_active = on;
        }
        self.generate_weapon_rarities();
        self.update_saved_data()
    }

    pub fn on_weapon_category_toggle(&mut self, index: u8, on: bool) -> String {
        if let Some(category) = self.categories.iter_mut().find(|category| category.index == index) {
            category.is_active = on;
        }
        self.generate_weapon_rarities();
        self.update_saved_data()
    }

    pub fn update_category_color(&self, index: usize, active: [f32; 4], deactive: [f32; 4]) -> Option<[f32; 4]> {
        let category = self.categories.get(index)?;
        Some(if category.is_active { active } else { deactive })
    }

    pub fn on_select(&mut self, position: [f32; 3], width: f32) {
        self.selector_position = [position[0], position[1] - 0.65, position[2]];
        self.selector_width = width;
    }

    pub fn on_deselect(&mut self) {
        self.selector_position[1] = 1000.0;
    }

    pub fn add_new_category(&mut self, category: WeaponCategoryUI) {
        self.categories.push(category);
    }

    pub fn add_new_weapon(&mut self, weapon: SingleWeaponUI) {
        self.weapons.push(weapon);
    }

    pub fn activate(&mut self) {
        self.active = true;
    }

    pub fn deactivate(&mut self) {
        self.active = false;
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn selectable_weapons(&self) -> &[SelectableWeapon] {
        &self.selectable_weapons
    }

    pub fn selector_position(&self) -> [f32; 3] {
        self.selector_position
    }

    pub fn selector_width(&self) -> f32 {
        self.selector_width
    }

    pub fn number_of_weapons(&self) -> usize {
        self.weapon_objects.len()
    }

    pub fn number_of_categories(&self) -> usize {
        self.categories.len()
    }
}

fn normal(name: &str) -> String {
    name.replace(' ', "").to_lowercase()
}

#[cfg(test)]
mod tests {
    use sf_maps::{MapPack, UnityRandom, Weapon};

    use super::WeaponSelectionHandler;

    fn weapon(id: u8, name: &str, category: &str, rarity: u8, selected: bool, category_active: bool) -> Weapon {
        Weapon { id, name: name.into(), category: category.into(), rarity, selected, category_active }
    }

    fn handler() -> WeaponSelectionHandler {
        let weapons = vec![
            weapon(0, "Pistol", "Pistols", 2, true, true),
            weapon(1, "Rifle", "Rifles", 1, true, false),
            weapon(2, "Shotgun", "Pistols", 3, false, true),
        ];
        WeaponSelectionHandler::new(&MapPack { weapons, ..MapPack::default() })
    }

    #[test]
    fn every_weapon_comes_as_often_as_its_rarity_before_one_comes_again() {
        let weapons = vec![
            weapon(0, "Pistol", "Pistols", 2, true, true),
            weapon(7, "Rifle", "Rifles", 1, true, true),
            weapon(31, "Shotgun", "Shotguns", 5, false, true),
        ];
        let mut handler = WeaponSelectionHandler::new(&MapPack { weapons, ..MapPack::default() });
        let mut random = UnityRandom::new(3);
        for _ in 0..3 {
            let mut drawn: Vec<u8> = (0..3).filter_map(|_| handler.get_random_weapon_index(&mut random)).collect();
            drawn.sort_unstable();
            assert_eq!(drawn, [0, 0, 7]);
        }
        handler.weapons.iter_mut().for_each(|weapon| weapon.is_locally_active = false);
        handler.generate_weapon_rarities();
        assert_eq!(handler.get_random_weapon_index(&mut random), None);
    }

    #[test]
    fn categories_and_individual_choices_both_control_drops() {
        let mut handler = handler();
        assert_eq!(handler.weapon_rarities, [0, 0]);
        handler.on_weapon_category_toggle(0, false);
        assert_eq!(handler.weapon_rarities, [] as [u8; 0]);
        handler.on_single_weapon_toggle(2, true);
        assert_eq!(handler.weapon_rarities, [] as [u8; 0]);
        handler.on_weapon_category_toggle(0, true);
        assert_eq!(handler.weapon_rarities, [0, 0, 2, 2, 2]);
        handler.on_weapon_category_toggle(1, true);
        assert_eq!(handler.weapon_rarities, [0, 0, 1, 2, 2, 2]);
    }

    #[test]
    fn saved_choices_round_trip_in_the_game_layout() {
        let mut original = handler();
        original.on_single_weapon_toggle(0, false);
        original.on_weapon_category_toggle(1, false);
        let text = original.update_saved_data();
        assert!(text.starts_with("{\"Actives\":"));
        let mut restored = handler();
        assert_eq!(restored.start(&text).expect("saved weapons parse"), text);
        assert!(!restored.weapons[0].is_locally_active);
        assert!(!restored.categories[1].is_active);
        assert_eq!(restored.update_saved_data(), text);
    }

    #[test]
    fn selectable_weapons_and_the_selector_follow_the_game() {
        let mut handler = handler();
        assert_eq!(handler.selectable_weapons().len(), 3);
        assert_eq!(handler.get_selectable_weapon_by_index(2).unwrap().name, "Shotgun");
        assert_eq!(handler.get_weapon_object_from_player(" s h o t g u n ").unwrap().0, 2);
        handler.on_select([1.0, 2.0, 3.0], 4.0);
        assert_eq!(handler.selector_position(), [1.0, 1.35, 3.0]);
        assert_eq!(handler.selector_width(), 4.0);
        handler.on_deselect();
        assert_eq!(handler.selector_position()[1], 1000.0);
        assert_eq!(handler.update_category_color(0, [1.0; 4], [0.0; 4]), Some([1.0; 4]));
    }
}
