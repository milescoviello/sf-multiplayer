use std::collections::VecDeque;
use std::sync::Arc;

use glam::{Vec2, Vec3};
use sf_characters::puppet::SWORD;
use sf_characters::{Input, KILLING_BLOW, Limb, PushKind};
use sf_client::arena::Arena;
use sf_client::fight::Limbs;
use sf_client::net::Push;
use sf_client::shots::Fired;
use sf_client::weapons::Thing;
use sf_game::invented::files;
use sf_maps::draw::ShakingCamera;
use sf_maps::{Body, Node, Part, Tree};

const FRAME: f32 = 1.0 / 60.0;
const US: u8 = 0;

fn arena() -> Arena {
    Arena::new(Arc::new(files())).expect("a start scene")
}

fn original_and_copy() -> (Arena, Arena) {
    let (mut original, mut copy) = (arena(), arena());
    original.game.spawn_player(US.into(), true, false);
    copy.game.spawn_player(US.into(), false, false);
    (original, copy)
}

fn middle(limbs: &Limbs) -> Vec3 {
    limbs.iter().map(|limb| Vec3::from(limb.translation)).sum::<Vec3>() / limbs.len() as f32
}

fn is_upright(limbs: &Limbs) -> bool {
    limbs[Limb::Head as usize].translation.y > limbs[Limb::Hip as usize].translation.y + 0.4
}

fn runs_to_and_fro(frame: u32) -> Input {
    let way = if (frame / 90).is_multiple_of(2) { 1.0 } else { -1.0 };
    Input { movement: [way, 0.0], aim: [way, 0.0], jump_pressed: frame % 200 == 20, ..Input::default() }
}

fn farthest_behind(delay: u32, jitter: u32) -> f32 {
    let (mut original, mut copy) = original_and_copy();
    let (mut on_the_way, mut behind, mut upright) = (VecDeque::new(), 0.0, 0);
    for frame in 0..900 {
        original.step(FRAME, Some(runs_to_and_fro(frame)));
        let arrives = frame + delay + frame * 7 % jitter.max(1);
        on_the_way.push_back((arrives, original.tell(US).expect("our fighter")));
        while let Some((_, state)) = on_the_way.pop_front_if(|(arrives, _)| *arrives <= frame) {
            copy.hear(US, &state);
        }
        copy.step(FRAME, None);
        if let (120.., Some(one), Some(other)) = (frame, original.fight().limbs(US), copy.fight().limbs(US)) {
            behind = middle(&one).distance(middle(&other)).max(behind);
            upright += u32::from(is_upright(&other));
        }
    }
    assert!(upright > 600, "the copy stood in {upright} of 780 frames");
    behind
}

#[test]
fn a_copy_follows_its_original_at_every_ping() {
    for (delay, jitter, most) in [(1, 0, 1.0), (3, 2, 1.5), (9, 5, 3.0)] {
        let behind = farthest_behind(delay, jitter);
        assert!(behind < most, "{delay} frames late, up to {jitter} more: {behind} behind");
    }
}

#[test]
fn a_copy_holds_what_its_original_holds_until_it_lets_go() {
    let (mut original, mut copy) = original_and_copy();
    original.arm(US, SWORD as u8);
    let tell = |original: &mut Arena, copy: &mut Arena, frames: u32| {
        for _ in 0..frames {
            original.step(FRAME, Some(Input { aim: [1.0, 0.0], ..Input::default() }));
            copy.hear(US, &original.tell(US).expect("our fighter"));
            copy.step(FRAME, None);
        }
    };
    tell(&mut original, &mut copy, 60);
    let ((weapon, at), (seen, seen_at)) = original.fight().held(US).zip(copy.fight().held(US)).expect("both hold it");
    assert_eq!((weapon, seen), (SWORD as u8, SWORD as u8));
    assert!(at.translation.distance(seen_at.translation) < 0.5, "{} and {}", at.translation, seen_at.translation);
    let in_hand = |arena: &mut Arena| arena.fight().in_hands(&[]).next().expect("a weapon in the hand");
    copy.fire(US, SWORD as u8, Fired { from: Vec2::ZERO, toward: Vec2::Y, snake: None });
    let (ours, theirs) = (in_hand(&mut original), in_hand(&mut copy));
    assert_eq!((ours.thing, theirs.thing), (Thing::InHand(SWORD as u8), Thing::InHand(SWORD as u8)));
    assert_eq!((ours.flashes, theirs.flashes), (0, 1));
    assert_eq!((ours.root, ours.bodies), (at, vec![Some(at)]));
    original.throw(US);
    tell(&mut original, &mut copy, 5);
    assert!(original.fight().held(US).is_none() && copy.fight().held(US).is_none());
}

