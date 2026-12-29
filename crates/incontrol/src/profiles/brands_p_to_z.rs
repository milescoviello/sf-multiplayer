use crate::InputControlSource::{UnityAnalog, UnityButton, UnityKeyCode};
use crate::InputControlType::{
    Action1, Action2, Action3, Action4, Back, DPadDown, DPadLeft, DPadRight, DPadUp, Home, LeftBumper, LeftStickButton,
    LeftTrigger, Power, RightBumper, RightStickButton, RightStickDown, RightStickUp, RightTrigger, Select, Start,
};
use crate::input_control_mapping::{
    d_pad_down_mapping, d_pad_down_mapping2, d_pad_left_mapping, d_pad_right_mapping, d_pad_up_mapping,
    d_pad_up_mapping2, left_stick_down_mapping, left_stick_left_mapping, left_stick_right_mapping,
    left_stick_up_mapping, mapping, right_stick_down_mapping, right_stick_left_mapping, right_stick_right_mapping,
    right_stick_up_mapping,
};
use crate::{InputDeviceClass, InputDeviceProfile, InputDeviceStyle, InputRange, KeyCode, UnityInputDeviceProfile};

pub fn razer_serval_forge_tv_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Razer Serval Controller"),
            meta: Some("Razer Serval Controller on Razer Forge TV"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Razer Forge"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Back", Back, UnityKeyCode(&[KeyCode::Escape])),
                mapping("Left Stick Button", LeftStickButton, UnityButton(8)),
                mapping("Right Stick Button", RightStickButton, UnityButton(9)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Select", Select, UnityButton(11)),
                mapping("Start", Start, UnityButton(10)),
                mapping("Power", Power, UnityButton(12)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(UnityAnalog(0)),
                left_stick_right_mapping(UnityAnalog(0)),
                left_stick_up_mapping(UnityAnalog(1)),
                left_stick_down_mapping(UnityAnalog(1)),
                right_stick_left_mapping(UnityAnalog(2)),
                right_stick_right_mapping(UnityAnalog(2)),
                right_stick_up_mapping(UnityAnalog(3)),
                right_stick_down_mapping(UnityAnalog(3)),
                d_pad_left_mapping(UnityAnalog(4)),
                d_pad_right_mapping(UnityAnalog(4)),
                d_pad_up_mapping(UnityAnalog(5)),
                d_pad_down_mapping(UnityAnalog(5)),
                mapping("Left Trigger", LeftTrigger, UnityAnalog(6)),
                mapping("Right Trigger", RightTrigger, UnityAnalog(7)),
                mapping("Left Trigger", LeftTrigger, UnityAnalog(12)),
                mapping("Right Trigger", RightTrigger, UnityAnalog(11)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Razer Serval"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn razer_serval_mac_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Razer Serval Controller"),
            meta: Some("Razer Serval Controller on Mac"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Back", Back, UnityButton(6)),
                mapping("Home", Home, UnityButton(11)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(8)),
                mapping("Right Stick Button", RightStickButton, UnityButton(9)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Select", Select, UnityButton(12)),
                mapping("Start", Start, UnityButton(7)),
                mapping("Power", Power, UnityButton(10)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(UnityAnalog(0)),
                left_stick_right_mapping(UnityAnalog(0)),
                left_stick_up_mapping(UnityAnalog(1)),
                left_stick_down_mapping(UnityAnalog(1)),
                right_stick_left_mapping(UnityAnalog(2)),
                right_stick_right_mapping(UnityAnalog(2)),
                right_stick_up_mapping(UnityAnalog(3)),
                right_stick_down_mapping(UnityAnalog(3)),
                d_pad_left_mapping(UnityAnalog(4)),
                d_pad_right_mapping(UnityAnalog(4)),
                d_pad_up_mapping(UnityAnalog(5)),
                d_pad_down_mapping(UnityAnalog(5)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Razer Razer Serval", "Unknown Razer Serval"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn red_samurai_android_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Red Samurai Wireless Controller"),
            meta: Some("Red Samurai Wireless Controller on Android"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Android"],
            button_mappings: vec![
                mapping("1", Action1, UnityButton(0)),
                mapping("2", Action2, UnityButton(1)),
                mapping("3", Action3, UnityButton(2)),
                mapping("4", Action4, UnityButton(3)),
                mapping("Escape", Select, UnityButton(11)),
                mapping("Enter", Start, UnityButton(10)),
                mapping("L1", LeftBumper, UnityButton(4)),
                mapping("L2", LeftTrigger, UnityButton(6)),
                mapping("R1", RightBumper, UnityButton(5)),
                mapping("R2", RightTrigger, UnityButton(7)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(8)),
                mapping("Right Stick Button", RightStickButton, UnityButton(9)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(UnityAnalog(0)),
                left_stick_right_mapping(UnityAnalog(0)),
                left_stick_up_mapping(UnityAnalog(1)),
                left_stick_down_mapping(UnityAnalog(1)),
                right_stick_left_mapping(UnityAnalog(2)),
                right_stick_right_mapping(UnityAnalog(2)),
                right_stick_up_mapping(UnityAnalog(3)),
                right_stick_down_mapping(UnityAnalog(3)),
                d_pad_left_mapping(UnityAnalog(4)),
                d_pad_right_mapping(UnityAnalog(4)),
                d_pad_up_mapping(UnityAnalog(5)),
                d_pad_down_mapping(UnityAnalog(5)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["GS Gamepad"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn saitek_aviator_win_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Saitek AV8R"),
            meta: Some("Saitek AV8R on Windows"),
            device_class: InputDeviceClass::FlightStick,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("X", Action1, UnityButton(2)),
                mapping("Circle", Action2, UnityButton(0)),
                mapping("Square", Action3, UnityButton(3)),
                mapping("Triangle", Action4, UnityButton(1)),
                mapping("DPad Up", DPadUp, UnityButton(4)),
                mapping("DPad Right", DPadRight, UnityButton(5)),
                mapping("DPad Down", DPadDown, UnityButton(6)).inverted(),
                mapping("DPad Left", DPadLeft, UnityButton(7)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(8)),
                mapping("Right Stick Button", RightStickButton, UnityButton(9)),
                mapping("Select", Select, UnityButton(10)),
                mapping("Start", Start, UnityButton(11)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(UnityAnalog(0)),
                left_stick_right_mapping(UnityAnalog(0)),
                left_stick_up_mapping(UnityAnalog(1)),
                left_stick_down_mapping(UnityAnalog(1)),
                right_stick_left_mapping(UnityAnalog(4)),
                right_stick_right_mapping(UnityAnalog(4)),
                mapping("Right Stick Up", RightStickUp, UnityAnalog(5))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Down", RightStickDown, UnityAnalog(5))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Throttle Up", RightTrigger, UnityAnalog(2))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_MINUS_ONE)
                    .inverted(),
                mapping("Throttle Down", LeftTrigger, UnityAnalog(2))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Bumper", LeftBumper, UnityAnalog(3))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_MINUS_ONE)
                    .inverted(),
                mapping("Right Bumper", RightBumper, UnityAnalog(3))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Aviator for Playstation 3/PC"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn samsung_gp20_android_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Samgsung Game Pad EI-GP20"),
            meta: Some("Samgsung Game Pad EI-GP20 on Android"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["ANDROID"],
            button_mappings: vec![
                mapping("1", Action1, UnityButton(0)),
                mapping("2", Action2, UnityButton(1)),
                mapping("3", Action3, UnityButton(2)),
                mapping("4", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Select", Select, UnityButton(11)),
                mapping("Start", Start, UnityButton(10)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(UnityAnalog(0)),
                left_stick_right_mapping(UnityAnalog(0)),
                left_stick_up_mapping(UnityAnalog(1)),
                left_stick_down_mapping(UnityAnalog(1)),
                right_stick_left_mapping(UnityAnalog(2)),
                right_stick_right_mapping(UnityAnalog(2)),
                right_stick_up_mapping(UnityAnalog(3)),
                right_stick_down_mapping(UnityAnalog(3)),
                d_pad_left_mapping(UnityAnalog(4)),
                d_pad_right_mapping(UnityAnalog(4)),
                d_pad_up_mapping(UnityAnalog(5)),
                d_pad_down_mapping(UnityAnalog(5)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Samsung Game Pad EI-GP20"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn speedlink_strike_mac_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Speedlink Strike Controller"),
            meta: Some("Speedlink Strike Controller on Mac (Analog Mode)"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("3", Action1, UnityButton(2)),
                mapping("2", Action2, UnityButton(1)),
                mapping("4", Action3, UnityButton(3)),
                mapping("1", Action4, UnityButton(0)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("10", Start, UnityButton(9)),
                mapping("9", Select, UnityButton(8)),
                mapping("Left Trigger", LeftTrigger, UnityButton(6)),
                mapping("Right Trigger", RightTrigger, UnityButton(7)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(10)),
                mapping("Right Stick Button", RightStickButton, UnityButton(11)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(UnityAnalog(0)),
                left_stick_right_mapping(UnityAnalog(0)),
                left_stick_up_mapping(UnityAnalog(1)),
                left_stick_down_mapping(UnityAnalog(1)),
                right_stick_left_mapping(UnityAnalog(3)),
                right_stick_right_mapping(UnityAnalog(3)),
                right_stick_up_mapping(UnityAnalog(4)),
                right_stick_down_mapping(UnityAnalog(4)),
                d_pad_left_mapping(UnityAnalog(5)),
                d_pad_right_mapping(UnityAnalog(5)),
                d_pad_up_mapping(UnityAnalog(6)),
                d_pad_down_mapping(UnityAnalog(6)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["DragonRise Inc.   Generic   USB  Joystick  "],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn speedlink_strike_win_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Speedlink Strike Controller"),
            meta: Some("Speedlink Strike Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Win"],
            button_mappings: vec![
                mapping("3", Action1, UnityButton(2)),
                mapping("2", Action2, UnityButton(1)),
                mapping("4", Action3, UnityButton(3)),
                mapping("1", Action4, UnityButton(0)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("10", Start, UnityButton(9)),
                mapping("9", Select, UnityButton(8)),
                mapping("Left Trigger", LeftTrigger, UnityButton(6)),
                mapping("Right Trigger", RightTrigger, UnityButton(7)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(10)),
                mapping("Right Stick Button", RightStickButton, UnityButton(11)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(UnityAnalog(0)),
                left_stick_right_mapping(UnityAnalog(0)),
                left_stick_up_mapping(UnityAnalog(1)),
                left_stick_down_mapping(UnityAnalog(1)),
                right_stick_left_mapping(UnityAnalog(2)),
                right_stick_right_mapping(UnityAnalog(2)),
                right_stick_up_mapping(UnityAnalog(3)),
                right_stick_down_mapping(UnityAnalog(3)),
                d_pad_left_mapping(UnityAnalog(4)),
                d_pad_right_mapping(UnityAnalog(4)),
                d_pad_up_mapping(UnityAnalog(5)),
                d_pad_down_mapping(UnityAnalog(5)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["SPEEDLINK STRIKE Gamepad"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn steel_series_free_android_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("SteelSeries Free"),
            meta: Some("SteelSeries Free on Android"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Android"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(8)),
                mapping("Right Stick Button", RightStickButton, UnityButton(9)),
                mapping("Back", Select, UnityButton(11)),
                mapping("Start", Start, UnityButton(10)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(UnityAnalog(0)),
                left_stick_right_mapping(UnityAnalog(0)),
                left_stick_up_mapping(UnityAnalog(1)),
                left_stick_down_mapping(UnityAnalog(1)),
                right_stick_left_mapping(UnityAnalog(2)),
                right_stick_right_mapping(UnityAnalog(2)),
                right_stick_up_mapping(UnityAnalog(3)),
                right_stick_down_mapping(UnityAnalog(3)),
                d_pad_left_mapping(UnityAnalog(4)),
                d_pad_right_mapping(UnityAnalog(4)),
                d_pad_up_mapping(UnityAnalog(5)),
                d_pad_down_mapping(UnityAnalog(5)),
                mapping("Left Trigger", LeftTrigger, UnityAnalog(12)),
                mapping("Right Trigger", RightTrigger, UnityAnalog(11)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Broadcom Bluetooth HID", "Zeemote: SteelSeries FREE"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn steel_series_free_linux_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("SteelSeries Free"),
            meta: Some("SteelSeries Free on Linux"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Linux"],
            button_mappings: vec![
                mapping("4", Action1, UnityButton(0)),
                mapping("3", Action2, UnityButton(1)),
                mapping("1", Action3, UnityButton(3)),
                mapping("2", Action4, UnityButton(4)),
                mapping("Left Bumper", LeftBumper, UnityButton(6)),
                mapping("Right Bumper", RightBumper, UnityButton(7)),
                mapping("Back", Select, UnityButton(12)),
                mapping("Start", Start, UnityButton(11)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(UnityAnalog(0)),
                left_stick_right_mapping(UnityAnalog(0)),
                left_stick_up_mapping(UnityAnalog(1)),
                left_stick_down_mapping(UnityAnalog(1)),
                right_stick_left_mapping(UnityAnalog(2)),
                right_stick_right_mapping(UnityAnalog(2)),
                right_stick_up_mapping(UnityAnalog(3)),
                right_stick_down_mapping(UnityAnalog(3)),
                d_pad_left_mapping(UnityAnalog(4)),
                d_pad_right_mapping(UnityAnalog(4)),
                d_pad_up_mapping(UnityAnalog(5)),
                d_pad_down_mapping(UnityAnalog(5)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Zeemote: SteelSeries FREE"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn steel_series_free_mac_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("SteelSeries Free"),
            meta: Some("SteelSeries Free on Mac"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(3)),
                mapping("Y", Action4, UnityButton(4)),
                mapping("Left Bumper", LeftBumper, UnityButton(6)),
                mapping("Right Bumper", RightBumper, UnityButton(7)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(8)),
                mapping("Right Stick Button", RightStickButton, UnityButton(9)),
                mapping("Back", Select, UnityButton(12)),
                mapping("Start", Start, UnityButton(11)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(UnityAnalog(0)),
                left_stick_right_mapping(UnityAnalog(0)),
                left_stick_up_mapping(UnityAnalog(1)),
                left_stick_down_mapping(UnityAnalog(1)),
                right_stick_left_mapping(UnityAnalog(2)),
                right_stick_right_mapping(UnityAnalog(2)),
                right_stick_up_mapping(UnityAnalog(3)),
                right_stick_down_mapping(UnityAnalog(3)),
                d_pad_left_mapping(UnityAnalog(4)),
                d_pad_right_mapping(UnityAnalog(4)),
                d_pad_up_mapping(UnityAnalog(5)),
                d_pad_down_mapping(UnityAnalog(5)),
                mapping("Left Trigger", LeftTrigger, UnityAnalog(9))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Trigger", RightTrigger, UnityAnalog(9))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Unknown Zeemote: SteelSeries FREE"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn steel_series_free_win_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("SteelSeries Free"),
            meta: Some("SteelSeries Free on Windows"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(3)),
                mapping("Y", Action4, UnityButton(4)),
                mapping("Left Bumper", LeftBumper, UnityButton(6)),
                mapping("Right Bumper", RightBumper, UnityButton(7)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(8)),
                mapping("Right Stick Button", RightStickButton, UnityButton(9)),
                mapping("Back", Select, UnityButton(12)),
                mapping("Start", Start, UnityButton(11)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(UnityAnalog(0)),
                left_stick_right_mapping(UnityAnalog(0)),
                left_stick_up_mapping(UnityAnalog(1)),
                left_stick_down_mapping(UnityAnalog(1)),
                right_stick_left_mapping(UnityAnalog(2)),
                right_stick_right_mapping(UnityAnalog(2)),
                right_stick_up_mapping(UnityAnalog(3)),
                right_stick_down_mapping(UnityAnalog(3)),
                d_pad_left_mapping(UnityAnalog(4)),
                d_pad_right_mapping(UnityAnalog(4)),
                d_pad_up_mapping(UnityAnalog(5)),
                d_pad_down_mapping(UnityAnalog(5)),
                mapping("Left Trigger", LeftTrigger, UnityAnalog(9))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Trigger", RightTrigger, UnityAnalog(9))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["GamePad"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn steel_series_stratus_xl_android_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("SteelSeries Stratus XL"),
            meta: Some("SteelSeries Stratus XL on Android"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Android"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("L1", LeftBumper, UnityButton(4)),
                mapping("R1", RightBumper, UnityButton(5)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(8)),
                mapping("Right Stick Button", RightStickButton, UnityButton(9)),
                mapping("Start", Start, UnityButton(10)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(UnityAnalog(0)),
                left_stick_right_mapping(UnityAnalog(0)),
                left_stick_up_mapping(UnityAnalog(1)),
                left_stick_down_mapping(UnityAnalog(1)),
                right_stick_left_mapping(UnityAnalog(2)),
                right_stick_right_mapping(UnityAnalog(2)),
                right_stick_up_mapping(UnityAnalog(3)),
                right_stick_down_mapping(UnityAnalog(3)),
                d_pad_left_mapping(UnityAnalog(4)),
                d_pad_right_mapping(UnityAnalog(4)),
                d_pad_up_mapping(UnityAnalog(5)),
                d_pad_down_mapping(UnityAnalog(5)),
                mapping("L2", LeftTrigger, UnityAnalog(12)),
                mapping("R2", RightTrigger, UnityAnalog(11)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["SteelSeries Stratus XL"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn steel_series_stratus_xl_win_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("SteelSeries Stratus XL"),
            meta: Some("SteelSeries Stratus XL on Windows"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(8)),
                mapping("Right Stick Button", RightStickButton, UnityButton(9)),
                mapping("Back", Back, UnityButton(6)),
                mapping("Start", Start, UnityButton(7)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(UnityAnalog(0)),
                left_stick_right_mapping(UnityAnalog(0)),
                left_stick_up_mapping(UnityAnalog(1)),
                left_stick_down_mapping(UnityAnalog(1)),
                right_stick_left_mapping(UnityAnalog(3)),
                right_stick_right_mapping(UnityAnalog(3)),
                right_stick_up_mapping(UnityAnalog(4)),
                right_stick_down_mapping(UnityAnalog(4)),
                d_pad_left_mapping(UnityAnalog(5)),
                d_pad_right_mapping(UnityAnalog(5)),
                d_pad_up_mapping2(UnityAnalog(6)),
                d_pad_down_mapping2(UnityAnalog(6)),
                mapping("Left Trigger", LeftTrigger, UnityAnalog(2))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Trigger", RightTrigger, UnityAnalog(2))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Trigger", LeftTrigger, UnityAnalog(8)),
                mapping("Right Trigger", RightTrigger, UnityAnalog(9)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Controller (SteelSeries XInput Controller)"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn valve_streaming_win_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Valve Streaming Gamepad"),
            meta: Some("Valve Streaming Gamepad on Windows"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(8)),
                mapping("Right Stick Button", RightStickButton, UnityButton(9)),
                mapping("Back", Back, UnityButton(6)),
                mapping("Start", Start, UnityButton(7)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(UnityAnalog(0)),
                left_stick_right_mapping(UnityAnalog(0)),
                left_stick_up_mapping(UnityAnalog(1)),
                left_stick_down_mapping(UnityAnalog(1)),
                right_stick_left_mapping(UnityAnalog(3)),
                right_stick_right_mapping(UnityAnalog(3)),
                right_stick_up_mapping(UnityAnalog(4)),
                right_stick_down_mapping(UnityAnalog(4)),
                d_pad_left_mapping(UnityAnalog(5)),
                d_pad_right_mapping(UnityAnalog(5)),
                d_pad_up_mapping2(UnityAnalog(6)),
                d_pad_down_mapping2(UnityAnalog(6)),
                mapping("Left Trigger", LeftTrigger, UnityAnalog(2))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Trigger", RightTrigger, UnityAnalog(2))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Controller (Valve Streaming Gamepad)"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn xtr55_g2_mac_unity_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("SAILI Simulator XTR5.5 G2 FMS Controller"),
            meta: Some("SAILI Simulator XTR5.5 G2 FMS Controller on OS X"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["OS X"],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["              SAILI Simulator --- XTR5.5+G2+FMS Controller"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn xtr55_g2_windows_unity_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("SAILI Simulator XTR5.5 G2 FMS Controller"),
            meta: Some("SAILI Simulator XTR5.5 G2 FMS Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Windows"],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["SAILI Simulator --- XTR5.5+G2+FMS Controller"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn xtrg2_mac_unity_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("KMODEL Simulator XTR G2 FMS Controller"),
            meta: Some("KMODEL Simulator XTR G2 FMS Controller on OS X"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["OS X"],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["FeiYing Model KMODEL Simulator - XTR+G2+FMS Controller"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn xtrg2_windows_unity_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("KMODEL Simulator XTR G2 FMS Controller"),
            meta: Some("KMODEL Simulator XTR G2 FMS Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Windows"],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["KMODEL Simulator - XTR+G2+FMS Controller"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn xiamoi_mac_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Xiamoi Bluetooth Controller"),
            meta: Some("Xiamoi Bluetooth Controller on Mac"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Xbox360,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(5)),
                mapping("B", Action2, UnityButton(6)),
                mapping("X", Action3, UnityButton(8)),
                mapping("Y", Action4, UnityButton(9)),
                mapping("Left Bumper", LeftBumper, UnityButton(11)),
                mapping("Right Bumper", RightBumper, UnityButton(12)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(18)),
                mapping("Right Stick Button", RightStickButton, UnityButton(19)),
                mapping("Start", Start, UnityButton(16)),
                mapping("Back", Back, UnityButton(15)),
                mapping("Left Trigger", LeftTrigger, UnityButton(13)),
                mapping("Right Trigger", RightTrigger, UnityButton(14)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(UnityAnalog(0)),
                left_stick_right_mapping(UnityAnalog(0)),
                left_stick_up_mapping(UnityAnalog(1)),
                left_stick_down_mapping(UnityAnalog(1)),
                right_stick_left_mapping(UnityAnalog(2)),
                right_stick_right_mapping(UnityAnalog(2)),
                right_stick_up_mapping(UnityAnalog(3)),
                right_stick_down_mapping(UnityAnalog(3)),
                d_pad_left_mapping(UnityAnalog(6)),
                d_pad_right_mapping(UnityAnalog(6)),
                d_pad_up_mapping(UnityAnalog(7)),
                d_pad_down_mapping(UnityAnalog(7)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Unknown 小米蓝牙手柄"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn xiamoi_win_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Xiamoi Bluetooth Controller"),
            meta: Some("Xiamoi Bluetooth Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Xbox360,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(3)),
                mapping("Y", Action4, UnityButton(4)),
                mapping("Left Bumper", LeftBumper, UnityButton(6)),
                mapping("Right Bumper", RightBumper, UnityButton(7)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(13)),
                mapping("Right Stick Button", RightStickButton, UnityButton(14)),
                mapping("Start", Start, UnityButton(11)),
                mapping("Back", Back, UnityButton(10)),
                mapping("Left Trigger", LeftTrigger, UnityButton(8)),
                mapping("Right Trigger", RightTrigger, UnityButton(9)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(UnityAnalog(0)),
                left_stick_right_mapping(UnityAnalog(0)),
                left_stick_up_mapping(UnityAnalog(1)),
                left_stick_down_mapping(UnityAnalog(1)),
                right_stick_left_mapping(UnityAnalog(2)),
                right_stick_right_mapping(UnityAnalog(2)),
                right_stick_up_mapping(UnityAnalog(5)),
                right_stick_down_mapping(UnityAnalog(5)),
                d_pad_left_mapping(UnityAnalog(6)),
                d_pad_right_mapping(UnityAnalog(6)),
                d_pad_up_mapping2(UnityAnalog(7)),
                d_pad_down_mapping2(UnityAnalog(7)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["XiaoMi Bluetooth Wireless GameController"],
        ..UnityInputDeviceProfile::new()
    }
}
