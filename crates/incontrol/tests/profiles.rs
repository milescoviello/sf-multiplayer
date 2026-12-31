use std::collections::BTreeSet;
use std::fmt::Write;

use sf_incontrol::profiles::{NATIVE_PROFILES, UNITY_PROFILES};
use sf_incontrol::{
    InputControlMapping, InputControlSource, InputDeviceProfile, InputRange, NativeDeviceDriverType, NativeDeviceInfo,
    NativeInputDeviceManager, NativeInputDeviceMatcher, NativeInputDeviceProfile, Platform, UnityInputDeviceManager,
    UnityInputDeviceProfile, VersionInfo,
};

fn bits(value: f32) -> String {
    format!("f{:08x}", value.to_bits())
}

fn text(value: Option<&str>) -> String {
    value.map_or("null".into(), |value| format!("{value:?}"))
}

fn list<T>(all: &[T], one: impl Fn(&T) -> String) -> String {
    format!("[{}]", all.iter().map(one).collect::<Vec<_>>().join(","))
}

fn list_or_null<T>(all: &[T], one: impl Fn(&T) -> String) -> String {
    if all.is_empty() { "null".into() } else { list(all, one) }
}

fn object(kind: &str, fields: &[(&str, String)]) -> String {
    let mut parts: Vec<String> = fields.iter().map(|(name, value)| format!("{name}:{value}")).collect();
    parts.sort_unstable();
    format!("{kind}{{{}}}", parts.join(","))
}

fn as_in_the_game(name: &str) -> String {
    let renamed = [("Nvidia", "NVIDIA"), ("NintendoNes", "NintendoNES"), ("NintendoSnes", "NintendoSNES")];
    let renamed = renamed.into_iter().chain([("FireTv", "FireTV"), ("Hid", "HID"), ("Usb", "USB")]);
    renamed.fold(name.to_owned(), |name, (ours, theirs)| name.replace(ours, theirs))
}

fn range(range: &InputRange) -> String {
    let types = [
        ("MinusOneToOne", InputRange::MINUS_ONE_TO_ONE),
        ("ZeroToOne", InputRange::ZERO_TO_ONE),
        ("ZeroToMinusOne", InputRange::ZERO_TO_MINUS_ONE),
        ("OneToMinusOne", InputRange::ONE_TO_MINUS_ONE),
        ("OneToZero", InputRange::ONE_TO_ZERO),
        ("MinusOneToZero", InputRange::MINUS_ONE_TO_ZERO),
        ("ZeroToNegativeInfinity", InputRange::ZERO_TO_NEGATIVE_INFINITY),
        ("ZeroToPositiveInfinity", InputRange::ZERO_TO_POSITIVE_INFINITY),
        ("Everything", InputRange::EVERYTHING),
    ];
    let (name, _) = types.iter().find(|(_, known)| known == range).expect("a range of the library");
    let values = [("Value0", bits(range.value0)), ("Value1", bits(range.value1)), ("Type", (*name).into())];
    object("InputRange", &values)
}

fn source(source: InputControlSource) -> String {
    let of = |kind, field, value: String| object(kind, &[(field, value)]);
    match source {
        InputControlSource::UnityButton(index) => of("UnityButtonSource", "ButtonIndex", index.to_string()),
        InputControlSource::UnityAnalog(index) => of("UnityAnalogSource", "AnalogIndex", index.to_string()),
        InputControlSource::UnityKeyCode(keys) => {
            of("UnityKeyCodeSource", "KeyCodeList", list(keys, |key| format!("{key:?}")))
        }
        InputControlSource::UnityMouseButton(id) => of("UnityMouseButtonSource", "ButtonId", id.to_string()),
        InputControlSource::UnityMouseAxis(axis) => of("UnityMouseAxisSource", "MouseAxisQuery", text(Some(axis))),
        InputControlSource::UnityKeyCodeAxis { .. }
        | InputControlSource::UnityKeyCodeCombo(_)
        | InputControlSource::UnityGyroAxis(_) => unreachable!("no profile of the library has it"),
        InputControlSource::NativeButton(index) => of("NativeButtonSource", "ButtonIndex", index.to_string()),
        InputControlSource::NativeAnalog(index) => of("NativeAnalogSource", "AnalogIndex", index.to_string()),
    }
}

fn mapping(own: &InputControlMapping) -> String {
    let fields = [
        ("Source", source(own.source)),
        ("Target", as_in_the_game(&format!("{:?}", own.target))),
        ("Invert", own.invert.to_string()),
        ("Scale", bits(own.scale)),
        ("Raw", own.raw.to_string()),
        ("Passive", own.passive.to_string()),
        ("IgnoreInitialZeroValue", own.ignore_initial_zero_value.to_string()),
        ("Sensitivity", bits(own.sensitivity)),
        ("LowerDeadZone", bits(own.lower_dead_zone)),
        ("UpperDeadZone", bits(own.upper_dead_zone)),
        ("SourceRange", range(&own.source_range)),
        ("TargetRange", range(&own.target_range)),
        ("handle", text(Some(own.handle))),
    ];
    object("InputControlMapping", &fields)
}

