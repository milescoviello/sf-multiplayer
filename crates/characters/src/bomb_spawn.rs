use sf_maps::Part;
use sf_runtime::single_with_decimals;
use sf_stage::{Level, Stage};

use crate::anatomy::Limb;
use crate::fighter::Brawl;
use crate::health_handler::{Damage, HealthHandler};

pub struct BombSpawn;

impl BombSpawn {
    pub const DAMAGE: f32 = 200.0;

    pub fn update(seconds_before_spawn: f32) -> String {
        single_with_decimals(seconds_before_spawn, 0)
    }

    pub fn is_on_the_side_of(own_z: f32, head_z: f32) -> bool {
        (own_z > 0.0) == (head_z > 0.0)
    }

    pub fn all_in(level: &Level) -> impl Iterator<Item = usize> {
        let nodes = level.tree.nodes.iter().enumerate();
        nodes.filter(|(_, node)| node.parts.iter().any(|part| matches!(part, Part::BombSpawn))).map(|(node, _)| node)
    }

    pub(crate) fn on_destroy(brawl: &mut Brawl, stage: &mut Stage, (level, gone): (u64, usize)) {
        let Some(level) = brawl.levels.get(&level) else { return };
        let below = level.nodes_under(gone);
        let bombs = Self::all_in(level).filter(|node| below.contains(node));
        let places: Vec<f32> = bombs.map(|node| level.place_of(node).position.z).collect();
        for own_z in places {
            Self::explode(brawl, stage, own_z);
        }
    }

    fn explode(brawl: &mut Brawl, stage: &mut Stage, own_z: f32) {
        for target in brawl.newest_first() {
            let head = brawl.fighters[target].bodies[Limb::Head as usize];
            let head = stage.scene.place_of_the_object(head).position;
            if Self::is_on_the_side_of(own_z, head.z) {
                HealthHandler::take_damage(brawl, stage, target, Damage::by_nobody(Self::DAMAGE));
            }
        }
        let snakes = brawl.devices.iter().filter_map(|(id, device)| Some((*id, device.snake.as_ref()?.ai.main_rig?)));
        for (id, head) in snakes.collect::<Vec<_>>() {
            if Self::is_on_the_side_of(own_z, stage.scene.place_of_the_object(head).position.z) {
                brawl.hurt_the_snake(id, Damage::by_nobody(Self::DAMAGE), stage.side);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::{Part, Tree};
    use sf_physics::math::{Transform, vec3};
    use sf_stage::Frame;

    use super::BombSpawn;
    use crate::MAP;
    use crate::anatomy::Limb;
    use crate::answers::compare;
    use crate::dice::Dice;
    use crate::puppet::{heavy_piece, two_players};

    fn along(dice: &mut Dice) -> f32 {
        (dice.roll(33) as f32 - 16.0) / 4.0
    }

    #[test]
    fn a_bomb_counts_down_and_hurts_everybody_on_its_side_as_in_the_game() {
        compare("BombSpawn", |dice, told| {
            dice.roll(1_000_000);
            let mut left = dice.roll(200) as f32 / 9.0;
            for _ in 0..12 {
                left -= dice.of(&[0.1, 0.5, 1.0]);
                told.say(format_args!("shows {}", BombSpawn::update(left)));
            }
            let own_z = along(dice);
            let heads: Vec<f32> = (0..=dice.roll(4)).map(|_| along(dice)).collect();
            for (player, head) in heads.into_iter().enumerate().rev() {
                if BombSpawn::is_on_the_side_of(own_z, head) {
                    told.say(format_args!("hurts player {player} {:08x}", BombSpawn::DAMAGE.to_bits()));
                }
            }
        });
    }

    #[test]
    fn whoever_stands_on_the_side_of_a_bomb_dies_when_it_is_gone() {
        let (mut stage, mut brawl) = two_players(false);
        brawl.is_fight_on = true;
        let mut tree = heavy_piece([0.0, 5.0, -3.0]);
        tree.nodes[0].parts.push(Part::BombSpawn);
        brawl.enter(&mut stage, &Tree { name: "Map".into(), ..tree });
        for (player, z) in [(0, -4.0), (1, 4.0)] {
            brawl.fighters[player].health_handler.pass(1.0);
            let head = brawl.fighters[player].bodies[Limb::Head as usize];
            let pose = stage.scene.bodies[head].pose();
            stage.scene.place(head, &Transform { position: vec3(0.0, 1.0, z), ..pose });
        }
        let level = brawl.levels.get_mut(&MAP).expect("the map");
        level.destroy(0);
        level.start_the_frame(&mut stage, Frame::of(0.02));
        brawl.go_on_with_the_levels(&mut stage, &[MAP]);
        let healths = [0, 1].map(|player| brawl.fighters[player].health_handler.health);
        assert!(healths[0] <= 0.0 && healths[1] > 99.0, "{healths:?}");
    }
}
