use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

use sf_xinputdotnetpure::{Imports, PluggedIn};

use crate::answers::{Answers, compare, list, yes};
use crate::dice::Dice;
use crate::input_control_mapping::mapping;
use crate::*;

const STICKS: [&str; 7] = [
    "Own Stick",
    "Some Pad of 2031",
    "Wireless Controller",
    "",
    "My Webcam",
    "Controller (XBOX 360 For Windows)",
    "nobody's",
];
const PROFILES: [&str; 3] =
    ["InControl.Xbox360WinProfile", "InControl.PlayStation4WinProfile", "InControl.NoSuchProfile"];
const MODELS: [[u16; 2]; 4] = [[0x045e, 0x028e], [0x054c, 0x05c4], [0x046d, 0xc21d], [0x1234, 0x5678]];
const DRIVERS: [NativeDeviceDriverType; 7] = [
    NativeDeviceDriverType::Unknown,
    NativeDeviceDriverType::Hid,
    NativeDeviceDriverType::Usb,
    NativeDeviceDriverType::Bluetooth,
    NativeDeviceDriverType::XInput,
    NativeDeviceDriverType::DirectInput,
    NativeDeviceDriverType::RawInput,
];
const KINDS: [InputControlType; 6] = [
    InputControlType::Action1,
    InputControlType::Action2,
    InputControlType::Action4,
    InputControlType::LeftStickLeft,
    InputControlType::LeftStickRight,
    InputControlType::LeftStickUp,
];
const BUTTONS: [Button; 4] = [Button::Action1, Button::Action2, Button::Action3, Button::Action4];
const TRANSPORTS: [NativeDeviceTransportType; 3] =
    [NativeDeviceTransportType::Unknown, NativeDeviceTransportType::Usb, NativeDeviceTransportType::Bluetooth];

struct Pad {
    handle: u32,
    info: NativeDeviceInfo,
    state: Vec<i16>,
}

impl Pad {
    fn let_go(&mut self) {
        let [buttons, analogs] = [self.info.num_buttons, self.info.num_analogs].map(|count| count as usize);
        self.state = [vec![i16::MIN; buttons], vec![0; analogs]].concat();
    }
}

#[derive(Default)]
struct Desk {
    realtime: f32,
    went_down: Vec<KeyCode>,
    pads: Vec<Pad>,
    events: Vec<u32>,
    is_there: bool,
    calls: Rc<RefCell<Vec<String>>>,
    joysticks: Vec<String>,
    pressed: BTreeSet<(usize, usize)>,
    analogs: BTreeMap<(usize, usize), f32>,
}

impl Desk {
    fn call(&self, text: String) {
        self.calls.borrow_mut().push(text);
    }

    fn plug_in(&mut self, joysticks: Vec<String>) {
        self.joysticks = joysticks;
        self.pressed.clear();
        self.analogs.clear();
    }

    fn press_something(&mut self, dice: &mut Dice) {
        if self.joysticks.is_empty() {
            return;
        }
        let button = (1 + dice.roll(3) as usize, dice.roll(5) as usize);
        if !self.pressed.remove(&button) {
            self.pressed.insert(button);
        }
        let analog = (1 + dice.roll(3) as usize, dice.roll(5) as usize);
        self.analogs.insert(analog, dice.of(&[0.0, 1.0, -1.0, 0.6]));
    }

    fn pad(&self, handle: u32) -> Option<&Pad> {
        self.pads.iter().find(|pad| pad.handle == handle)
    }
}

fn is_on(flag: bool) -> &'static str {
    if flag { "True" } else { "False" }
}

