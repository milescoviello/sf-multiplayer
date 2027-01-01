use sf_maps::animation::{Animator, AnimatorState, Clip, Moves, SpriteSwap, Stretch, Switch, Track, Transition};
use sf_maps::{Node, Part, PhysicsSettings, Tree};
use sf_stage::{Frame, Level, Luck, Stage};

const SECONDS: f32 = 0.125;

fn state(rises_by: f32, from: f32, transitions: Vec<Transition>) -> AnimatorState {
    let still = || vec![Stretch { from: f32::MIN, cubic: [0.0; 4] }];
    let height = vec![Stretch { from: 0.0, cubic: [0.0, 0.0, rises_by, from] }];
    let track = Track { node: 0, moves: Moves::Position, axes: [still(), height, still()] };
    AnimatorState { clip: Clip { seconds: 1.0, tracks: vec![track], ..Clip::default() }, transitions }
}

fn node(name: &str, parent: Option<u32>, active: bool, parts: Vec<Part>) -> Node {
    Node {
        name: name.into(),
        parent,
        active,
        layer: 0,
        position: [0.0; 3],
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [1.0; 3],
        parts,
        file_orders: vec![],
    }
}

#[test]
fn a_part_comes_on_during_a_strike_and_goes_off_again_with_the_state() {
    let rests = Transition { to: 1, needs_flag: None, exit_time: Some(0.8125), seconds: 0.0 };
    let mut strikes = state(1.0, 0.0, vec![rests]);
    let key = |from: f32, is_on: f32| Stretch { from, cubic: [0.0, 0.0, 0.0, is_on] };
    strikes.clip.switches = vec![Switch { node: 1, is_on: vec![key(0.0, 0.0), key(0.5, 1.0)] }];
    let own = Animator { states: vec![strikes, state(0.0, 7.0, vec![])], starts_in: 0, flag: false };
    let nodes = vec![node("Sword", None, true, vec![Part::Animator(own)]), node("Sparks", Some(0), false, vec![])];
    let mut stage = Stage::new(&PhysicsSettings::default());
    let mut level = Level::new(&mut stage, &Tree { name: "Strike".into(), nodes }, Luck::of(|_, [least, _]| least));
    let seen: Vec<(f32, bool)> = (0..8)
        .map(|_| {
            level.update(&mut stage, Frame::of(SECONDS));
            (level.tree.nodes[0].position[1], level.tree.nodes[1].active)
        })
        .collect();
    let strike = [(0.125, false), (0.25, false), (0.375, false), (0.5, true), (0.625, true), (0.75, true)];
    assert_eq!(seen, [&strike[..], &[(7.0, false), (7.0, false)]].concat());
}

#[test]
fn a_moon_opens_its_mouth_while_its_clip_shows_the_other_picture() {
    let key = |from: f32, sprite: f32| Stretch { from, cubic: [0.0, 0.0, 0.0, sprite] };
    let mut talks = state(0.0, 0.0, vec![]);
    talks.clip.swaps = vec![SpriteSwap { node: 1, sprite: vec![key(f32::MIN, 8.0), key(0.5, 9.0), key(0.75, 10.0)] }];
    let moon = Part::Animator(Animator { states: vec![talks], starts_in: 0, flag: false });
    let nodes = vec![node("Moon", None, true, vec![moon]), node("Mouth", Some(0), true, vec![])];
    let mut stage = Stage::new(&PhysicsSettings::default());
    let mut level = Level::new(&mut stage, &Tree { name: "Night".into(), nodes }, Luck::of(|_, [least, _]| least));
    let shown = (0..8).map(|_| {
        level.update(&mut stage, Frame::of(SECONDS));
        level.looks[&1].sprite
    });
    assert_eq!(shown.flatten().collect::<Vec<_>>(), [8, 8, 8, 9, 9, 10, 10, 8]);
}

#[test]
fn a_lid_fades_from_state_to_state_and_leaves_one_at_its_exact_exit_time() {
    let closes = Transition { to: 1, needs_flag: Some(false), exit_time: None, seconds: 0.5 };
    let is_closed = Transition { to: 2, needs_flag: None, exit_time: Some(0.5625), seconds: 0.25 };
    let states = vec![state(0.0, 0.0, vec![closes]), state(2.0, 0.0, vec![is_closed]), state(0.0, 5.0, vec![])];
    let lid = node("Lid", None, true, vec![Part::Animator(Animator { states, starts_in: 0, flag: true })]);
    let mut stage = Stage::new(&PhysicsSettings::default());
    let tree = Tree { name: "Box".into(), nodes: vec![lid] };
    let mut level = Level::new(&mut stage, &tree, Luck::of(|_, [least, _]| least));
    let mut heights = |level: &mut Level, frames: usize| -> Vec<f32> {
        let mut height = |_| {
            level.update(&mut stage, Frame::of(SECONDS));
            level.tree.nodes[0].position[1]
        };
        (0..frames).map(&mut height).collect()
    };
    assert_eq!(heights(&mut level, 3), [0.0; 3], "it stays open while the flag is on");
    level.set_flag(0, false);
    let fade = [0.0, 0.25 * 0.25, 0.5 * 0.5, 0.75 * 0.75, 1.0];
    assert_eq!(heights(&mut level, 5), fade, "the fade begins with nothing of the next state");
    let last_fade = [0.75 * 1.25 + 0.25 * 5.0, 0.25 * 1.5 + 0.75 * 5.0, 5.0, 5.0];
    assert_eq!(heights(&mut level, 4), last_fade, "the next one is as old as the time since the exit");
}