#[test]
fn a_push_moves_a_copy_and_the_dead_fall() {
    const OTHER: u8 = 1;
    let mut arena = arena();
    let steps = |arena: &mut Arena, frames: usize| (0..frames).for_each(|_| arena.step(FRAME, None));
    arena.game.spawn_player(OTHER.into(), true, false);
    arena.game.spawn_player_dummy(US.into());
    let stands = arena.tell(OTHER).expect("a fighter");
    arena.hear(US, &stands);
    steps(&mut arena, 60);
    let before = arena.tell(US).expect("a fighter").position[1];
    arena.push(US, &Push { limb: Limb::Torso, force: Vec2::new(0.0, 3000.0), kind: PushKind::Impulse });
    steps(&mut arena, 10);
    assert!(arena.tell(US).expect("a fighter").position[1] > before + 1.0);
    assert!(is_upright(&arena.fight().limbs(OTHER).expect("limbs")));
    arena.game.sync_client_health(OTHER.into(), KILLING_BLOW, US.into());
    assert!(!arena.listens(OTHER) && arena.is_active(OTHER), "the dead hear nothing");
    steps(&mut arena, 90);
    assert!(!is_upright(&arena.fight().limbs(OTHER).expect("limbs")));
    arena.game.remove_client(OTHER.into());
    steps(&mut arena, 1);
    assert!(arena.fight().limbs(OTHER).is_none() && arena.fight().limbs(US).is_some());
}

#[test]
fn a_kick_moves_the_view_along_it_and_a_ball_on_the_move_takes_less() {
    let body = Body {
        file_order: 0,
        mass: 1.0,
        drag: 0.0,
        angular_drag: 0.0,
        gravity: false,
        kinematic: false,
        is_smoothed: false,
        constraints: 0,
    };
    let node = Node {
        name: "Base".into(),
        parent: None,
        active: true,
        layer: 0,
        position: [0.0, 500.0, 0.0],
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [1.0; 3],
        parts: vec![Part::Body(body)],
        file_orders: vec![],
    };
    let base = Tree { name: "Base".into(), nodes: vec![node] };
    let stand = [0.0, 500.0, 0.0];
    let mut files = files();
    let start = files.pack.start.as_mut().expect("a start scene");
    start.camera = Some(ShakingCamera { base, camera: [0.0; 3], stand, multiplier: 2.0 });
    let step = files.pack.physics.step_seconds;
    let mut arena = Arena::new(Arc::new(files)).expect("a start scene");
    arena.step(step, None);
    let rests = arena.fight().shaken_by();
    let mut kick = || {
        arena.shake(Vec2::X);
        let before = arena.fight().shaken_by();
        arena.step(step, None);
        arena.fight().shaken_by() - before
    };
    let (first, second) = (kick(), kick());
    assert!(first.x == 0.0 && first.y > 0.0, "{first}");
    assert!(second.y > first.y && second.y < first.y * 1.5, "{second} after {first}");
    arena.shake(Vec2::Y);
    arena.step(step, None);
    assert!(arena.fight().shaken_by().x < rests.x, "what lies ahead along z is on the left of the screen");
}
