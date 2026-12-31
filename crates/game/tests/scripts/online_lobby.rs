use sf_game::{HostLeverHandler, LobbyType, OnlineRoom};
use sf_physics::math::{Quat, Vec3};
use sf_physics::script::turn_vector;

use crate::level_selection::start;
use crate::{compare, yes};

const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };

#[test]
fn the_lever_opens_the_lobby_as_in_the_game() {
    compare("HostLeverHandler", |dice, answers| {
        start(dice);
        let is_server = dice.chance();
        let mut own = HostLeverHandler::new(false);
        let mut turn = Quat { x: 0.0, y: 0.0, z: 0.0, w: 1.0 };
        let mut is_there = true;
        if dice.chance() {
            own.set_lever_active();
        }
        own.start();
        for _ in 0..20 {
            if dice.one_in(3) {
                let [x, y, z, w] = std::array::from_fn(|_| dice.roll(9) as f32 / 8.0);
                turn = Quat { x, y, z, w };
            }
            if dice.one_in(8) {
                own.set_lever_active();
            }
            if dice.one_in(30) {
                is_there = false;
                answers.say("destroys lever");
            }
            let forward = is_there.then(|| turn_vector(turn, FORWARD));
            match own.update(forward, is_server) {
                Some(LobbyType::Public) => answers.say("changes to k_ELobbyTypePublic"),
                Some(_) => answers.say("changes to k_ELobbyTypeFriendsOnly"),
                None => {}
            }
            answers.say(format_args!("{} {}", yes(own.is_on), yes(is_there && own.lever_is_active)));
            if !is_there {
                break;
            }
        }
    });
}

#[test]
fn going_online_changes_the_room_as_in_the_game() {
    compare("OnlineRoom.GoBack", |dice, answers| {
        start(dice);
        dice.roll(1);
        let mut are_active: [bool; 4] = std::array::from_fn(|_| dice.chance());
        let first =
            |first: u32, second_is_missing: bool| if second_is_missing { vec![first] } else { vec![first, first + 1] };
        let enable = first(0, dice.one_in(3));
        let disable = first(2, dice.one_in(3));
        if !dice.one_in(4) {
            dice.chance();
        }
        let mut room = OnlineRoom::new(Vec3::ZERO);
        room.go_back(&enable, &disable, |node, is_active| are_active[node] = is_active);
        for (node, is_active) in are_active.iter().enumerate() {
            answers.say(format_args!("object {node} {}", yes(*is_active)));
        }
        answers.say(yes(room.shows_the_local_side()));
    });
}
