mod ground;

use std::collections::VecDeque;

use glam::{Vec2, Vec3};
use sf_characters::puppet::{SWORD, puppet};
use sf_characters::{Input, KILLING_BLOW, Limb, PushKind};
use sf_client::arena::Arena;
use sf_client::fight::Limbs;
use sf_client::net::Push;
use sf_client::place::Placed;
use sf_client::shots::Fired;
use sf_client::walls::Walls;
use sf_client::weapons::Thing;
use sf_maps::PhysicsSettings;

use crate::ground::floor;

const FRAME: f32 = 1.0 / 60.0;
const US: u8 = 0;

fn arena() -> Arena {
    let mut arena = Arena::new(puppet(), PhysicsSettings::default());
    let floor = floor(0.0);
    arena.enter(&Walls::of(&floor, &Placed::of(&floor)), None, true);
    arena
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
    let (mut original, mut copy) = (arena(), arena());
    original.play(US, Vec2::new(1.0, 0.0));
    let (mut on_the_way, mut behind, mut upright) = (VecDeque::new(), 0.0, 0);
    for frame in 0..900 {
        original.press(US, runs_to_and_fro(frame));
        original.step(FRAME, 1.0);
        let arrives = frame + delay + frame * 7 % jitter.max(1);
        on_the_way.push_back((arrives, original.tell(US).expect("our fighter"), (frame * 1000 / 60) as u16));
        while let Some((_, state, sent)) = on_the_way.pop_front_if(|(arrives, ..)| *arrives <= frame) {
            copy.hear(US, &state, Some(sent));
        }
        copy.step(FRAME, 1.0);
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
    let (mut original, mut copy) = (arena(), arena());
    original.play(US, Vec2::new(1.0, 0.0));
    original.arm(US, SWORD as u8);
    let tell = |original: &mut Arena, copy: &mut Arena, frames: u32| {
        for _ in 0..frames {
            original.press(US, Input { aim: [1.0, 0.0], ..Input::default() });
            original.step(FRAME, 1.0);
            copy.hear(US, &original.tell(US).expect("our fighter"), None);
            copy.step(FRAME, 1.0);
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
    let mut arena = arena();
    let state = |arena: &mut Arena| arena.tell(US).expect("a fighter");
    arena.play(1, Vec2::new(1.0, 5.0));
    let stands = arena.tell(1).expect("a fighter");
    arena.hear(US, &stands, None);
    for _ in 0..60 {
        arena.step(FRAME, 1.0);
    }
    let before = state(&mut arena).position[1];
    arena.push(US, &Push { limb: Limb::Torso, force: Vec2::new(0.0, 3000.0), kind: PushKind::Impulse });
    for _ in 0..10 {
        arena.step(FRAME, 1.0);
    }
    assert!(state(&mut arena).position[1] > before + 1.0);
    assert!(is_upright(&arena.fight().limbs(1).expect("limbs")));
    arena.hurt(1, KILLING_BLOW, US);
    for _ in 0..90 {
        arena.step(FRAME, 1.0);
    }
    assert!(!is_upright(&arena.fight().limbs(1).expect("limbs")));
    arena.leave(1);
    arena.step(FRAME, 1.0);
    assert!(arena.fight().limbs(1).is_none() && arena.fight().limbs(US).is_some());
}
