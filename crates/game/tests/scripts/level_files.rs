use sf_maps::editor::{CustomLevel, SaveableLevelObject, SaveableWeaponObject, read_custom_level, write_custom_level};

use crate::dice::Dice;
use crate::{compare, hex, yes};

fn share(dice: &mut Dice) -> f32 {
    dice.roll(100) as f32 / 8.0
}

fn pair(dice: &mut Dice) -> [f32; 2] {
    [share(dice), share(dice)]
}

fn level(dice: &mut Dice) -> CustomLevel {
    CustomLevel {
        spawn_points: (0..4).map(|_| pair(dice)).collect(),
        objects: dice.some(0, 9, |dice, _| SaveableLevelObject {
            position: pair(dice),
            rotation: pair(dice),
            scale: pair(dice),
            object_id: format!("block {}", dice.roll(5)),
            has_mirror_object: dice.chance(),
            props_seed: if dice.chance() { i32::MIN } else { dice.roll(99) as i32 },
            network_id: dice.roll(9) as i32 - 1,
        }),
        weapons: dice.some(0, 9, |dice, _| SaveableWeaponObject {
            position: pair(dice),
            weapon_index: dice.roll(60) as i32,
            has_mirror_object: dice.chance(),
            network_id: dice.roll(9) as i32 - 1,
        }),
        map_size: share(dice),
        theme: dice.roll(4) as i32,
        version: if dice.chance() { None } else { Some(format!("version {}", dice.roll(9))) },
    }
}

#[test]
fn a_level_file_has_the_bytes_of_the_game() {
    compare("EditorLoadSave.SerializeLevel", |dice, answers| {
        let bytes = write_custom_level(&level(dice)).expect("it fits");
        answers.say(yes(true));
        answers.say(hex(&bytes));
        let Ok(read) = read_custom_level(&bytes) else { return answers.say("BROKEN") };
        let (size, version) = (read.map_size.to_bits(), read.version.as_deref().unwrap_or("nothing"));
        let with_plants = read.objects.iter().filter(|own| own.has_valid_seed()).count();
        let (objects, weapons) = (read.objects.len(), read.weapons.len());
        answers.say(format_args!("{objects} {weapons} {size:08x} {} {version} {with_plants}", read.theme));
    });
}
