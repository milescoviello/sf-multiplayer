use sf_stage::AnyInputEvent;
use sf_unused_scripts::constrain_selection::ConstrainSelectionToChildren;
use sf_unused_scripts::extensions::{ByteFloat, RectTransform, fetch_component, merge};
use sf_unused_scripts::switches::{EnableIfAttacking, EnableParticlesByRaycast, EnableScriptIfActive};
use sf_unused_scripts::touches::{DestructibleObject, TeamHolder};

use crate::answers::{compare, list, yes};
use crate::bosses::word;

#[test]
fn a_script_runs_while_its_weapon_does() {
    compare("EnableScriptIfActive", |dice, told| {
        dice.roll(1_000_000);
        let mut script_enabled = true;
        for _ in 0..10 {
            EnableScriptIfActive { script_enabled: &mut script_enabled }.update(dice.chance());
            told.say(yes(script_enabled));
        }
    });
}

#[test]
fn any_button_or_key_counts_after_the_first_frames() {
    compare("AnyInputEvent", |dice, told| {
        dice.roll(1_000_000);
        let mut held = dice.some(0, 3, |_, _| false);
        let mut own = AnyInputEvent { any_input_event: vec![], frames: 0, enabled: true };
        for _ in 0..12 {
            let mut were_pressed = Vec::new();
            for is_held in &mut held {
                let is_down = dice.one_in(6);
                let was_held = std::mem::replace(is_held, is_down);
                were_pressed.push(is_down && !was_held);
            }
            let any_key = dice.one_in(8);
            if own.enabled && own.is_invoked(were_pressed.contains(&true) || any_key) {
                told.say("invoked");
            }
            told.say(yes(own.enabled));
        }
    });
}

#[test]
fn a_sign_shows_while_a_computer_player_attacks() {
    compare("EnableIfAttacking", |dice, told| {
        dice.roll(1_000_000);
        let mut obj_active = true;
        for _ in 0..10 {
            EnableIfAttacking { obj_active: &mut obj_active }.update(dice.chance());
            told.say(yes(obj_active));
        }
    });
}

#[test]
fn sparks_fly_where_a_ray_hits() {
    compare("EnableParticlesByRaycast", |dice, told| {
        dice.roll(1_000_000);
        let mut emits = dice.some(1, 3, |_, _| true);
        let mut own = EnableParticlesByRaycast::default();
        for _ in 0..12 {
            let has_hit = dice.chance();
            own.update(has_hit, !dice.one_in(3), &mut emits);
            told.say(format_args!("{} {}", yes(own.is_on), list(emits.iter().map(|on| yes(*on)))));
        }
    });
}

#[test]
fn folders_are_put_behind_each_other() {
    compare("DirectoryExtensions.Merge", |dice, told| {
        dice.roll(1_000_000);
        let one = dice.some(0, 3, |_, at| format!("a{at}"));
        let other = dice.some(0, 3, |_, at| format!("b{at}"));
        told.say(merge(one, other).join(" "));
    });
}

#[test]
fn a_panel_takes_a_new_size_around_its_pivot() {
    compare("ObjectExtensions.SetRectWidth", |dice, told| {
        dice.roll(1_000_000);
        let anchored_position = [dice.roll(33) as f32 - 16.0, dice.roll(33) as f32 / 3.0];
        let mut size = || [dice.roll(90) as f32 / 7.0, dice.roll(90) as f32 / 3.0];
        let (size_delta, new_size) = (size(), size());
        let mut own = RectTransform { anchored_position, size_delta, pivot: [0.5, 0.5] };
        own.set_rect_width(size_delta, new_size);
        told.say([own.anchored_position, own.size_delta].concat().into_iter().map(word).collect::<Vec<_>>().join(" "));
    });
}

#[test]
fn a_component_is_added_only_when_there_is_none() {
    compare("ObjectExtensions.FetchComponent", |dice, told| {
        dice.roll(1_000_000);
        let mut components = if dice.chance() { vec![1] } else { vec![] };
        let mut known = components.first().copied();
        for _ in 0..3 {
            let found: &mut i32 = fetch_component(&mut components);
            *found = 1;
            let found = Some(*found);
            told.say(format_args!("{} {} {}", yes(known.is_none()), yes(found == known), components.len()));
            known = found;
        }
    });
}

#[test]
fn a_number_is_kept_in_tenths_in_one_byte() {
    compare("ByteFloat", |dice, told| {
        let wide = (dice.roll(40_001) as f32 - 20_000.0) / 100.0;
        let narrow = (dice.roll(2_001) as f32 - 960.0) / 64.0;
        told.say(ByteFloat::new(dice.of(&[wide, narrow])).value);
    });
}

#[test]
fn what_is_selected_stays_inside_of_the_panel() {
    const OUTSIDE: usize = 2;
    compare("ConstrainSelectionToChildren", |dice, told| {
        dice.roll(1_000_000);
        let mut own = ConstrainSelectionToChildren::default();
        let mut selected = None;
        let name = |own: Option<usize>| own.map_or("nothing", |own| ["inside", "also inside", "outside"][own]);
        for _ in 0..20 {
            own.is_active = !dice.one_in(4);
            if dice.chance() {
                selected = dice.of(&[None, Some(0), Some(1), Some(OUTSIDE)]);
            }
            own.update(&mut selected, |own| own != OUTSIDE);
            told.say(name(selected));
            own.end_of_frame(&mut selected);
            told.say(name(selected));
        }
    });
}

#[test]
fn classes_start_with_the_values_of_the_game() {
    compare("Values.Started", |dice, told| {
        dice.roll(1_000_000);
        let ice = DestructibleObject::default();
        let flags = [ice.simple_destruction, ice.should_disable_all_rigid_bodies_on_init].map(yes).join(" ");
        told.say(format_args!("{} {flags}", word(ice.force_threshold)));
        told.say(TeamHolder::default().team);
    });
}
