use std::sync::Arc;

use internet::{GUEST, HOST, Internet};
use sf_characters::{Input, MAP, START};
use sf_game::invented::{ROOM, files};
use sf_game::multiplayer_manager::arriving::request_weapon_pick_up;
use sf_game::{MapWrapper, Shared, matchmaking_handler};
use sf_maps::{Body, GameMap, Node, NodeId, Part, StartScene, Synced};
use sf_physics::script::distance;

mod internet;

impl Internet {
    fn leave(&mut self, who: usize) {
        matchmaking_handler::disconnect(&mut self.games[who], false);
        self.answer(who);
    }

    fn run(&mut self, seconds: f64) {
        let end = self.now + seconds;
        while self.now < end {
            self.frame();
        }
    }
}

const PINGS: [f64; 2] = [0.02, 0.3];

const CANVAS: usize = 9;
const LEVER: usize = 11;
const TIP_OF_THE_LEVER: usize = 12;

fn body(mass: f32, gravity: bool) -> Part {
    let (drag, angular_drag) = if gravity { (0.0, 0.05) } else { (1.0, 1.0) };
    Part::Body(Body {
        file_order: 0,
        mass,
        drag,
        angular_drag,
        gravity,
        kinematic: false,
        is_smoothed: false,
        collides_continuously: false,
        constraints: 0,
    })
}

fn hang_up_the_lever(start: &mut StartScene) {
    let floor = start.tree.nodes[ROOM as usize + 1].clone();
    let node = |name: &str, parent: usize, parts: Vec<Part>| {
        let (name, parent, position) = (name.to_owned(), Some(parent as NodeId), [0.0, 5.0, 25.0]);
        Node { name, parent, position, scale: [1.0; 3], parts, ..floor.clone() }
    };
    let handler = Part::HostLever { lever: TIP_OF_THE_LEVER as NodeId, is_on: false };
    start.tree.nodes.extend([
        Node { active: false, ..node("ServerCanvas", ROOM as usize - 1, vec![]) },
        node("HostMatchLever", CANVAS, vec![handler]),
        node("Lever", CANVAS + 1, vec![body(100.0, false)]),
        node("Forward", LEVER, vec![]),
    ]);
    start.places_in_the_room.extend([None; 4]);
    start.enabled_when_online = vec![CANVAS as NodeId];
}

fn drop_a_crate_on(map: &mut GameMap) {
    let floor = map.tree.nodes[1].clone();
    let mut parts = floor.parts.clone();
    parts.extend([body(20.0, true), Part::Synced(Synced { index: 900, ..Synced::default() })]);
    let position = [0.0, floor.position[1] + 3.5, -1.0];
    map.places_in_file.push(map.tree.nodes.len() as u32);
    map.tree.nodes.push(Node { name: "Crate".into(), position, scale: [1.0; 3], parts, ..floor });
}

/// A fighter from elsewhere waits ten metres below the middle and comes up from there, so the floor has to lie as deep as
/// in the room of the game.
fn meet(ping_seconds: f64) -> Internet {
    const DEPTH_OF_THE_FLOOR: f32 = 9.0;
    let mut files = files();
    let start = files.pack.start.as_mut().expect("a start scene");
    start.tree.nodes[ROOM as usize].position[1] -= DEPTH_OF_THE_FLOOR;
    hang_up_the_lever(start);
    files.pack.maps.iter_mut().for_each(drop_a_crate_on);
    let mut internet = Internet::new(&Arc::new(files), 3, ping_seconds);
    internet.meet();
    internet.run(3.0);
    internet
}

fn assert_that_both_see_the_same(internet: &Internet) {
    const AT_MOST: f32 = 0.3;
    for seat in [HOST, GUEST] {
        let away = internet.distance_between_both_views(seat);
        assert!(away < AT_MOST, "player {seat} stands {away} away at {} s", internet.now);
    }
    assert_eq!(internet.thrown, []);
}

fn fight(ping_seconds: f64) -> Internet {
    let mut internet = meet(ping_seconds);
    let guest = internet.games[GUEST].controller_handler.player_with_id(GUEST).expect("a player").fighter;
    internet.games[GUEST].hurt(guest, 500.0, None);
    internet.run_until("the fight", |own| own.games.iter().all(|game| game.manager.in_fight));
    internet
}

