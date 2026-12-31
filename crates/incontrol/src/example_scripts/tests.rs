use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use super::multiplayer_basic::Player;
use super::virtual_device::apply_smoothing;
use super::*;
use crate::answers::{Answers, compare, list, yes};
use crate::dice::Dice;
use crate::{
    DeviceChange, DrivenDevice, GamePadState, Input, InputManager, KeyCode, LogMessageType, Platform, Tick,
    TouchManager, Vector2,
};

const KEYS: [KeyCode; 10] = [
    KeyCode::A,
    KeyCode::S,
    KeyCode::D,
    KeyCode::F,
    KeyCode::Space,
    KeyCode::UpArrow,
    KeyCode::DownArrow,
    KeyCode::LeftArrow,
    KeyCode::RightArrow,
    KeyCode::Escape,
];
const STICKS: [&str; 4] = ["Wireless Controller", "Controller (XBOX 360 For Windows)", "nobody's", ""];

#[derive(Default)]
struct Desk {
    realtime: f32,
    joysticks: Vec<String>,
    pressed: BTreeSet<(usize, usize)>,
    analogs: BTreeMap<(usize, usize), f32>,
    keys: Vec<KeyCode>,
    mouse_buttons: BTreeSet<usize>,
    mouse: [f32; 2],
}

fn toggle<T: Ord>(all: &mut BTreeSet<T>, own: T) {
    if let Some(own) = all.take(&own).is_none().then_some(own) {
        all.insert(own);
    }
}

impl Desk {
    fn plug_in(&mut self, dice: &mut Dice) {
        self.joysticks = dice.some(0, 3, |dice, _| dice.of(&STICKS).to_owned());
        self.pressed.clear();
        self.analogs.clear();
        self.mouse = [0.0; 2];
    }

    fn press_keys(&mut self, dice: &mut Dice, sides: u32) {
        for key in KEYS {
            if dice.one_in(sides) {
                let before = self.keys.len();
                self.keys.retain(|own| *own != key);
                if self.keys.len() == before {
                    self.keys.push(key);
                }
            }
        }
    }

    fn press(&mut self, dice: &mut Dice) {
        if !self.joysticks.is_empty() {
            toggle(&mut self.pressed, (1 + dice.roll(3) as usize, dice.roll(5) as usize));
            let analog = (1 + dice.roll(3) as usize, dice.roll(5) as usize);
            self.analogs.insert(analog, dice.of(&[0.0, 1.0, -1.0, 0.6]));
        }
        self.press_keys(dice, 6);
        for button in 0..2 {
            if dice.one_in(6) {
                toggle(&mut self.mouse_buttons, button);
            }
        }
        self.mouse = [dice.of(&[0.0, 0.0, 3.3, -20.0]), dice.of(&[0.0, 0.0, 0.7, -33.0])];
        if dice.one_in(12) {
            self.plug_in(dice);
        }
    }
}

impl Input for Desk {
    fn realtime_since_startup(&self) -> f32 {
        self.realtime
    }
    fn joystick_names(&self) -> Vec<String> {
        self.joysticks.clone()
    }
    fn joystick_button(&self, joystick_id: usize, button: usize) -> bool {
        self.pressed.contains(&(joystick_id, button))
    }
    fn joystick_analog(&self, joystick_id: usize, analog: usize) -> f32 {
        self.analogs.get(&(joystick_id, analog)).copied().unwrap_or(0.0)
    }
    fn key(&self, key: KeyCode) -> bool {
        self.keys.contains(&key)
    }
    fn mouse_button(&self, button: usize) -> bool {
        self.mouse_buttons.contains(&button)
    }
    fn axis_raw(&self, axis: &str) -> f32 {
        match axis {
            "mouse x" => self.mouse[0],
            "mouse y" => self.mouse[1],
            _ => 0.0,
        }
    }
    fn game_pad_state(&self, _: usize) -> GamePadState {
        GamePadState::default()
    }
    fn set_vibration(&self, _: usize, _: f32, _: f32) {}
}

