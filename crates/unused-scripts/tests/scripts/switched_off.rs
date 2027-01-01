use sf_maps::{CallAction, Node, Part, PhysicsSettings, Tree, UnityRandom};
use sf_physics::math::{Vec3, vec3};
use sf_physics::unity::{Local, Object, from_euler_degrees, stored_rotation};
use sf_stage::{Frame, Happening, Level, Luck, Stage};
use sf_unused_scripts::camera_color::CameraColor;
use sf_unused_scripts::switched_off::{LaserSpecialBehaviour, ScaleRandomGameObjects};

use crate::answers::{compare, yes};
use crate::bosses::{share, word, words};
use crate::dice::Dice;

fn spot(dice: &mut Dice) -> Vec3 {
    let y = (dice.roll(33) as f32 - 16.0) / 8.0;
    vec3(0.0, y, (dice.roll(33) as f32 - 16.0) / 8.0)
}

#[test]
fn a_laser_ends_where_it_hits_something() {
    compare("LaserSpecialBehaviour", |dice, told| {
        dice.roll(1_000_000);
        let has_a_target = !dice.one_in(3);
        let mut target = Vec3::ZERO;
        for _ in 0..10 {
            let position = spot(dice);
            let rotation = stored_rotation(from_euler_degrees([dice.roll(1440) as f32 / 4.0, 0.0, 0.0]));
            let (width, height) = (share(dice, 4.0), share(dice, 4.0));
            let own = Object::world().holding(Local { position, rotation, scale: vec3(width, height, 1.0) });
            let is_met = !dice.one_in(3);
            let at = spot(dice);
            let shines = LaserSpecialBehaviour::late_update(&own, is_met.then_some(at));
            if has_a_target {
                target = shines.target_position;
            }
            told.say(format_args!("{} {}", words(vec3(width, height, shines.length)), words(target)));
        }
    });
}

#[test]
fn parts_of_a_map_grow_and_spin_by_chance() {
    compare("ScaleRandomGameObjects", |dice, told| {
        let mut random = UnityRandom::new(dice.roll(1_000_000) as i32);
        let has_a_map = !dice.one_in(6);
        let parts = (0..4).filter(|_| !dice.one_in(4)).map(|part| format!("part {part}"));
        let parts: Vec<_> = std::iter::once("map".to_string()).chain(parts).collect();
        let mut own = ScaleRandomGameObjects::default();
        for _ in 0..20 {
            let seconds = dice.of(&[1.0 / 64.0, 0.125, 0.25]);
            let match_time = dice.of(&[1.0, 3.0, 3.0, 3.0]);
            if let Some(grows) = own.update(&mut random, match_time, has_a_map.then_some(parts.len()), seconds) {
                told.say(format_args!("{} {} {}", parts[grows.part], word(grows.spin), word(grows.speed)));
            }
            told.say(word(own.counter));
        }
    });
}

#[test]
fn an_intro_plays_only_once() {
    compare("DisableIfPlayed", |dice, told| {
        dice.roll(1_000_000);
        let settings = PhysicsSettings { gravity: -20.0, step_seconds: 1.0 / 60.0, layer_masks: vec![u32::MAX; 32] };
        let mut stage = Stage::new(&settings);
        stage.has_played = dice.chance();
        let intro = Node {
            name: "Intro".into(),
            parent: None,
            active: true,
            layer: 0,
            position: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            parts: vec![Part::DisableIfPlayed],
            file_orders: vec![],
        };
        let tree = Tree { name: "Menu".into(), nodes: vec![intro] };
        let mut level = Level::new(&mut stage, &tree, Luck::of(|_, [least, _]| least));
        level.update(&mut stage, Frame::of(1.0 / 60.0));
        for happening in &level.happened {
            if matches!(happening, Happening::Called { action: CallAction::StartMusic, .. }) {
                told.say("music");
            }
        }
        told.say(yes(level.is_active(0)));
    });
}

#[test]
fn the_background_goes_over_to_another_color() {
    compare("CameraColor", |dice, told| {
        dice.roll(1_000_000);
        let mut hue = || std::array::from_fn(|_| share(dice, 16.0));
        let mut own = CameraColor { current_color: 0, colors: vec![hue(), hue()] };
        let mut background = hue();
        for _ in 0..12 {
            let seconds = dice.of(&[1.0 / 64.0, 1.0 / 60.0, 0.25]);
            own.current_color = dice.roll(2) as usize;
            background = own.update(background, seconds);
            told.say(background.map(word).join(" "));
        }
    });
}
