use std::collections::HashMap;
use std::fmt::Write;

use sf_incontrol::{
    DeviceChange, GamePadState, Input, InputControl, InputControlType, InputManager, KeyCode, Platform, RawState,
    TwoAxisInputControl,
};

const FRAMES: usize = 6000;
const FRAMES_IN_A_ROW: usize = 60;
const ATTACHED: [&[&str]; 5] = [
    &["Controller (XBOX 360 For Windows)", "Wireless Controller", "", "Some Pad of 2031"],
    &["Wireless Controller", "SAILI Simulator --- XTR5.5+G2+FMS Controller"],
    &[],
    &["My Webcam", "MotioninJoy Virtual Game Controller", "USB 2-axis 8-button gamepad  ", "Controller (Gamepad F310)"],
    &["Generic   USB  Joystick  ", "Controller (Xbox One For Windows)", "Wireless Controller", "Wireless Controller"],
];

struct Dice(u32);

impl Dice {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
}

#[derive(Default)]
struct Pad {
    connected: bool,
    state: RawState,
}

struct Desk {
    dice: Dice,
    realtime_since_startup: f32,
    joystick_names: &'static [&'static str],
    pads: [Pad; 4],
    buttons: [[bool; 20]; 4],
    analogs: [[f32; 20]; 4],
    keys: [bool; 2],
    mouse_x: f32,
}

impl Input for Desk {
    fn realtime_since_startup(&self) -> f32 {
        self.realtime_since_startup
    }

    fn joystick_names(&self) -> Vec<String> {
        self.joystick_names.iter().map(|name| (*name).to_owned()).collect()
    }

    fn joystick_button(&self, joystick_id: usize, button: usize) -> bool {
        self.buttons[joystick_id - 1][button]
    }

    fn joystick_analog(&self, joystick_id: usize, analog: usize) -> f32 {
        self.analogs[joystick_id - 1][analog]
    }

    fn key(&self, key: KeyCode) -> bool {
        self.keys[usize::from(key == KeyCode::Menu)]
    }

    fn mouse_button(&self, _: usize) -> bool {
        false
    }

    fn axis_raw(&self, axis_name: &str) -> f32 {
        if axis_name == "mouse x" { self.mouse_x } else { 0.0 }
    }

    fn game_pad_state(&self, player_index: usize) -> GamePadState {
        let pad = &self.pads[player_index];
        GamePadState::new(pad.connected.then_some(pad.state))
    }

    fn set_vibration(&self, _: usize, _: f32, _: f32) {}
}

impl Desk {
    fn change(&mut self, frame: usize) {
        self.realtime_since_startup = (frame + 1) as f32 / 60.0;
        if frame.is_multiple_of(150) {
            self.joystick_names = ATTACHED[frame / 150 % ATTACHED.len()];
        }
        for pad in &mut self.pads {
            pad.change(&mut self.dice);
        }
        for (buttons, analogs) in self.buttons.iter_mut().zip(&mut self.analogs) {
            let what = self.dice.next();
            if what.is_multiple_of(3) {
                let button = &mut buttons[self.dice.next() as usize % 20];
                *button = !*button;
            }
            if (what >> 8).is_multiple_of(2) {
                let (axis, value) = (self.dice.next() as usize % 20, self.dice.next());
                let end = [0.0, 1.0, -1.0].get(value as usize % 5);
                analogs[axis] = end.copied().unwrap_or_else(|| (((value >> 8) % 2001) as i32 - 1000) as f32 / 1000.0);
            }
        }
        let other = self.dice.next();
        for (key, shift) in self.keys.iter_mut().zip([0, 8]) {
            *key ^= (other >> shift).is_multiple_of(9);
        }
        if (other >> 16).is_multiple_of(5) {
            self.mouse_x = ((self.dice.next() % 201) as i32 - 100) as f32 / 50.0;
        }
    }
}

impl Pad {
    fn change(&mut self, dice: &mut Dice) {
        let what = dice.next();
        self.connected ^= what.is_multiple_of(89);
        if (what >> 8).is_multiple_of(4) {
            self.state.buttons ^= 1 << (dice.next() % 16);
        }
        if (what >> 12).is_multiple_of(6) {
            self.state.triggers = (dice.next() as u16).to_le_bytes();
        }
        let mut thumb = || {
            let value = dice.next();
            [value as i16, (value >> 16) as i16]
        };
        if (what >> 16).is_multiple_of(3) {
            self.state.left_thumb = thumb();
        }
        if (what >> 20).is_multiple_of(3) {
            self.state.right_thumb = thumb();
        }
        if (what >> 24).is_multiple_of(40) {
            self.state = RawState::default();
        }
    }
}

fn yes(value: bool) -> &'static str {
    if value { "True" } else { "False" }
}

fn adjust(manager: &mut InputManager, value: f32) {
    for device in manager.devices_mut().filter(|device| device.is_known) {
        for stick in [&mut device.left_stick, &mut device.right_stick] {
            stick.set_state_threshold(value / 2.0);
            stick.set_lower_dead_zone(value / 2.0);
            stick.set_upper_dead_zone(1.0 - value / 4.0);
            stick.set_sensitivity(value);
        }
        device.controls_mut()[0].set_state_threshold(value);
    }
}

