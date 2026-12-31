#[derive(Clone, Copy, Debug, Default)]
pub struct SetParticleColor {
    pub set_material_instead: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Taken<Material> {
    SharedMaterial(Material),
    StartColor([f32; 4]),
}

pub struct Character<Material> {
    pub my_material: Option<Material>,
    pub line: Option<[f32; 4]>,
}

impl SetParticleColor {
    pub fn start<Material>(self, is_drawn: bool, root: Character<Material>) -> Option<Taken<Material>> {
        if self.set_material_instead && is_drawn {
            root.my_material.map(Taken::SharedMaterial)
        } else {
            root.line.map(Taken::StartColor)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Character, SetParticleColor, Taken};
    use crate::answers::compare;

    #[test]
    fn particles_take_the_color_of_their_character_as_in_the_game() {
        compare("SetParticleColor", |dice, told| {
            dice.roll(1_000_000);
            let own = SetParticleColor { set_material_instead: dice.chance() };
            let (is_drawn, has_information, has_a_line) = (!dice.one_in(4), dice.chance(), !dice.one_in(4));
            let [mine, line] = [dice.roll(4), dice.roll(4)];
            let color = [line as f32 / 4.0, 0.5, 1.0 - line as f32 / 4.0, 1.0];
            let root = Character { my_material: has_information.then_some(mine), line: has_a_line.then_some(color) };
            match own.start(is_drawn, root) {
                Some(Taken::SharedMaterial(paint)) => told.say(format_args!("paint {paint}")),
                Some(Taken::StartColor(color)) => {
                    told.say(color.map(|part| format!("{:08x}", part.to_bits())).join(","));
                }
                None => told.say("stays"),
            }
        });
    }
}
