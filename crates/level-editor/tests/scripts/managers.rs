use sf_incontrol::KeyCode;
use sf_level_editor::action::Action;
use sf_level_editor::interface_manager::InterfaceManager;
use sf_level_editor::level_editor_input_manager::LevelEditorInputManager;
use sf_level_editor::level_tools_handler::{LevelToolsHandler, ToolState};
use sf_level_editor::map_grid::MapGrid;
use sf_level_editor::map_size_handler::{DEFAULT_MAP_SIZE, MapSizeHandler};
use sf_level_editor::map_space::MapSpace;
use sf_level_editor::scene::{Hit, Scene, Thing};
use sf_level_editor::spike_rotate_from_normal::SpikeRotateFromNormal;
use sf_physics::math::{Vec3, vec3};

use crate::answers::{Answers, compare, yes};
use crate::dice::Dice;
use crate::stage::{Desk, Stage, bits, less, share, somewhere};

const HEARD: Action = Action::OnMapGridSnapChanged;

fn all_yes(all: &[bool]) -> String {
    all.iter().map(|own| yes(*own)).collect::<Vec<_>>().join(" ")
}

#[test]
fn a_map_is_mirrored_as_in_the_game() {
    compare("LevelEditor.MapSpace", |dice, answers| {
        let own = MapSpace::new(somewhere(dice), somewhere(dice));
        let (from, to) = (somewhere(dice), somewhere(dice));
        let [left, mirrored] = [own.bot_left(), own.get_mirrored_position(from)].map(|at| bits(at.to_array()));
        let sides = yes(own.is_on_different_sides(from, to));
        answers.say(format_args!("{left} {sides} {mirrored} {}", bits([own.get_distance_to_middle(to)])));
        answers.say(format_args!("{} {}", bits([own.get_length_in_x()]), bits([own.get_length_in_y()])));
    });
}

#[test]
fn the_grid_of_the_editor_is_that_of_the_game() {
    compare("LevelEditor.MapGrid", |dice, answers| {
        let mut stage = Stage::start(dice);
        let mut below = |most| less(-share(dice, most), 1.0);
        let (y, z) = (below(9.0), below(20.0));
        let (top, right) = (share(dice, 9.0), share(dice, 20.0));
        let space = MapSpace::new(vec3(0.0, y, z), vec3(0.0, top, right));
        let mut own = MapGrid::new(&space, 1 + dice.roll(7) as i32, &mut stage);
        (0..dice.roll(3)).for_each(|_| own.add_on_snap_changed_action(HEARD));
        own.grid_positions.iter().for_each(|at| answers.say(bits(*at)));
        for _ in 0..6 {
            let heard = match (dice.chance(), dice.chance()) {
                (true, on) => own.show_or_hide(on, &mut stage),
                (false, true) => own.show(&mut stage),
                (false, false) => own.hide(&mut stage),
            };
            answers.say(format_args!("{} {} {}", yes(own.using_grid(&stage)), own.snap_x, own.snap_y));
            answers.say(format_args!("heard {}", heard.len()));
        }
        stage.tell_the_scene(answers);
    });
}

fn use_a_tool(own: &mut LevelToolsHandler, dice: &mut Dice, stage: &mut Stage, answers: &mut Answers) -> usize {
    match dice.roll(9) {
        0 => own.add_on_mirror_action(HEARD),
        1 => own.add_on_snap_action(HEARD),
        2 => own.add_on_tool_action(Action::OnToolChanged),
        3 if dice.one_in(4) => own.clear_actions(),
        4 if dice.one_in(4) => own.destruct(),
        3 | 4 => {}
        5 => {
            let new = [ToolState::Placing, ToolState::Dragging, ToolState::WeaponPlacing][dice.roll(3) as usize];
            for (_, before) in own.set_new_tool_state(new, stage) {
                answers.say(format_args!("before {before:?}"));
            }
        }
        6 => return own.set_new_mirror_state(dice.chance(), stage).len(),
        7 => own.set_new_mirror_rotation_state(dice.chance()),
        _ => return own.set_new_snap_state(dice.chance(), stage).len(),
    }
    0
}

#[test]
fn tools_change_as_in_the_game() {
    compare("LevelEditor.LevelToolsHandler", |dice, answers| {
        let mut stage = Stage::start(dice);
        let mut own = LevelToolsHandler::default();
        for _ in 0..20 {
            let heard = use_a_tool(&mut own, dice, &mut stage, answers);
            stage.tell(answers);
            let states = all_yes(&[own.is_mirroring(), own.is_mirroring_rotation(), own.is_snapping()]);
            answers.say(format_args!("{:?} {states}", own.current_tool_state()));
            answers.say(format_args!("heard {heard}"));
        }
    });
}

fn press(dice: &mut Dice) -> Desk {
    let mut desk = Desk::default();
    for key in [KeyCode::Space, KeyCode::Escape, KeyCode::F, KeyCode::R] {
        if dice.chance() {
            desk.pressed.push(key);
        }
    }
    for button in 0..2 {
        desk.buttons.iter_mut().for_each(|state| state[button] = dice.chance());
    }
    desk
}

