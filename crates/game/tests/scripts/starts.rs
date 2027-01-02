use std::sync::Arc;

use sf_characters::{MAP, WeaponPickUp};
use sf_game::invented::files;
use sf_game::multiplayer_manager::elsewhere::Elsewhere;
use sf_game::{Game, Shared};
use sf_maps::{GameMap, ShakeOnImpact};
use sf_physics::math::{Quat, vec3};

use crate::level_selection::start;
use crate::{compare, yes};

fn word(number: f32) -> String {
    format!("{:08x}", number.to_bits())
}

fn game() -> Game {
    Game::new(Arc::new(files()), 1).expect("the invented files have a start scene")
}

#[test]
fn what_shakes_the_screen_finds_its_speaker() {
    compare("ShakeOnImpact", |dice, answers| {
        start(dice);
        let beside = dice.chance().then_some("beside");
        let linked = dice.chance().then_some("linked");
        let own = ShakeOnImpact::default();
        let numbers = [own.amount, own.threshold].map(word).join(" ");
        answers.say(format_args!("{} {numbers} {}", yes(own.ignore_rigidbodies), yes(own.scale_with_impact)));
        answers.say(ShakeOnImpact::start(linked, beside).unwrap_or("none"));
    });
}

#[test]
fn a_new_map_stays_where_it_is() {
    compare("MapInfo", |dice, answers| {
        start(dice);
        let GameMap { no_weapon_drops, dont_spawn_bots, extra_weapon_delay, meta_data, .. } = GameMap::default();
        let flags = [!game().follows_the_swoosher(MAP), no_weapon_drops, dont_spawn_bots].map(yes).join(" ");
        answers.say(format_args!("{flags} {} {}", word(extra_weapon_delay), meta_data.len()));
    });
}

#[test]
fn weapons_keep_the_numbers_of_the_network() {
    compare("WeaponPickUp.InitNetwork", |dice, answers| {
        start(dice);
        let mut now = 0.0;
        let mut game = game();
        let lie = |game: &mut Game, height| {
            let at = vec3(0.0, height, 0.0);
            game.brawl.drop_from_the_sky(&mut game.stage, 0, at, Quat::IDENTITY).expect("a gun")
        };
        let bodies = [20.0, 30.0].map(|height| lie(&mut game, height));
        for _ in 0..6 {
            let own = dice.of(&bodies);
            now += dice.of(&[0.25, 0.5]);
            if dice.chance() {
                game.init_network(Shared::Loose(own), dice.roll(65_536) as u16);
            } else {
                let seconds = dice.of(&[-0.5, 0.5, 2.0]);
                game.brawl.loose.get_mut(&own).expect("it lies there").pick_up.delay_by(now, seconds);
            }
            let told = bodies.map(|body| {
                let dead_time = game.brawl.loose[&body].pick_up.current_dead_time();
                let place = WeaponPickUp::start_pos().map(word).join(",");
                format!("{} {} {place}", game.network_spawn_index(Shared::Loose(body)), word(dead_time))
            });
            answers.say(told.join(" "));
        }
    });
}
