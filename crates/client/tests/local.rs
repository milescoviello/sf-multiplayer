use std::ops::{Deref, DerefMut};
use std::sync::Arc;
use std::time::{Duration, Instant};

use glam::{Affine3A, Vec3};
use sf_characters::{Damage, HealthHandler};
use sf_client::devices::Devices;
use sf_client::gestures::Gestures;
use sf_client::inputs::Inputs;
use sf_client::lines_of_weapons::LinesOfWeapons;
use sf_client::local_match::LocalMatch;
use sf_client::match_view::MapTurn;
use sf_client::noises::Noise;
use sf_client::shots::Shots;
use sf_client::show::Props;
use sf_client::unity_input::Key;
use sf_client::weapons::Model;
use sf_game::invented::files;
use sf_game::{Device, Game, Preferences};
use sf_maps::draw::{Pictures, Scene};
use sf_physics::math::vec3;
use sf_xinputdotnetpure::{ButtonsConstants, GamePad, RawState};
use winit::keyboard::KeyCode;

const FRAME: f32 = 1.0 / 60.0;
const GRAVITY: f32 = -20.0;

struct Playing {
    playing: LocalMatch,
    inputs: Inputs,
}

impl Deref for Playing {
    type Target = LocalMatch;

    fn deref(&self) -> &LocalMatch {
        &self.playing
    }
}

impl DerefMut for Playing {
    fn deref_mut(&mut self) -> &mut LocalMatch {
        &mut self.playing
    }
}

impl Playing {
    fn step(&mut self, seconds: f32) -> Option<MapTurn> {
        self.inputs.begin_a_frame(seconds);
        let turn = self.playing.step(seconds, &mut self.inputs, &Preferences::new());
        self.inputs.unity.end_of_frame();
        turn
    }

    fn press(&mut self, key: KeyCode, is_down: bool) {
        self.inputs.unity.change(Key::Board(key), is_down);
    }

    fn wait_for(&mut self, players: usize) {
        let end = Instant::now() + Duration::from_secs(60);
        while self.view.players_shown(&self.game).len() != players {
            assert!(Instant::now() < end, "there never were {players} players");
            self.step(FRAME);
        }
    }

    fn tap(&mut self, key: KeyCode) {
        self.press(key, true);
        self.step(FRAME);
        self.press(key, false);
    }
}

fn local_match() -> Playing {
    let props = Props {
        colors: vec![[1.0, 0.0, 0.0, 1.0], [0.0, 1.0, 0.0, 1.0]],
        materials: vec![0],
        shots: Shots::new(&[], &Pictures::default(), GRAVITY),
        devices: Devices::new(std::iter::empty(), 0, GRAVITY),
        lines_of_weapons: LinesOfWeapons::new(&[], &[]),
        gestures: Gestures::new(&Scene::default(), 0, GRAVITY),
        announcer: None,
        talk: None,
        bombs: None,
        count_downs: None,
        boss_bars: None,
        shields: None,
        crown: Affine3A::IDENTITY,
        fire: None,
        ghost: None,
    };
    let playing = LocalMatch::new(Arc::new(files()), props).expect("a start scene");
    Playing { playing, inputs: Inputs::without_pads() }
}

#[test]
fn two_players_on_one_computer_fight_and_the_next_map_comes() {
    let mut playing = local_match();
    playing.tap(KeyCode::KeyW);
    playing.tap(KeyCode::ShiftRight);
    playing.tap(KeyCode::KeyV);
    for _ in 0..120 {
        assert_eq!(playing.step(FRAME), None);
    }
    let players = playing.view.players_shown(&playing.game);
    assert_eq!(players.iter().map(|player| player.color[0]).collect::<Vec<_>>(), [1.0, 0.0]);
    let before = players[0].limbs[0].place().position;
    playing.press(KeyCode::KeyD, true);
    (0..30).for_each(|_| assert_eq!(playing.step(FRAME), None));
    playing.press(KeyCode::KeyD, false);
    let players = playing.view.players_shown(&playing.game);
    assert!((players[0].limbs[0].place().position - before).magnitude() > 0.5, "the first one walks");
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
    playing.tap(KeyCode::KeyV);
    let pad =
        RawState { packet_number: 1, gamepad: GamePad { buttons: ButtonsConstants::A as u16, ..GamePad::default() } };
    playing.inputs.unity.plug_in([None, Some(pad), None, None]);
    playing.wait_for(2);
    playing.inputs.unity.plug_in([None; 4]);
    playing.wait_for(1);
    assert_eq!(playing.game.controller_handler.players[0].device, Device::Keyboard);
}

#[test]
fn whoever_changes_sides_in_the_room_leaves_a_fading_copy_behind() {
    const AWAY: f32 = -30.0;
    let mut playing = local_match();
    playing.tap(KeyCode::KeyV);
    (0..60).for_each(|_| assert_eq!(playing.step(FRAME), None));
    let drawn_last = playing.view.players_shown(&playing.game);
    let game = &mut playing.game;
    game.brawl.fighters[0].carry_by(&game.brawl.anatomy, &mut game.stage, vec3(0.0, 0.0, AWAY));
    playing.step(FRAME);
    let shown = playing.view.players_shown(&playing.game);
    let [player, copy] = &shown[..] else { panic!("{} are shown", shown.len()) };
    assert_eq!((copy.head, &copy.limbs), (drawn_last[0].head, &drawn_last[0].limbs));
    assert!((player.head.z - copy.head.z).abs() > 5.0);
    assert_eq!((player.fade_sprite.alpha, copy.fade_sprite.alpha), (1.0, 1.0));
    (0..15).for_each(|_| assert_eq!(playing.step(FRAME), None));
    assert!((playing.view.players_shown(&playing.game)[1].fade_sprite.alpha - 0.5).abs() < 0.01);
    (0..16).for_each(|_| assert_eq!(playing.step(FRAME), None));
    assert_eq!(playing.view.players_shown(&playing.game).len(), 1);
}
