use crate::InputControlSource::{UnityAnalog, UnityButton, UnityKeyCode};
use crate::InputControlType::{
    Action1, Action2, Action3, Action4, Back, DPadDown, DPadLeft, DPadRight, DPadUp, LeftBumper, LeftStickButton,
    LeftStickDown, LeftStickLeft, LeftStickRight, LeftStickUp, LeftTrigger, Menu, RightBumper, RightStickButton,
    RightStickDown, RightStickLeft, RightStickRight, RightStickUp, RightTrigger, Start, System, View,
};
use crate::input_control_mapping::{
    d_pad_down_mapping, d_pad_down_mapping2, d_pad_left_mapping, d_pad_right_mapping, d_pad_up_mapping,
    d_pad_up_mapping2, left_stick_down_mapping, left_stick_left_mapping, left_stick_right_mapping,
    left_stick_up_mapping, left_trigger_mapping, mapping, right_stick_down_mapping, right_stick_left_mapping,
    right_stick_right_mapping, right_stick_up_mapping, right_trigger_mapping,
};
use crate::{
    InputDeviceClass, InputDeviceProfile, InputDeviceStyle, InputRange, KeyCode, UnityInputDeviceProfile, VersionInfo,
};

pub fn xbox360_amazon_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("XBox 360 Controller"),
            meta: Some("XBox 360 Controller on Amazon Fire TV"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Xbox360,
            include_platforms: &["Amazon AFT"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(8)),
                mapping("Right Stick Button", RightStickButton, UnityButton(9)),
                mapping("Back", Back, UnityKeyCode(&[KeyCode::Escape])),
                mapping("Start", Start, UnityKeyCode(&[KeyCode::Menu])),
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
        joystick_names: &["Microsoft X-Box 360 pad"],
        last_resort_regex: Some("360"),
        ..UnityInputDeviceProfile::new()
    }
}

pub fn xbox360_android_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("XBox 360 Controller"),
            meta: Some("XBox 360 Controller on Android"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Xbox360,
            include_platforms: &["Android"],
            exclude_platforms: &["Amazon AFT"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(8)),
                mapping("Right Stick Button", RightStickButton, UnityButton(9)),
                mapping("Back", Back, UnityButton(11)),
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
                mapping("Left Trigger", LeftTrigger, UnityAnalog(6)),
                mapping("Right Trigger", RightTrigger, UnityAnalog(7)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Microsoft X-Box 360 pad"],
        last_resort_regex: Some("360"),
        ..UnityInputDeviceProfile::new()
    }
}

pub fn xbox360_linux_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("XBox 360 Controller"),
            meta: Some("XBox 360 Controller on Linux"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Xbox360,
            include_platforms: &["Linux"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(9)),
                mapping("Right Stick Button", RightStickButton, UnityButton(10)),
                mapping("DPad Left", DPadLeft, UnityButton(11)).inverted(),
                mapping("DPad Right", DPadRight, UnityButton(12)),
                mapping("DPad Up", DPadUp, UnityButton(13)).inverted(),
                mapping("DPad Down", DPadDown, UnityButton(14)),
                mapping("Back", Back, UnityButton(6)),
                mapping("Start", Start, UnityButton(7)),
                mapping("System", System, UnityButton(8)),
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
                d_pad_left_mapping(UnityAnalog(6)),
                d_pad_right_mapping(UnityAnalog(6)),
                d_pad_up_mapping(UnityAnalog(7)),
                d_pad_down_mapping(UnityAnalog(7)),
                mapping("Left Trigger", LeftTrigger, UnityAnalog(2)),
                mapping("Right Trigger", RightTrigger, UnityAnalog(5)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Microsoft X-Box 360 pad", "Generic X-Box pad", "Mega World Thrustmaster dual analog 3.2"],
        last_resort_regex: Some("360"),
        max_unity_version: VersionInfo::new(4, 9, 0, 0),
        ..UnityInputDeviceProfile::new()
    }
}

