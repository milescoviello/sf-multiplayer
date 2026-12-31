use std::sync::Arc;

use glam::{Affine3A, Vec3};
use sf_characters::{Damage, HealthHandler};
use sf_client::devices::Devices;
use sf_client::gestures::Gestures;
use sf_client::keys::Key;
use sf_client::local::LocalDevice;
use sf_client::local_match::LocalMatch;
use sf_client::match_view::MapTurn;
use sf_client::noises::Noise;
use sf_client::shots::Shots;
use sf_client::show::Props;
use sf_client::weapons::Model;
use sf_game::Game;
use sf_game::invented::files;
use sf_maps::draw::{Pictures, Scene};
use sf_physics::math::vec3;
use winit::keyboard::KeyCode;

const FRAME: f32 = 1.0 / 60.0;
const GRAVITY: f32 = -20.0;

fn local_match() -> LocalMatch {
    let props = Props {
        colors: vec![[1.0, 0.0, 0.0, 1.0], [0.0, 1.0, 0.0, 1.0]],
        shots: Shots::new(&[], &Pictures::default(), GRAVITY),
        devices: Devices::new(std::iter::empty(), 0, GRAVITY),
        gestures: Gestures::new(&Scene::default(), 0, GRAVITY),
        announcer: None,
        talk: None,
        boss_bars: None,
        shields: None,
        crown: Affine3A::IDENTITY,
        fire: None,
        ghost: None,
    };
    LocalMatch::new(Arc::new(files()), props).expect("a start scene")
}

#[test]
fn two_players_on_one_computer_fight_and_the_next_map_comes() {
    let mut playing = local_match();
    playing.join(LocalDevice::Keyboard);
    playing.join(LocalDevice::KeyboardSecond);
    playing.join(LocalDevice::Keyboard);
    for _ in 0..120 {
        assert_eq!(playing.step(FRAME), None);
    }
    let players = playing.view.players_shown(&playing.game);
    assert_eq!(players.iter().map(|player| player.color[0]).collect::<Vec<_>>(), [1.0, 0.0]);
    let before = players[0].limbs[0].translation;
    playing.change_key(Key::Board(KeyCode::KeyD), true);
    (0..30).for_each(|_| assert_eq!(playing.step(FRAME), None));
    playing.change_key(Key::Board(KeyCode::KeyD), false);
    let players = playing.view.players_shown(&playing.game);
    assert!((players[0].limbs[0].translation - before).length() > 0.5, "the first one walks");
    playing.view.take_noises();
    let head_before = playing.view.players_shown(&playing.game)[1].head;
    let Game { brawl, stage, .. } = &mut playing.game;
    assert!(HealthHandler::take_damage(brawl, stage, 0, Damage::by_nobody(500.0)));
    playing.step(FRAME);
    let is_hurt = playing.view.players_shown(&playing.game).iter().map(|player| player.is_hurt).collect::<Vec<_>>();
    assert_eq!(is_hurt, [true, false], "a hit turns a player red with the next frame");
    let crown = playing
        .view
        .loose(&playing.game)
        .models
        .iter()
        .find(|(model, _)| *model == Model::Crown)
        .map(|(_, place)| place.translation);
    assert_eq!(crown.map(Vec3::from), Some(head_before), "the crown goes where the head was in the frame before");
    let turns: Vec<MapTurn> = (0..400).filter_map(|_| playing.step(FRAME)).collect();
    assert_eq!(turns, [MapTurn::Load(1), MapTurn::Leave, MapTurn::Show]);
    assert!(playing.view.take_noises().iter().any(|made| matches!(made.noise, Noise::Won { choice: Some(_) })));
    let [leaving, map] = playing.view.maps(&playing.game);
    assert!(leaving.is_none() && !playing.is_in_the_room());
    assert_eq!(map.expect("the map").places.len(), 2, "the map stands where the match has it");
}

#[test]
fn whoever_unplugs_a_gamepad_leaves() {
    let mut playing = local_match();
    playing.join(LocalDevice::Keyboard);
    playing.join(LocalDevice::KeyboardSecond);
    playing.step(FRAME);
    playing.leave(LocalDevice::KeyboardSecond);
    playing.step(FRAME);
    assert_eq!(playing.view.players_shown(&playing.game).len(), 1);
    assert!(playing.has(LocalDevice::Keyboard) && !playing.has(LocalDevice::KeyboardSecond));
}

#[test]
fn whoever_changes_sides_in_the_room_leaves_a_fading_copy_behind() {
    const AWAY: f32 = -30.0;
    let mut playing = local_match();
    playing.join(LocalDevice::Keyboard);
    (0..60).for_each(|_| assert_eq!(playing.step(FRAME), None));
    let game = &mut playing.game;
    game.brawl.fighters[0].carry_by(&game.brawl.anatomy, &mut game.stage, vec3(0.0, 0.0, AWAY));
    playing.step(FRAME);
    let shown = playing.view.players_shown(&playing.game);
    let [player, copy] = &shown[..] else { panic!("{} are shown", shown.len()) };
    assert!((copy.head.z - AWAY).abs() < 1.0 && (player.head.z - copy.head.z).abs() > 5.0);
    assert_eq!((player.opacity, copy.opacity), (1.0, 1.0));
    (0..15).for_each(|_| assert_eq!(playing.step(FRAME), None));
    assert!((playing.view.players_shown(&playing.game)[1].opacity - 0.5).abs() < 0.01);
    (0..16).for_each(|_| assert_eq!(playing.step(FRAME), None));
    assert_eq!(playing.view.players_shown(&playing.game).len(), 1);
}
