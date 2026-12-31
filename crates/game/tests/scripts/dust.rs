use sf_maps::{Node, Part, PhysicsSettings, Tree};
use sf_physics::math::{Vec3, vec3};
use sf_stage::{Frame, Happening, Level, Luck, Materials, Stage};

use crate::dice::Dice;
use crate::level_selection::start;
use crate::map_scripts::{a_body, node, words};
use crate::{compare, list};

const BUSH: usize = 0;
const LEAVES: usize = 1;
const LIMB: usize = 2;

fn spot(dice: &mut Dice) -> Vec3 {
    let y = (dice.roll(33) as f32 - 16.0) / 8.0;
    vec3(0.0, y, (dice.roll(33) as f32 - 16.0) / 4.0)
}

fn nodes(own: Part) -> Vec<Node> {
    let part = |name, parent, parts| node(name, parent, Vec3::ZERO, parts);
    vec![part("bush", None, vec![own]), part("leaves", Some(BUSH as u32), vec![]), part("limb", None, vec![a_body()])]
}

#[test]
fn a_bush_rustles_and_sprinkles_leaves_as_in_the_game() {
    compare("ParticleTrigger", |dice, told| {
        let random = start(dice);
        let (multiplier, cap) = (dice.roll(17) as f32 / 80.0, dice.roll(7) as i32);
        let own = Part::ParticleTrigger { particles: Some(LEAVES as u32), multiplier, cap, clips: dice.roll(3) as i32 };
        let mut stage = Stage::new(&PhysicsSettings::default());
        stage.random = random;
        let tree = Tree { name: "Map".into(), nodes: nodes(own) };
        let mut level = Level::load(&mut stage, &tree, Luck::default());
        let limb = level.added.bodies[LIMB].expect("a body");
        let mut turn = [0.0, 0.0, 0.0, 1.0];
        for _ in 0..20 {
            level.update(&mut stage, Frame::of(dice.of(&[1.0 / 64.0, 1.0 / 60.0, 0.3])));
            let speed = if dice.one_in(4) { Vec3::ZERO } else { spot(dice) * dice.of(&[1.0, 5.0]) };
            stage.scene.bodies[limb].velocity = speed;
            if !dice.one_in(5) {
                level.on_trigger_stay(&mut stage, BUSH, limb);
            }
            for happening in std::mem::take(&mut level.happened) {
                match happening {
                    Happening::PlayedOneShot { clip, volume, .. } => {
                        told.say(format_args!("plays rustle {clip} {}", words(&[volume])));
                    }
                    Happening::Sprinkled { turned, start_speed, count, .. } => {
                        turn = turned.map_or(turn, |turned| [turned.x, turned.y, turned.z, turned.w]);
                        told.say(format_args!("flies at {}", words(&[start_speed])));
                        told.say(format_args!("bleeds {count} {}", words(&[0.0; 3])));
                    }
                    _ => {}
                }
            }
            told.say(words(&turn));
        }
    });
}

#[test]
fn a_gun_that_nobody_can_take_yet_is_a_ghost_as_in_the_game() {
    const FROM_THE_FILE: u8 = 0;
    compare("GhostGun", |dice, told| {
        let random = start(dice);
        let mut stage = Stage::new(&PhysicsSettings::default());
        stage.random = random;
        let gun = Part::WeaponPickup {
            id: 1,
            up_force: 0.0,
            fly_up_after: 0.0,
            cant_be_pickled_up_for: 1.0,
            unending: false,
            send_the_movement_ability: None,
        };
        let nodes = vec![node("gun", None, Vec3::ZERO, vec![a_body(), gun, Part::GhostGun])];
        let mut level = Level::load(&mut stage, &Tree { name: "Map".into(), nodes }, Luck::default());
        let parts = 1 + dice.roll(3);
        for _ in 0..20 {
            let own = level.weapon_lying_at(0).expect("a weapon");
            own.cant_be_pickled_up_for = dice.of(&[0.0, 0.5, -0.1]);
            level.update(&mut stage, Frame::of(0.0));
            let paint = match level.looks.get(&0).map(|look| look.materials) {
                None | Some(Materials::Own) => FROM_THE_FILE,
                Some(Materials::On) => 1,
                Some(Materials::Off) => 2,
            };
            told.say(list((0..parts).map(|_| paint)));
        }
    });
}
