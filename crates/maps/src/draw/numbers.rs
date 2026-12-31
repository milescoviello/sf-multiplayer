use std::collections::BTreeSet;

use super::Art;

const LOADED_BEFORE_ALL_OTHERS: [&str; 2] = ["Sprites-Default", "Sprites/Default"];

type Key = (u8, i64);

// The engine numbers what it loads file by file and, within a file, by the place in it. The numbers of a map start at
// about 59,000 and are kept in 12 bits, which puts them right after the first ones.
fn key(name: &str, (file, place): (&str, i64)) -> Key {
    if LOADED_BEFORE_ALL_OTHERS.contains(&name) {
        return (0, 0);
    }
    let file = match file.rsplit('/').next().unwrap_or(file) {
        "resources.assets" => 2,
        "unity_builtin_extra" | "unity default resources" => 3,
        "sharedassets0.assets" => 4,
        _ => 1,
    };
    (file, place)
}

fn ranks(keys: &[Key]) -> Vec<u32> {
    let sorted: Vec<Key> = keys.iter().copied().collect::<BTreeSet<_>>().into_iter().collect();
    keys.iter().map(|key| sorted.partition_point(|other| other < key) as u32 + 1).collect()
}

impl Art {
    pub fn shaders_and_materials_as_the_game_numbers_them(&self) -> Vec<(i32, u32)> {
        let shaders = self.materials.items.iter().map(|own| key(&own.shader, (&own.shader_at.0, own.shader_at.1)));
        let materials = self.materials.items.iter().map(|own| key(&own.name, (&own.at.0, own.at.1)));
        let [shaders, materials] = [ranks(&shaders.collect::<Vec<_>>()), ranks(&materials.collect::<Vec<_>>())];
        shaders.into_iter().map(|shader| shader as i32).zip(materials).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{key, ranks};

    #[test]
    fn materials_come_in_the_order_the_recorded_game_gave_them() {
        let recorded = [
            ("Sprites-Default", ("resources/unity_builtin_extra", 10_754)),
            ("LaserGround2", ("sharedassets59.assets", 3)),
            ("particleRound", ("resources.assets", 40)),
            ("Default-Material", ("resources/unity_builtin_extra", 10_303)),
            ("AI", ("sharedassets0.assets", 4)),
            ("DMG", ("sharedassets0.assets", 20)),
            ("blue", ("sharedassets0.assets", 97)),
        ];
        let keys: Vec<_> = recorded.iter().rev().map(|(name, at)| key(name, *at)).collect();
        assert_eq!(ranks(&keys), [7, 6, 5, 4, 3, 2, 1]);
    }
}
