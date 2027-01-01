use sf_maps::Hazard;
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::unity::look_along;

use crate::Event;
use crate::answers::{compare, list, yes};
use crate::check_for_ground_collision::{CheckForGroundCollision, Collision};
use crate::dice::Dice;
use crate::fighters_hurt_each_other::{LIMBS, Round, bits, tell_what_happened, way, words};
use crate::fights_over_the_network::spread;
use crate::weapons_that_lie::bring_the_fighters;

fn slope(dice: &mut Dice) -> Vec3 {
    let slopes = [
        (1.0, 0.0),
        (-1.0, 0.0),
        (0.0, 1.0),
        (0.6, 0.8),
        (0.25, -0.968),
        (0.26, 0.966),
        (-0.08, 0.997),
        (-0.09, -0.996),
    ];
    let (y, z) = dice.of(&slopes);
    vec3(0.0, y, z)
}

fn meets(dice: &mut Dice, limb: usize) -> Collision {
    let tag = dice.of(&["Untagged", "Untagged", "Lava", "Kill", "Kill"]);
    let belongs_to_a_controller = dice.one_in(4);
    let is_the_edge = !belongs_to_a_controller && tag == "Kill" && dice.chance();
    let hazard = match tag {
        "Lava" => Some(Hazard::Lava),
        "Kill" => Some(if is_the_edge { Hazard::Edge } else { Hazard::Kill }),
        _ => None,
    };
    let layer = dice.of(&[0, 0, 0, 0, 26, 27]);
    let (point, normal) = (spread(dice), slope(dice));
    dice.chance();
    Collision { limb: LIMBS[limb], hazard, belongs_to_a_controller, layer, normal, point }
}

fn told_of_the_fall(round: &Round, index: usize, normal: Vec3, at: Vec3) -> Vec<String> {
    let Quat { x, y, z, w } = look_along(normal);
    let turn = list([x, y, z, w].map(|part| f64::from(part).mul_add(4096.0, 0.5).floor()));
    let to_the_others = round.is_online.then(|| format!("tells of the fall {index}"));
    to_the_others.into_iter().chain([format!("falls {} {turn}", words(at))]).collect()
}

#[test]
fn a_limb_stands_leans_burns_and_falls_as_in_the_game() {
    compare("CheckForGroundCollision", |dice, told| {
        let (mut stage, mut brawl, mut round) = bring_the_fighters(dice);
        for _ in 0..12 {
            let (index, limb) = (dice.roll(2) as usize, dice.roll(3) as usize);
            let body = brawl.fighters[index].body(LIMBS[limb]);
            stage.scene.place(body, &Transform { position: way(dice), rotation: Quat::IDENTITY });
            brawl.fighters[index].health_handler.since_spawn = 1.0;
            let collision = meets(dice, limb);
            CheckForGroundCollision::collide(&mut brawl, &mut stage, index, &collision);
            let events = std::mem::take(&mut brawl.fighters[index].events);
            for event in events {
                if let Event::FellOut { normal, at } = event {
                    for line in told_of_the_fall(&round, index, normal, at) {
                        told.say(line);
                    }
                } else {
                    brawl.fighters[index].events.push(event);
                    tell_what_happened(&mut brawl, index, &mut round, told);
                }
            }
            let own = &mut brawl.fighters[index];
            let checker = own.info.ground_checkers[LIMBS[limb] as usize];
            let shakes =
                list(std::mem::take(&mut own.shakes).into_iter().map(|shake| format!("shakes {}", words(shake))));
            told.say(format_args!(
                "{} {} {} {} {} {} {} {shakes}",
                bits(own.health_handler.health),
                yes(own.info.is_dead),
                yes(checker.is_grounded),
                words(checker.collision_position),
                bits(own.info.since_wall),
                words(own.info.wall_normal),
                own.stats.falls,
            ));
            let checker = &mut own.info.ground_checkers[LIMBS[limb] as usize];
            if dice.chance() {
                checker.fixed_update();
            }
            told.say(yes(checker.is_grounded));
            if dice.one_in(3) {
                own.info.is_dead = false;
            }
        }
    });
}
