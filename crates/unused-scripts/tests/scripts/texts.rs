use sf_maps::Curve;
use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::unity::stored_rotation;
use sf_unused_scripts::text_examples::benchmark01::Benchmark01;
use sf_unused_scripts::text_examples::benchmark01_ugui::Benchmark01Ugui;
use sf_unused_scripts::text_examples::chat_controller::{ChatController, Clock};
use sf_unused_scripts::text_examples::env_map_animator::EnvMapAnimator;
use sf_unused_scripts::text_examples::example_script_01::ExampleScript01;
use sf_unused_scripts::text_examples::floating_text::{Text, TextMeshProFloatingText};
use sf_unused_scripts::text_examples::frame_rate_counter::{
    Camera, FpsCounterAnchorPositions, FrameRateCounter, UiFrameRateCounter,
};
use sf_unused_scripts::text_examples::instruction_overlay::InstructionOverlay;
use sf_unused_scripts::text_examples::matrix::Matrix;
use sf_unused_scripts::text_examples::object_spin::{MotionType, ObjectSpin};
use sf_unused_scripts::text_examples::place::Place;
use sf_unused_scripts::text_examples::shader_prop_animator::ShaderPropAnimator;
use sf_unused_scripts::text_examples::simple_script::SimpleScript;
use sf_unused_scripts::text_examples::spawners::{Benchmark02, Benchmark03, Benchmark04, Spawned, TextMeshSpawner};
use sf_unused_scripts::text_examples::tele_type::TeleType;
use sf_unused_scripts::text_examples::text_console_simulator::{RevealWords, TextConsoleSimulator};
use sf_unused_scripts::text_examples::text_event_check::{Selection, TextEventCheck};

use crate::answers::{Answers, compare, yes};
use crate::dice::Dice;
use crate::letters::steps;
use crate::library::{
    Library, Stage, a_font, a_label, at, lay_out, name_of_the_anchor, number, numbers, or_nothing, spot, tell_any,
    tell_the_old_text, tell_the_text, tell_the_wait, turn,
};

const NO_TURN: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

#[test]
fn letters_are_typed_and_revealed_as_in_the_game() {
    compare("TMPro.Examples.TeleType", |dice, answers| {
        Stage::begin(dice);
        let (mut label, mut own) = (a_label(), TeleType::default());
        TeleType::awake(&mut label);
        tell_the_text(answers, &label);
        let wait = own.start(&mut label, &mut Library(dice));
        tell_the_wait(answers, Some(wait));
        for _ in 0..40 {
            answers.say(format_args!("{} {}", label.shown(), label.max_visible_characters));
            let wait = own.go_on(&mut label);
            tell_the_wait(answers, Some(wait));
        }
    });
    compare("TMPro.Examples.TextConsoleSimulator", reveal);
}

fn reveal(dice: &mut Dice, answers: &mut Answers) {
    Stage::begin(dice);
    let (mut label, mut own) = (a_label(), TextConsoleSimulator::default());
    if dice.chance() {
        own.on_enable();
    }
    let mut words = None;
    let mut wait = if dice.chance() {
        Some(own.start(&mut label, &mut Library(dice)))
    } else {
        words.insert(RevealWords::begin(&mut label, &mut Library(dice))).reveal_words(&mut label)
    };
    tell_the_wait(answers, wait);
    for _ in 0..40 {
        answers.say(label.max_visible_characters);
        if dice.one_in(6) {
            lay_out(dice, &mut label);
            if own.listens() {
                own.on_text_changed();
            }
        }
        if dice.one_in(9) {
            if own.listens() {
                own.on_disable();
            } else {
                own.on_enable();
            }
        }
        wait = match &mut words {
            Some(words) => words.reveal_words(&mut label),
            None => Some(own.reveal_characters(&mut label)),
        };
        tell_the_wait(answers, wait);
        if wait.is_none() {
            break;
        }
    }
}

fn pace(dice: &mut Dice) -> f32 {
    dice.of(&[1.0 / 60.0, 0.02, 0.1, 0.3])
}

pub fn stand(dice: &mut Dice) -> Place {
    let position = spot(dice);
    let [x, y, z] = [(); 3].map(|()| dice.roll(4) as f32 / 7.0);
    Place { position, rotation: stored_rotation(Quat { x, y, z, w: 1.0 }) }
}

