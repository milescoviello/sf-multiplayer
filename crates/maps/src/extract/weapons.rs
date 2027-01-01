use super::hierarchy::{Component, Hierarchy};
use super::scripts;
use super::tree::{PlacedTree, TreeReader};
use crate::model::{Tree, Weapon};
use crate::unity::{GameFiles, Pointer, Reader, Result, fail};

struct HeldWeapon {
    id: u8,
    key: String,
    rarity: u8,
    drop: Option<Pointer>,
    projectile: Option<Pointer>,
}

pub fn weapons(files: &GameFiles, main: &Hierarchy, character: &Pointer) -> Result<Vec<Weapon>> {
    let held = held_weapons(files, character)?;
    let (menu, _) = main.find_script("WeaponSelectionHandler")?;
    let mut found = Vec::new();
    for node in main.active_descendants(menu) {
        if main.script(node, "WeaponCategoryTAG").is_none() {
            continue;
        }
        let category = &main.nodes[node].object.name;
        let Some(grid) = main.child(node, "Grid") else { return fail(format!("weapon category {category} is empty")) };
        let category_on = main.child(node, "Toggle").and_then(|node| main.script(node, "Toggle"));
        let category_on = category_on.map(is_on).transpose()?.unwrap_or(true);
        for cell in main.active_descendants(grid) {
            let Some(toggle) = main.script(cell, "Toggle") else { continue };
            let name = label(main, cell)?;
            let Some(weapon) = held.iter().find(|weapon| weapon.key == normal(&name)) else {
                return fail(format!("the player holds no weapon named {name}"));
            };
            found.push(Weapon {
                id: weapon.id,
                category: category.clone(),
                rarity: weapon.rarity,
                selected: is_on(toggle)?,
                category_active: category_on,
                name,
            });
        }
    }
    Ok(found)
}

fn by_number<T>(
    held: Vec<HeldWeapon>,
    mut read: impl FnMut(HeldWeapon) -> Result<Option<T>>,
) -> Result<Vec<Option<T>>> {
    let mut found = Vec::new();
    for weapon in held {
        let place = usize::from(weapon.id);
        if found.len() <= place {
            found.resize_with(place + 1, || None);
        }
        found[place] = read(weapon)?;
    }
    Ok(found)
}

pub fn shots(reader: &mut TreeReader, character: &Pointer) -> Result<Vec<Option<PlacedTree>>> {
    by_number(held_weapons(reader.files, character)?, |weapon| {
        weapon.projectile.map(|shot| shot_tree(reader, &weapon.key, &shot)).transpose()
    })
}

pub fn drops(reader: &mut TreeReader, character: &Pointer) -> Result<Vec<Option<Tree>>> {
    by_number(held_weapons(reader.files, character)?, |weapon| {
        let drop = weapon.drop.map(|drop| reader.tree(&weapon.key, &Hierarchy::prefab(reader.files, &drop)?));
        drop.transpose()
    })
}

fn shot_tree(reader: &mut TreeReader, name: &str, projectile: &Pointer) -> Result<PlacedTree> {
    reader.tree_and_places(name, &Hierarchy::prefab(reader.files, projectile)?)
}

fn normal(name: &str) -> String {
    name.replace(' ', "").to_lowercase()
}

pub(crate) struct SelectableDrop {
    pub(crate) index: u8,
    pub(crate) name: String,
    pub(crate) drop: Pointer,
}

pub(crate) fn selectable_drops(
    files: &GameFiles,
    main: &Hierarchy,
    character: &Pointer,
) -> Result<Vec<SelectableDrop>> {
    let held = held_weapons(files, character)?;
    let drop = |index: u8| held.iter().find(|weapon| weapon.id == index)?.drop.clone();
    let listed = weapons(files, main, character)?.into_iter();
    Ok(listed.filter_map(|Weapon { id, name, .. }| Some(SelectableDrop { index: id, name, drop: drop(id)? })).collect())
}

fn held_weapons(files: &GameFiles, character: &Pointer) -> Result<Vec<HeldWeapon>> {
    let player = Hierarchy::prefab(files, character)?;
    let Some(rack) = player.child(0, "Weapons") else { return fail("the player prefab has no weapons") };
    let mut held = Vec::new();
    for &node in &player.nodes[rack].children {
        let Some(weapon) = player.script(node, "Weapon") else { continue };
        let title = &player.nodes[node].object.name;
        let (number, name) = title.split_once(' ').unwrap_or((title, ""));
        let Ok(id) = number.parse() else { return fail(format!("weapon {title} has no number")) };
        let (_, mut data) = scripts::open(weapon.at.read()?)?;
        let rarity = data.u8()?;
        data.align();
        data.pointer()?;
        for _ in 0..3 {
            data.list(Reader::pointer)?;
        }
        let drop = files.follow(&weapon.at, data.pointer()?)?;
        data.f32()?;
        for _ in 0..5 {
            data.script_bool()?;
        }
        data.floats::<2>()?;
        let projectile = files.follow(&weapon.at, data.pointer()?)?;
        held.push(HeldWeapon { id, key: normal(name), rarity, drop, projectile });
    }
    Ok(held)
}

fn is_on(toggle: &Component) -> Result<bool> {
    let mut data = toggle.at.read()?;
    data.bytes(data.remaining() - 4)?;
    data.script_bool()
}

fn label(main: &Hierarchy, cell: usize) -> Result<String> {
    let text = main.active_descendants(cell).into_iter().find_map(|node| main.script(node, "TextMeshProUGUI"));
    let Some(text) = text else { return fail("weapon toggle without a label") };
    let (_, mut data) = scripts::open(text.at.read()?)?;
    data.pointer()?;
    data.floats::<4>()?;
    data.script_bool()?;
    scripts::event(&mut data)?;
    data.string()
}
