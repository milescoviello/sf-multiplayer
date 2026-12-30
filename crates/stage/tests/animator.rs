use sf_maps::animation::{Animator, AnimatorState, Clip, Moves, Stretch, Track, Transition};
use sf_maps::{Node, Part, PhysicsSettings, Tree};
use sf_stage::{Frame, Level, Luck, Stage};

const SECONDS: f32 = 0.125;

fn state(rises_by: f32, from: f32, transitions: Vec<Transition>) -> AnimatorState {
    let still = || vec![Stretch { from: f32::MIN, cubic: [0.0; 4] }];
    let height = vec![Stretch { from: 0.0, cubic: [0.0, 0.0, rises_by, from] }];
    let track = Track { node: 0, moves: Moves::Position, axes: [still(), height, still()] };
    AnimatorState { clip: Clip { seconds: 1.0, tracks: vec![track] }, transitions }
}

#[test]
fn a_lid_fades_from_state_to_state_and_leaves_one_at_its_exact_exit_time() {
    let closes = Transition { to: 1, needs_flag: Some(false), exit_time: None, seconds: 0.5 };
    let is_closed = Transition { to: 2, needs_flag: None, exit_time: Some(0.5625), seconds: 0.25 };
    let states = vec![state(0.0, 0.0, vec![closes]), state(2.0, 0.0, vec![is_closed]), state(0.0, 5.0, vec![])];
    let lid = Node {
        name: "Lid".into(),
        parent: None,
        active: true,
        layer: 0,
        position: [0.0; 3],
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [1.0; 3],
        parts: vec![Part::Animator(Animator { states, starts_in: 0, flag: true })],
        file_orders: vec![],
    };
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
