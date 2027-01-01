use serde::{Deserialize, Serialize};
use sf_maps::{MapPack, UnityRandom, Weapon};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase", default)]
pub struct SavedWeapons {
    pub actives: Vec<bool>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WeaponCategoryUI {
    pub is_active: bool,
    pub category: String,
    pub index: u8,
    pub panel_color: Option<[f32; 4]>,
}

impl WeaponCategoryUI {
    pub fn new(category_name: String, index: u8) -> Self {
        Self { is_active: true, category: category_name, index, panel_color: None }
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
    pub fn new(weapon_name: String, category: String, index: u8, rarity: u8) -> Self {
        Self { is_locally_active: true, weapon_name, category, weapon_index: index, rarity }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectableWeapon {
    pub index: usize,
    pub weapon_name: String,
    pub weapon_object: Option<usize>,
}

impl SelectableWeapon {
    pub fn new(index: usize, name: String, pickup: Option<usize>) -> Self {
        Self { index, weapon_name: name, weapon_object: pickup }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeaponCategoryTag {
    pub name: String,
    pub is_on: bool,
    pub weapons: Vec<WeaponCell>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeaponCell {
    pub text: String,
    pub is_on: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeaponOfThePlayer {
    pub name: String,
    pub rarity: u8,
}

#[derive(Clone, Debug, Default)]
pub struct WeaponSelectionHandler {
    pub weapons: Vec<SingleWeaponUI>,
    pub categories: Vec<WeaponCategoryUI>,
    pub selectable_weapons: Vec<SelectableWeapon>,
    pub category_active_color: [f32; 4],
    pub category_deactive_color: [f32; 4],
    pub selector: [f32; 3],
    pub selector_width: f32,
    pub saves: Option<String>,
    player_object: Vec<WeaponOfThePlayer>,
    weapon_objects: Vec<Option<usize>>,
    saved: SavedWeapons,
    has_saved_data: bool,
    number_of_categories: usize,
    weapon_rarities: Option<Vec<u8>>,
}

fn menu_of(weapons: &[Weapon]) -> Vec<WeaponCategoryTag> {
    let mut menu: Vec<WeaponCategoryTag> = Vec::new();
    for weapon in weapons {
        let cell = WeaponCell { text: weapon.name.clone(), is_on: weapon.selected };
        match menu.iter_mut().find(|category| category.name == weapon.category) {
            Some(category) => category.weapons.push(cell),
            None => menu.push(WeaponCategoryTag {
                name: weapon.category.clone(),
                is_on: weapon.category_active,
                weapons: vec![cell],
            }),
        }
    }
    menu
}

fn player_with(weapons: &[Weapon]) -> Vec<WeaponOfThePlayer> {
    let count = weapons.iter().map(|weapon| usize::from(weapon.id) + 1).max().unwrap_or(0);
    let held = |index: usize| {
        let weapon = weapons.iter().find(|weapon| usize::from(weapon.id) == index);
        let name = weapon.map_or(String::new(), |weapon| weapon.name.clone());
        WeaponOfThePlayer { name: format!("{index} {name}"), rarity: weapon.map_or(0, |weapon| weapon.rarity) }
    };
    (0..count).map(held).collect()
}

fn without_spaces(name: &str) -> String {
    name.trim().replace(' ', "").to_lowercase()
}

impl WeaponSelectionHandler {
    pub fn of_the_game(
        pack: &MapPack,
        saved_weapons: &str,
        [category_active_color, category_deactive_color]: [[f32; 4]; 2],
    ) -> Result<Self, String> {
        let player_object = player_with(&pack.weapons);
        let mut own = Self { category_active_color, category_deactive_color, ..Self::with_player(player_object) };
        own.start(&menu_of(&pack.weapons), saved_weapons)?;
        Ok(own)
    }

    pub fn with_player(player_object: Vec<WeaponOfThePlayer>) -> Self {
        Self { player_object, ..Self::default() }
    }

    pub fn start(&mut self, category_tags: &[WeaponCategoryTag], saved_weapons: &str) -> Result<(), String> {
        self.get_saved_data(saved_weapons)?;
        self.init_weapon_list(category_tags)?;
        self.update_saved_data();
        self.generate_weapon_rarity_array();
        self.fill_selectable_weapons();
        Ok(())
    }

    pub fn get_selectable_weapon_by_index(&self, index: usize) -> Option<&SelectableWeapon> {
        self.selectable_weapons.iter().find(|weapon| weapon.index == index)
    }

    fn fill_selectable_weapons(&mut self) {
        let selectable = |weapon: &SingleWeaponUI| {
            let weapon_index = usize::from(weapon.weapon_index);
            SelectableWeapon::new(weapon_index, weapon.weapon_name.clone(), self.weapon_objects[weapon_index])
        };
        self.selectable_weapons = self.weapons.iter().map(selectable).collect();
    }

    fn get_saved_data(&mut self, saved_weapons: &str) -> Result<(), String> {
        self.has_saved_data = !saved_weapons.is_empty();
        if self.has_saved_data {
            self.saved = serde_json::from_str(saved_weapons).map_err(|error| error.to_string())?;
        }
        Ok(())
    }

    fn update_saved_data(&mut self) {
        let number_of_weapons = self.player_object.len();
        let mut actives = vec![false; number_of_weapons + self.number_of_categories];
        for weapon in &self.weapons {
            actives[usize::from(weapon.weapon_index)] = weapon.is_locally_active;
        }
        for category in &self.categories {
            actives[number_of_weapons + usize::from(category.index)] = category.is_active;
        }
        self.saved = SavedWeapons { actives };
        self.saves = serde_json::to_string(&self.saved).ok();
    }

    fn init_weapon_list(&mut self, category_tags: &[WeaponCategoryTag]) -> Result<(), String> {
        let number_of_weapons = self.player_object.len();
        self.number_of_categories = category_tags.len();
        self.weapon_objects = vec![None; number_of_weapons];
        for (place, tag) in category_tags.iter().enumerate() {
            let mut category = WeaponCategoryUI::new(tag.name.clone(), place as u8);
            if self.has_saved_data {
                category.is_active = self.saved.actives.get(number_of_weapons + place).copied().unwrap_or(true);
            }
            let is_active = category.is_active;
            self.add_new_category(category);
            if self.has_saved_data {
                self.update_category_color(place, is_active);
            }
            for cell in &tag.weapons {
                let found = self.get_weapon_object_from_player(&cell.text);
                let (index, held) = found.ok_or_else(|| format!("the player holds no weapon named {}", cell.text))?;
                let place = usize::from(index);
                let slot = self.weapon_objects.get_mut(place).ok_or_else(|| format!("no place for weapon {index}"))?;
                *slot = Some(held);
                let rarity = self.player_object[held].rarity;
                self.add_new_weapon(SingleWeaponUI::new(cell.text.clone(), tag.name.clone(), index, rarity));
                let is_on = if self.has_saved_data { self.saved.actives.get(place).copied() } else { Some(cell.is_on) };
                let is_on = is_on.ok_or_else(|| format!("nothing is saved for {}", cell.text))?;
                if let Some(weapon) = self.weapons.last_mut() {
                    weapon.is_locally_active = is_on;
                }
            }
        }
        Ok(())
    }

    fn get_active_state_for_weapon(&self, weapon: &SingleWeaponUI) -> bool {
        let category = self.categories.iter().find(|category| category.category.eq_ignore_ascii_case(&weapon.category));
        category.is_some_and(|category| category.is_active) && weapon.is_locally_active
    }

    pub fn on_select(&mut self, [x, y, z]: [f32; 3], width: f32) {
        const BELOW: f32 = 0.65;
        (self.selector, self.selector_width) = ([x, y - BELOW, z], width);
    }

    pub fn on_deselect(&mut self, [x, _, z]: [f32; 3]) {
        const OUT_OF_SIGHT: f32 = 1000.0;
        self.selector = [x, OUT_OF_SIGHT, z];
    }

    fn get_weapon_object_from_player(&self, weapon_name: &str) -> Option<(u8, usize)> {
        let wanted = without_spaces(weapon_name);
        self.player_object.iter().enumerate().find_map(|(place, child)| {
            let number = child.name.split(' ').next().unwrap_or_default();
            let is_it = without_spaces(&child.name[number.len()..]) == wanted;
            is_it.then(|| Some((number.parse().ok()?, place)))?
        })
    }

    fn add_new_weapon(&mut self, weapon: SingleWeaponUI) {
        self.weapons.push(weapon);
    }

    fn add_new_category(&mut self, category: WeaponCategoryUI) {
        self.categories.push(category);
    }

    fn find_category_by_name(&mut self, category_name: &str) -> Option<&mut WeaponCategoryUI> {
        self.categories.iter_mut().find(|category| category.category.eq_ignore_ascii_case(category_name))
    }

    fn find_weapon_by_name(&mut self, weapon_name: &str) -> Option<&mut SingleWeaponUI> {
        self.weapons.iter_mut().find(|weapon| weapon.weapon_name.eq_ignore_ascii_case(weapon_name))
    }

    fn toggle_category_active(&mut self, category_name: &str, is_on: bool) -> Option<()> {
        self.find_category_by_name(category_name)?.is_active = is_on;
        Some(())
    }

    fn toggle_weapon_active(&mut self, weapon_name: &str, is_on: bool) -> Option<()> {
        self.find_weapon_by_name(weapon_name)?.is_locally_active = is_on;
        Some(())
    }

    pub fn get_weapon_by_index(&self, index: usize) -> Option<usize> {
        self.weapon_objects.get(index).copied()?
    }

    fn generate_weapon_rarity_array(&mut self) {
        let active = self.weapons.iter().filter(|weapon| self.get_active_state_for_weapon(weapon));
        let rarities = active.flat_map(|weapon| std::iter::repeat_n(weapon.weapon_index, usize::from(weapon.rarity)));
        self.weapon_rarities = Some(rarities.collect());
    }

    pub fn get_random_weapon_index(&mut self, random: &mut UnityRandom) -> Option<u8> {
        if self.weapon_rarities.as_ref()?.is_empty() {
            self.generate_weapon_rarity_array();
        }
        let rarities = self.weapon_rarities.as_mut().filter(|rarities| !rarities.is_empty())?;
        let index = random.range(0, rarities.len() as i32) as usize;
        Some(rarities.remove(index))
    }

    pub fn on_single_weapon_toggle(&mut self, text: &str, is_on: bool) -> Option<()> {
        self.toggle_weapon_active(text, is_on)?;
        self.generate_weapon_rarity_array();
        self.update_saved_data();
        Some(())
    }

    pub fn on_weapon_category_toggle(&mut self, category: usize, text: &str, is_on: bool) -> Option<()> {
        self.toggle_category_active(text, is_on)?;
        self.generate_weapon_rarity_array();
        self.update_saved_data();
        self.update_category_color(category, is_on);
        Some(())
    }

    fn update_category_color(&mut self, category: usize, is_on: bool) {
        let color = if is_on { self.category_active_color } else { self.category_deactive_color };
        self.categories[category].panel_color = Some(color);
    }
}
