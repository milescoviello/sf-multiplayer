use crate::InputControlSource::{NativeAnalog, NativeButton};
use crate::InputControlType::{
    Action1, Action2, Action3, Action4, Back, DPadDown, DPadLeft, DPadRight, DPadUp, LeftBumper, LeftStickButton,
    LeftStickDown, LeftStickLeft, LeftStickRight, LeftStickUp, LeftTrigger, Menu, RightBumper, RightStickButton,
    RightStickDown, RightStickLeft, RightStickRight, RightStickUp, RightTrigger, Start, System, View,
};
use crate::input_control_mapping::mapping;
use crate::{InputDeviceClass, InputDeviceProfile, InputDeviceStyle, InputRange, NativeInputDeviceProfile, usb};

pub fn afterglow_xbox360_windows_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Afterglow Xbox 360 Controller"),
            meta: Some("Afterglow Xbox 360 Controller on Windows"),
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
                mapping("DPad Up", DPadUp, NativeAnalog(5))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, NativeAnalog(5))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, NativeAnalog(6))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![usb(3695, 531)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn xbox360_wired_windows_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Xbox 360 Wired Controller"),
            meta: Some("Xbox 360 Wired Controller on Windows"),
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
        matchers: vec![usb(1118, 654)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn xbox360_wireless_windows_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Xbox 360 Wireless Controller"),
            meta: Some("Xbox 360 Wireless Controller on Windows"),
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
        matchers: vec![usb(1118, 673)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn xbox_one_elite_windows10_ae_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Xbox One Elite Controller"),
            meta: Some("Xbox One Elite Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::XboxOne,
            include_platforms: &["Windows"],
            exclude_platforms: &["Windows 7", "Windows 8"],
            min_system_build_number: 14393,
            button_mappings: vec![
                mapping("A", Action1, NativeButton(0)),
                mapping("B", Action2, NativeButton(1)),
                mapping("X", Action3, NativeButton(2)),
                mapping("Y", Action4, NativeButton(3)),
                mapping("Left Bumper", LeftBumper, NativeButton(4)),
                mapping("Right Bumper", RightBumper, NativeButton(5)),
                mapping("View", View, NativeButton(6)),
                mapping("Menu", Menu, NativeButton(7)),
                mapping("Left Stick Button", LeftStickButton, NativeButton(8)),
                mapping("Right Stick Button", RightStickButton, NativeButton(9)),
                mapping("Guide", System, NativeButton(10)),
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
        matchers: vec![usb(1118, 739)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn xbox_one_elite_windows_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Xbox One Elite Controller"),
            meta: Some("Xbox One Elite Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::XboxOne,
            include_platforms: &["Windows 7", "Windows 8"],
            button_mappings: vec![
                mapping("A", Action1, NativeButton(0)),
                mapping("B", Action2, NativeButton(1)),
                mapping("X", Action3, NativeButton(2)),
                mapping("Y", Action4, NativeButton(3)),
                mapping("Left Bumper", LeftBumper, NativeButton(4)),
                mapping("Right Bumper", RightBumper, NativeButton(5)),
                mapping("View", View, NativeButton(6)),
                mapping("Menu", Menu, NativeButton(7)),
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
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE)
                    .ignoring_the_first_zero(),
                mapping("Right Trigger", RightTrigger, NativeAnalog(4))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE)
                    .ignoring_the_first_zero(),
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
        matchers: vec![usb(1118, 739)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn xbox_one_windows10_ae_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Xbox One Controller"),
            meta: Some("Xbox One Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::XboxOne,
            include_platforms: &["Windows"],
            exclude_platforms: &["Windows 7", "Windows 8"],
            min_system_build_number: 14393,
            button_mappings: vec![
                mapping("A", Action1, NativeButton(0)),
                mapping("B", Action2, NativeButton(1)),
                mapping("X", Action3, NativeButton(2)),
                mapping("Y", Action4, NativeButton(3)),
                mapping("Left Bumper", LeftBumper, NativeButton(4)),
                mapping("Right Bumper", RightBumper, NativeButton(5)),
                mapping("View", View, NativeButton(6)),
                mapping("Menu", Menu, NativeButton(7)),
                mapping("Left Stick Button", LeftStickButton, NativeButton(8)),
                mapping("Right Stick Button", RightStickButton, NativeButton(9)),
                mapping("Guide", System, NativeButton(10)),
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
        matchers: vec![usb(1118, 767), usb(1118, 721), usb(1118, 736)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn xbox_one_windows10_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Xbox One Controller"),
            meta: Some("Xbox One Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::XboxOne,
            include_platforms: &["Windows"],
            exclude_platforms: &["Windows 7", "Windows 8"],
            max_system_build_number: 14392,
            button_mappings: vec![
                mapping("A", Action1, NativeButton(0)),
                mapping("B", Action2, NativeButton(1)),
                mapping("X", Action3, NativeButton(2)),
                mapping("Y", Action4, NativeButton(3)),
                mapping("Left Bumper", LeftBumper, NativeButton(4)),
                mapping("Right Bumper", RightBumper, NativeButton(5)),
                mapping("View", View, NativeButton(6)),
                mapping("Menu", Menu, NativeButton(7)),
                mapping("Left Stick Button", LeftStickButton, NativeButton(8)),
                mapping("Right Stick Button", RightStickButton, NativeButton(9)),
                mapping("Guide", System, NativeButton(10)),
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
                    .ranges(InputRange::MINUS_ONE_TO_ONE, InputRange::ZERO_TO_ONE)
                    .ignoring_the_first_zero(),
                mapping("Right Trigger", RightTrigger, NativeAnalog(5))
                    .ranges(InputRange::MINUS_ONE_TO_ONE, InputRange::ZERO_TO_ONE)
                    .ignoring_the_first_zero(),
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
        matchers: vec![usb(1118, 767)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn xbox_one_windows_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Xbox One Controller"),
            meta: Some("Xbox One Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::XboxOne,
            include_platforms: &["Windows 7", "Windows 8"],
            button_mappings: vec![
                mapping("A", Action1, NativeButton(0)),
                mapping("B", Action2, NativeButton(1)),
                mapping("X", Action3, NativeButton(2)),
                mapping("Y", Action4, NativeButton(3)),
                mapping("Left Bumper", LeftBumper, NativeButton(4)),
                mapping("Right Bumper", RightBumper, NativeButton(5)),
                mapping("View", View, NativeButton(6)),
                mapping("Menu", Menu, NativeButton(7)),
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
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE)
                    .ignoring_the_first_zero(),
                mapping("Right Trigger", RightTrigger, NativeAnalog(4))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE)
                    .ignoring_the_first_zero(),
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
        matchers: vec![usb(1118, 721), usb(1118, 746)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn xbox_one_wireless_adapter_windows_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Xbox One Controller"),
            meta: Some("Xbox One Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::XboxOne,
            include_platforms: &["Windows 7", "Windows 8"],
            button_mappings: vec![
                mapping("A", Action1, NativeButton(0)),
                mapping("B", Action2, NativeButton(1)),
                mapping("X", Action3, NativeButton(2)),
                mapping("Y", Action4, NativeButton(3)),
                mapping("Left Bumper", LeftBumper, NativeButton(4)),
                mapping("Right Bumper", RightBumper, NativeButton(5)),
                mapping("View", View, NativeButton(6)),
                mapping("Menu", Menu, NativeButton(7)),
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
                    .ranges(InputRange::MINUS_ONE_TO_ONE, InputRange::ZERO_TO_ONE)
                    .ignoring_the_first_zero(),
                mapping("Right Trigger", RightTrigger, NativeAnalog(5))
                    .ranges(InputRange::MINUS_ONE_TO_ONE, InputRange::ZERO_TO_ONE)
                    .ignoring_the_first_zero(),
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
        matchers: vec![usb(1118, 767)],
        ..NativeInputDeviceProfile::new()
    }
}