impl Native for Desk {
    fn init(&self, options: NativeInputOptions) {
        let NativeInputOptions { update_rate, enable_x_input, prevent_sleep } = options;
        self.call(format!("begins {update_rate} {} {}", is_on(enable_x_input), is_on(prevent_sleep)));
    }
    fn stop(&self) {
        self.call("stops".into());
    }
    fn get_version_info(&self) -> NativeVersionInfo {
        NativeVersionInfo { major: 1, minor: 2, patch: 3, build: 4 }
    }
    fn get_device_info(&self, handle: u32) -> Option<NativeDeviceInfo> {
        self.pad(handle).map(|pad| pad.info.clone())
    }
    fn get_device_state(&self, handle: u32) -> Option<Vec<i16>> {
        self.pad(handle).map(|pad| pad.state.clone())
    }
    fn get_device_events(&self) -> Vec<u32> {
        self.events.clone()
    }
    fn set_haptic_state(&self, handle: u32, [left, right]: [u8; 2]) {
        self.call(format!("shakes {handle} {left} {right}"));
    }
    fn set_light_color(&self, handle: u32, [red, green, blue]: [u8; 3]) {
        self.call(format!("shines {handle} {red} {green} {blue}"));
    }
    fn set_light_flash(&self, handle: u32, [on, off]: [u8; 2]) {
        self.call(format!("flashes {handle} {on} {off}"));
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
    fn key(&self, _: KeyCode) -> bool {
        false
    }
    fn mouse_button(&self, _: usize) -> bool {
        false
    }
    fn axis_raw(&self, _: &str) -> f32 {
        0.0
    }
    fn key_went_down(&self, key: KeyCode) -> bool {
        self.went_down.contains(&key)
    }
    fn x_input(&self) -> Option<Arc<dyn Imports>> {
        Some(Arc::new(PluggedIn::default()))
    }
    fn native(&self) -> Option<&dyn Native> {
        self.is_there.then_some(self as &dyn Native)
    }
}

fn bits(numbers: impl IntoIterator<Item = f32>) -> String {
    numbers.into_iter().map(|number| format!("{:08x}", number.to_bits())).collect::<Vec<_>>().join(",")
}

struct Scene {
    desk: Desk,
    input: InputManager,
    manager: InControlManager,
    screen: TestInputManager,
    size: [i32; 2],
    set: Set,
    module: InControlInputModule,
    uses: [bool; 3],
    next_handle: u32,
    time_scale: f32,
    logs_to_the_engine: bool,
    ears_for_logs: usize,
    ears_for_events: usize,
    heard: Vec<String>,
}

#[derive(Clone, Copy)]
struct Set {
    id: PlayerActionSetId,
    action: ActionIndex,
    submit: ActionIndex,
    cancel: ActionIndex,
    lean: OneAxisActionIndex,
    moves: TwoAxisActionIndex,
}

fn listen(listeners: &mut Listeners, listener: Listener, gone: &Listener) {
    listeners.add(listener);
    listeners.add(Rc::clone(gone));
    listeners.remove(gone);
}

fn own_pad() -> UnityInputDeviceProfile {
    let fire = mapping("Fire", InputControlType::Action1, InputControlSource::UnityButton(0));
    let pull = mapping("Pull", InputControlType::Action2, InputControlSource::UnityAnalog(3));
    let mut own = UnityInputDeviceProfile::new();
    (own.profile.name, own.profile.meta) = (Some("Own stick"), Some("Made for this"));
    own.profile.button_mappings = vec![fire, pull];
    own.joystick_names = &["Own Stick"];
    own.last_resort_regex = Some("some pad");
    own
}

fn own_native() -> NativeInputDeviceProfile {
    let fire = mapping("Fire", InputControlType::Action1, InputControlSource::NativeButton(0));
    let pull = mapping("Pull", InputControlType::Action2, InputControlSource::NativeAnalog(1));
    let (vendor_id, version_number) = (Some(0x1234), Some(0x114));
    let matcher = NativeInputDeviceMatcher { vendor_id, version_number, ..NativeInputDeviceMatcher::ANY };
    let mut own = NativeInputDeviceProfile::new().known_as("Own native", "Made for this too", vec![matcher]);
    own.profile.button_mappings = vec![fire, pull];
    own
}

impl Set {
    fn new(input: &mut InputManager, calls: &Rc<RefCell<Vec<String>>>, dice: &mut Dice) -> Self {
        let mut set = PlayerActionSet::default();
        let action = set.create_player_action("act", input);
        let all = ["submit", "cancel", "left", "right", "down", "up"].map(|name| set.create_player_action(name, input));
        for index in all {
            set.action_mut(index).add_default_binding(dice.of(&KINDS));
        }
        let [submit, cancel, negative_x, positive_x, negative_y, positive_y] = all;
        let lean = set.create_one_axis_player_action(negative_x, positive_x);
        let moves = set.create_two_axis_player_action(Directions { negative_x, positive_x, negative_y, positive_y });
        set.listen_options.include_unknown_controllers = true;
        let tell = |who: &'static str| -> Listener {
            let calls = Rc::clone(calls);
            Rc::new(move |input_type| calls.borrow_mut().push(format!("{who} by {input_type:?}")))
        };
        let gone = tell("nobody");
        listen(&mut set.on_last_input_type_changed, tell("set"), &gone);
        listen(&mut set.action_mut(submit).on_last_input_type_changed, tell("submit"), &gone);
        listen(&mut set.one_axis_action_mut(lean).on_last_input_type_changed, tell("lean"), &gone);
        listen(&mut set.two_axis_action_mut(moves).on_last_input_type_changed, tell("move"), &gone);
        Self { id: input.attach_player_action_set(set), action, submit, cancel, lean, moves }
    }
}

