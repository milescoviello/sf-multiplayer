use glam::Vec3;
use sf_maps::draw::LineLook;

#[derive(Clone, Copy, Debug)]
pub struct SetLinePositions<'a> {
    pub transforms: &'a [usize],
    pub dmg_mat: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LineRenderer {
    pub positions: Vec<Vec3>,
    pub shared_material: Option<usize>,
}

impl<'a> From<&'a LineLook> for SetLinePositions<'a> {
    fn from(look: &'a LineLook) -> Self {
        Self { transforms: &look.through, dmg_mat: look.hurt_material }
    }
}

impl SetLinePositions<'_> {
    pub fn update(
        &self,
        start_mat: Option<usize>,
        shows_damage: bool,
        position: impl Fn(usize) -> Vec3,
    ) -> LineRenderer {
        let flat = |transform: &usize| Vec3 { x: 0.0, ..position(*transform) };
        LineRenderer {
            positions: self.transforms.iter().map(flat).collect(),
            shared_material: if shows_damage { self.dmg_mat } else { start_mat },
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::{Vec3, vec3};
    use sf_characters::shows_damage;

    use super::SetLinePositions;
    use crate::answers::{compare, list, yes};

    const SINCE_DAMAGE: [f32; 6] = [0.0, 0.05, 0.099_999_994, 0.1, 0.100_000_01, 5.0];

    fn words(at: Vec3) -> String {
        at.to_array().map(|part| format!("{:08x}", part.to_bits())).join(",")
    }

    #[test]
    fn a_line_goes_through_its_joints_and_shows_a_wound_as_in_the_game() {
        compare("SetLinePositions", |dice, answers| {
            dice.roll(1_000_000);
            let has_health = !dice.one_in(4);
            for _ in 0..8 {
                dice.roll(5);
            }
            let joints = 1 + dice.roll(4) as usize;
            let transforms: Vec<usize> = (0..joints).collect();
            let own = SetLinePositions { transforms: &transforms, dmg_mat: Some(1) };
            for _ in 0..5 {
                let mut part = |least: f32, sides: u32| (least + dice.roll(sides) as f32) / 4.0;
                let places: Vec<Vec3> =
                    (0..joints).map(|_| vec3(part(0.0, 9), part(-16.0, 33), part(-16.0, 33))).collect();
                let is_hurt = has_health && shows_damage(dice.of(&SINCE_DAMAGE));
                let line = own.update(Some(0), is_hurt, |transform| places[transform]);
                let material = line.shared_material.expect("both have one");
                answers.say(format!("{} {material} {}", list(line.positions.into_iter().map(words)), yes(true)));
            }
        });
    }
}