fn fields(own: &InputDeviceProfile) -> Vec<(&'static str, String)> {
    let names = |names: &[&str]| list(names, |name| text(Some(name)));
    vec![
        ("Name", text(own.name)),
        ("Meta", text(own.meta)),
        ("AnalogMappings", list(&own.analog_mappings, mapping)),
        ("ButtonMappings", list(&own.button_mappings, mapping)),
        ("IncludePlatforms", names(own.include_platforms)),
        ("ExcludePlatforms", names(own.exclude_platforms)),
        ("MaxSystemBuildNumber", own.max_system_build_number.to_string()),
        ("MinSystemBuildNumber", own.min_system_build_number.to_string()),
        ("DeviceClass", format!("{:?}", own.device_class)),
        ("DeviceStyle", as_in_the_game(&format!("{:?}", own.device_style))),
        ("sensitivity", bits(own.sensitivity)),
        ("lowerDeadZone", bits(own.lower_dead_zone)),
        ("upperDeadZone", bits(own.upper_dead_zone)),
    ]
}

fn version(VersionInfo { major, minor, patch, build }: VersionInfo) -> String {
    let parts = [("Major", major), ("Minor", minor), ("Patch", patch), ("Build", build)];
    object("VersionInfo", &parts.map(|(name, value)| (name, value.to_string())))
}

fn matcher(own: &NativeInputDeviceMatcher) -> String {
    let number = |value: Option<u32>| value.map_or("null".into(), |value| value.to_string());
    let name = |value: Option<String>| value.map_or("null".into(), |value| as_in_the_game(&value));
    let fields = [
        ("VendorID", number(own.vendor_id.map(u32::from))),
        ("ProductID", number(own.product_id.map(u32::from))),
        ("VersionNumber", number(own.version_number)),
        ("DriverType", name(own.driver_type.map(|kind| format!("{kind:?}")))),
        ("TransportType", name(own.transport_type.map(|kind| format!("{kind:?}")))),
        ("NameLiterals", list_or_null(own.name_literals, |name| text(Some(name)))),
        ("NamePatterns", list_or_null(own.name_patterns, |name| text(Some(name)))),
    ];
    object("NativeInputDeviceMatcher", &fields)
}

fn unity(name: &str, own: &UnityInputDeviceProfile) -> String {
    let names = |names: &[&str]| list_or_null(names, |name| text(Some(name)));
    let mut all = fields(&own.profile);
    all.extend([
        ("JoystickNames", names(own.joystick_names)),
        ("JoystickRegex", names(own.joystick_regex)),
        ("LastResortRegex", text(own.last_resort_regex)),
        ("MinUnityVersion", version(own.min_unity_version)),
        ("MaxUnityVersion", version(own.max_unity_version)),
    ]);
    object(name, &all)
}

fn native(name: &str, own: &NativeInputDeviceProfile) -> String {
    let mut all = fields(&own.profile);
    all.push(("Matchers", list_or_null(&own.matchers, matcher)));
    all.push(("LastResortMatchers", list_or_null(&own.last_resort_matchers, matcher)));
    object(name, &all)
}