impl Scene {
    fn new(dice: &mut Dice, answers: &mut Answers) -> Self {
        dice.roll(1_000_000);
        let is_there = !dice.one_in(6);
        let platform = if dice.one_in(10) { "Android" } else { "Windows" };
        let size = [dice.of(&[640, 1280, 1921]), dice.of(&[360, 720, 1081])];
        let mut input = InputManager::not_set_up(Platform::new(&format!("{platform} 10 Pro 64Bit Build 9200"), 9200));
        let desk = Desk { is_there, ..Desk::default() };
        let set = Set::new(&mut input, &desk.calls, &mut Dice::begin("a set that is thrown away"));
        let mut own = Self {
            desk,
            input,
            manager: InControlManager::default(),
            screen: TestInputManager::default(),
            size,
            set,
            module: InControlInputModule::default(),
            uses: [false; 3],
            next_handle: 1,
            time_scale: 1.0,
            logs_to_the_engine: false,
            ears_for_logs: 0,
            ears_for_events: 0,
            heard: vec![],
        };
        own.change_the_settings(dice);
        for _ in 0..dice.roll(3) {
            own.add_a_pad(dice);
        }
        own.send_the_events(0, dice);
        own.switch_on(answers);
        if dice.chance() {
            own.switch_the_screen(answers);
        }
        own.module.analog_move_threshold = dice.of(&[0.5, 0.2]);
        own.module.submit_button = dice.of(&BUTTONS);
        own.module.cancel_button = dice.of(&BUTTONS);
        own.uses = [(); 3].map(|()| dice.chance());
        own.make_a_set(dice);
        own.tell_the_rest(answers);
        own
    }

    fn make_a_set(&mut self, dice: &mut Dice) {
        self.set = Set::new(&mut self.input, &self.desk.calls, dice);
        let Set { id, submit, cancel, moves, .. } = self.set;
        let [uses_submit, uses_cancel, uses_move] = self.uses;
        self.module.submit_action = uses_submit.then_some((id, submit));
        self.module.cancel_action = uses_cancel.then_some((id, cancel));
        self.module.move_action = uses_move.then_some((id, moves));
    }

