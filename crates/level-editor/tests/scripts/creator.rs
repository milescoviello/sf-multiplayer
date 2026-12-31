use sf_incontrol::KeyCode;
use sf_level_editor::action::Action;
use sf_level_editor::editor_tools_ui::EditorToolsUI;
use sf_level_editor::error::EditorError;
use sf_level_editor::frame::{Frame, Managers};
use sf_level_editor::level_creator::{
    Gizmo, GizmoColor, LevelCreator, SnapAxis, SnapCorner, SnapFace, SnapMask, SnapPosition, Vector2Pair,
};
use sf_level_editor::level_editor_input_manager::LevelEditorInputManager;
use sf_level_editor::level_tools_handler::LevelToolsHandler;
use sf_level_editor::scene::{BoxCollider, Scene, Thing};
use sf_physics::math::{Vec3, vec3};

use crate::answers::{Answers, compare, list, yes};
use crate::dice::Dice;
use crate::levels::{KNOWN, managers, prefab, tell_the_level};
use crate::stage::{Animation, Desk, Stage, bits, less, share, somewhere};

struct Editor {
    stage: Stage,
    managers: Managers,
    creator: LevelCreator,
    points: Vec<Thing>,
    desk: Desk,
    drags_blocks: bool,
    heard: Vec<&'static str>,
}

fn named(action: Action) -> &'static str {
    match action {
        Action::PlayDragSound => "drag",
        Action::PlayPlaceSound => "place",
        Action::PlayRemoveSound => "remove",
        Action::PlayChangeToggleSound => "toggle",
        Action::SetHasBeenTouched => "added",
        other => panic!("{other:?} is heard by the creator"),
    }
}

fn build_the_map(stage: &mut Stage, dice: &mut Dice) -> (Thing, Vec<Thing>) {
    if !dice.one_in(4) {
        let wall = stage.with("Wall", &["BoxCollider"]);
        stage.set_position(wall, vec3(5.0, 0.0, 0.0));
        stage.set_collider(wall, Some(BoxCollider { center: Vec3::ZERO, size: vec3(1.0, 100.0, 100.0) }));
    }
    let map = stage.create("Map");
    let points = ["1", "2", "3", "4"].map(|name| stage.inside(map, name, &["CodeAnimation", "BoxCollider"]));
    for point in points {
        stage.set_position(point, somewhere(dice));
    }
    (map, points.to_vec())
}

pub struct Workshop {
    pub stage: Stage,
    pub managers: Managers,
    pub windows: [Thing; 2],
    pub size_x: i32,
    pub map: Thing,
    pub points: Vec<Thing>,
    pub creator: Thing,
}

impl Workshop {
    pub fn build(mut stage: Stage, dice: &mut Dice) -> Self {
        let named = |index: usize| (if index == 0 { "GROUND" } else { KNOWN[index].0 }, KNOWN[index].1);
        let placeable = [0, 1, 2, 3, 4, 6].map(named).map(|(name, kinds)| prefab(&mut stage, dice, name, kinds));
        let gun = ["WeaponPickUp", "Rigidbody", "BoxCollider"];
        stage.weapons = dice.some(1, 3, |dice, index| prefab(&mut stage, dice, &format!("Gun{index}"), &gun));
        let (resources, levels) = managers(&mut stage, dice, placeable.to_vec());
        let (map, points) = build_the_map(&mut stage, dice);
        stage.with("eye", &["Camera"]);
        stage.with("interface", &["InterfaceManager"]);
        stage.with("tools", &["EditorToolsUI"]);
        let [mirror, snap, mirror_rotation, audio] = [(); 4].map(|()| dice.chance());
        let mut tools_ui = EditorToolsUI { mirror, snap, mirror_rotation, audio, ..EditorToolsUI::default() };
        tools_ui.awake();
        let managers = Managers {
            levels,
            resources,
            tools: LevelToolsHandler::default(),
            inputs: LevelEditorInputManager::default(),
            tools_ui,
            current_selected_weapon: 0,
            is_dialouge_panel_open: false,
        };
        let creator = stage.with("creator", &["LevelCreator"]);
        let size_x = 1 + dice.roll(4) as i32;
        let window = stage.with("DragWindow", &["MeshRenderer"]);
        stage.set_active(window, false);
        let windows = [window, LevelCreator::awake(window, &mut stage)];
        Self { stage, managers, windows, size_x, map, points, creator }
    }
}

