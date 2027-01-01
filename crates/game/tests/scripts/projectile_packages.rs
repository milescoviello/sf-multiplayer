use sf_game::network_player::packages::{ProjectilePackageStruct, ProjectilePackages};
use sf_physics::math::{Vec3, vec3};

use crate::answers::{compare, list};
use crate::dice::Dice;

fn spread(dice: &mut Dice) -> Vec3 {
    let mut part = || (dice.roll(90) as f32 - 45.0) / 3.0;
    vec3(0.0, part(), part())
}

fn way(dice: &mut Dice) -> Vec3 {
    let mut part = || (f64::from(dice.roll(201)) / 100.0 - 1.0) as f32;
    vec3(0.0, part(), part())
}

fn told(own: ProjectilePackageStruct) -> String {
    let ProjectilePackageStruct { shoot_position: at, shoot_vector: toward, sync_index } = own;
    format!("{},{},{},{},{sync_index}", at.x, at.y, toward.x, toward.y)
}

#[test]
fn shots_are_packed_for_the_next_message_as_in_the_game() {
    compare("Fighting.ProjectilePackages", |dice, answers| {
        dice.roll(1_000_000);
        let mut has_control = false;
        let mut own = ProjectilePackages::default();
        for _ in 0..20 {
            if dice.one_in(6) {
                has_control = dice.chance();
            }
            if dice.one_in(4) {
                answers.say(format_args!("sends {}", list(own.get().into_iter().map(told))));
            } else {
                let way = [spread(dice), way(dice)];
                own.add_new(has_control, way, dice.roll(900) as u16);
            }
        }
    });
}