    fn work_the_menu(&mut self, dice: &mut Dice, answers: &mut Answers) {
        self.read_a_binding(dice, answers);
        let devices: Vec<_> = self.input.devices().map(|device| device.id).collect();
        self.module.device = (!devices.is_empty() && dice.one_in(3)).then(|| dice.of(&devices));
        let submit_and_cancel = self.module.read_the_actions(&self.input);
        let realtime = self.desk.realtime;
        self.module.should_activate_module(submit_and_cancel, realtime, false);
        let flags = [
            self.module.submit_was_pressed(),
            self.module.cancel_was_pressed(),
            self.module.vector_was_pressed(realtime),
            self.module.vector_has_changed(),
        ];
        let Vector2 { x, y } = self.module.vector_state();
        let device = self.module.device(&self.input);
        let name = device.map_or("None", |device| &device.name);
        let set = self.input.player_action_set(self.set.id).expect("the newest set is never thrown away");
        let lean = bits([set.one_axis_action(self.set.lean).value()]);
        let nothing = TwoAxisInputControl::default();
        let direction = device.map_or(&nothing, InputDevice::direction);
        let sf_physics::math::Vec3 { x: across, y: up, z: deep } = direction.value().into();
        let direction_in_space = bits([across, up, deep]);
        let vector = bits([x, y]);
        answers.say(format_args!("menu {} {vector} {name} {lean} {direction_in_space}", list(flags.map(yes))));
        if self.module.update(direction, self.input.tick(&self.desk)).is_err() {
            answers.say("the menu fails");
        }
    }

    fn change_the_settings(&mut self, dice: &mut Dice) {
        let own = &mut self.manager;
        own.log_debug_info = dice.chance();
        own.invert_y_axis = dice.one_in(4);
        own.use_fixed_update = dice.one_in(4);
        own.dont_destroy_on_load = dice.chance();
        own.suspend_in_background = dice.chance();
        own.enable_i_cade = dice.chance();
        own.enable_native_input = !dice.one_in(3);
        own.native_input_enable_x_input = dice.chance();
        own.native_input_prevent_sleep = dice.chance();
        own.native_input_update_rate = dice.of(&[0, -5, 60, 70000]);
        own.custom_profiles = dice.some(0, 2, |dice, _| dice.of(&PROFILES).to_owned());
    }

    fn switch_on(&mut self, answers: &mut Answers) {
        let was_set_up = self.input.is_setup();
        let result = self.manager.on_enable(true, &mut self.input, &self.desk);
        self.after_an_update("", Ok(false), answers);
        if result.is_err() {
            answers.say("switched on fails");
        } else {
            if !was_set_up && self.manager.log_debug_info {
                self.logs_to_the_engine = true;
            }
            if self.manager.dont_destroy_on_load {
                self.desk.call("stays".into());
            }
        }
    }

    fn switch_the_screen(&mut self, answers: &mut Answers) {
        self.time_scale = self.screen.on_enable(&mut self.input);
        self.ears_for_logs += 1;
        self.ears_for_events += 1;
        answers.say(format_args!("time goes {}", bits([self.time_scale])));
    }

    fn forget_the_events(&mut self) {
        self.ears_for_events = 0;
    }

    fn hear(&mut self) {
        for message in self.input.logs.logger.take_log_messages() {
            for _ in 0..self.ears_for_logs {
                self.screen.add_log_message(&message);
            }
            if self.logs_to_the_engine {
                InControlManager::log_message(&mut self.input, message);
            }
        }
        self.heard.extend(self.input.logs.take_engine_log().into_iter().map(|message| message.text));
    }

    fn add_a_pad(&mut self, dice: &mut Dice) {
        let [vendor_id, product_id] = if dice.chance() { MODELS[3] } else { dice.of(&MODELS) };
        let info = NativeDeviceInfo {
            name: dice.of(&["Pad", "Controller (XBOX 360 For Windows)", "Stick 7"]).into(),
            location: dice.of(&["", "port 1", "port 2"]).into(),
            serial_number: dice.of(&["", "", "A7", "B8"]).into(),
            vendor_id,
            product_id,
            version_number: dice.of(&[0, 0x114, 0x0100]),
            driver_type: dice.of(&DRIVERS),
            transport_type: dice.of(&TRANSPORTS),
            num_buttons: dice.of(&[0, 3, 14, 20, 21, 23]),
            num_analogs: dice.of(&[0, 2, 6, 11, 20, 24]),
        };
        let mut pad = Pad { handle: self.next_handle, info, state: vec![] };
        pad.let_go();
        self.desk.pads.push(pad);
        self.next_handle += 1;
    }