pub fn press(desk: &mut Desk, drags_blocks: bool, dice: &mut Dice) {
    let near = |from: f32, dice: &mut Dice| (f64::from(from) + (f64::from(share(dice, 60.0)) - 30.0)) as f32;
    let mut mouse = desk.mouse;
    let [jumps_in, changes_in] = if drags_blocks { [6, 5] } else { [3, 3] };
    if dice.one_in(jumps_in) {
        mouse = vec3(less(share(dice, 1400.0), 40.0), less(share(dice, 800.0), 20.0), 0.0);
    } else if dice.chance() {
        mouse = vec3(near(mouse.x, dice), near(mouse.y, dice), 0.0);
    }
    let changes = dice.one_in(changes_in);
    let before = desk.buttons[0][0];
    let holds_right = dice.one_in(9);
    let buttons = [[before != changes, holds_right], [changes && !before, false], [changes && before, false]];
    let mut pressed =
        |keys: &[KeyCode], sides| -> Vec<KeyCode> { keys.iter().copied().filter(|_| dice.one_in(sides)).collect() };
    let mut down = pressed(&[KeyCode::R, KeyCode::F], 8);
    down.extend(pressed(&[KeyCode::M, KeyCode::S, KeyCode::I, KeyCode::X, KeyCode::D, KeyCode::Escape], 16));
    let held = pressed(&[KeyCode::LeftShift, KeyCode::RightShift, KeyCode::LeftControl, KeyCode::X], 6);
    *desk = Desk { held, pressed: down, buttons, mouse, wheel: 0.0 };
}

impl Editor {
    fn start(dice: &mut Dice, answers: &mut Answers) -> Self {
        let stage = Stage::start(dice);
        let Workshop { mut stage, mut managers, windows, size_x, map, points, .. } = Workshop::build(stage, dice);
        managers.levels.add_on_object_added_action(Action::SetHasBeenTouched);
        let desk = Desk { mouse: vec3(640.0, 360.0, 0.0), ..Desk::default() };
        let creator = LevelCreator::start(
            windows,
            size_x,
            map,
            &mut Frame { managers: &mut managers, input: &desk, scene: &mut stage, outside: &mut |_, _| {} },
        );
        let mut creator = creator.expect("the map has all of its spawn points");
        stage.tell(answers);
        creator.add_on_drag_action(Action::PlayDragSound);
        creator.add_on_place_action(Action::PlayPlaceSound);
        creator.add_on_remove_action(Action::PlayRemoveSound);
        creator.add_on_toggle_changed_action(Action::PlayChangeToggleSound);
        if !dice.one_in(10) {
            creator.init();
        }
        Self { stage, managers, creator, points, desk, drags_blocks: false, heard: vec![] }
    }

    fn begin_to_drag(&mut self, dice: &mut Dice) -> Result<(), EditorError> {
        let outside = &mut |action, _: &mut Stage| self.heard.push(named(action));
        let frame = &mut Frame { managers: &mut self.managers, input: &self.desk, scene: &mut self.stage, outside };
        self.creator.set_selected_game_object_from_ui("ground", frame)?;
        if !frame.managers.tools_ui.snap {
            EditorToolsUI::toggle_snap(&mut self.creator, frame)?;
        }
        if dice.chance() { EditorToolsUI::toggle_mirror(&mut self.creator, frame) } else { Ok(()) }
    }