#[test]
fn things_spin_and_shine_as_in_the_game() {
    compare("TMPro.Examples.ObjectSpin", |dice, answers| {
        let mut stage = Stage::begin(dice);
        let mut own = ObjectSpin::default();
        own.spin_speed = dice.of(&[5.0, 0.0, -33.3]);
        own.rotation_range = dice.of(&[15, 0, 90]);
        own.motion = dice.of(&[MotionType::Rotation, MotionType::BackAndForth, MotionType::Translation]);
        let mut place = stand(dice);
        let light = dice.chance().then(|| [300, 256, 256, 256].map(|most| dice.roll(most) as f32 / 255.0));
        own.awake(&place, light, &stage);
        answers.say(own.light_color().iter().fold("x".to_owned(), |text, part| format!("{text}{part:02x}")));
        for _ in 0..12 {
            stage.begin_a_frame(pace(dice), 0.0);
            own.update(&mut place, &stage);
            let before = at(own.previous_position());
            answers.say(format_args!("{} {} {before} {}", at(place.position), turn(place.rotation), own.frames()));
        }
    });
    compare("TMPro.Examples.ShaderPropAnimator", |dice, answers| {
        let mut stage = Stage::begin(dice);
        let curve: Curve = steps(dice);
        let mut own = ShaderPropAnimator { glow_curve: curve, frame: 0.0 };
        let mut glow = 0.0;
        let wait = own.start(&mut glow, &mut stage);
        tell_the_wait(answers, Some(wait));
        for _ in 0..12 {
            answers.say(format_args!("{} {}", number(glow), number(own.frame)));
            stage.begin_a_frame(pace(dice), 0.0);
            let wait = own.animate_properties(&mut glow, &mut stage);
            tell_the_wait(answers, Some(wait));
        }
    });
    compare("EnvMapAnimator", |dice, answers| {
        let mut stage = Stage::begin(dice);
        let own = EnvMapAnimator { rotation_speeds: spot(dice) };
        let mut around = Matrix::default();
        let wait = own.go_on(&mut around, &stage);
        tell_the_wait(answers, Some(wait));
        for _ in 0..8 {
            answers.say(numbers(around.columns().into_iter().flatten()));
            stage.begin_a_frame(pace(dice), 0.0);
            let wait = own.go_on(&mut around, &stage);
            tell_the_wait(answers, Some(wait));
        }
    });
}

#[test]
fn numbers_are_counted_and_measured_as_in_the_game() {
    compare("TMPro.Examples.SimpleScript", |dice, answers| {
        let mut stage = Stage::begin(dice);
        let mut own = SimpleScript::default();
        own.start(&stage);
        tell_the_text(answers, &own.label);
        for _ in 0..20 {
            stage.begin_a_frame(dice.of(&[0.0, 1.0 / 60.0, 0.3, 77.77, 450.0]), 0.0);
            own.update(&stage);
            answers.say(own.label.shown());
        }
    });
    compare("TMPro.Examples.Benchmark01", measure);
    compare("TMPro.Examples.TMP_ExampleScript_01", |dice, answers| {
        let stage = Stage::begin(dice);
        dice.chance();
        let is_static = dice.one_in(3);
        let there = dice.chance().then(|| {
            let mut label = a_label();
            label.extra_padding = true;
            label
        });
        let mut own = ExampleScript01::awake(is_static, there, &mut Library(dice), &stage);
        own.count = dice.of(&[0, 990, 123_456, i32::MAX - 3]);
        for _ in 0..12 {
            tell_the_text(answers, &own.label);
            own.update();
        }
    });
}

fn measure(dice: &mut Dice, answers: &mut Answers) {
    let mut stage = Stage::begin(dice);
    let benchmark_type = dice.roll(3) as i32;
    let tm_pro_font = dice.chance().then(|| a_font("own"));
    let text_mesh_font = dice.chance().then(|| a_font("old"));
    for path in [
        "Fonts/ARIAL",
        "Fonts & Materials/LiberationSans SDF - Drop Shadow",
        "Fonts & Materials/LiberationSans SDF - BEVEL",
    ] {
        if dice.one_in(5) {
            stage.missing.insert(path.to_owned());
        }
    }
    if dice.chance() {
        let mut own = Benchmark01Ugui::default();
        (own.benchmark_type, own.tm_pro_font, own.text_mesh_font) = (benchmark_type, tm_pro_font, text_mesh_font);
        let mut wait = own.start(&stage);
        tell_the_wait(answers, wait);
        for frame in 0..1100 {
            own.index = if frame == 1050 { 999_991 } else { own.index };
            if wait.is_none() {
                break;
            }
            if let Some(label) = &own.label {
                tell_the_text(answers, label);
            }
            if let Some(text) = &own.text {
                let font = or_nothing(text.font.as_ref().map(|font| &font.name));
                answers.say(format_args!(
                    "{} {font} {} {}",
                    text.text,
                    text.font_size,
                    name_of_the_anchor(text.anchor)
                ));
            }
            wait = own.go_on();
            tell_the_wait(answers, wait);
        }
        return;
    }
    let mut own = Benchmark01::default();
    (own.benchmark_type, own.tm_pro_font, own.text_mesh_font) = (benchmark_type, tm_pro_font, text_mesh_font);
    let mut wait = own.start(&stage);
    tell_the_wait(answers, wait);
    for frame in 0..1100 {
        own.index = if frame == 1050 { 999_991 } else { own.index };
        if wait.is_none() {
            break;
        }
        if let Some(label) = &own.label {
            tell_the_text(answers, label);
        }
        if let Some(text) = &own.text_mesh {
            tell_the_old_text(answers, text);
        }
        wait = own.go_on();
        tell_the_wait(answers, wait);
    }
}