    fn send_the_events(&mut self, from: usize, dice: &mut Dice) {
        let mut came: Vec<u32> = self.desk.pads[from..].iter().map(|pad| pad.handle).collect();
        came.extend(dice.one_in(20).then_some(77));
        let mut gone = vec![];
        if from > 0 && dice.one_in(5) {
            gone.push(self.desk.pads.remove(dice.roll(from as u32) as usize).handle);
        }
        gone.extend(dice.one_in(20).then_some(78));
        let is_silent = came.is_empty() && gone.is_empty() && dice.chance();
        let counted = |all: Vec<u32>| std::iter::once(all.len() as u32).chain(all);
        self.desk.events = if is_silent { vec![] } else { counted(came).chain(counted(gone)).collect() };
    }

    fn frame(&mut self, dice: &mut Dice, answers: &mut Answers) {
        self.desk.calls.take();
        self.heard.clear();
        self.desk.realtime += dice.of(&[1.0, 2.0, 70.0]) / 64.0;
        let known = self.desk.pads.len();
        if dice.one_in(5) {
            self.add_a_pad(dice);
        }
        self.send_the_events(known, dice);
        for pad in &mut self.desk.pads {
            if dice.one_in(4) {
                pad.let_go();
            }
            if !pad.state.is_empty() && dice.one_in(3) {
                let place = dice.roll(pad.state.len() as u32) as usize;
                let any = (dice.roll(65536) as i32 - 32768) as i16;
                pad.state[place] = dice.of(&[i16::MIN, -32767, -32766, 0, i16::MAX, any]);
            }
        }
        self.desk.press_something(dice);
        self.desk.went_down = [KeyCode::R, KeyCode::E, KeyCode::P].into_iter().filter(|_| dice.one_in(9)).collect();
        self.act(dice, answers);
        let result = self.manager.update(self.time_scale, &mut self.input, &self.desk);
        self.after_an_update("updates", result, answers);
        let result = self.manager.fixed_update(&mut self.input, &self.desk);
        self.after_an_update("updates at the fixed rate", result, answers);
        self.desk.events.clear();
        self.show_the_screen(answers);
        if dice.one_in(4) {
            self.draw_gizmos(answers);
        }
        self.work_the_menu(dice, answers);
        self.tell_the_rest(answers);
    }

    fn after_an_update(&mut self, what: &str, result: Result<bool, InputError>, answers: &mut Answers) {
        let changes = self.input.take_device_changes();
        for change in changes {
            for _ in 0..self.ears_for_events {
                self.screen.log_device_changes(&mut self.input, &[change]);
            }
        }
        match result {
            Ok(true) => {
                for _ in 0..self.ears_for_events {
                    let time_scale = self.screen.handle_input_update(&self.input, &self.desk);
                    self.time_scale = time_scale.unwrap_or(self.time_scale);
                }
            }
            Ok(false) => {}
            Err(_) => answers.say(format_args!("{what} fails")),
        }
        self.hear();
    }

    fn act(&mut self, dice: &mut Dice, answers: &mut Answers) {
        let devices: Vec<_> = self.input.devices().map(|device| device.id).collect();
        let device = (!devices.is_empty()).then(|| dice.of(&devices));
        let share = (f64::from(dice.roll(9)) / 7.0 - f64::from(0.1_f32)) as f32;
        let what = dice.roll(50);
        let Self { input, desk, .. } = self;
        match (what, device) {
            (0, Some(id)) => input.vibrate(id, share, 1.0 - share, desk),
            (1, Some(id)) => input.vibrate_evenly(id, share, desk),
            (2, Some(id)) => input.stop_vibration(id, desk),
            (3, Some(id)) => input.set_light_color(id, [share, 0.5, 1.0], desk),
            (4, Some(id)) => input.set_light_to_color(id, [share, 0.7, 1.0, 0.3], desk),
            (5, Some(id)) => input.set_light_flash(id, share, 0.6, desk),
            (6, Some(id)) => input.stop_light_flash(id, desk),
            _ => self.act_on_the_manager(what, dice, answers),
        }
    }

