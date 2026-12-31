use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

use sf_physics::math::Quat;
use sf_runtime::{single_to_string, single_with_decimals};

use crate::analog_snapshot::RawControls;
use crate::answers::{Answers, compare, list, yes};
use crate::code_writer::{is_white_space, trimmed};
use crate::dice::Dice;
use crate::*;

fn bits(numbers: impl IntoIterator<Item = f32>) -> String {
    let bits = |number: f32| if number.is_nan() { "NaN".into() } else { format!("{:08x}", number.to_bits()) };
    numbers.into_iter().map(bits).collect::<Vec<_>>().join(",")
}

fn hex(bytes: &[u8]) -> String {
    let digits: Vec<String> = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("x{}", digits.concat())
}

fn between(dice: &mut Dice, below: i32) -> f64 {
    f64::from(dice.roll(below.cast_unsigned() * 2 + 1).cast_signed() - below)
}

fn any(dice: &mut Dice) -> f32 {
    const SPECIAL: [f32; 14] = [
        0.0,
        -0.0,
        1.0,
        -1.0,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        0.05,
        0.95,
        1.25,
        2.675,
        999_999.9,
        9_999_999.0,
        1e-5,
    ];
    match dice.roll(6) {
        0 => dice.of(&SPECIAL),
        1 => (between(dice, 2000) / 100.0) as f32,
        2 => (between(dice, 1000) / 1000.0) as f32,
        3 => (f64::from(dice.roll(2_000_000)) / 7.0) as f32,
        4 => (between(dice, 1000) / 7e6) as f32,
        _ => {
            let low = dice.roll(i32::MAX.cast_unsigned());
            f32::from_bits(low ^ if dice.chance() { 1 << 31 } else { 0 })
        }
    }
}

#[test]
fn numbers() {
    compare("InControl.Numbers", |dice, answers| {
        let own = any(dice);
        let texts = [single_to_string(own), single_with_decimals(own, 1), single_with_decimals(own, 2)];
        answers.say(format_args!("{} {}", bits([own]), texts.join(" ")));
    });
}

#[test]
fn helpers() {
    use utility::{
        apply_smoothing, array_expand, array_resize, is_32_bit, is_64_bit, max, min, next_power_of_two,
        plugin_file_extension, vectors_are_approximately_the_same,
    };
    compare("InControl.Utility", |dice, answers| {
        let [one, two, three] = [(); 3].map(|()| any(dice));
        let seconds = dice.of(&[1.0, 0.0, 0.5, 0.05, 1.0 / 60.0]);
        let smooth = apply_smoothing(one, two, seconds, dice.of(&[1.0, 1.0, 0.0, 0.3]));
        let least = min(min(one, two), min(three, seconds));
        let most = max(max(one, two), max(three, seconds));
        answers.say(bits([smooth, min(one, two), max(one, two), least, most]));
        let one = Vector2 { x: dice.of(&[0.0, 1e-8, 2e-7]), y: 1.0 };
        let other = Vector2 { x: 0.0, y: dice.of(&[1.0, 0.999_999_94, 1.1]) };
        answers.say(yes(vectors_are_approximately_the_same(one, other)));
        let sizes = [
            dice.roll(5).cast_signed(),
            dice.roll(3000).cast_signed(),
            1_i32 << dice.roll(31),
            -dice.roll(9).cast_signed(),
            i32::MAX,
        ];
        let size = dice.of(&sizes);
        let unsigned = NativeInputDeviceManager::next_power_of_two(size.cast_unsigned());
        answers.say(format_args!("{} {unsigned}", next_power_of_two(size)));
        let mut all = dice.some(1, 5, |_, index| 1 + index);
        let mut fresh = all.clone();
        let room = dice.roll(12);
        array_resize(&mut all, room as usize);
        array_expand(&mut fresh, room as usize);
        answers.say(format_args!("{} {}", list(all), list(fresh)));
        let mut into = [0; 6];
        let length = 1 + dice.roll(4) as usize;
        marshal_utility::copy(&[size.cast_unsigned(), room, u32::MAX, 7], &mut into, length);
        answers.say(list(into));
        answers.say(format_args!("{} {} {}", plugin_file_extension(), yes(is_32_bit()), yes(is_64_bit())));
    });
}

