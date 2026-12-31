use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use sf_incontrol::{Input, InputManager, KEY_LIST, KeyCode, Platform};
use sf_xinputdotnetpure::{Imports, PluggedIn, RawState};

const ATTACHED: [&[&str]; 5] = [
    &["Controller (XBOX 360 For Windows)", "Wireless Controller", "", "Some Pad of 2031"],
    &["Wireless Controller", "SAILI Simulator --- XTR5.5+G2+FMS Controller"],
    &[],
    &["My Webcam", "MotioninJoy Virtual Game Controller", "USB 2-axis 8-button gamepad  ", "Controller (Gamepad F310)"],
    &["Generic   USB  Joystick  ", "Controller (Xbox One For Windows)", "Wireless Controller", "Wireless Controller"],
];

pub struct Dice(u32);

impl Dice {
    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    pub fn roll(&mut self, sides: usize) -> usize {
        self.next() as usize % sides
    }

    fn speed(&mut self) -> f32 {
        ((self.next() % 201) as i32 - 100) as f32 / 50.0
    }
}

#[derive(Default)]
struct Pad {
    connected: bool,
    state: RawState,
}

pub struct Desk {
    pub dice: Dice,
    realtime_since_startup: f32,
    joystick_names: &'static [&'static str],
    pads: [Pad; 4],
    plugged_in: Arc<PluggedIn>,
    buttons: [[bool; 20]; 4],
    analogs: [[f32; 20]; 4],
    keys: BTreeMap<KeyCode, bool>,
    mouse_buttons: [bool; 9],
    mouse: [f32; 3],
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
        self.keys.get(&key).is_some_and(|pressed| *pressed)
    }

    fn mouse_button(&self, button: usize) -> bool {
        self.mouse_buttons[button]
    }

    fn axis_raw(&self, axis_name: &str) -> f32 {
        ["mouse x", "mouse y", "mouse z"]
            .iter()
            .zip(self.mouse)
            .find(|(own, _)| **own == axis_name)
            .map_or(0.0, |own| own.1)
    }

    fn x_input(&self) -> Option<Arc<dyn Imports>> {
        Some(Arc::clone(&self.plugged_in) as Arc<dyn Imports>)
    }
}

impl Desk {
    pub fn new(seed: u32) -> Self {
        Self {
            dice: Dice(seed),
            realtime_since_startup: 0.0,
            joystick_names: &[],
            pads: Default::default(),
            plugged_in: Arc::default(),
            buttons: [[false; 20]; 4],
            analogs: [[0.0; 20]; 4],
            keys: BTreeMap::new(),
            mouse_buttons: [false; 9],
            mouse: [0.0; 3],
        }
    }

    pub fn unplug_pads(&mut self) {
        self.pads.iter_mut().for_each(|pad| pad.connected = false);
        self.plug_in();
    }

    fn plug_in(&self) {
        for (number, pad) in self.pads.iter().enumerate() {
            self.plugged_in.set(number, pad.connected.then_some(pad.state));
        }
    }

    pub fn change_keys(&mut self) {
        for _ in 0..3 {
            let key_codes = KEY_LIST[1 + self.dice.roll(110)].key_codes;
            let key_code = key_codes[self.dice.roll(key_codes.len())];
            let pressed = self.dice.roll(4) == 0;
            if key_code != KeyCode::Escape {
                self.keys.insert(key_code, pressed);
            }
        }
        if self.dice.roll(3) == 0 {
            let button = self.dice.roll(self.mouse_buttons.len());
            self.mouse_buttons[button] = self.dice.roll(4) == 0;
        }
        for axis in 1..3 {
            if self.dice.roll(5) == 0 {
                self.mouse[axis] = self.dice.speed();
            }
        }
    }

    fn begin(&mut self, frame: usize) {
        self.realtime_since_startup = (frame + 1) as f32 / 60.0;
        if frame.is_multiple_of(150) {
            self.joystick_names = ATTACHED[frame / 150 % ATTACHED.len()];
        }
    }

    fn let_go(&mut self) {
        self.pads.iter_mut().for_each(|pad| pad.state = RawState::default());
        self.buttons = [[false; 20]; 4];
        self.analogs = [[0.0; 20]; 4];
        self.keys.clear();
        self.mouse_buttons = [false; 9];
        self.mouse = [0.0; 3];
    }