    fn act_on_the_manager(&mut self, what: u32, dice: &mut Dice, answers: &mut Answers) {
        match what {
            7 => self.input.on_application_focus(dice.chance()),
            8 => {
                dice.chance();
            }
            9 => {
                if dice.one_in(4) {
                    self.input.reset_internal(&self.desk);
                    self.forget_the_events();
                }
                self.make_a_set(dice);
            }
            10 => {
                let result = InControlManager::on_scene_was_loaded(&mut self.input, &self.desk);
                self.after_an_update("a scene", result, answers);
            }
            11 => {
                if dice.one_in(3) {
                    let result = self.input.reload(&self.desk);
                    self.forget_the_events();
                    self.after_an_update("set up again", result.map(|_| false), answers);
                }
                self.make_a_set(dice);
            }
            12 => {
                self.manager.on_disable(true, &mut self.input, &self.desk);
                self.forget_the_events();
                self.make_a_set(dice);
            }
            13 => {
                self.change_the_settings(dice);
                self.switch_on(answers);
                self.make_a_set(dice);
            }
            14 => self.switch_the_screen(answers),
            15..=17 | 21..=25 => {
                let Set { id, action, .. } = self.set;
                let set = self.input.player_action_set(id).expect("the newest set is never thrown away");
                if !set.is_listening_for_binding(action) {
                    self.input.listen_for_binding(id, action, None, &self.desk);
                }
            }
            26 => {
                if let Some(own) = self.input.unity_input_device_manager_mut() {
                    own.custom_device_profiles.push(("Natives+OwnPad", own_pad()));
                }
                if let Some(own) = self.input.native_input_device_manager_mut() {
                    own.custom_device_profiles.push(("Natives+OwnNative", own_native()));
                }
            }
            27 | 28 => self.desk.plug_in(dice.some(0, 3, |dice, _| dice.of(&STICKS).to_owned())),
            29 => self.begin_again(dice, answers),
            18 => {
                self.input.logs.logger.log_error("one\nand two");
                self.hear();
            }
            19 => Self::write(self.screen.draw_unity_input_debugger(&self.desk, self.size[0]), answers),
            20 => {
                let native = self.input.native_input_device_manager();
                let has_unity = self.input.unity_input_device_manager().is_some();
                answers.say(format_args!("{} {} {}", yes(native.is_some()), yes(native.is_none()), yes(has_unity)));
            }
            _ => {}
        }
    }

    fn begin_again(&mut self, dice: &mut Dice, answers: &mut Answers) {
        if self.desk.pads.is_empty() {
            return;
        }
        let pad = &self.desk.pads[dice.roll(self.desk.pads.len() as u32) as usize];
        let Some(natives) = self.input.native_input_device_manager() else { return };
        let is_the_pad = |id: &DeviceId| natives.device(*id).is_some_and(|own| own.handle() == pad.handle);
        let Some(id) = self.input.devices().map(|device| device.id).find(is_the_pad) else { return };
        let device = self.input.native_input_device_manager_mut().and_then(|own| own.device_mut(id));
        if device.is_some_and(|device| device.initialize_again(pad.handle, pad.info.clone()).is_err()) {
            answers.say("begins again fails");
        }
    }

    fn read_a_binding(&self, dice: &mut Dice, answers: &mut Answers) {
        let own = match dice.roll(4) {
            0 => BindingSource::Device(dice.of(&KINDS)),
            1 => BindingSource::from(Key::W),
            2 => BindingSource::Mouse(Mouse::LeftButton),
            _ => {
                let first = if dice.chance() { 400 } else { 500 };
                let control = InputControlType::at(first + dice.roll(4)).expect("one of four");
                let ranges = [InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_MINUS_ONE, InputRange::MINUS_ONE_TO_ONE];
                BindingSource::UnknownDevice(UnknownDeviceControl { control, source_range: dice.of(&ranges) })
            }
        };
        let device = self.module.device(&self.input);
        let state = yes(own.get_state(device, &self.desk));
        answers.say(format_args!("reads {state} {}", bits([own.get_value(device, &self.desk)])));
    }