const RANGES: [InputRangeType; 10] = [
    InputRangeType::None,
    InputRangeType::MinusOneToOne,
    InputRangeType::OneToMinusOne,
    InputRangeType::ZeroToOne,
    InputRangeType::ZeroToMinusOne,
    InputRangeType::OneToZero,
    InputRangeType::MinusOneToZero,
    InputRangeType::ZeroToNegativeInfinity,
    InputRangeType::ZeroToPositiveInfinity,
    InputRangeType::Everything,
];

fn a_combo(dice: &mut Dice) -> KeyCombo {
    let key = |dice: &mut Dice, below: u32| KEY_LIST[1 + dice.roll(below) as usize].key;
    let included = dice.some(0, 8, |dice, _| key(dice, 110));
    let excluded: Vec<Key> = (0..dice.roll(4)).map(|_| key(dice, 12)).collect();
    KeyCombo::with(&included).and_not(&excluded)
}

fn named_controls() -> Vec<InputControlType> {
    let has_a_name = |own: &InputControlType| own.name().parse::<u32>().is_err() && *own != InputControlType::Count;
    InputControlType::ALL.iter().copied().filter(has_a_name).collect()
}

#[test]
fn names() {
    let controls = named_controls();
    compare("InControl.Names", |dice, answers| {
        let combo = a_combo(dice);
        let included = (0..combo.include_count()).filter_map(|index| combo.get_include(index)).map(|key| key as i32);
        let excluded = (0..combo.exclude_count()).filter_map(|index| combo.get_exclude(index)).map(|key| key as i32);
        answers.say(format_args!(
            "{} {} {} {} {}",
            combo.hash_code(),
            combo.include_count(),
            combo.exclude_count(),
            list(included),
            list(excluded)
        ));
        let first = if dice.chance() { 400 } else { 500 };
        let control = InputControlType::at(first + dice.roll(20)).expect("one of twenty");
        let unknown = UnknownDeviceControl { control, source_range: dice.of(&RANGES).into() };
        answers.say(format_args!("{} {} {unknown}", unknown.hash_code(), unknown.index()));
        let control = dice.of(&controls);
        let sources = [
            BindingSource::Device(control),
            BindingSource::Key(combo),
            BindingSource::Mouse(dice.of(&Mouse::ALL)),
            BindingSource::UnknownDevice(unknown),
        ];
        answers.say(sources.map(|own| own.hash_code().to_string()).join(" "));
        let [major, minor, patch] = [9, 20, 40].map(|below| dice.roll(below).cast_signed());
        let any_build = dice.roll(100).cast_signed();
        let version = VersionInfo::new(major, minor, patch, dice.of(&[0, 0, 8995, any_build]));
        answers.say(format_args!("{} {version} {}", version.hash_code(), version.to_short_string()));
        answers.say(format_args!("{} {}", VersionInfo::in_control_version(), VersionInfo::unity_version()));
        name_a_control(control.name().as_str(), control as i32, &controls, dice, answers);
        let [a, b, c] = [i32::MAX.cast_unsigned(), 30000, 30000].map(|below| u128::from(dice.roll(below)));
        let last = u128::from(dice.roll(256));
        answers.say(Guid(a << 96 | b << 80 | c << 64 | 0x0102_0304_0506_0700 | last));
        let range = InputRange::from(dice.of(&RANGES));
        let value = any(dice);
        answers.say(format_args!("{} {}", yes(range.includes(value)), yes(range.excludes(value))));
    });
}

fn name_a_control(control: &str, number: i32, controls: &[InputControlType], dice: &mut Dice, answers: &mut Answers) {
    let two = format!("{control}, {}", dice.of(controls).name());
    let texts = [
        control.to_owned(),
        format!(" {control} "),
        number.to_string(),
        two,
        "leftstickup".into(),
        String::new(),
        "Nothing".into(),
        format!("{control}x"),
        " 7 ".into(),
        "7,8".into(),
        "+7".into(),
        "-7".into(),
        "0x7".into(),
    ];
    let name = dice.of(&texts);
    match get_input_control_type_by_name(&name) {
        Some(number) => {
            let known = InputControlType::at(number.cast_unsigned());
            answers.say(known.map_or_else(|| number.to_string(), InputControlType::name));
        }
        None => answers.say(format_args!("the control of {name} fails")),
    }
}

