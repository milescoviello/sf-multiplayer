use super::hierarchy::{Component, Hierarchy};
use super::scripts;
use super::tree::{TreeReader, needs_the_server};
use crate::model::{Tree, Weapon};
use crate::unity::{GameFiles, Pointer, Reader, Result, fail};

struct HeldWeapon {
    id: u8,
    key: String,
    rarity: u8,
    drop: Option<Pointer>,
    projectile: Option<Pointer>,
}

pub fn weapons(reader: &mut TreeReader, main: &Hierarchy, character: &Pointer) -> Result<Vec<Weapon>> {
    let held = held_weapons(reader.files, character)?;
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
            let Some(drop) = &weapon.drop else { return fail(format!("{name} has no drop")) };
            let shot = weapon.projectile.as_ref().map(|shot| shot_tree(reader, &name, shot)).transpose()?;
            found.push(Weapon {
                id: weapon.id,
                category: category.clone(),
                rarity: weapon.rarity,
                selected: category_on && is_on(toggle)?,
                drop: reader.tree(&name, &Hierarchy::prefab(reader.files, drop)?)?,
                server_shot: shot.filter(needs_the_server),
                name,
            });
        }
    }
    Ok(found)
}

fn by_number(
    held: Vec<HeldWeapon>,
    mut read: impl FnMut(HeldWeapon) -> Result<Option<Tree>>,
) -> Result<Vec<Option<Tree>>> {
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

pub fn shots(reader: &mut TreeReader, character: &Pointer) -> Result<Vec<Option<Tree>>> {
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

fn shot_tree(reader: &mut TreeReader, name: &str, projectile: &Pointer) -> Result<Tree> {
    reader.tree(name, &Hierarchy::prefab(reader.files, projectile)?)
}

fn normal(name: &str) -> String {
    name.replace(' ', "").to_lowercase()
}

pub(crate) fn drop_by_index(files: &GameFiles, character: &Pointer, index: i32) -> Result<Option<Pointer>> {
    Ok(held_weapons(files, character)?
        .into_iter()
        .find(|weapon| i32::from(weapon.id) == index)
        .and_then(|weapon| weapon.drop))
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