fn fingerprint(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

fn of_the_values(profile: &InputDeviceProfile) -> u64 {
    let steps = (-40..=40_i8).map(|step| f32::from(step) / 32.0);
    let values: Vec<f32> = steps.chain([0.1, -0.1, 1e-8, -1e-8, 0.333_333, -0.777_777]).collect();
    let mapped = profile.analog_mappings.iter().chain(&profile.button_mappings);
    let mapped = mapped.flat_map(|mapping| values.iter().map(|value| mapping.map_value(*value)));
    let mut text = String::new();
    for value in mapped {
        write!(text, "{:08x}", value.to_bits()).expect("a string takes it");
    }
    fingerprint(&text)
}

#[test]
fn every_profile_is_the_one_of_the_library_and_maps_values_like_it() {
    let short = |name: &'static str| name.rsplit('.').next().unwrap_or(name);
    let of_unity = UNITY_PROFILES.iter().map(|(name, make)| {
        let own = make();
        (*name, unity(short(name), &own), of_the_values(&own.profile))
    });
    let of_native = NATIVE_PROFILES.iter().map(|(name, make)| {
        let own = make();
        (*name, native(short(name), &own), of_the_values(&own.profile))
    });
    let mut found = String::new();
    for (name, text, values) in of_unity.chain(of_native) {
        writeln!(found, "{name}\t{:016x}\t{values:016x}", fingerprint(&text)).expect("a string takes it");
    }
    let wanted = include_str!("profiles.tsv");
    let differs = found.lines().zip(wanted.lines()).find(|(found, wanted)| found != wanted);
    assert_eq!(differs, None);
    assert_eq!(found.lines().count(), wanted.lines().count());
}

fn joystick_names() -> BTreeSet<String> {
    let odd = [
        "",
        "Wireless Controller",
        "wireless controller",
        "Unknown Gamepad",
        "XBOX something",
        "MadCatz pad 360",
        "My Controller",
        "PLAYSTATION(R)3 Controller",
        "PLAYSTATIONR3",
        "NVIDIA Controller v01.04",
        "Controller (XBOX 360 For Windows)",
    ];
    let known = UNITY_PROFILES.iter().flat_map(|(_, make)| make().joystick_names);
    let spelled = known.flat_map(|name| [(*name).to_owned(), name.to_uppercase(), format!("{name} ")]);
    odd.map(str::to_owned).into_iter().chain(spelled).collect()
}

fn devices() -> Vec<NativeDeviceInfo> {
    let device = |name: &str, vendor_id: u16, product_id: u16, version_number: u32, driver: NativeDeviceDriverType| {
        let name = name.to_owned();
        NativeDeviceInfo { name, vendor_id, product_id, version_number, driver_type: driver, ..<_>::default() }
    };
    let mut all = vec![
        device("", 0, 0, 0, NativeDeviceDriverType::Unknown),
        device("Gamepad", 1, 2, 3, NativeDeviceDriverType::Hid),
        device("XInput Controller", 0, 0, 0, NativeDeviceDriverType::XInput),
        device("x", 0, 0, 0, NativeDeviceDriverType::XInput),
        device("x", 0x45e, 0x2d1, 0, NativeDeviceDriverType::RawInput),
        device("x", u16::MAX, u16::MAX, 0, NativeDeviceDriverType::Hid),
    ];
    for own in NATIVE_PROFILES.iter().flat_map(|(_, make)| make().matchers) {
        let name = own.name_literals.first().copied().unwrap_or("some name");
        for name in [name.to_owned(), name.to_uppercase()] {
            for driver in [NativeDeviceDriverType::Unknown, NativeDeviceDriverType::Hid, NativeDeviceDriverType::XInput]
            {
                let (vendor, product) = (own.vendor_id.unwrap_or(7), own.product_id.unwrap_or(8));
                let version = own.version_number.unwrap_or(9);
                let new = device(&name, vendor, product, version, own.driver_type.unwrap_or(driver));
                if !all.contains(&new) {
                    all.push(new);
                }
            }
        }
    }
    all
}

#[test]
fn a_controller_finds_the_profile_that_the_library_finds() {
    let (names, devices) = (joystick_names(), devices());
    for wanted in include_str!("matching.tsv").lines() {
        let (kind, name) = wanted.split_once('\t').expect("a kind");
        let name = name.split('\t').next().expect("a platform");
        let platform = Platform::new(name, 0);
        let (count, answers) = if kind == "unity" {
            let manager = UnityInputDeviceManager::new(&platform);
            let answer =
                |name: &String| format!("{name}\t{}\n", manager.profile_for(name).map_or("-", |(found, _)| found));
            (manager.system_device_profiles().len(), names.iter().map(answer).collect::<String>())
        } else {
            let manager = NativeInputDeviceManager::new(&platform);
            let answer = |own: &NativeDeviceInfo| {
                let found = manager.profile_for(own).map_or("-", |(found, _)| found);
                let NativeDeviceInfo { name, vendor_id, product_id, version_number, driver_type, .. } = own;
                format!("{name}\t{vendor_id}\t{product_id}\t{version_number}\t{}\t{found}\n", *driver_type as u16)
            };
            (manager.system_device_profiles().len(), devices.iter().map(answer).collect())
        };
        assert_eq!(format!("{kind}\t{name}\t{count}\t{:016x}", fingerprint(&answers)), wanted);
    }
}

#[test]
fn a_profile_can_ask_for_a_build_of_windows() {
    let on = |build: i32| UnityInputDeviceManager::new(&Platform::new("Windows 10 Pro 64Bit", build));
    let found = |build: i32| on(build).profile_for("Xbox Bluetooth Gamepad").map(|(name, _)| *name);
    assert_eq!(found(14_392), Some("InControl.XboxOneWin10Profile"));
    assert_eq!(found(14_393), Some("InControl.XboxOneWin10AEProfile"));
}