#[test]
fn texts_come_into_the_scene_as_in_the_game() {
    compare("TMPro.Examples.Spawners", spawn);
    compare("TMPro.Examples.TextMeshProFloatingText", float);
}

fn spawn(dice: &mut Dice, answers: &mut Answers) {
    let mut stage = Stage::begin(dice);
    if dice.one_in(4) {
        stage.missing.insert("Fonts/ARIAL".to_owned());
    }
    let the_font = (!dice.one_in(4)).then(|| a_font("the font"));
    let place = spot(dice);
    let screen = [dice.of(&[1920, 1366, 333]), dice.of(&[1080, 767, 41])];
    let (spawn_type, number_of_npc) = (dice.roll(4) as i32, dice.roll(4) as i32);
    let mut tall = 0.0;
    let spawned = match dice.roll(4) {
        0 => Benchmark02 { spawn_type, number_of_npc }.start(&mut stage),
        1 => Benchmark03 { spawn_type, number_of_npc, the_font }.start(&stage),
        2 => {
            let own = Benchmark04 {
                spawn_type: spawn_type / 2,
                min_point_size: dice.of(&[12, 7]),
                max_point_size: dice.of(&[64, 20]),
                steps: dice.of(&[4, 9]),
            };
            let sizes = own.start(place, screen, &stage);
            tall = sizes.orthographic_size;
            sizes.spawned
        }
        _ => TextMeshSpawner { spawn_type, number_of_npc, the_font }.start(&mut stage),
    };
    if spawned.iter().any(|own| matches!(&own.text, Some(Text::Mesh(text)) if text.font.is_none())) {
        answers.say("fails");
    }
    for own in &spawned {
        tell_the_object(answers, own);
    }
    answers.say(number(tall));
}

fn tell_the_object(answers: &mut Answers, own: &Spawned) {
    answers.say(format_args!("{} {} {} {}", own.name, at(own.position), at(own.scale), yes(own.has_a_canvas)));
    tell_any(answers, own.text.as_ref());
    if let Some(floating) = &own.floating_text {
        answers.say(format_args!("{} {}", floating.spawn_type, floating.name));
    }
}

fn float(dice: &mut Dice, answers: &mut Answers) {
    let mut stage = Stage::begin(dice);
    if dice.one_in(6) {
        stage.missing.insert("Fonts/ARIAL".to_owned());
    }
    let mut camera = stand(dice);
    let mut place = stand(dice);
    let mut own = TextMeshProFloatingText::awake("npc");
    own.spawn_type = (dice.roll(4) % 3) as i32;
    stage.begin_a_frame(pace(dice), 0.0);
    let mut wait = own.start(&mut place, &camera, &mut stage);
    if wait.is_some() || own.spawn_type < 2 {
        tell_the_wait(answers, wait);
    }
    for _ in 0..60 {
        let floating = format!("{} {}", at(own.floating.position), turn(own.floating.rotation));
        answers.say(format_args!("{} {floating} {} {}", own.name, at(place.position), turn(place.rotation)));
        tell_any(answers, own.text.as_ref());
        if wait.is_none() {
            break;
        }
        if dice.one_in(6) {
            camera = stand(dice);
        }
        stage.begin_a_frame(pace(dice), 0.0);
        wait = Some(own.display(&mut place, &camera, &mut stage));
        tell_the_wait(answers, wait);
    }
}

struct Eye {
    depth: f32,
    across: f32,
}

impl Camera for Eye {
    fn viewport_to_world_point(&self, point: Vec3) -> Vec3 {
        vec3(point.x * self.across, point.y * 9.7, point.z + self.depth)
    }
}

const CORNERS: [FpsCounterAnchorPositions; 4] = [
    FpsCounterAnchorPositions::TopLeft,
    FpsCounterAnchorPositions::BottomLeft,
    FpsCounterAnchorPositions::TopRight,
    FpsCounterAnchorPositions::BottomRight,
];

enum Counter {
    InTheScene(FrameRateCounter),
    OnTheCanvas(UiFrameRateCounter),
}