pub fn xbox360_mac_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("XBox 360 Controller"),
            meta: Some("XBox 360 Controller on Mac"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Xbox360,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(16)),
                mapping("B", Action2, UnityButton(17)),
                mapping("X", Action3, UnityButton(18)),
                mapping("Y", Action4, UnityButton(19)),
                mapping("DPad Up", DPadUp, UnityButton(5)),
                mapping("DPad Down", DPadDown, UnityButton(6)),
                mapping("DPad Left", DPadLeft, UnityButton(7)),
                mapping("DPad Right", DPadRight, UnityButton(8)),
                mapping("Left Bumper", LeftBumper, UnityButton(13)),
                mapping("Right Bumper", RightBumper, UnityButton(14)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(11)),
                mapping("Right Stick Button", RightStickButton, UnityButton(12)),
                mapping("Start", Start, UnityButton(9)),
                mapping("Back", Back, UnityButton(10)),
                mapping("System", System, UnityButton(15)),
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
                left_trigger_mapping(UnityAnalog(4)),
                right_trigger_mapping(UnityAnalog(5)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &[
            "",
            "Microsoft Wireless 360 Controller",
            "Mad Catz, Inc. Mad Catz FPS Pro GamePad",
            "Mad Catz, Inc. MadCatz Call of Duty GamePad",
            "©Microsoft Corporation Controller",
            "©Microsoft Corporation Xbox Original Wired Controller",
        ],
        last_resort_regex: Some("360"),
        ..UnityInputDeviceProfile::new()
    }
}

pub fn xbox360_rock_candy_android_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("XBox 360 Rock Candy Controller"),
            meta: Some("XBox 360 Rock Candy Controller on Android"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Xbox360,
            include_platforms: &["Android"],
            exclude_platforms: &["Amazon AFT"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(8)),
                mapping("Right Stick Button", RightStickButton, UnityButton(9)),
                mapping("Back", Back, UnityButton(11)),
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
                mapping("Left Trigger", LeftTrigger, UnityAnalog(13)),
                mapping("Right Trigger", RightTrigger, UnityAnalog(14)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Generic X-Box pad"],
        last_resort_regex: Some("360"),
        ..UnityInputDeviceProfile::new()
    }
}

pub fn xbox360_win_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Xbox 360 Controller"),
            meta: Some("Xbox 360 Controller on Windows"),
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
                mapping("Left Trigger", LeftTrigger, UnityAnalog(8))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Trigger", RightTrigger, UnityAnalog(9))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &[
            "AIRFLO             ",
            "AxisPad",
            "Controller (Afterglow Gamepad for Xbox 360)",
            "Controller (Batarang wired controller (XBOX))",
            "Controller (Gamepad for Xbox 360)",
            "Controller (GPX Gamepad)",
            "Controller (Infinity Controller 360)",
            "Controller (Mad Catz FPS Pro GamePad)",
            "Controller (MadCatz Call of Duty GamePad)",
            "Controller (MadCatz GamePad)",
            "Controller (MLG GamePad for Xbox 360)",
            "Controller (Razer Sabertooth Elite)",
            "Controller (Rock Candy Gamepad for Xbox 360)",
            "Controller (SL-6566)",
            "Controller (Xbox 360 For Windows)",
            "Controller (Xbox 360 Wireless Receiver for Windows)",
            "Controller (Xbox Airflo wired controller)",
            "Controller (XEOX Gamepad)",
            "Cyborg V.3 Rumble Pad",
            "Generic USB Joystick ",
            "MadCatz GamePad (Controller)",
            "Saitek P990 Dual Analog Pad",
            "SL-6566 (Controller)",
            "USB Gamepad ",
            "WingMan RumblePad",
            "XBOX 360 For Windows (Controller)",
            "XEOX Gamepad (Controller)",
            "XEQX Gamepad SL-6556-BK",
            "Controller (<BETOP GAME FOR WINDOWS>)",
        ],
        last_resort_regex: Some("360|xbox|catz"),
        ..UnityInputDeviceProfile::new()
    }
}

