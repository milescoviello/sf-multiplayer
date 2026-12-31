use sf_game::analytics_events::{connection_error_event, connection_successful_event, never_got_to_play_online};
use sf_game::matchmaking_handler::{LOBBY_TYPE_KEY, VERSION_KEY, VERSION_VALUE};
use sf_game::{Acts, Joining, OnlineBox};
use sf_maps::BoxOfTheRoom;
use sf_physics::math::{Vec3, vec3};

use crate::dice::Dice;
use crate::level_selection::start;
use crate::{compare, yes};

fn share(dice: &mut Dice, parts: f32) -> f32 {
    dice.roll(17) as f32 / parts
}

#[test]
fn a_box_closes_around_all_players_as_in_the_game() {
    compare("OnlineBox", |dice, answers| {
        start(dice);
        let hosts = dice.of(&[true, false]);
        let at = vec3(0.0, share(dice, 5.0), share(dice, 3.0));
        let mut torsos = dice.some(0, 3, |_, _| Vec3::ZERO);
        let mut own = OnlineBox::new(BoxOfTheRoom { node: 0, blockers: 0, particles_in_the_room: 0, hosts });
        let (mut joining, mut is_closed, mut is_assigned) = (Joining::default(), true, false);
        for _ in 0..30 {
            let seconds = dice.of(&[1.0 / 60.0, 0.1, 0.4]);
            for torso in &mut torsos {
                if !dice.one_in(3) {
                    continue;
                }
                let away = if dice.one_in(6) {
                    vec3(0.0, 2.0, 3.0)
                } else {
                    let mut near = || (f64::from(share(dice, 16.0)) - f64::from(0.1_f32)) as f32;
                    let (up, along) = (near(), near());
                    vec3(0.0, up, along)
                };
                *torso = at + away;
            }
            if dice.one_in(25) {
                own.done = true;
            }
            if dice.one_in(25) {
                joining.joined();
            }
            if dice.one_in(20) {
                joining.disconnect_timer = 119.7;
            }
            if dice.one_in(20) {
                answers.say("plays its animation");
            }
            match own.update(at, &torsos, &mut joining, seconds) {
                Acts::Opens => {
                    is_closed = false;
                    answers.say("IsOpen yes");
                }
                Acts::Closes => {
                    (is_closed, is_assigned) = (true, true);
                    answers.say("IsOpen no\nplays dust");
                    answers.say(if hosts { "creates a lobby 4 yes" } else { "joins a server" });
                }
                Acts::TimesOut => answers.say("fails TimeOut "),
                Acts::Waits => {}
            }
            let [counter, timer] = [own.counter, joining.disconnect_timer].map(f32::to_bits);
            let [done, closed, assigned] = [own.done, is_closed, is_assigned].map(yes);
            answers.say(format_args!("{counter:08x} {done} {closed} {assigned} {timer:08x}"));
        }
    });
}

#[test]
fn names_are_those_of_the_game() {
    compare("StickFightConstants", |_, answers| {
        answers.say([LOBBY_TYPE_KEY, VERSION_KEY, VERSION_VALUE].join(" "));
        answers.say([never_got_to_play_online(), connection_error_event(), connection_successful_event()].join(" "));
    });
}