#[test]
fn frames_are_counted_as_in_the_game() {
    compare("TMPro.Examples.TMP_FrameRateCounter", |dice, answers| {
        let mut stage = Stage::begin(dice);
        let eye = Eye { depth: dice.of(&[-10.0, 0.0, -3.3]), across: dice.of(&[10.0, 6.7, 14.9]) };
        let kind = dice.roll(3);
        let corner = CORNERS[dice.roll(4) as usize];
        let interval = dice.of(&[5.0, 0.0, 0.7]);
        let mut own = match kind {
            0 => Counter::InTheScene(FrameRateCounter::awake(corner, interval, &eye, &stage)),
            1 => Counter::OnTheCanvas(UiFrameRateCounter::awake(corner, interval, &stage)),
            _ => {
                let own = InstructionOverlay::awake(corner, &eye, &stage);
                answers.say(0);
                tell_the_text(answers, &own.label);
                let (at, turn) = (at(own.position), turn(own.local_rotation));
                answers.say(format_args!("{at} {turn} {} eye", numbers([0.0; 4])));
                answers.say(format_args!("{:?}", own.container_anchor));
                return;
            }
        };
        answers.say(match &mut own {
            Counter::InTheScene(own) => {
                own.start(stage.real_time);
                FrameRateCounter::TARGET_FRAME_RATE
            }
            Counter::OnTheCanvas(own) => {
                own.start(stage.real_time);
                UiFrameRateCounter::TARGET_FRAME_RATE
            }
        });
        for _ in 0..15 {
            tell_the_counter(answers, &own);
            if dice.one_in(4) {
                let corner = CORNERS[dice.roll(4) as usize];
                match &mut own {
                    Counter::InTheScene(own) => own.anchor_position = corner,
                    Counter::OnTheCanvas(own) => own.anchor_position = corner,
                }
            }
            stage.begin_a_frame(0.0, dice.of(&[0.0, 0.004, 1.0 / 60.0, 0.02, 0.3]));
            match &mut own {
                Counter::InTheScene(own) => own.update(&eye, stage.real_time),
                Counter::OnTheCanvas(own) => own.update(stage.real_time),
            }
        }
    });
}

fn tell_the_counter(answers: &mut Answers, own: &Counter) {
    match own {
        Counter::InTheScene(own) => {
            tell_the_text(answers, &own.label);
            let (at, turn) = (at(own.position), turn(own.local_rotation));
            answers.say(format_args!("{at} {turn} {} eye", numbers([0.0; 4])));
        }
        Counter::OnTheCanvas(own) => {
            let frame = own.frame;
            let mut label = own.label.clone();
            label.pivot = frame.pivot;
            tell_the_text(answers, &label);
            let [x, y] = frame.anchored_position;
            let anchors = numbers(frame.anchor_min.into_iter().chain(frame.anchor_max));
            answers.say(format_args!("{} {} {anchors} counter", numbers([x, y, 0.0]), numbers(NO_TURN)));
        }
    }
}

#[test]
fn what_was_selected_and_said_is_written_as_in_the_game() {
    compare("TMPro.Examples.TMP_TextEventCheck", |dice, answers| {
        Stage::begin(dice);
        let mut own = TextEventCheck::default();
        for _ in 0..12 {
            let has_a_handler = !dice.one_in(4);
            if dice.chance() {
                own.on_enable(has_a_handler);
            }
            let first = dice.roll(9) as i32 - 1;
            let length = dice.roll(200) as i32;
            let text = dice.of(&["", "abc", "a \"b\""]).to_owned();
            let selection = match dice.roll(4) {
                0 => Selection::Character { character: dice.of(&['a', '[', 'é']), index: first },
                1 => Selection::Word { word: text, first_character_index: first, length },
                2 => Selection::Line { text, first_character_index: first, length },
                _ => Selection::Link { id: dice.of(&["id_01", ""]).to_owned(), text, index: first },
            };
            for log in own.hear(&selection) {
                answers.say(format_args!("logs {log}"));
            }
            own.on_disable(has_a_handler);
        }
    });
    compare("ChatController", |dice, answers| {
        Stage::begin(dice);
        let mut own = ChatController::default();
        let mut is_on = false;
        for _ in 0..8 {
            if dice.one_in(3) {
                is_on = !is_on;
                if is_on { own.on_enable() } else { own.on_disable() }
            }
            let [hour, minute, second] = [24, 60, 60].map(|most| dice.roll(most));
            let text = dice.of(&["", "hello", "<b>1\n"]);
            own.input.is_activated = false;
            own.submit(text, Clock { hour, minute, second });
            if own.input.is_activated {
                answers.say(format_args!("the input says {}", own.input.text));
                answers.say("the input is active");
                answers.say(format_args!("scrolls to {}", number(own.scrollbar)));
            }
            answers.say(&own.output.text);
        }
    });
}