fn bits<const COUNT: usize>(values: [f32; COUNT]) -> String {
    values.map(|value| format!("{:08x}", value.to_bits())).join(" ")
}

fn of_a_stick(stick: &TwoAxisInputControl) -> String {
    let settings = [stick.lower_dead_zone(), stick.upper_dead_zone(), stick.sensitivity(), stick.state_threshold()];
    format!(
        "{} {} {} {} {} {} {}\n",
        bits([stick.value().x, stick.value().y]),
        [stick.is_pressed(), stick.last_state(), stick.has_changed()].map(yes).join(" "),
        stick.update_tick(),
        bits([stick.angle()]),
        [stick.was_pressed(), stick.was_released()].map(yes).join(" "),
        bits([stick.last_value().x, stick.last_value().y]),
        bits(settings),
    )
}

fn of_a_control(own: &InputControl) -> String {
    let states = [own.was_pressed(), own.was_released(), own.was_repeated(), own.has_changed()];
    let settings = [own.lower_dead_zone(), own.upper_dead_zone(), own.sensitivity(), own.state_threshold()];
    format!(
        "{} {} {} {} {} {} {}\n",
        own.handle,
        own.target as u16,
        bits([own.value(), own.last_value(), own.raw_value()]),
        states.map(yes).join(" "),
        own.update_tick(),
        [own.is_analog(), own.is_standard()].map(yes).join(" "),
        bits(settings),
    )
}

fn note(manager: &InputManager, frame: usize, text: &mut String) -> std::fmt::Result {
    let active = manager.active_device().map_or("", |device| &device.meta);
    writeln!(text, "{frame} {active} {}", yes(manager.command_was_pressed()))?;
    for device in manager.devices() {
        let button = device.any_button().map_or("None", |button| &button.handle);
        let (name, meta, order, tick) = (&device.name, &device.meta, device.sort_order, device.last_change_tick());
        let buttons =
            [device.any_button_was_pressed(), device.any_button_was_released(), device.any_button_is_pressed()];
        let commands = [
            device.is_attached(),
            device.command_is_pressed(),
            device.command_was_released(),
            device.has_control(InputControlType::Action1),
        ];
        let (class, style) = (device.device_class as i32, device.device_style as i32);
        let (buttons, commands) = (buttons.map(yes).join("|"), commands.map(yes).join("|"));
        writeln!(text, "{name}|{meta}|{order}|{tick}|{button}|{buttons}|{class}|{style}|{commands}")?;
        for stick in [&device.left_stick, &device.right_stick, &device.d_pad, device.direction()] {
            text.push_str(&of_a_stick(stick));
        }
        text.extend(device.controls().iter().map(of_a_control));
    }
    Ok(())
}

fn fingerprint(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

fn play() -> Vec<String> {
    let mut desk = Desk {
        dice: Dice(2_463_534_242),
        realtime_since_startup: 0.0,
        joystick_names: &[],
        pads: Default::default(),
        buttons: [[false; 20]; 4],
        analogs: [[0.0; 20]; 4],
        keys: [false; 2],
        mouse_x: 0.0,
    };
    let mut manager = InputManager::new(Platform::new("Windows 10 Pro 64Bit Build 9200", 9200), &desk);
    let mut metas = HashMap::new();
    let (mut rows, mut text) = (vec![], String::new());
    for frame in 0..FRAMES {
        desk.change(frame);
        manager.invert_y_axis = frame >= 5000;
        manager.suspend_in_background = frame >= 4000;
        if frame == 3000 {
            desk.pads.iter_mut().for_each(|pad| pad.connected = false);
            manager.reload(&desk);
            manager.take_device_changes();
        }
        if frame % 173 == 70 {
            manager.on_level_was_loaded(&desk);
        }
        if let 100 | 101 = frame % 211 {
            manager.on_application_focus(frame % 211 == 101);
        }
        if let 50 | 53 = frame % 307 {
            manager.set_enabled(frame % 307 == 53);
        }
        if frame % 97 == 30 {
            adjust(&mut manager, (frame % 10) as f32 / 10.0);
        }
        manager.update_internal(&desk);
        let changes = manager.take_device_changes();
        metas.extend(manager.devices().map(|device| (device.id, device.meta.clone())));
        for change in changes {
            let (what, id) = match change {
                DeviceChange::Attached(id) => ("attached", id),
                DeviceChange::Detached(id) => ("detached", id),
            };
            writeln!(text, "{what} {}", metas[&id]).expect("a string takes it");
        }
        note(&manager, frame, &mut text).expect("a string takes it");
        if frame % FRAMES_IN_A_ROW == FRAMES_IN_A_ROW - 1 {
            rows.push(std::mem::take(&mut text));
        }
    }
    rows
}

#[test]
fn controllers_give_the_input_that_they_give_in_the_game() {
    let found = play();
    if let Some(path) = std::env::var_os("DEVICES_TEXT") {
        std::fs::write(path, found.concat()).expect("the text is written");
    }
    let rows: Vec<String> = found
        .iter()
        .zip(1..)
        .map(|(text, row)| format!("{}\t{:016x}", row * FRAMES_IN_A_ROW, fingerprint(text)))
        .collect();
    let wanted: Vec<&str> = include_str!("devices.tsv").lines().skip(1).collect();
    assert_eq!(rows, wanted);
}