fn bits(numbers: impl IntoIterator<Item = f32>) -> String {
    numbers.into_iter().map(|number| format!("{:08x}", number.to_bits())).collect::<Vec<_>>().join(",")
}

fn turns(spin: Spin) -> [String; 2] {
    let about = |axis: [f32; 3], radians| format!("{} {}", bits(axis), bits([radians]));
    [about([0.0, -1.0, 0.0], spin.radians_about_down), about([1.0, 0.0, 0.0], spin.radians_about_right)]
}

fn tell(answers: &mut Answers, name: &str, look: Look) {
    let turns = look.spin.map(turns).into_iter().flatten();
    answers.say(format_args!("{name} {} {}", bits(look.color), list(turns)));
}

fn tell_the_logs(manager: &mut InputManager, answers: &mut Answers) {
    for log in manager.logs.take_engine_log().into_iter().filter(|log| log.message_type != LogMessageType::Warning) {
        answers.say(format_args!("logs {}", log.text));
    }
}

struct Window<'a> {
    dice: &'a mut Dice,
    answers: &'a mut Answers,
}

impl Gui for Window<'_> {
    fn label(&mut self, place: Rect, text: &str) {
        self.answers.say(format_args!("label {} {text}", bits([place.x, place.y, place.width, place.height])));
    }

    fn button(&mut self, place: Rect, text: &str) -> bool {
        let is_pressed = self.dice.one_in(25);
        let place = bits([place.x, place.y, place.width, place.height]);
        self.answers.say(format_args!("button {place} {text} {}", yes(is_pressed)));
        is_pressed
    }
}

struct Scene {
    desk: Desk,
    manager: InputManager,
    delta_time: f32,
    bindings: BindingsExample,
    players: PlayerManager,
    bound: PlayerManagerWithBindings,
    virtually: VirtualDeviceExample,
    is_virtual: bool,
    kept: Option<String>,
}

impl Scene {
    fn new(dice: &mut Dice, answers: &mut Answers) -> Self {
        dice.roll(1_000_000);
        let mut desk = Desk::default();
        desk.plug_in(dice);
        let mut manager = InputManager::not_set_up(Platform::new("Windows 10 Pro 64Bit Build 9200", 9200));
        manager.options.enable_x_input = false;
        manager.setup_internal(&desk).expect("no native library, nothing fails");
        tell_the_logs(&mut manager, answers);
        answers.say(format_args!("logs {}", what_the_cube_says()));
        Self {
            bindings: BindingsExample::on_enable(&mut manager, None),
            players: PlayerManager::default(),
            bound: PlayerManagerWithBindings::on_enable(&mut manager),
            virtually: VirtualDeviceExample::on_enable(&mut manager),
            desk,
            manager,
            delta_time: 0.0,
            is_virtual: true,
            kept: None,
        }
    }

    fn frame(&mut self, dice: &mut Dice, answers: &mut Answers) {
        self.delta_time = dice.of(&[1.0, 2.0]) / 64.0;
        self.desk.realtime += dice.of(&[1.0, 2.0, 20.0]) / 64.0;
        self.desk.press(dice);
        self.manager.update_internal(&self.desk).expect("no native library, nothing fails");
        tell_the_logs(&mut self.manager, answers);
        for log in self.bindings.take_the_logs(&mut self.manager) {
            answers.say(format_args!("logs {log}"));
        }
        self.hear_who_left();
        answers.say(format_args!("active {}", self.manager.active_device().map_or("None", |device| &device.name)));
        if dice.one_in(15) {
            if self.is_virtual {
                self.virtually.on_disable(&mut self.manager);
            } else {
                self.virtually = VirtualDeviceExample::on_enable(&mut self.manager);
            }
            self.is_virtual = !self.is_virtual;
            self.hear_who_left();
        }
        tell(answers, "basic", BasicExample.update(&self.manager, self.delta_time));
        tell(
            answers,
            "bindings",
            self.bindings.update(&self.manager, self.delta_time).expect("they stay until the end"),
        );
        self.players.update(&self.manager);
        self.bound.update(&mut self.manager);
        self.tell_the_players(answers);
        let look = self.virtually.update(&self.manager, self.delta_time);
        let spins = look.left.spin.into_iter().chain([look.right]).flat_map(turns);
        answers.say(format_args!("virtual {} {}", bits(look.left.color), list(spins)));
        let mut window = Window { dice, answers };
        self.players.on_gui(&mut window);
        self.bound.on_gui(&mut window);
        if window.dice.one_in(4)
            && self.bindings.on_gui(&mut self.manager, &mut self.kept, &self.desk, &mut window).is_none()
        {
            window.answers.say("the bindings fails");
        }
        answers.say(format_args!("kept {}", self.kept.as_deref().unwrap_or("nothing")));
    }

