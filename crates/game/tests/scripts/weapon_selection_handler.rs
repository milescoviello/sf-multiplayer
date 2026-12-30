use sf_game::{SavedWeapons, WeaponCategoryTag, WeaponCell, WeaponOfThePlayer, WeaponSelectionHandler};
use sf_maps::UnityRandom;

use crate::dice::Dice;
use crate::level_selection::start;
use crate::{Answers, BLUE, RED, compare, red_and_blue, yes};

const NAMES: [&str; 8] = ["Pistol", "Big Gun", "big gun", "Saw", "ICE  gun", "Lava Beam", "Spike Ball", "Bow"];

struct Toggle {
    text: String,
    is_a_category: bool,
    is_on: bool,
    listens: bool,
}

struct Menu {
    own: WeaponSelectionHandler,
    toggles: Vec<Toggle>,
    selected: Option<usize>,
    saved_weapons: Option<String>,
    has_rarities: bool,
    weapons_held: usize,
}

fn category(dice: &mut Dice, held: &[String]) -> WeaponCategoryTag {
    let name = dice.of(&["Guns", "Snakes", "guns", "Other"]).to_owned();
    let texts = dice.some(0, 6, |dice, _| if dice.one_in(40) { "Nothing".to_owned() } else { dice.of(held) });
    let weapons = texts.into_iter().map(|text| WeaponCell { text, is_on: dice.chance() }).collect();
    WeaponCategoryTag { name, is_on: true, weapons }
}

fn saved(dice: &mut Dice) -> String {
    let least = if dice.one_in(4) { 0 } else { 34 };
    let actives = dice.some(least, 40, |dice, _| !dice.one_in(3));
    serde_json::to_string(&SavedWeapons { actives }).expect("it can be written")
}

impl Menu {
    fn open(dice: &mut Dice, answers: &mut Answers) -> Self {
        let held = dice.some(6, 30, |dice, _| dice.of(&NAMES).to_owned());
        let player = held
            .iter()
            .enumerate()
            .map(|(index, name)| WeaponOfThePlayer { name: format!("{index} {name}"), rarity: dice.roll(5) as u8 });
        let mut own = WeaponSelectionHandler::with_player(player.collect());
        (own.category_active_color, own.category_deactive_color) = (RED, BLUE);
        let count = 1 + dice.roll(4);
        let tags: Vec<WeaponCategoryTag> = (0..count).map(|_| category(dice, &held)).collect();
        let saved_weapons = (!dice.one_in(3)).then(|| saved(dice));
        let started = own.start(&tags, saved_weapons.as_deref().unwrap_or_default());
        answers.ask("Start", started.is_ok().then(|| "nothing".to_owned()));
        let is_one_without = matches!(&started, Err(error) if error.starts_with("nothing is saved"));
        let listening = own.weapons.len() - usize::from(is_one_without);
        let mut weapons = own.weapons[..listening].iter().map(|weapon| weapon.is_locally_active);
        let mut toggles = Vec::new();
        for (index, tag) in tags.iter().enumerate() {
            let category = own.categories.get(index).map(|category| category.is_active);
            let text = tag.name.to_uppercase();
            toggles.push(Toggle {
                text,
                is_a_category: true,
                is_on: category.unwrap_or(true),
                listens: category.is_some(),
            });
            for cell in &tag.weapons {
                let is_on = weapons.next();
                let (text, listens) = (cell.text.clone(), is_on.is_some());
                toggles.push(Toggle { text, is_a_category: false, is_on: is_on.unwrap_or(cell.is_on), listens });
            }
        }
        let has_rarities = started.is_ok();
        Self { own, toggles, selected: None, saved_weapons, has_rarities, weapons_held: held.len() }
    }

    fn press(&mut self, answers: &mut Answers, toggle: usize) {
        let category = self.toggles[..toggle].iter().filter(|toggle| toggle.is_a_category).count();
        let Toggle { text, is_a_category, is_on, listens } = &mut self.toggles[toggle];
        *is_on = !*is_on;
        if !*listens {
            return;
        }
        let done = if *is_a_category {
            self.own.on_weapon_category_toggle(category, text, *is_on)
        } else {
            self.own.on_single_weapon_toggle(text, *is_on)
        };
        self.has_rarities |= done.is_some();
        if done.is_none() {
            answers.ask("press", None);
        }
    }

    fn select(&mut self, toggle: usize) {
        if self.selected == Some(toggle) {
            return;
        }
        let place = |toggle: usize| [3.5 * toggle as f32, (f64::from(0.7_f32) * toggle as f64) as f32, 0.25];
        if let Some(before) = self.selected.replace(toggle).filter(|before| self.toggles[*before].listens) {
            self.own.on_deselect(place(before));
        }
        if self.toggles[toggle].listens {
            self.own.on_select(place(toggle), 1.0);
        }
    }

    fn tell(&mut self, answers: &mut Answers) {
        self.saved_weapons = self.own.saves.take().or(self.saved_weapons.take());
        answers.say(self.saved_weapons.as_deref().unwrap_or("nothing"));
        for category in &self.own.categories {
            answers.say(format_args!("{} {} {}", category.category, category.index, yes(category.is_active)));
        }
        for weapon in &self.own.weapons {
            let is_active = yes(weapon.is_locally_active);
            let (name, category) = (&weapon.weapon_name, &weapon.category);
            answers.say(format_args!("{name} {category} {} {} {is_active}", weapon.weapon_index, weapon.rarity));
        }
        for category in 0..self.toggles.iter().filter(|toggle| toggle.is_a_category).count() {
            let color = self.own.categories.get(category).and_then(|category| category.panel_color);
            answers.say(red_and_blue(color));
        }
        let [x, y, z] = self.own.selector.map(f32::to_bits);
        answers.say(format_args!("{x:08x} {y:08x} {z:08x}"));
    }

    fn draw(&mut self, answers: &mut Answers, random: &mut UnityRandom) {
        if !self.has_rarities {
            return answers.ask("draws", None);
        }
        let drawn = self.own.get_random_weapon_index(random);
        let drop = drawn.and_then(|drawn| self.own.get_weapon_by_index(usize::from(drawn)));
        answers.say(format_args!("draws {} {}", drawn.map_or(-1, i32::from), drop_called(drop)));
    }
}

fn drop_called(drop: Option<usize>) -> String {
    drop.map_or("nothing".into(), |drop| format!("drop{drop}"))
}

#[test]
fn the_menu_of_the_weapons_does_what_it_does_in_the_game() {
    compare("WeaponSelectionHandler", |dice, answers| {
        let mut random = start(dice);
        let mut menu = Menu::open(dice, answers);
        menu.tell(answers);
        for _ in 0..15 {
            let toggle = dice.roll(menu.toggles.len() as u32) as usize;
            match dice.roll(5) {
                0 => menu.press(answers, toggle),
                1 => menu.select(toggle),
                2 => {
                    let index = dice.roll(32) as usize;
                    let is_there = index < menu.weapons_held;
                    let drop = is_there.then(|| drop_called(menu.own.get_weapon_by_index(index)));
                    answers.ask("GetWeaponByIndex", drop);
                }
                3 => {
                    let found = menu.own.get_selectable_weapon_by_index(dice.roll(32) as usize);
                    let in_words = |weapon: &sf_game::SelectableWeapon| {
                        format!("{} {} {}", weapon.index, weapon.weapon_name, drop_called(weapon.weapon_object))
                    };
                    answers.ask("GetSelectableWeaponByIndex", found.map(in_words));
                }
                _ => (0..9).for_each(|_| menu.draw(answers, &mut random)),
            }
            menu.tell(answers);
        }
    });
}