#[test]
fn both_games_see_where_the_others_run() {
    for ping_seconds in PINGS {
        let mut internet = meet(ping_seconds);
        assert_that_both_see_the_same(&internet);
        internet.inputs[HOST].movement = [1.0, 0.0];
        internet.inputs[GUEST].movement = [-1.0, 0.0];
        let before = internet.fighter(HOST, GUEST).expect("a fighter").stats;
        internet.run(0.5);
        internet.inputs = [Input::default(); 2];
        internet.run(2.5);
        assert_that_both_see_the_same(&internet);
        assert_eq!(internet.fighter(HOST, GUEST).expect("a fighter").stats, before);
    }
}

#[test]
fn a_death_in_the_lobby_takes_both_games_to_the_same_fight() {
    for ping_seconds in PINGS {
        let mut internet = fight(ping_seconds);
        let maps: Vec<&MapWrapper> = internet.games.iter().map(|game| &game.manager.last_map_number).collect();
        assert_eq!(maps[HOST], maps[GUEST]);
        assert_ne!(*maps[HOST], MapWrapper::of_scene(0));
        let deaths = |on| internet.fighter(on, GUEST).expect("a fighter").stats.deaths;
        assert_eq!([deaths(HOST), deaths(GUEST)], [1, 1]);
        internet.run(1.0);
        assert_that_both_see_the_same(&internet);
    }
}

#[test]
fn a_crate_falls_and_lies_still_in_both_games() {
    for ping_seconds in PINGS {
        let mut internet = fight(ping_seconds);
        let place = |internet: &Internet, on: usize| {
            let map = &internet.games[on].brawl.levels[&MAP];
            let crate_ = map.tree.nodes.iter().position(|node| node.name == "Crate").expect("a crate");
            map.place_of(crate_).position
        };
        let fell_from = place(&internet, HOST).y;
        internet.run(4.0);
        assert!(place(&internet, HOST).y < fell_from - 1.0);
        for _ in 0..60 {
            internet.frame();
            let away = distance(place(&internet, HOST), place(&internet, GUEST));
            assert!(away < 0.05, "the crate lies {away} away with a ping of {ping_seconds} s");
        }
    }
}

fn weapon_there(internet: &Internet, on: usize) -> Option<(u16, Shared)> {
    internet.games[on].multiplayer_manager.spawned_weapons.iter().find(|(_, weapon)| weapon.is_there())
}

#[test]
fn a_weapon_has_one_number_from_the_sky_through_a_hand_back_to_the_ground() {
    for ping_seconds in PINGS {
        let mut internet = fight(ping_seconds);
        internet.games[HOST].manager.random_weapon_counter = 0.0;
        internet.run_until("the weapon", |own| [HOST, GUEST].iter().all(|on| weapon_there(own, *on).is_some()));
        let number = |internet: &Internet, on| weapon_there(internet, on).map(|(number, _)| number);
        assert_eq!(number(&internet, HOST), number(&internet, GUEST));
        let weapon = number(&internet, GUEST).expect("a weapon");
        request_weapon_pick_up(&mut internet.games[GUEST], weapon, GUEST as u8).expect("a guest with a seat");
        let holds = |own: &Internet, on| own.fighter(on, GUEST).is_some_and(|fighter| fighter.held.is_some());
        internet.run_until("the weapon in the hand", |own| holds(own, HOST) && holds(own, GUEST));
        internet.run(1.0);
        internet.inputs[GUEST] = Input { throw_pressed: true, aim: [1.0, 0.0], ..Input::default() };
        internet.run_until("the throw", |own| !holds(own, HOST) && !holds(own, GUEST));
        let thrown = [HOST, GUEST].map(|on| weapon_there(&internet, on).map(|(number, _)| number));
        assert!(thrown[HOST].is_some() && thrown[HOST] == thrown[GUEST], "{thrown:?}");
        assert_eq!(internet.thrown, []);
    }
}

#[test]
fn going_online_brings_the_lever_and_switches_only_its_tip_off() {
    let internet = meet(PINGS[0]);
    for game in &internet.games {
        let room = &game.brawl.levels[&START];
        assert_eq!([CANVAS, LEVER, TIP_OF_THE_LEVER].map(|node| room.is_active(node)), [true, true, false]);
        assert!(room.added.bodies[LEVER].is_some() && !game.host_lever_handler.lever_is_active);
    }
}

#[test]
fn who_leaves_is_gone_in_the_game_of_the_other() {
    let mut internet = meet(PINGS[0]);
    internet.leave(GUEST);
    internet.run(0.5);
    let host = &internet.games[HOST].multiplayer_manager;
    assert_eq!((host.get_players_in_lobby(false), internet.fighter(HOST, GUEST).is_none()), (1, true));
    assert_eq!(internet.games[GUEST].multiplayer_manager.get_players_in_lobby(false), 0);
}