#[test]
fn keys_of_the_editor_answer_as_in_the_game() {
    compare("LevelEditor.LevelEditorInputManager", |dice, answers| {
        let _ = Stage::start(dice);
        let mut own = LevelEditorInputManager::default();
        for _ in 0..12 {
            let heard = match dice.roll(5) {
                0 => {
                    own.add_on_input_state_changed_action(Action::OnInputStateChanged);
                    vec![]
                }
                1 => {
                    if dice.one_in(3) {
                        own.destruct();
                    }
                    vec![]
                }
                2 => own.set_new_input_state(dice.chance(), dice.chance()),
                3 => own.set_new_keyboard_input_state(dice.chance()),
                _ => own.set_new_mouse_input_state(dice.chance()),
            };
            let can = all_yes(&[own.can_use_mouse(), own.can_use_keyboard()]);
            for _ in heard {
                answers.say(format_args!("changed {can}"));
            }
            let desk = press(dice);
            let did = [
                own.did_press_space(&desk),
                LevelEditorInputManager::did_press_escape(&desk),
                own.did_press_flip(&desk),
                own.did_press_rotate(&desk),
                own.did_released_mouse(&desk),
                own.is_holding_place(&desk),
                own.did_click_place(&desk),
                own.did_click_delete(&desk),
                own.is_holding_delete(&desk),
            ];
            answers.say(format_args!("{can} {}", all_yes(&did)));
        }
    });
}

#[test]
fn the_mouse_leaves_the_editor_as_in_the_game() {
    compare("LevelEditor.InterfaceManager", |dice, answers| {
        let mut stage = Stage::start(dice);
        let parent = stage.create("menus");
        let own = InterfaceManager::awake(parent, &mut stage);
        answers.say(bits([stage.time_scale]));
        for _ in 0..6 {
            let mouse = vec3(less(share(dice, 2000.0), 400.0), less(share(dice, 1200.0), 300.0), 0.0);
            let desk = Desk { mouse, ..Desk::default() };
            if dice.chance() {
                own.hide_all_ui(&mut stage);
            } else {
                own.show_all_ui(&mut stage);
            }
            let outside = InterfaceManager::is_outside_of_editor_area(&desk, &stage);
            answers.say(all_yes(&[outside, stage.is_on(parent)]));
        }
    });
}

#[test]
fn the_size_of_a_map_springs_as_in_the_game() {
    compare("LevelEditor.MapSizeHandler", |dice, answers| {
        let mut stage = Stage::start(dice);
        let any_size = |dice: &mut Dice| less(share(dice, 10.0), -5.0);
        let size = if dice.chance() { DEFAULT_MAP_SIZE } else { any_size(dice) };
        let mut own = MapSizeHandler::new(size, stage.create("frame"));
        let skies = dice.some(0, 3, |_, _| stage.create("sky"));
        stage.start_scales = skies.iter().map(|sky| (*sky, somewhere(dice))).collect();
        own.start();
        for _ in 0..25 {
            let is_play_testing = dice.one_in(6);
            let mut desk = Desk::default();
            if dice.one_in(6) {
                desk.pressed.push(KeyCode::H);
            }
            desk.wheel = if dice.one_in(3) { less(share(dice, 1.0), 0.5) } else { 0.0 };
            if dice.one_in(9) {
                own.load_size(any_size(dice), &mut stage);
            }
            own.update(is_play_testing, &desk, &mut stage);
            own.fixed_update(&mut stage);
            let scale = |own| bits(stage.local_scale(own).to_array());
            let scales: Vec<_> = skies.iter().map(|sky| scale(*sky)).collect();
            let (size, share, frame) = (bits([own.map_size]), bits([own.get_map_scale()]), scale(own.map_size_frame));
            answers.say(format_args!("{size} {share} {frame} {}", scales.join(" ")));
        }
    });
}

fn a_hit(around: &[Option<Thing>], dice: &mut Dice) -> Option<Hit> {
    let thing = dice.of(around);
    let distance = share(dice, 4.0);
    thing.map(|thing| Hit { thing, point: Vec3::ZERO, distance })
}

#[test]
fn a_spike_turns_away_from_the_wall_as_in_the_game() {
    compare("LevelEditor.SpikeRotateFromNormal", |dice, answers| {
        let mut stage = Stage::start(dice);
        let spike = stage.with("Spike", &["SpikeRotateFromNormal"]);
        let position: Vec3 = somewhere(dice);
        stage.set_position(spike, position);
        let [block, other, root] = ["Block", "other SPIKE", "Spike"].map(|name| stage.create(name));
        let around = [None, Some(block), Some(other), Some(stage.inside(root, "tip", &[]))];
        let (mut own, mut is_used) = (SpikeRotateFromNormal::default(), false);
        for _ in 0..5 {
            if dice.chance() {
                own.begin();
                is_used = true;
            }
            if is_used {
                *stage.rays.borrow_mut() = Some((0..4).map(|_| a_hit(&around, dice)).collect());
            }
            own.update(spike, &mut stage);
            stage.looked.borrow_mut().drain(..).for_each(|look| answers.say(look));
            stage.tell(answers);
            let turned = stage.local_rotation(spike);
            answers.say(bits([turned.x, turned.y, turned.z, turned.w]));
        }
        SpikeRotateFromNormal::exit(spike, &mut stage);
        stage.tell(answers);
    });
}