    fn hear_who_left(&mut self) {
        for change in self.manager.take_device_changes() {
            if let DeviceChange::Detached(device) = change {
                self.players.on_device_detached(device);
                self.bound.on_device_detached(device, &self.manager);
            }
        }
    }

    fn tell_the_players(&self, answers: &mut Answers) {
        for player in &self.players.players {
            answers.say(format_args!("stands {}", bits(player.position.to_array())));
            tell(answers, "player(Clone)", player.update(&self.manager, self.delta_time));
        }
        for player in &self.bound.players {
            answers.say(format_args!("stands {}", bits(player.position.to_array())));
            tell(answers, "bound player(Clone)", player.update(&self.manager, self.delta_time));
        }
    }

    fn end(&mut self, answers: &mut Answers) {
        let place = sf_physics::math::Vec3::ZERO;
        let mut gone = BTreeSet::new();
        for player in &self.bound.players {
            player.on_disable(&mut self.manager);
            let set = player.actions.expect("each has some").set;
            assert!(self.manager.player_action_set(set).is_none());
            gone.insert(format!("{set:?}"));
        }
        answers.say(gone.len());
        let sets = self.bound.players.iter().filter(|player| self.bound.uses_the_keyboard(player)).count();
        self.bound.on_disable(&mut self.manager);
        self.bindings.on_disable(&mut self.manager);
        answers.say(gone.len() + 3 - sets);
        answers.say("saves");
        tell(answers, "lonely", Player { position: place, device: None }.update(&self.manager, 0.0));
        let unbound = PlayerWithBindings { position: place, actions: None };
        tell(answers, "unbound", unbound.update(&self.manager, 0.0));
        unbound.on_disable(&mut self.manager);
    }
}

#[test]
fn the_virtual_device_follows_keys_and_mouse() {
    compare("InControl.VirtualDevice", |dice, answers| {
        let mut own = VirtualDevice::default();
        let mut desk = Desk::default();
        for _ in 0..6 {
            desk.press_keys(dice, 3);
            desk.mouse = [dice.of(&[0.0, 3.3, -20.0]), dice.of(&[0.0, 0.7, -33.0])];
            let seconds = dice.of(&[0.0, 1.0 / 64.0, 0.0166, 0.3]);
            let is_smooth = dice.chance();
            let keyboard = own.get_vector_from_keyboard(&desk, seconds, is_smooth);
            let mouse = own.get_vector_from_mouse(&desk, seconds, is_smooth);
            answers.say(format_args!("{} {}", bits([keyboard.x, keyboard.y]), bits([mouse.x, mouse.y])));
            let [last, next] = [(); 2].map(|()| dice.roll(9) as f32 / 7.0);
            let sensitivity = dice.of(&[0.0, 0.3, 1.0, 2.0, 0.999_999_9]);
            answers.say(bits([apply_smoothing(last, next, seconds, sensitivity)]));
        }
    });
}

#[test]
fn the_examples_work_as_in_the_game() {
    compare("InControl.Examples", |dice, answers| {
        let mut scene = Scene::new(dice, answers);
        for _ in 0..30 {
            scene.frame(dice, answers);
        }
        scene.end(answers);
    });
}

#[derive(Clone, Debug, Default)]
pub struct Pad(Rc<Cell<[bool; 4]>>);

impl Pad {
    pub fn press(&self, dice: &mut Dice) {
        self.0.set(self.0.get().map(|is_pressed| is_pressed != dice.one_in(8)));
    }
}

