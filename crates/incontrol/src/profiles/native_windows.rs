use crate::InputControlSource::{NativeAnalog, NativeButton};
use crate::InputControlType::{
    Action1, Action2, Action3, Action4, Back, DPadDown, DPadLeft, DPadRight, DPadUp, Home, LeftBumper, LeftStickButton,
    LeftStickDown, LeftStickLeft, LeftStickRight, LeftStickUp, LeftTrigger, Options, RightBumper, RightStickButton,
    RightStickDown, RightStickLeft, RightStickRight, RightStickUp, RightTrigger, Select, Share, Start, System,
    TouchPadButton,
};
use crate::input_control_mapping::{
    left_stick_down_mapping2, left_stick_left_mapping, left_stick_right_mapping, left_stick_up_mapping2, mapping,
    right_stick_down_mapping2, right_stick_left_mapping, right_stick_right_mapping, right_stick_up_mapping2,
};
use crate::{
    InputDeviceClass, InputDeviceProfile, InputDeviceStyle, InputRange, NativeDeviceDriverType,
    NativeInputDeviceMatcher, NativeInputDeviceProfile, usb,
};

pub fn air_flo_ps3_windows_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Air Flo PS3 Controller"),
            meta: Some("Air Flo PS3 Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::PlayStation3,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("Square", Action3, NativeButton(0)),
                mapping("Cross", Action1, NativeButton(1)),
                mapping("Circle", Action2, NativeButton(2)),
                mapping("Triangle", Action4, NativeButton(3)),
                mapping("Left Bumper", LeftBumper, NativeButton(4)),
                mapping("Right Bumper", RightBumper, NativeButton(5)),
                mapping("Left Trigger", LeftTrigger, NativeButton(6)),
                mapping("Right Trigger", RightTrigger, NativeButton(7)),
                mapping("Select", Select, NativeButton(8)),
                mapping("Start", Start, NativeButton(9)),
                mapping("Left Stick Button", LeftStickButton, NativeButton(10)),
                mapping("Right Stick Button", RightStickButton, NativeButton(11)),
                mapping("Home", Home, NativeButton(12)),
            ],
            analog_mappings: vec![
                mapping("Right Stick Up", RightStickUp, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Down", RightStickDown, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Left", RightStickLeft, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Right", RightStickRight, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Up", LeftStickUp, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Down", LeftStickDown, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Left", LeftStickLeft, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Right", LeftStickRight, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Left", DPadLeft, NativeAnalog(4))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, NativeAnalog(4))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Up", DPadUp, NativeAnalog(5)).ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, NativeAnalog(5))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![usb(8406, 22301)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn buffalo_classic_windows_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("iBuffalo Classic Controller"),
            meta: Some("iBuffalo Classic Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("A", Action2, NativeButton(0)),
                mapping("B", Action1, NativeButton(1)),
                mapping("X", Action4, NativeButton(2)),
                mapping("Y", Action3, NativeButton(3)),
                mapping("Left Bumper", LeftBumper, NativeButton(4)),
                mapping("Right Bumper", RightBumper, NativeButton(5)),
                mapping("Select", Select, NativeButton(6)),
                mapping("Start", Start, NativeButton(7)),
            ],
            analog_mappings: vec![
                mapping("DPad Up", DPadUp, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Left", DPadLeft, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![usb(1411, 8288)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn logitech_f310_mode_d_windows_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Logitech F310 Mode D Controller"),
            meta: Some("Logitech F310 Mode D Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Xbox360,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("X", Action3, NativeButton(0)),
                mapping("A", Action1, NativeButton(1)),
                mapping("B", Action2, NativeButton(2)),
                mapping("Y", Action4, NativeButton(3)),
                mapping("Left Bumper", LeftBumper, NativeButton(4)),
                mapping("Right Bumper", RightBumper, NativeButton(5)),
                mapping("Left Trigger", LeftTrigger, NativeButton(6)),
                mapping("Right Trigger", RightTrigger, NativeButton(7)),
                mapping("Back", Back, NativeButton(8)),
                mapping("Start", Start, NativeButton(9)),
                mapping("Left Stick Button", LeftStickButton, NativeButton(10)),
                mapping("Right Stick Button", RightStickButton, NativeButton(11)),
            ],
            analog_mappings: vec![
                mapping("Right Stick Up", RightStickUp, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Down", RightStickDown, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Left", RightStickLeft, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Right", RightStickRight, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Up", LeftStickUp, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Down", LeftStickDown, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Left", LeftStickLeft, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Right", LeftStickRight, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Left", DPadLeft, NativeAnalog(4))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, NativeAnalog(4))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Up", DPadUp, NativeAnalog(5)).ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, NativeAnalog(5))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![usb(1133, 49686)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn logitech_f310_mode_x_windows_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Logitech F310 Mode X Controller"),
            meta: Some("Logitech F310 Mode X Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Xbox360,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("A", Action1, NativeButton(0)),
                mapping("B", Action2, NativeButton(1)),
                mapping("X", Action3, NativeButton(2)),
                mapping("Y", Action4, NativeButton(3)),
                mapping("Left Bumper", LeftBumper, NativeButton(4)),
                mapping("Right Bumper", RightBumper, NativeButton(5)),
                mapping("Back", Back, NativeButton(6)),
                mapping("Start", Start, NativeButton(7)),
                mapping("Left Stick Button", LeftStickButton, NativeButton(8)),
                mapping("Right Stick Button", RightStickButton, NativeButton(9)),
            ],
            analog_mappings: vec![
                mapping("Left Stick Up", LeftStickUp, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Down", LeftStickDown, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Left", LeftStickLeft, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Right", LeftStickRight, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Up", RightStickUp, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Down", RightStickDown, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Left", RightStickLeft, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Right", RightStickRight, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Trigger", LeftTrigger, NativeAnalog(4))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Trigger", RightTrigger, NativeAnalog(4))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Left", DPadLeft, NativeAnalog(5))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, NativeAnalog(5))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Up", DPadUp, NativeAnalog(6)).ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, NativeAnalog(6))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![usb(1133, 49693)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn logitech_f510_mode_d_windows_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Logitech F510 Mode D Controller"),
            meta: Some("Logitech F510 Mode D Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Xbox360,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("X", Action3, NativeButton(0)),
                mapping("A", Action1, NativeButton(1)),
                mapping("B", Action2, NativeButton(2)),
                mapping("Y", Action4, NativeButton(3)),
                mapping("Left Bumper", LeftBumper, NativeButton(4)),
                mapping("Right Bumper", RightBumper, NativeButton(5)),
                mapping("Left Trigger", LeftTrigger, NativeButton(6)),
                mapping("Right Trigger", RightTrigger, NativeButton(7)),
                mapping("Back", Back, NativeButton(8)),
                mapping("Start", Start, NativeButton(9)),
                mapping("Left Stick Button", LeftStickButton, NativeButton(10)),
                mapping("Right Stick Button", RightStickButton, NativeButton(11)),
            ],
            analog_mappings: vec![
                mapping("Right Stick Up", RightStickUp, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Down", RightStickDown, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Left", RightStickLeft, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Right", RightStickRight, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Up", LeftStickUp, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Down", LeftStickDown, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Left", LeftStickLeft, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Right", LeftStickRight, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Left", DPadLeft, NativeAnalog(4))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, NativeAnalog(4))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Up", DPadUp, NativeAnalog(5)).ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, NativeAnalog(5))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![usb(1133, 49688)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn logitech_f510_mode_x_windows_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Logitech F510 Mode X Controller"),
            meta: Some("Logitech F510 Mode X Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Xbox360,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("A", Action1, NativeButton(0)),
                mapping("B", Action2, NativeButton(1)),
                mapping("X", Action3, NativeButton(2)),
                mapping("Y", Action4, NativeButton(3)),
                mapping("Left Bumper", LeftBumper, NativeButton(4)),
                mapping("Right Bumper", RightBumper, NativeButton(5)),
                mapping("Back", Back, NativeButton(6)),
                mapping("Start", Start, NativeButton(7)),
                mapping("Left Stick Button", LeftStickButton, NativeButton(8)),
                mapping("Right Stick Button", RightStickButton, NativeButton(9)),
            ],
            analog_mappings: vec![
                mapping("Left Stick Up", LeftStickUp, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Down", LeftStickDown, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Left", LeftStickLeft, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Right", LeftStickRight, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Up", RightStickUp, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Down", RightStickDown, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Left", RightStickLeft, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Right", RightStickRight, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Trigger", LeftTrigger, NativeAnalog(4))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Trigger", RightTrigger, NativeAnalog(4))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Left", DPadLeft, NativeAnalog(5))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, NativeAnalog(5))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Up", DPadUp, NativeAnalog(6)).ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, NativeAnalog(6))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![usb(1133, 49694)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn logitech_f710_mode_d_windows_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Logitech F710 Mode D Controller"),
            meta: Some("Logitech F710 Mode D Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Xbox360,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("X", Action3, NativeButton(0)),
                mapping("A", Action1, NativeButton(1)),
                mapping("B", Action2, NativeButton(2)),
                mapping("Y", Action4, NativeButton(3)),
                mapping("Left Bumper", LeftBumper, NativeButton(4)),
                mapping("Right Bumper", RightBumper, NativeButton(5)),
                mapping("Left Trigger", LeftTrigger, NativeButton(6)),
                mapping("Right Trigger", RightTrigger, NativeButton(7)),
                mapping("Back", Back, NativeButton(8)),
                mapping("Start", Start, NativeButton(9)),
                mapping("Left Stick Button", LeftStickButton, NativeButton(10)),
                mapping("Right Stick Button", RightStickButton, NativeButton(11)),
            ],
            analog_mappings: vec![
                mapping("Right Stick Up", RightStickUp, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Down", RightStickDown, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Left", RightStickLeft, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Right", RightStickRight, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Up", LeftStickUp, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Down", LeftStickDown, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Left", LeftStickLeft, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Right", LeftStickRight, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Left", DPadLeft, NativeAnalog(4))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, NativeAnalog(4))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Up", DPadUp, NativeAnalog(5)).ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, NativeAnalog(5))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![usb(1133, 49689)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn logitech_f710_mode_x_windows_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Logitech F710 Mode X Controller"),
            meta: Some("Logitech F710 Mode X Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Xbox360,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("A", Action1, NativeButton(0)),
                mapping("B", Action2, NativeButton(1)),
                mapping("X", Action3, NativeButton(2)),
                mapping("Y", Action4, NativeButton(3)),
                mapping("Left Bumper", LeftBumper, NativeButton(4)),
                mapping("Right Bumper", RightBumper, NativeButton(5)),
                mapping("Back", Back, NativeButton(6)),
                mapping("Start", Start, NativeButton(7)),
                mapping("Left Stick Button", LeftStickButton, NativeButton(8)),
                mapping("Right Stick Button", RightStickButton, NativeButton(9)),
            ],
            analog_mappings: vec![
                mapping("Left Stick Up", LeftStickUp, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Down", LeftStickDown, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Left", LeftStickLeft, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Right", LeftStickRight, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Up", RightStickUp, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Down", RightStickDown, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Left", RightStickLeft, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Right", RightStickRight, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Trigger", LeftTrigger, NativeAnalog(4))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Trigger", RightTrigger, NativeAnalog(4))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Left", DPadLeft, NativeAnalog(5))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, NativeAnalog(5))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Up", DPadUp, NativeAnalog(6)).ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, NativeAnalog(6))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![usb(1133, 49695)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn n_vidia_shield_windows_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("NVIDIA SHIELD Controller"),
            meta: Some("NVIDIA SHIELD Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::NvidiaShield,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("A", Action1, NativeButton(0)),
                mapping("B", Action2, NativeButton(1)),
                mapping("X", Action3, NativeButton(2)),
                mapping("Y", Action4, NativeButton(3)),
                mapping("Left Bumper", LeftBumper, NativeButton(4)),
                mapping("Right Bumper", RightBumper, NativeButton(5)),
                mapping("Back", Back, NativeButton(6)),
                mapping("Start", Start, NativeButton(7)),
                mapping("Left Stick Button", LeftStickButton, NativeButton(8)),
                mapping("Right Stick Button", RightStickButton, NativeButton(9)),
            ],
            analog_mappings: vec![
                mapping("Left Stick Left", LeftStickLeft, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Right", LeftStickRight, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Up", LeftStickUp, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Down", LeftStickDown, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Trigger", LeftTrigger, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Trigger", RightTrigger, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Left", RightStickLeft, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Right", RightStickRight, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Up", RightStickUp, NativeAnalog(4))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Down", RightStickDown, NativeAnalog(4))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Left", DPadLeft, NativeAnalog(5))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, NativeAnalog(5))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Up", DPadUp, NativeAnalog(6)).ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, NativeAnalog(6))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![usb(2389, 46080)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn play_station4_windows_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("PlayStation 4 Controller"),
            meta: Some("PlayStation 4 Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::PlayStation4,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("Square", Action3, NativeButton(0)),
                mapping("Cross", Action1, NativeButton(1)),
                mapping("Circle", Action2, NativeButton(2)),
                mapping("Triangle", Action4, NativeButton(3)),
                mapping("Left Bumper", LeftBumper, NativeButton(4)),
                mapping("Right Bumper", RightBumper, NativeButton(5)),
                mapping("Share", Share, NativeButton(8)),
                mapping("Options", Options, NativeButton(9)),
                mapping("Left Stick Button", LeftStickButton, NativeButton(10)),
                mapping("Right Stick Button", RightStickButton, NativeButton(11)),
                mapping("System", System, NativeButton(12)),
                mapping("Touch Pad Tap", TouchPadButton, NativeButton(13)),
            ],
            analog_mappings: vec![
                mapping("Right Stick Up", RightStickUp, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Down", RightStickDown, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Left", RightStickLeft, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Right", RightStickRight, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Up", LeftStickUp, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Down", LeftStickDown, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Left", LeftStickLeft, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Right", LeftStickRight, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Trigger", RightTrigger, NativeAnalog(4))
                    .ranges(InputRange::MINUS_ONE_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Trigger", LeftTrigger, NativeAnalog(5))
                    .ranges(InputRange::MINUS_ONE_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Left", DPadLeft, NativeAnalog(6))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, NativeAnalog(6))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Up", DPadUp, NativeAnalog(7)).ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, NativeAnalog(7))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![usb(1356, 1476), usb(1356, 2508), usb(1356, 2976)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn razer_serval_windows_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Razer Serval Controller"),
            meta: Some("Razer Serval Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("A", Action1, NativeButton(0)),
                mapping("B", Action2, NativeButton(1)),
                mapping("X", Action3, NativeButton(2)),
                mapping("Y", Action4, NativeButton(3)),
                mapping("Left Bumper", LeftBumper, NativeButton(4)),
                mapping("Right Bumper", RightBumper, NativeButton(5)),
                mapping("Back", Back, NativeButton(6)),
                mapping("Options", Options, NativeButton(7)),
                mapping("Left Stick Button", LeftStickButton, NativeButton(8)),
                mapping("Right Stick Button", RightStickButton, NativeButton(9)),
                mapping("Start", Start, NativeButton(11)),
                mapping("Select", Select, NativeButton(12)),
            ],
            analog_mappings: vec![
                mapping("Right Stick Up", RightStickUp, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Down", RightStickDown, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Left", RightStickLeft, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Right", RightStickRight, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Up", LeftStickUp, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Down", LeftStickDown, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Left", LeftStickLeft, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Right", LeftStickRight, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Left", DPadLeft, NativeAnalog(6))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, NativeAnalog(6))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Up", DPadUp, NativeAnalog(7)).ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, NativeAnalog(7))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![usb(5426, 2304)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn steam_windows_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Steam Controller"),
            meta: Some("Steam Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Steam,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("A", Action1, NativeButton(0)),
                mapping("B", Action2, NativeButton(1)),
                mapping("X", Action3, NativeButton(2)),
                mapping("Y", Action4, NativeButton(3)),
                mapping("Left Bumper", LeftBumper, NativeButton(4)),
                mapping("Right Bumper", RightBumper, NativeButton(5)),
                mapping("Back", Back, NativeButton(6)),
                mapping("Start", Start, NativeButton(7)),
                mapping("Left Stick Button", LeftStickButton, NativeButton(8)),
                mapping("Right Stick Button", RightStickButton, NativeButton(9)),
            ],
            analog_mappings: vec![
                mapping("Left Stick Up", LeftStickUp, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Down", LeftStickDown, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Left", LeftStickLeft, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Right", LeftStickRight, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Up", RightStickUp, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Down", RightStickDown, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Left", RightStickLeft, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Right", RightStickRight, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Trigger", LeftTrigger, NativeAnalog(4))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Trigger", RightTrigger, NativeAnalog(4))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Left", DPadLeft, NativeAnalog(5))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, NativeAnalog(5))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Up", DPadUp, NativeAnalog(6)).ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, NativeAnalog(6))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![usb(10462, 4607)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn x_input_windows_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("XInput Controller"),
            meta: Some("XInput Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::XboxOne,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("A", Action1, NativeButton(10)),
                mapping("B", Action2, NativeButton(11)),
                mapping("X", Action3, NativeButton(12)),
                mapping("Y", Action4, NativeButton(13)),
                mapping("DPad Up", DPadUp, NativeButton(0)),
                mapping("DPad Down", DPadDown, NativeButton(1)),
                mapping("DPad Left", DPadLeft, NativeButton(2)),
                mapping("DPad Right", DPadRight, NativeButton(3)),
                mapping("Left Bumper", LeftBumper, NativeButton(8)),
                mapping("Right Bumper", RightBumper, NativeButton(9)),
                mapping("Left Stick Button", LeftStickButton, NativeButton(6)),
                mapping("Right Stick Button", RightStickButton, NativeButton(7)),
                mapping("Back", Back, NativeButton(5)),
                mapping("Start", Start, NativeButton(4)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(NativeAnalog(0)),
                left_stick_right_mapping(NativeAnalog(0)),
                left_stick_up_mapping2(NativeAnalog(1)),
                left_stick_down_mapping2(NativeAnalog(1)),
                right_stick_left_mapping(NativeAnalog(2)),
                right_stick_right_mapping(NativeAnalog(2)),
                right_stick_up_mapping2(NativeAnalog(3)),
                right_stick_down_mapping2(NativeAnalog(3)),
                mapping("Left Trigger", LeftTrigger, NativeAnalog(4))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Trigger", RightTrigger, NativeAnalog(5))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![NativeInputDeviceMatcher {
            driver_type: Some(NativeDeviceDriverType::XInput),
            ..NativeInputDeviceMatcher::ANY
        }],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn eight_bitdo_nes30_pro_windows_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("8Bitdo NES30 Pro Controller"),
            meta: Some("8Bitdo NES30 Pro Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::NintendoNes,
            button_mappings: vec![
                mapping("A", Action2, NativeButton(0)),
                mapping("B", Action1, NativeButton(1)),
                mapping("X", Action4, NativeButton(3)),
                mapping("Y", Action3, NativeButton(4)),
                mapping("L1", LeftBumper, NativeButton(6)),
                mapping("R1", RightBumper, NativeButton(7)),
                mapping("L2", LeftTrigger, NativeButton(8)),
                mapping("R2", RightTrigger, NativeButton(9)),
                mapping("Select", Select, NativeButton(10)),
                mapping("Start", Start, NativeButton(11)),
                mapping("Left Stick Button", LeftStickButton, NativeButton(13)),
                mapping("Right Stick Button", RightStickButton, NativeButton(14)),
            ],
            analog_mappings: vec![
                mapping("Right Stick Up", RightStickUp, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Down", RightStickDown, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Left", RightStickLeft, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Right", RightStickRight, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Up", LeftStickUp, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Down", LeftStickDown, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Left", LeftStickLeft, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Right", LeftStickRight, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Left", DPadLeft, NativeAnalog(6))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, NativeAnalog(6))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Up", DPadUp, NativeAnalog(7)).ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, NativeAnalog(7))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![usb(11720, 36865), usb(11720, 14368)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn eight_bitdo_sfc30_windows_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("8Bitdo SFC30 Controller"),
            meta: Some("8Bitdo SFC30 Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::NintendoSnes,
            button_mappings: vec![
                mapping("A", Action2, NativeButton(0)),
                mapping("B", Action1, NativeButton(1)),
                mapping("X", Action4, NativeButton(3)),
                mapping("Y", Action3, NativeButton(4)),
                mapping("Left Trigger", LeftTrigger, NativeButton(6)),
                mapping("Right Trigger", RightTrigger, NativeButton(7)),
                mapping("Select", Select, NativeButton(10)),
                mapping("Start", Start, NativeButton(11)),
            ],
            analog_mappings: vec![
                mapping("DPad Up", DPadUp, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Left", DPadLeft, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![usb(11720, 43809), usb(11720, 10288)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn eight_bitdo_snes30_windows_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("8Bitdo SNES30 Controller"),
            meta: Some("8Bitdo SNES30 Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::NintendoSnes,
            button_mappings: vec![
                mapping("A", Action2, NativeButton(0)),
                mapping("B", Action1, NativeButton(1)),
                mapping("X", Action4, NativeButton(3)),
                mapping("Y", Action3, NativeButton(4)),
                mapping("Left Trigger", LeftTrigger, NativeButton(6)),
                mapping("Right Trigger", RightTrigger, NativeButton(7)),
                mapping("Select", Select, NativeButton(10)),
                mapping("Start", Start, NativeButton(11)),
            ],
            analog_mappings: vec![
                mapping("DPad Up", DPadUp, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Left", DPadLeft, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![usb(11720, 43808), usb(11720, 10304)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn xtr55_g2_windows_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("SAILI Simulator XTR5.5 G2 FMS Controller"),
            meta: Some("SAILI Simulator XTR5.5 G2 FMS Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Windows"],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![NativeInputDeviceMatcher {
            vendor_id: Some(2971),
            product_id: Some(16402),
            name_literals: &["SAILI Simulator --- XTR5.5+G2+FMS Controller"],
            ..NativeInputDeviceMatcher::ANY
        }],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn xtrg2_windows_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("KMODEL Simulator XTR G2 FMS Controller"),
            meta: Some("KMODEL Simulator XTR G2 FMS Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Windows"],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![NativeInputDeviceMatcher {
            vendor_id: Some(2971),
            product_id: Some(16402),
            name_literals: &["KMODEL Simulator - XTR+G2+FMS Controller"],
            ..NativeInputDeviceMatcher::ANY
        }],
        ..NativeInputDeviceProfile::new()
    }
}