pub fn xbox_one_bluetooth_android_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("XBox One Controller"),
            meta: Some("XBox One Controller on Android"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::XboxOne,
            include_platforms: &["Android"],
            exclude_platforms: &["Amazon AFT"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(8)),
                mapping("Right Stick Button", RightStickButton, UnityButton(9)),
                mapping("Menu", Menu, UnityButton(10)),
                mapping("View", View, UnityButton(11)),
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
        joystick_names: &["Xbox Wireless Controller"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn xbox_one_mac_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Xbox One Controller"),
            meta: Some("Xbox One Controller on OSX"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::XboxOne,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(16)),
                mapping("B", Action2, UnityButton(17)),
                mapping("X", Action3, UnityButton(18)),
                mapping("Y", Action4, UnityButton(19)),
                mapping("DPad Up", DPadUp, UnityButton(5)),
                mapping("DPad Down", DPadDown, UnityButton(6)),
                mapping("DPad Left", DPadLeft, UnityButton(7)),
                mapping("DPad Right", DPadRight, UnityButton(8)),
                mapping("Left Bumper", LeftBumper, UnityButton(13)),
                mapping("Right Bumper", RightBumper, UnityButton(14)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(11)),
                mapping("Right Stick Button", RightStickButton, UnityButton(12)),
                mapping("View", View, UnityButton(10)),
                mapping("Menu", Menu, UnityButton(9)),
                mapping("Guide", System, UnityButton(15)),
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
                left_trigger_mapping(UnityAnalog(4)),
                right_trigger_mapping(UnityAnalog(5)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Microsoft Xbox One Wired Controller"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn xbox_one_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Xbox One Controller"),
            meta: Some("Xbox One Controller on Xbox One"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::XboxOne,
            include_platforms: &["XBOXONE", "DURANGOOS"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(8)),
                mapping("Right Stick Button", RightStickButton, UnityButton(9)),
                mapping("View", View, UnityButton(6)),
                mapping("Menu", Menu, UnityButton(7)),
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
                mapping("Left Trigger", LeftTrigger, UnityAnalog(8))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Trigger", RightTrigger, UnityAnalog(9))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Windows.Xbox.Input.Gamepad"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn xbox_one_win10_ae_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("XBox One Controller"),
            meta: Some("XBox One Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::XboxOne,
            include_platforms: &["Windows"],
            exclude_platforms: &["Windows 7", "Windows 8"],
            min_system_build_number: 14393,
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("View", View, UnityButton(6)),
                mapping("Menu", Menu, UnityButton(7)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(8)),
                mapping("Right Stick Button", RightStickButton, UnityButton(9)),
                mapping("Guide", System, UnityButton(10)),
            ],
            analog_mappings: vec![
                mapping("Left Stick Left", LeftStickLeft, UnityAnalog(0))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Right", LeftStickRight, UnityAnalog(0))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Up", LeftStickUp, UnityAnalog(1))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Down", LeftStickDown, UnityAnalog(1))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Left", RightStickLeft, UnityAnalog(3))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Right", RightStickRight, UnityAnalog(3))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Up", RightStickUp, UnityAnalog(4))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Down", RightStickDown, UnityAnalog(4))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Left", DPadLeft, UnityAnalog(5))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, UnityAnalog(5))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Up", DPadUp, UnityAnalog(6)).ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, UnityAnalog(6))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Trigger", LeftTrigger, UnityAnalog(2))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Trigger", RightTrigger, UnityAnalog(2))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Trigger", LeftTrigger, UnityAnalog(8))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Trigger", RightTrigger, UnityAnalog(9))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Controller (Xbox One For Windows)", "Xbox Bluetooth Gamepad"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn xbox_one_win10_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("XBox One Controller"),
            meta: Some("XBox One Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::XboxOne,
            include_platforms: &["Windows"],
            exclude_platforms: &["Windows 7", "Windows 8"],
            max_system_build_number: 14392,
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("View", View, UnityButton(6)),
                mapping("Menu", Menu, UnityButton(7)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(8)),
                mapping("Right Stick Button", RightStickButton, UnityButton(9)),
                mapping("Guide", System, UnityButton(10)),
            ],
            analog_mappings: vec![
                mapping("Left Stick Left", LeftStickLeft, UnityAnalog(0))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Right", LeftStickRight, UnityAnalog(0))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Up", LeftStickUp, UnityAnalog(1))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Stick Down", LeftStickDown, UnityAnalog(1))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Left Trigger", LeftTrigger, UnityAnalog(8))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Left", RightStickLeft, UnityAnalog(3))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Right", RightStickRight, UnityAnalog(3))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Up", RightStickUp, UnityAnalog(4))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Down", RightStickDown, UnityAnalog(4))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Trigger", RightTrigger, UnityAnalog(9))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Left", DPadLeft, UnityAnalog(6))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, UnityAnalog(6))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Up", DPadUp, UnityAnalog(7)).ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, UnityAnalog(7))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Controller (Xbox One For Windows)", "Xbox Bluetooth Gamepad"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn xbox_one_win_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("XBox One Controller"),
            meta: Some("XBox One Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::XboxOne,
            include_platforms: &["Windows 7", "Windows 8"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(8)),
                mapping("Right Stick Button", RightStickButton, UnityButton(9)),
                mapping("View", View, UnityButton(6)),
                mapping("Menu", Menu, UnityButton(7)),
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
                mapping("Left Trigger", LeftTrigger, UnityAnalog(8)),
                mapping("Right Trigger", RightTrigger, UnityAnalog(9)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Controller (XBOX One For Windows)"],
        ..UnityInputDeviceProfile::new()
    }
}