    fn happen(&mut self, dice: &mut Dice) -> Result<(), EditorError> {
        let Self { stage, managers, creator, desk, heard, .. } = self;
        let outside = &mut |action, _: &mut Stage| heard.push(named(action));
        let frame = &mut Frame { managers, input: desk, scene: stage, outside };
        match dice.roll(30) {
            0..=5 => {
                let name = if dice.one_in(9) {
                    "nothing known".to_owned()
                } else {
                    frame.scene.name(dice.of(&frame.managers.resources.placeable_objects)).to_lowercase()
                };
                creator.set_selected_game_object_from_ui(&name, frame)
            }
            6 => creator.show_grid(dice.chance(), frame),
            7 | 8 => {
                let known = frame.scene.weapons.len() as u32 + u32::from(dice.one_in(8));
                frame.managers.current_selected_weapon = dice.roll(known) as i32;
                creator.on_weapon_brush_changed(frame)
            }
            9 => {
                creator.on_play_test_started(frame.scene);
                Ok(())
            }
            10 => {
                creator.on_play_test_ended(frame);
                Ok(())
            }
            11 => {
                frame.managers.is_dialouge_panel_open = dice.one_in(3);
                Ok(())
            }
            12 => {
                let (mouse, keyboard) = (!dice.one_in(4), !dice.one_in(4));
                let actions = frame.managers.inputs.set_new_input_state(mouse, keyboard);
                creator.hear(actions, frame)
            }
            13 if dice.chance() => {
                let actions = frame.managers.levels.clear_level(None, frame.scene);
                creator.hear(actions, frame)
            }
            14 => EditorToolsUI::toggle_mirror(creator, frame),
            15 => EditorToolsUI::toggle_snap(creator, frame),
            16 => EditorToolsUI::toggle_mirror_rotation(creator, frame),
            17 => {
                let own = &mut frame.managers.tools_ui;
                own.audio = !own.audio;
                EditorToolsUI::on_audio_value_changed(own.audio, frame.scene);
                Ok(())
            }
            18 => {
                self.points.iter().for_each(|point| frame.scene.animation(*point).is_playing = false);
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn step(&mut self, dice: &mut Dice, answers: &mut Answers) {
        let happened = if !self.drags_blocks || dice.one_in(8) { self.happen(dice) } else { Ok(()) };
        self.stage.tell(answers);
        if happened.is_err() {
            answers.ask("happens", None);
        }
        press(&mut self.desk, self.drags_blocks, dice);
        let outside = &mut |action, _: &mut Stage| self.heard.push(named(action));
        let frame = &mut Frame { managers: &mut self.managers, input: &self.desk, scene: &mut self.stage, outside };
        let updated = self.creator.update(frame);
        frame.scene.tell(answers);
        if updated.is_err() {
            answers.ask("update", None);
        }
        self.creator.run_the_coroutines(frame);
        self.stage.tell(answers);
        self.stage.end_the_frame();
        answers.say(std::mem::take(&mut self.heard).join(" "));
        self.tell(dice, answers);
        tell_the_level(&self.managers.levels, &self.stage, answers);
        self.stage.tell_the_scene(answers);
    }

    fn tell(&mut self, dice: &mut Dice, answers: &mut Answers) {
        let color = |color| match color {
            GizmoColor::Red => bits([1.0, 0.0, 0.0, 1.0]),
            GizmoColor::Green => bits([0.0, 1.0, 0.0, 1.0]),
            GizmoColor::Blue => bits([0.0, 0.0, 1.0, 1.0]),
        };
        for gizmo in self.creator.on_draw_gizmos(!dice.one_in(10)) {
            match gizmo {
                Gizmo::Sphere { at, radius, color: own } => {
                    answers.say(format_args!("sphere {} {} {}", color(own), bits(at.to_array()), bits([radius])));
                }
                Gizmo::Line { from, to, color: own } => {
                    let [from, to] = [from, to].map(|at| bits(at.to_array()));
                    answers.say(format_args!("line {} {from} {to}", color(own)));
                }
            }
        }
        let at = vec3(share(dice, 1280.0), share(dice, 720.0), 0.0);
        let hit = LevelCreator::cast_raycast_from_screen_pos(at, &self.stage);
        let thing = hit.map(|hit| format!("{} {}", self.stage.name(hit.thing), bits(hit.point.to_array())));
        answers.say(format_args!("looks {}", thing.as_deref().unwrap_or("nothing")));
        let Managers { tools, tools_ui: ui, current_selected_weapon: weapon, .. } = &self.managers;
        let states = [tools.is_mirroring(), tools.is_mirroring_rotation(), tools.is_snapping()].map(yes).join(" ");
        let shows = yes(self.creator.get_grid_visibility());
        answers.say(format_args!("{shows} {weapon} {:?} {states}", tools.current_tool_state()));
        let toggles = list([ui.mirror, ui.snap, ui.mirror_rotation, ui.audio].map(yes));
        answers.say(format_args!("{toggles} {}", yes(ui.mirror_rotation_is_interactable)));
        for point in &self.points {
            let Animation { is_playing, is_looping } = *self.stage.animation(*point);
            answers.say(format_args!("{} {}", yes(is_playing), yes(is_looping)));
        }
    }
}

#[test]
fn a_level_is_made_with_the_mouse_as_in_the_game() {
    compare("LevelEditor.LevelCreator", |dice, answers| {
        let mut own = Editor::start(dice, answers);
        own.drags_blocks = dice.chance();
        if own.drags_blocks {
            own.begin_to_drag(dice).expect("the first object is a block");
            own.stage.tell(answers);
        }
        for _ in 0..30 {
            own.step(dice, answers);
        }
        own.creator.destruct(&mut own.managers);
    });
}

#[test]
fn a_position_snaps_and_breaks_loose_as_in_the_game() {
    compare("LevelEditor.SnapPosition", |dice, answers| {
        let mut flat = || [share(dice, 9.0), share(dice, 9.0)];
        let face = Vector2Pair { vec_a: flat(), vec_b: flat() };
        let axis = dice.of(&[SnapAxis::Both, SnapAxis::XAxis, SnapAxis::YAxis]);
        let mask = dice.of(&[SnapMask::None, SnapMask::Drag, SnapMask::Corner]);
        let at = somewhere(dice);
        let mut own = match dice.roll(3) {
            0 => SnapPosition::new(at),
            1 => SnapPosition::with_axis(at, axis),
            _ => SnapPosition::on_face(face, at, axis),
        };
        for _ in 0..4 {
            if dice.chance() {
                own.set_new_diff(somewhere(dice));
            }
            if dice.one_in(3) {
                own.set_new_point(somewhere(dice));
            }
            match own.has_reached_threshold(somewhere(dice), share(dice, 9.0)) {
                Ok(reaches) => answers.say(yes(reaches)),
                Err(_) => answers.ask("reaches", None),
            }
            answers.say(format_args!("{} {:?} {:?}", bits(own.point.to_array()), own.axis, own.kind));
        }
        let (corner, side) = (SnapCorner { point: face.vec_a, mask }, SnapFace { face, mask });
        let [x, y] = corner.point;
        let [a, b] = [side.face.vec_a, side.face.vec_b].map(bits);
        let point = bits(corner.point);
        answers.say(format_args!("{} {} {point} {:?} {a} {b} {:?}", bits([x]), bits([y]), corner.mask, side.mask));
    });
}