    pub fn press_one(&mut self, frame: usize) {
        self.begin(frame);
        if self.dice.roll(3) == 0 {
            self.let_go();
        }
        let (what, which, side) = (self.dice.roll(12), self.dice.next(), self.dice.next() as usize);
        let index = which as usize;
        match what {
            0 => {
                let key_codes = KEY_LIST[1 + index % 110].key_codes;
                self.keys.insert(key_codes[side % key_codes.len()], true);
            }
            1 => self.mouse_buttons[index % 9] = true,
            2 => self.pads[side % 4].state.gamepad.buttons |= 1 << (which % 16),
            3 => self.pads[side % 4].left_thumb(which),
            4 => self.buttons[side % 4][index % 20] = true,
            5 => self.analogs[side % 4][index % 20] = if (which >> 8).is_multiple_of(2) { 1.0 } else { -1.0 },
            _ => {}
        }
        self.plug_in();
    }

    pub fn change(&mut self, frame: usize) {
        self.begin(frame);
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
        for (key, shift) in [(KeyCode::Escape, 0), (KeyCode::Menu, 8)] {
            *self.keys.entry(key).or_default() ^= (other >> shift).is_multiple_of(9);
        }
        if (other >> 16).is_multiple_of(5) {
            self.mouse[0] = self.dice.speed();
        }
        self.plug_in();
    }
}

pub fn ask_the_pads(manager: &mut InputManager) {
    let pads = manager.x_input_device_manager().expect("Windows has the library");
    pads.stop_worker();
    pads.ask();
}

impl Pad {
    fn left_thumb(&mut self, value: u32) {
        (self.state.gamepad.thumb_lx, self.state.gamepad.thumb_ly) = (value as i16, (value >> 16) as i16);
    }

    fn right_thumb(&mut self, value: u32) {
        (self.state.gamepad.thumb_rx, self.state.gamepad.thumb_ry) = (value as i16, (value >> 16) as i16);
    }

    fn change(&mut self, dice: &mut Dice) {
        let what = dice.next();
        self.connected ^= what.is_multiple_of(89);
        if (what >> 8).is_multiple_of(4) {
            self.state.gamepad.buttons ^= 1 << (dice.next() % 16);
        }
        if (what >> 12).is_multiple_of(6) {
            let triggers = dice.next();
            (self.state.gamepad.left_trigger, self.state.gamepad.right_trigger) =
                (triggers as u8, (triggers >> 8) as u8);
        }
        if (what >> 16).is_multiple_of(3) {
            self.left_thumb(dice.next());
        }
        if (what >> 20).is_multiple_of(3) {
            self.right_thumb(dice.next());
        }
        if (what >> 24).is_multiple_of(40) {
            self.state = RawState::default();
        }
    }
}

pub fn yes(value: bool) -> &'static str {
    if value { "True" } else { "False" }
}

pub fn bits<const COUNT: usize>(values: [f32; COUNT]) -> String {
    values.map(|value| format!("{:08x}", value.to_bits())).join(" ")
}

fn fingerprint(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

pub fn windows() -> Platform {
    Platform::new("Windows 10 Pro 64Bit Build 9200", 9200)
}

pub fn record(name: &str, mut frame: impl FnMut(usize, &mut String) -> std::fmt::Result) -> Vec<String> {
    const FRAMES: usize = 6000;
    const FRAMES_IN_A_ROW: usize = 60;
    let mut texts = vec![String::new(); FRAMES / FRAMES_IN_A_ROW];
    for number in 0..FRAMES {
        frame(number, &mut texts[number / FRAMES_IN_A_ROW]).expect("a string takes it");
    }
    if let Some(folder) = std::env::var_os("SF_TEXTS") {
        std::fs::write(Path::new(&folder).join(name), texts.join("\n")).expect("the texts are written");
    }
    let row = |(text, row): (&String, usize)| format!("{}\t{:016x}", row * FRAMES_IN_A_ROW, fingerprint(text));
    texts.iter().zip(1..).map(row).collect()
}