    fn write(labels: Vec<Label>, answers: &mut Answers) {
        for Label { place, text, color } in labels {
            let text = if text.starts_with("GUID: ") { "GUID: another one each time" } else { &text };
            let place = bits([place.x, place.y, place.width, place.height]);
            answers.say(format_args!("label {place} {} {text}", bits(color)));
        }
    }

    fn show_the_screen(&mut self, answers: &mut Answers) {
        let desk = &self.desk;
        let mut load = |scene: &str| desk.call(format!("loads {scene}"));
        if self.screen.update(&mut self.input, desk, &mut load).is_err() {
            answers.say("the screen fails");
        } else {
            Self::write(self.screen.on_gui(&self.input, self.size), answers);
        }
    }

    fn draw_gizmos(&self, answers: &mut Answers) {
        let deep = |at: sf_physics::math::Vec3| bits([at.x, at.y, at.z]);
        for (color, shape) in self.screen.on_draw_gizmos(&self.input).shapes {
            match shape {
                GizmoShape::Line { from, to } => {
                    answers.say(format_args!("line {} {} {}", bits(color), deep(from), deep(to)));
                }
                GizmoShape::Sphere { center, radius } => {
                    answers.say(format_args!("sphere {} {}", deep(center), bits([radius])));
                }
            }
        }
    }

    fn tell_the_rest(&mut self, answers: &mut Answers) {
        self.hear();
        answers.say(format_args!("calls {}", list(self.desk.calls.borrow().iter())));
        let of_devices = ["Attached: ", "Detached: ", "Active device changed to: "];
        let (hears, logs): (Vec<_>, Vec<_>) =
            self.heard.iter().partition(|text| of_devices.iter().any(|start| text.starts_with(start)));
        let logged = |mut all: Vec<&String>| {
            all.sort();
            list(all.into_iter().map(|text| format!("logs {text}")))
        };
        answers.say(format_args!("hears {}", logged(hears)));
        answers.say(format_args!("logs {}", logged(logs)));
        let own = &self.input.options;
        let flags = [
            self.input.is_setup(),
            self.input.enabled(),
            own.invert_y_axis,
            own.suspend_in_background,
            own.enable_i_cade,
            own.enable_x_input,
        ];
        answers.say(format_args!(
            "set up {} {} {} {} {} {} {} {}",
            flags.map(yes).join(" "),
            own.x_input_update_rate,
            own.x_input_buffer_size,
            yes(own.enable_native_input),
            yes(own.native_input_enable_x_input),
            yes(own.native_input_prevent_sleep),
            own.native_input_update_rate,
            bits([self.time_scale]),
        ));
        answers.say(format_args!("hears of scenes {}", yes(self.manager.hears_of_scenes())));
        let set = self.input.player_action_set(self.set.id).expect("the newest set is never thrown away");
        let bindings = set.action(self.set.action).unfiltered_bindings().map(|own| match own {
            BindingSource::UnknownDevice(own) => own.to_string(),
            BindingSource::Device(control) => format!("DeviceBindingSource {}", control.name()),
            _ => unreachable!("no key and no button of the mouse is pressed"),
        });
        answers.say(format_args!("listens {} {}", yes(set.is_listening_for_binding(self.set.action)), list(bindings)));
        for own in self.input.devices() {
            let moved = own.controls().iter().filter(|control| control.value() != 0.0 || control.last_value() != 0.0);
            let moved = moved.map(|own| format!("{} {}", own.handle, bits([own.raw_value(), own.value()])));
            answers.say(format_args!(
                "device {} {} {} {} {} {}",
                own.name,
                own.meta,
                own.sort_order,
                own.last_change_tick(),
                own.controls().len(),
                list(moved),
            ));
        }
    }
}

#[test]
fn the_manager_and_controllers_of_the_native_library() {
    compare("InControlManager", |dice, answers| {
        let mut scene = Scene::new(dice, answers);
        for _ in 0..40 {
            scene.frame(dice, answers);
        }
    });
}