impl DrivenDevice for Pad {
    fn name(&self) -> &'static str {
        "a pad"
    }

    fn add_the_controls(&self, device: &mut InputDevice) {
        for (index, action) in ACTIONS.into_iter().enumerate() {
            device.add_control(action, format!("button {index}"));
        }
    }

    fn update(&mut self, device: &mut InputDevice, _: &dyn Input, tick: Tick, _: f32) {
        for (action, is_pressed) in ACTIONS.into_iter().zip(self.0.get()) {
            device.update_with_state(action, is_pressed, tick);
        }
        device.commit(tick);
    }
}

pub fn tell_the_cube(manager: &mut InputManager, delta_time: f32, dice: &mut Dice, answers: &mut Answers) {
    tell(answers, "cube", CubeController.update(manager, delta_time));
    answers.say(yes(manager.touch_manager().is_some_and(TouchManager::controls_enabled)));
    CubeController.on_gui(manager, &mut Window { dice, answers });
}

#[derive(Clone, Debug, Default)]
struct Stick(Rc<Cell<Vector2>>);

const WAYS: [InputControlType; 4] = [
    InputControlType::LeftStickUp,
    InputControlType::LeftStickDown,
    InputControlType::LeftStickLeft,
    InputControlType::LeftStickRight,
];

impl DrivenDevice for Stick {
    fn name(&self) -> &'static str {
        "a stick"
    }

    fn add_the_controls(&self, device: &mut InputDevice) {
        for (index, way) in WAYS.into_iter().enumerate() {
            device.add_control(way, format!("way {index}"));
        }
    }

    fn update(&mut self, device: &mut InputDevice, _: &dyn Input, tick: Tick, _: f32) {
        device.update_left_stick_with_value(self.0.get(), tick);
        device.commit(tick);
    }
}

#[test]
fn a_stick_moves_the_focus_from_button_to_button() {
    compare("InterfaceMovement", |dice, answers| {
        dice.roll(1_000_000);
        let mut desk = Desk::default();
        let mut manager = InputManager::new(Platform::new("Nothing", 0), &desk);
        let stick = Stick::default();
        manager.attach_at_the_setup(Box::new(stick.clone()));
        let mut places = vec![];
        let mut buttons: Vec<Button> = (0..4)
            .map(|_| {
                places.push(spot(dice));
                let [up, down, left, right] = [(); 4].map(|()| dice.of(&[Some(0), Some(1), Some(2), Some(3), None]));
                Button { up, down, left, right, alpha: 0.0 }
            })
            .collect();
        let mut own = ButtonManager::awake(0);
        let mut focus = sf_physics::math::Vec3::ZERO;
        for _ in 0..40 {
            let seconds = dice.of(&[1.0 / 64.0, 0.3]);
            desk.realtime += dice.of(&[1.0, 8.0, 30.0]) / 64.0;
            if dice.one_in(3) {
                stick.0.set(Vector2 { x: dice.of(&[0.0, 1.0, -1.0, 0.6]), y: dice.of(&[0.0, 1.0, -1.0, -0.4]) });
            }
            manager.update_internal(&desk).expect("no native library, nothing fails");
            match own.update(&buttons, &manager, manager.tick(&desk)) {
                Ok(log) => log.into_iter().for_each(|log| answers.say(format_args!("logs {log}"))),
                Err(_) => answers.ask("the manager", None),
            }
            for (index, button) in buttons.iter_mut().enumerate() {
                button.update(index == own.focused_button, seconds);
            }
            focus = follow_the_focus(focus, places[own.focused_button], seconds);
            let alphas = bits(buttons.iter().map(|button| button.alpha));
            answers.say(format_args!("button {} {alphas} {}", own.focused_button, bits(focus.to_array())));
        }
    });
}

fn spot(dice: &mut Dice) -> sf_physics::math::Vec3 {
    let [x, y, z] = [(); 3].map(|()| (dice.roll(4001) as i32 - 2000) as f32 / 7.0);
    sf_physics::math::Vec3 { x, y, z }
}