#[derive(Default)]
struct Desk {
    keys: Vec<KeyCode>,
    mouse_buttons: Vec<usize>,
    axis: Option<(&'static str, f32)>,
    gyro: UnityGyroAxisSource,
    joysticks: Vec<String>,
    buttons: BTreeSet<(usize, usize)>,
    analogs: BTreeMap<(usize, usize), f32>,
}

impl Input for Desk {
    fn realtime_since_startup(&self) -> f32 {
        0.0
    }
    fn joystick_names(&self) -> Vec<String> {
        self.joysticks.clone()
    }
    fn joystick_button(&self, joystick_id: usize, button: usize) -> bool {
        self.buttons.contains(&(joystick_id, button))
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
    fn axis_raw(&self, name: &str) -> f32 {
        self.axis.filter(|(own, _)| *own == name).map_or(0.0, |(_, value)| value)
    }
    fn game_pad_state(&self, _: usize) -> GamePadState {
        GamePadState::default()
    }
    fn set_vibration(&self, _: usize, _: f32, _: f32) {}
    fn gyro(&self) -> UnityGyroAxisSource {
        self.gyro
    }
}

struct NoControls;

impl RawControls for NoControls {
    fn num_unknown_buttons(&self) -> usize {
        0
    }
    fn num_unknown_analogs(&self) -> usize {
        0
    }
    fn read_raw_button_state(&self, _: usize) -> bool {
        false
    }
    fn read_raw_analog_value(&self, _: usize) -> f32 {
        0.0
    }
}

const KEYS: [KeyCode; 3] = [KeyCode::W, KeyCode::LeftShift, KeyCode::Return];

fn turned(dice: &mut Dice) -> Quat {
    let [x, y, z, w] = [(); 4].map(|()| (between(dice, 100) / 100.0) as f32);
    Quat { x, y, z, w }
}

#[test]
fn sources() {
    compare("InControl.Sources", |dice, answers| {
        let mut desk = Desk { keys: KEYS.into_iter().filter(|_| dice.chance()).collect(), ..Desk::default() };
        let button = dice.roll(3) as usize;
        desk.mouse_buttons = (0..3).filter(|_| dice.chance()).collect();
        let axis = dice.of(&["mouse x", "mouse y", "mouse z"]);
        desk.axis = Some((axis, dice.of(&[0.0, 1e-8, 0.3, -2.0])));
        let sources = [
            InputControlSource::UnityKeyCodeAxis { negative: KEYS[0], positive: KEYS[1] },
            InputControlSource::UnityKeyCodeCombo(&[KeyCode::W, KeyCode::LeftShift]),
            InputControlSource::UnityKeyCode(&[KeyCode::LeftShift, KeyCode::Return]),
            InputControlSource::UnityMouseButton(button),
            InputControlSource::UnityMouseAxis(axis),
            key_code_button(&KEYS),
            key_code_combo_button(&KEYS),
            MOUSE_BUTTON1,
            MOUSE_Y_AXIS,
        ];
        let read = |own: InputControlSource, desk: &Desk| {
            (own.get_value(desk, &NoControls), yes(own.get_state(desk, &NoControls)))
        };
        answers
            .say(list(sources.map(|own| read(own, &desk)).map(|(value, state)| format!("{} {state}", bits([value])))));
        desk.gyro = UnityGyroAxisSource::new(turned(dice));
        if dice.chance() {
            desk.gyro.attitude = turned(dice);
        }
        desk.gyro.calibrate();
        desk.gyro.attitude = turned(dice);
        let [x, y] = [GyroAxis::X, GyroAxis::Y].map(|axis| read(InputControlSource::UnityGyroAxis(axis), &desk));
        answers.say(format_args!("{} {} {}", bits([x.0, y.0]), x.1, y.1));
        let own = custom_input_device_profile();
        let profile = &own.profile;
        answers.say(format_args!(
            "{} {} {} {} {} {} {} {} {} {} {}",
            profile.name.expect("a name"),
            profile.meta.expect("a meta"),
            list(profile.include_platforms),
            bits([profile.sensitivity, profile.lower_dead_zone, profile.upper_dead_zone]),
            yes(own.is_joystick()),
            yes(own.has_joystick_name("a")),
            yes(own.has_last_resort_regex("a")),
            yes(own.has_joystick_or_regex_name("a")),
            profile.analog_count(),
            profile.button_count(),
            yes(own.is_not_joystick()),
        ));
    });
}

fn a_control(dice: &mut Dice) -> InputControl {
    let target = dice.of(&[InputControlType::LeftStickLeft, InputControlType::Action1]);
    let mut own = InputControl::with_passive("side", target, dice.chance());
    own.set_lower_dead_zone(dice.of(&[0.0, 0.2, 0.3]));
    own.set_upper_dead_zone(dice.of(&[1.0, 0.9, 0.6]));
    own.raw = dice.one_in(4);
    own
}

#[test]
fn controls() {
    compare("InControl.Controls", |dice, answers| {
        let mut state = InputControlState::default();
        state.set(dice.of(&[0.0, 1e-8, -0.2, 1.0]));
        answers.say(format_args!("{} {}", yes(state.state), bits([state.value, state.raw_value])));
        let mut sides = [(); 2].map(|()| a_control(dice));
        let mut own = InputControl::with_passive("both", InputControlType::LeftStickX, dice.chance());
        for number in 1..5 {
            let tick = Tick { number, realtime_since_startup: 0.0, invert_y_axis: false };
            for side in &mut sides {
                side.commit_with_value(dice.of(&[0.0, 0.1, 0.4, -0.7, 1.0]), tick);
            }
            own.commit_with_sides(&sides[0], &sides[1], tick);
            answers.say(format_args!(
                "{} {} {} {} {}",
                yes(own.passive),
                yes(own.raw),
                bits([own.lower_dead_zone(), own.upper_dead_zone(), own.raw_value(), own.value()]),
                yes(own.is_pressed()),
                yes(own.has_changed()),
            ));
        }
        let about: UserData = match dice.roll(3) {
            0 => Some(std::rc::Rc::new("something")),
            1 => Some(std::rc::Rc::new("7")),
            _ => None,
        };
        let text =
            |own: &UserData| own.as_ref().and_then(|own| own.downcast_ref::<&str>()).map_or("nothing", |own| *own);
        let _bindings: Vec<u32> = (0..6).map(|_| dice.roll(6)).collect();
        let mut set = PlayerActionSet::default();
        set.user_data.clone_from(&about);
        let manager = InputManager::not_set_up(Platform::new("Windows 10", 0));
        let [one, two] = ["one", "two"].map(|name| set.create_player_action(name, &manager));
        let lean = set.create_one_axis_player_action(one, two);
        let sides = Directions { negative_x: one, positive_x: two, negative_y: one, positive_y: two };
        let moves = set.create_two_axis_player_action(sides);
        set.action_mut(one).user_data.clone_from(&about);
        set.two_axis_action_mut(moves).user_data.clone_from(&about);
        set.one_axis_action_mut(lean).user_data = about;
        let all = [
            &set.user_data,
            &set.action(one).user_data,
            &set.two_axis_action(moves).user_data,
            &set.one_axis_action(lean).user_data,
        ];
        for name in ["one", "nobody"] {
            let found = set.get_player_action_by_name(name);
            answers.say(yes(found.is_none()));
            answers.say(found.map_or_else(|| format!("{name} fails"), |_| "submit".to_owned()));
        }
        let failure = InControlException::with_inner("outside", Box::new(InControlException::new("inside")));
        let inside = failure.source().expect("the other one");
        answers.say(format_args!("{failure} {inside} {}", yes(inside.source().is_none())));
        answers.say(all.map(text).join(" "));
    });
}

#[test]
fn code_writer() {
    const CODES: [&str; 14] = [
        "",
        " ",
        "a",
        "a\nb",
        " a \r\n\r\nb \n",
        "\n",
        "\r\n",
        "\r",
        "a\rb",
        "\tif (x)\n{\n\n}\n",
        "\u{a0}",
        "\u{200b}",
        " \u{2028}x\u{3000} ",
        "\u{85}y\u{180e}",
    ];
    let mut has_begun = false;
    compare("InControl.CodeWriter", |dice, answers| {
        if !std::mem::replace(&mut has_begun, true) {
            let all = (0..=0xffff_u32).filter_map(char::from_u32);
            answers.say(list(all.clone().filter(|own| is_white_space(*own)).map(|own| own as u32)));
            answers.say(list(all.filter(|own| trimmed(&own.to_string()).is_empty()).map(|own| own as u32)));
        }
        let mut own = CodeWriter::default();
        let mut indent = 0;
        for index in 0..12 {
            let code = dice.of(&CODES);
            match dice.roll(8) {
                0 => {
                    own.increase_indent();
                    indent += 1;
                }
                1 if indent > 0 => {
                    own.decrease_indent();
                    indent -= 1;
                }
                1 => {}
                2 => own.append(code),
                3 => own.append_trimmed(dice.chance(), code),
                4 => own.append_line(code),
                5 => own.append_lines(dice.roll(3) as usize),
                6 => own.append_format(format_args!("a = {index};\n")),
                _ => own.append_line_format(format_args!("b = {index};")),
            }
        }
        answers.say(own);
    });
}

#[test]
fn queue() {
    compare("InControl.ThreadSafeQueue", |dice, answers| {
        let own = if dice.chance() {
            ThreadSafeQueue::default()
        } else {
            ThreadSafeQueue::with_capacity(1 + dice.roll(4) as usize)
        };
        for index in 0..30 {
            match dice.roll(6) {
                0 => {
                    let found = own.dequeue();
                    answers.say(format_args!("{} {}", yes(found.is_some()), found.unwrap_or(0)));
                }
                1 => answers.say(own.dequeue_or_default()),
                2 => {
                    if dice.one_in(3) {
                        let mut all = vec![-1];
                        let count = own.dequeue_into(&mut all);
                        answers.say(format_args!("{count} {}", list(all)));
                    }
                }
                _ => own.enqueue(index),
            }
        }
    });
}

fn tell_a_console(own: &InputDevice, answers: &mut Answers) {
    answers.say(format_args!(
        "{} {} {} {:?} {} {}",
        own.name,
        own.meta,
        own.sort_order,
        own.device_class,
        own.device_style.name(),
        yes(own.is_attached())
    ));
    for control in own.controls() {
        let name = control.target.name();
        let found = own.get_control_by_name(&name).expect("it is there");
        let dead_zones = bits([control.lower_dead_zone(), control.upper_dead_zone()]);
        answers.say(format_args!("{name} {} {dead_zones}", found.handle));
    }
}

#[test]
fn consoles() {
    compare("InControl.Consoles", |_, answers| {
        let mut attached = AttachedDevices::default();
        let console = Platform::new("Xbox One", 0);
        let mut xbox = XboxOneInputDeviceManager::enable(&console, &mut attached).expect("the console");
        let mut ouya = OuyaEverywhereDeviceManager::default();
        xbox.update(&mut attached);
        ouya.update(&mut attached);
        for own in &xbox.devices {
            tell_a_console(&own.device, answers);
            let names = (0..16).map(|id| own.analog_axis_name_for_id(id).unwrap_or("nothing"));
            let is_connected = yes(XboxOneInputDevice::is_connected());
            answers.say(format_args!("{is_connected} 0 {} {}", own.joystick_id(), list(names)));
        }
        for own in &ouya.devices {
            tell_a_console(&own.device, answers);
            answers.say(format_args!("{} {}", yes(OuyaEverywhereDevice::is_connected()), own.device_index()));
        }
        let windows = Platform::new("Windows 10", 0);
        let is_enabled = XboxOneInputDeviceManager::enable(&windows, &mut attached).is_some();
        answers.say(format_args!("{} 0", yes(is_enabled)));
    });
}

struct Registry {
    keys: BTreeMap<&'static str, RegistryKey>,
    is_readable: bool,
}

impl LocalMachine for Registry {
    fn open_sub_key(&self, path: &str) -> Result<Option<RegistryKey>, KeyUnreadable> {
        if self.is_readable { Ok(self.keys.get(path).cloned()) } else { Err(KeyUnreadable) }
    }
}

const VERSION: &str = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";

fn registry(values: &[(&str, Option<&str>)]) -> Registry {
    let there = values.iter().filter_map(|(name, value)| Some(((*name).to_owned(), (*value)?.to_owned())));
    Registry { keys: BTreeMap::from([(VERSION, there.collect())]), is_readable: true }
}

#[test]
fn files() {
    let path = std::env::temp_dir().join(format!("sf-incontrol-{}", Guid::new_guid()));
    compare("InControl.Files", |dice, answers| {
        let separator = dice.of(&["", "\n", "\r\n"]);
        let text = dice.some(0, 4, |dice, _| dice.of(&["a line", "", "å 画", "\u{1f600}"])).join(separator);
        utility::write_to_file(&path, &text).expect("the file is written");
        let written = std::fs::read(&path).expect("the file is there");
        answers.say(hex(&written));
        let others: [&[u8]; 6] = [
            &[0xef, 0xbb, 0xbf, 65],
            &[0xff, 0xfe, 65, 0, 0x3b, 0x75],
            &[0xfe, 0xff, 0, 65, 0x75, 0x3b],
            &[65, 0xff, 66],
            &[],
            &written,
        ];
        std::fs::write(&path, dice.of(&others)).expect("the file is written");
        answers.say(hex(utility::read_from_file(&path).expect("the file is there").as_bytes()));
        let machine = registry(&[("ProductName", Some("a name"))]);
        let found = [
            hklm_get_string(&machine, "SOFTWARE\\There is no such key", "ProductName").as_deref() == Some(""),
            hklm_get_string(&machine, VERSION, "There is no such value").is_none(),
            hklm_get_string(&machine, VERSION, "ProductName").as_deref() == Some("a name"),
        ];
        answers.say(found.map(yes).join(" "));
    });
    std::fs::remove_file(path).expect("the file is there");
}

#[test]
fn windows_version() {
    compare("InControl.WindowsVersion", |dice, answers| {
        let product = dice.of(&[None, Some(""), Some("Windows 10 Pro"), Some("Windows 7")]);
        let service_pack = dice.of(&[None, Some(""), Some("Service Pack 1")]);
        let machine = registry(&[("ProductName", product), ("CSDVersion", service_pack)]);
        answers.say(get_windows_version(&machine, utility::is_32_bit(), 9200, "An OS"));
    });
    let locked = Registry { keys: BTreeMap::new(), is_readable: false };
    assert_eq!(get_windows_version(&locked, false, 9200, "An OS"), "An OS");
}

#[test]
fn debugger() {
    compare("InControl.Debugger", |dice, answers| {
        let mut desk = Desk {
            joysticks: dice.some(0, 3, |dice, _| dice.of(&["Pad", "", "Stick \"7\""]).to_owned()),
            ..Desk::default()
        };
        for _ in 0..12 {
            desk.buttons.insert((1 + dice.roll(3) as usize, dice.roll(20) as usize));
        }
        for _ in 0..12 {
            let place = (1 + dice.roll(3) as usize, dice.roll(20) as usize);
            desk.analogs.insert(place, any(dice));
        }
        let width = dice.of(&[640, 1281]);
        for Label { place, text, color } in TestInputManager::default().draw_unity_input_debugger(&desk, width) {
            let place = bits([place.x, place.y, place.width, place.height]);
            answers.say(format_args!("label {place} {} {text}", bits(color)));
        }
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Single,
    Manager,
}

#[derive(Default)]
struct Scene {
    names: BTreeMap<u32, String>,
    parts: Vec<(ObjectId, u32, Option<Part>)>,
    next: u32,
    told: Vec<String>,
    short_name: &'static str,
    prefab: Option<bool>,
}

impl Scene {
    fn next(&mut self) -> u32 {
        self.next += 1;
        self.next
    }

    fn add(&mut self, game_object: u32, part: Part) -> ObjectId {
        let id = ObjectId(self.next());
        self.parts.push((id, game_object, Some(part)));
        id
    }

    fn holder(&self, component: ObjectId) -> u32 {
        self.parts.iter().find(|(id, ..)| *id == component).expect("it is there").1
    }

    fn singles(&self) -> impl DoubleEndedIterator<Item = &(ObjectId, u32, Option<Part>)> {
        self.parts.iter().filter(|(_, _, part)| *part == Some(Part::Single))
    }

    fn name_of(&self, component: Option<ObjectId>) -> &str {
        let holder = component.filter(|component| self.is_alive(*component)).map(|component| self.holder(component));
        holder.map_or("nothing", |holder| &self.names[&holder])
    }
}

impl SingletonScene for Scene {
    fn find_objects_of_type(&self) -> Vec<ObjectId> {
        self.singles().rev().map(|(id, ..)| *id).collect()
    }
    fn find_object_of_the_required_type(&self) -> Option<ObjectId> {
        let mut newest_first = self.parts.iter().rev();
        newest_first.find(|(_, _, part)| *part == Some(Part::Manager)).map(|(_, holder, _)| ObjectId(*holder))
    }
    fn create_game_object(&mut self, name: &str) -> ObjectId {
        let own = self.next();
        self.names.insert(own, name.into());
        ObjectId(own)
    }
    fn instantiate_prefab(&mut self, name: &str) -> Result<Option<ObjectId>, NoPrefab> {
        let is_whole = self.prefab.ok_or(NoPrefab)?;
        let own = self.create_game_object(&format!("{name}(Clone)"));
        if is_whole {
            self.add(own.0, Part::Single);
        }
        Ok(Some(own))
    }
    fn is_alive(&self, object: ObjectId) -> bool {
        self.parts.iter().any(|(id, ..)| *id == object)
    }
    fn set_name(&mut self, game_object: ObjectId, name: &str) {
        self.names.insert(game_object.0, name.into());
    }
    fn get_component(&self, game_object: ObjectId) -> Option<ObjectId> {
        self.singles().find(|(_, holder, _)| *holder == game_object.0).map(|(id, ..)| *id)
    }
    fn add_component(&mut self, game_object: ObjectId) -> ObjectId {
        self.add(game_object.0, Part::Single)
    }
    fn destroy_game_object_of(&mut self, component: ObjectId) {
        let holder = self.holder(component);
        self.told.push(format!("destroys {}", self.names[&holder]));
        self.parts.retain(|(_, own, _)| *own != holder);
    }
    fn destroy_component(&mut self, component: ObjectId) {
        let name = &self.names[&self.holder(component)];
        self.told.push(format!("destroys {name}.{}", self.short_name));
        self.parts.retain(|(own, ..)| *own != component);
    }
    fn log(&mut self, _: LogMessageType, text: String) {
        self.told.push(format!("logs {text}"));
    }
}

#[test]
fn singletons() {
    compare("InControl.Singletons", |dice, answers| {
        dice.roll(1_000_000);
        let (short_name, mut single) = match dice.roll(3) {
            0 => ("Lonely", SingletonMonoBehavior::new("Library+Lonely", None, None)),
            1 => ("Needy", SingletonMonoBehavior::new("Library+Needy", Some("InControlManager"), None)),
            _ => ("Ready", SingletonMonoBehavior::new("Library+Ready", None, Some("a prefab"))),
        };
        let has_the_prefab = !dice.one_in(3);
        let is_whole = dice.chance();
        let mut scene = Scene { short_name, prefab: has_the_prefab.then_some(is_whole), ..Scene::default() };
        let mut all = vec![];
        for index in 0..10 {
            scene.told.clear();
            match dice.roll(7) {
                0 => {
                    let holder = scene.create_game_object(&format!("own {index}"));
                    all.push(scene.add_component(holder));
                }
                1 => {
                    if dice.chance() {
                        let holder = scene.create_game_object("the manager");
                        scene.add(holder.0, Part::Manager);
                    }
                }
                2 => match single.get_instance(&mut scene) {
                    Ok(found) => answers.say(format_args!("one {}", scene.name_of(found))),
                    Err(NoPrefab) => answers.say("one fails"),
                },
                what @ 3..=5 if !all.is_empty() => {
                    let own = dice.of(&all);
                    if what == 3 {
                        let is_alone = single.enforce_singleton(own, &mut scene).ok();
                        answers.ask("EnforceSingleton", is_alone.map(|is_alone| yes(is_alone).into()));
                    } else if what == 4 {
                        let is_alone = single.enforce_singleton_component(own, &mut scene);
                        answers.ask("EnforceSingletonComponent", Some(yes(is_alone).into()));
                    } else {
                        single.on_destroy();
                    }
                }
                _ => {}
            }
            all.retain(|own| scene.is_alive(*own));
            let names = scene.singles().map(|(_, holder, _)| &scene.names[holder]);
            answers.say(format_args!("{} {}", list(&scene.told), list(names)));
        }
    });
}
