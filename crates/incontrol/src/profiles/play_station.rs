use crate::InputControlSource::{UnityAnalog, UnityButton, UnityKeyCode};
use crate::InputControlType::{
    Action1, Action2, Action3, Action4, DPadDown, DPadLeft, DPadRight, DPadUp, LeftBumper, LeftStickButton,
    LeftStickDown, LeftStickLeft, LeftStickRight, LeftStickUp, LeftTrigger, Options, RightBumper, RightStickButton,
    RightStickDown, RightStickLeft, RightStickRight, RightStickUp, RightTrigger, Select, Share, Start, System,
    TouchPadButton,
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

pub fn play_station2_win_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("PlayStation DualShock 2 Controller"),
            meta: Some("Compatible with PlayStation 2 Controller to USB adapter."),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::PlayStation2,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("Cross", Action1, UnityButton(2)),
                mapping("Circle", Action2, UnityButton(1)),
                mapping("Square", Action3, UnityButton(3)),
                mapping("Triangle", Action4, UnityButton(0)),
                mapping("Left Bumper", LeftBumper, UnityButton(6)),
                mapping("Right Bumper", RightBumper, UnityButton(7)),
                mapping("Left Trigger", LeftTrigger, UnityButton(4)),
                mapping("Right Trigger", RightTrigger, UnityButton(5)),
                mapping("Select", Select, UnityButton(8)),
                mapping("Start", Start, UnityButton(9)),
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
                right_stick_up_mapping(UnityAnalog(2)),
                right_stick_down_mapping(UnityAnalog(2)),
                d_pad_left_mapping(UnityAnalog(4)),
                d_pad_right_mapping(UnityAnalog(4)),
                d_pad_up_mapping(UnityAnalog(5)),
                d_pad_down_mapping(UnityAnalog(5)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Twin USB Joystick"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn play_station3_android_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("PlayStation 3 Controller"),
            meta: Some("PlayStation 3 Controller on Android"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::PlayStation3,
            include_platforms: &["Android"],
            button_mappings: vec![
                mapping("Cross", Action1, UnityButton(0)),
                mapping("Circle", Action2, UnityButton(1)),
                mapping("Square", Action3, UnityButton(2)),
                mapping("Triangle", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(8)),
                mapping("Right Stick Button", RightStickButton, UnityButton(9)),
                mapping("Start", Start, UnityButton(10)),
                mapping("System", System, UnityKeyCode(&[KeyCode::Menu])),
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
        joystick_names: &[
            "PLAYSTATION(R)3 Controller",
            "SHENGHIC 2009/0708ZXW-V1Inc. PLAYSTATION(R)3Conteroller",
            "Sony PLAYSTATION(R)3 Controller",
        ],
        last_resort_regex: Some("PLAYSTATION(R)3"),
        ..UnityInputDeviceProfile::new()
    }
}

pub fn play_station3_b_win_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("PlayStation 3 Controller"),
            meta: Some("PlayStation 3 Controller on Windows (via MotioninJoy Gamepad Tool)"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::PlayStation3,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("Cross", Action1, UnityButton(14)),
                mapping("Circle", Action2, UnityButton(13)),
                mapping("Square", Action3, UnityButton(15)),
                mapping("Triangle", Action4, UnityButton(12)),
                mapping("Left Bumper", LeftBumper, UnityButton(10)),
                mapping("Right Bumper", RightBumper, UnityButton(11)),
                mapping("Left Trigger", LeftTrigger, UnityButton(8)),
                mapping("Right Trigger", RightTrigger, UnityButton(9)),
                mapping("Select", Select, UnityButton(0)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(1)),
                mapping("Right Stick Button", RightStickButton, UnityButton(2)),
                mapping("Start", Start, UnityButton(3)),
                mapping("System", System, UnityButton(16)),
                mapping("DPad Left", DPadLeft, UnityButton(7)),
                mapping("DPad Right", DPadRight, UnityButton(5)),
                mapping("DPad Up", DPadUp, UnityButton(4)),
                mapping("DPad Down", DPadDown, UnityButton(6)),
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
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["MotioninJoy Virtual DS3"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn play_station3_linux_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("PlayStation 3 Controller"),
            meta: Some("PlayStation 3 Controller on Linux"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::PlayStation3,
            include_platforms: &["Linux"],
            button_mappings: vec![
                mapping("Cross", Action1, UnityButton(14)),
                mapping("Circle", Action2, UnityButton(13)),
                mapping("Square", Action3, UnityButton(15)),
                mapping("Triangle", Action4, UnityButton(12)),
                mapping("DPad Up", DPadUp, UnityButton(4)),
                mapping("DPad Down", DPadDown, UnityButton(6)),
                mapping("DPad Left", DPadLeft, UnityButton(7)),
                mapping("DPad Right", DPadRight, UnityButton(5)),
                mapping("Left Bumper", LeftBumper, UnityButton(10)),
                mapping("Right Bumper", RightBumper, UnityButton(11)),
                mapping("Start", Start, UnityButton(3)),
                mapping("Select", Select, UnityButton(0)),
                mapping("Left Trigger", LeftTrigger, UnityButton(8)),
                mapping("Right Trigger", RightTrigger, UnityButton(9)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(1)),
                mapping("Right Stick Button", RightStickButton, UnityButton(2)),
                mapping("System", System, UnityButton(16)),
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
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Sony PLAYSTATION(R)3 Controller", "SHENGHIC 2009/0708ZXW-V1Inc. PLAYSTATION(R)3Conteroller"],
        max_unity_version: VersionInfo::new(4, 9, 0, 0),
        ..UnityInputDeviceProfile::new()
    }
}

pub fn play_station3_mac_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("PlayStation 3 Controller"),
            meta: Some("PlayStation 3 Controller on Mac"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::PlayStation3,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("Cross", Action1, UnityButton(14)),
                mapping("Circle", Action2, UnityButton(13)),
                mapping("Square", Action3, UnityButton(15)),
                mapping("Triangle", Action4, UnityButton(12)),
                mapping("DPad Up", DPadUp, UnityButton(4)),
                mapping("DPad Down", DPadDown, UnityButton(6)),
                mapping("DPad Left", DPadLeft, UnityButton(7)),
                mapping("DPad Right", DPadRight, UnityButton(5)),
                mapping("Left Bumper", LeftBumper, UnityButton(10)),
                mapping("Right Bumper", RightBumper, UnityButton(11)),
                mapping("Start", Start, UnityButton(3)),
                mapping("Select", Select, UnityButton(0)),
                mapping("Left Trigger", LeftTrigger, UnityButton(8)),
                mapping("Right Trigger", RightTrigger, UnityButton(9)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(1)),
                mapping("Right Stick Button", RightStickButton, UnityButton(2)),
                mapping("System", System, UnityButton(16)),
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
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &[
            "Sony PLAYSTATION(R)3 Controller",
            "SHENGHIC 2009/0708ZXW-V1Inc. PLAYSTATION(R)3Conteroller",
            "SZMY-POWER CO.,LTD. GAMEPAD 3 TURBO",
            "Gasia Co.,Ltd PS(R) Gamepad",
        ],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn play_station3_shenghic_win_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("PlayStation 3 Controller"),
            meta: Some("Shenghic PlayStation 3 Controller on Windows (not MotionInJoy)"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::PlayStation3,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("Cross", Action1, UnityButton(14)),
                mapping("Circle", Action2, UnityButton(13)),
                mapping("Square", Action3, UnityButton(15)),
                mapping("Triangle", Action4, UnityButton(12)),
                mapping("DPad Up", DPadUp, UnityButton(4)),
                mapping("DPad Down", DPadDown, UnityButton(6)),
                mapping("DPad Left", DPadLeft, UnityButton(7)),
                mapping("DPad Right", DPadRight, UnityButton(5)),
                mapping("Left Bumper", LeftBumper, UnityButton(10)),
                mapping("Right Bumper", RightBumper, UnityButton(11)),
                mapping("Left Trigger", LeftTrigger, UnityButton(8)),
                mapping("Right Trigger", RightTrigger, UnityButton(9)),
                mapping("Select", Select, UnityButton(3)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(1)),
                mapping("Right Stick Button", RightStickButton, UnityButton(2)),
                mapping("Start", Start, UnityButton(3)),
                mapping("System", System, UnityButton(16)),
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
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["PLAYSTATION(R)3Conteroller"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn play_station3_win_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("PlayStation 3 Controller"),
            meta: Some("PlayStation 3 Controller on Windows (via MotioninJoy Gamepad Tool)"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::PlayStation3,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("Cross", Action1, UnityButton(2)),
                mapping("Circle", Action2, UnityButton(1)),
                mapping("Square", Action3, UnityButton(3)),
                mapping("Triangle", Action4, UnityButton(0)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Trigger", LeftTrigger, UnityButton(6)),
                mapping("Right Trigger", RightTrigger, UnityButton(7)),
                mapping("Select", Select, UnityButton(8)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(10)),
                mapping("Right Stick Button", RightStickButton, UnityButton(11)),
                mapping("Start", Start, UnityButton(9)),
                mapping("System", System, UnityButton(12)),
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
                d_pad_left_mapping(UnityAnalog(8)),
                d_pad_right_mapping(UnityAnalog(8)),
                d_pad_up_mapping2(UnityAnalog(9)),
                d_pad_down_mapping2(UnityAnalog(9)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["MotioninJoy Virtual Game Controller"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn play_station4_amazon_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("PlayStation 4 Controller"),
            meta: Some("PlayStation 4 Controller on Amazon Fire TV"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::PlayStation4,
            include_platforms: &["Amazon AFT"],
            button_mappings: vec![
                mapping("Cross", Action1, UnityButton(0)),
                mapping("Circle", Action2, UnityButton(1)),
                mapping("Square", Action3, UnityButton(2)),
                mapping("Triangle", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(8)),
                mapping("Right Stick Button", RightStickButton, UnityButton(9)),
                mapping("TouchPad Button", TouchPadButton, UnityButton(11)),
                mapping("Options", Options, UnityKeyCode(&[KeyCode::Menu])),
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
                mapping("Left Trigger", LeftTrigger, UnityAnalog(11))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Trigger", RightTrigger, UnityAnalog(12))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Wireless Controller"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn play_station4_android_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("PlayStation 4 Controller"),
            meta: Some("PlayStation 4 Controller on Android"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::PlayStation4,
            include_platforms: &["Android"],
            exclude_platforms: &["Amazon AFT"],
            button_mappings: vec![
                mapping("Cross", Action1, UnityButton(1)),
                mapping("Circle", Action2, UnityButton(13)),
                mapping("Square", Action3, UnityButton(0)),
                mapping("Triangle", Action4, UnityButton(2)),
                mapping("Left Bumper", LeftBumper, UnityButton(3)),
                mapping("Right Bumper", RightBumper, UnityButton(14)),
                mapping("Share", Share, UnityButton(7)),
                mapping("Options", Options, UnityButton(6)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(11)),
                mapping("Right Stick Button", RightStickButton, UnityButton(10)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(UnityAnalog(0)),
                left_stick_right_mapping(UnityAnalog(0)),
                left_stick_up_mapping(UnityAnalog(1)),
                left_stick_down_mapping(UnityAnalog(1)),
                right_stick_left_mapping(UnityAnalog(13)),
                right_stick_right_mapping(UnityAnalog(13)),
                right_stick_up_mapping(UnityAnalog(14)),
                right_stick_down_mapping(UnityAnalog(14)),
                d_pad_left_mapping(UnityAnalog(4)),
                d_pad_right_mapping(UnityAnalog(4)),
                d_pad_up_mapping(UnityAnalog(5)),
                d_pad_down_mapping(UnityAnalog(5)),
                mapping("Left Trigger", LeftTrigger, UnityAnalog(2))
                    .ranges(InputRange::MINUS_ONE_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Trigger", RightTrigger, UnityAnalog(3))
                    .ranges(InputRange::MINUS_ONE_TO_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Sony Computer Entertainment Wireless Controller"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn play_station4_android_xperia_z5_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("PlayStation 4 Controller"),
            meta: Some("PlayStation 4 Controller on Android"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::PlayStation4,
            include_platforms: &["Android"],
            exclude_platforms: &["Amazon AFT"],
            button_mappings: vec![
                mapping("Cross", Action1, UnityButton(0)),
                mapping("Circle", Action2, UnityButton(1)),
                mapping("Square", Action3, UnityButton(2)),
                mapping("Triangle", Action4, UnityButton(3)),
                mapping("L1", LeftBumper, UnityButton(4)),
                mapping("L2", LeftTrigger, UnityButton(6)),
                mapping("R1", RightBumper, UnityButton(5)),
                mapping("R2", RightTrigger, UnityButton(7)),
                mapping("Share", Share, UnityButton(11)),
                mapping("Options", Options, UnityButton(10)),
                mapping("L3", LeftStickButton, UnityButton(8)),
                mapping("R3", RightStickButton, UnityButton(9)),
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
        joystick_names: &["Wireless Controller"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn play_station4_linux_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("PlayStation 4 Controller"),
            meta: Some("PlayStation 4 Controller on Linux"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::PlayStation4,
            include_platforms: &["Linux"],
            button_mappings: vec![
                mapping("Cross", Action1, UnityButton(1)),
                mapping("Circle", Action2, UnityButton(2)),
                mapping("Square", Action3, UnityButton(0)),
                mapping("Triangle", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Options", Options, UnityButton(9)),
                mapping("Left Trigger", LeftTrigger, UnityButton(6)),
                mapping("Right Trigger", RightTrigger, UnityButton(7)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(10)),
                mapping("Right Stick Button", RightStickButton, UnityButton(11)),
                mapping("TouchPad Button", TouchPadButton, UnityButton(13)),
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
                d_pad_up_mapping(UnityAnalog(7)),
                d_pad_down_mapping(UnityAnalog(7)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Sony Computer Entertainment Wireless Controller"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn play_station4_mac_bt_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("PlayStation 4 Controller"),
            meta: Some("PlayStation 4 Controller on Mac"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::PlayStation4,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("Cross", Action1, UnityButton(1)),
                mapping("Circle", Action2, UnityButton(2)),
                mapping("Square", Action3, UnityButton(0)),
                mapping("Triangle", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Share", Share, UnityButton(8)),
                mapping("Options", Options, UnityButton(9)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(10)),
                mapping("Right Stick Button", RightStickButton, UnityButton(11)),
                mapping("System", System, UnityButton(12)),
                mapping("TouchPad Button", TouchPadButton, UnityButton(13)),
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
                d_pad_left_mapping(UnityAnalog(10)),
                d_pad_right_mapping(UnityAnalog(10)),
                d_pad_up_mapping(UnityAnalog(11)),
                d_pad_down_mapping(UnityAnalog(11)),
                d_pad_left_mapping(UnityAnalog(6)),
                d_pad_right_mapping(UnityAnalog(6)),
                d_pad_up_mapping(UnityAnalog(7)),
                d_pad_down_mapping(UnityAnalog(7)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &[
            "Unknown Wireless Controller",
            "Sony Interactive Entertainment DUALSHOCK®4 USB Wireless Adaptor",
        ],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn play_station4_mac_usb_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("PlayStation 4 Controller"),
            meta: Some("PlayStation 4 Controller on Mac"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::PlayStation4,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("Cross", Action1, UnityButton(1)),
                mapping("Circle", Action2, UnityButton(2)),
                mapping("Square", Action3, UnityButton(0)),
                mapping("Triangle", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Share", Share, UnityButton(8)),
                mapping("Options", Options, UnityButton(9)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(10)),
                mapping("Right Stick Button", RightStickButton, UnityButton(11)),
                mapping("System", System, UnityButton(12)),
                mapping("TouchPad Button", TouchPadButton, UnityButton(13)),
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
                d_pad_left_mapping(UnityAnalog(6)),
                d_pad_right_mapping(UnityAnalog(6)),
                d_pad_up_mapping(UnityAnalog(7)),
                d_pad_down_mapping(UnityAnalog(7)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &[
            "Sony Computer Entertainment Wireless Controller",
            "Sony Interactive Entertainment Wireless Controller",
        ],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn play_station4_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("DUALSHOCK®4 wireless controller"),
            meta: Some("DUALSHOCK®4 wireless controller on PlayStation®4 system"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::PlayStation4,
            include_platforms: &["PS4"],
            button_mappings: vec![
                mapping("cross button", Action1, UnityButton(0)),
                mapping("circle button", Action2, UnityButton(1)),
                mapping("square button", Action3, UnityButton(2)),
                mapping("triangle button", Action4, UnityButton(3)),
                mapping("L1 button", LeftBumper, UnityButton(4)),
                mapping("R1 button", RightBumper, UnityButton(5)),
                mapping("touch pad button", TouchPadButton, UnityButton(6)),
                mapping("OPTIONS button", Options, UnityButton(7)),
                mapping("L3 button", LeftStickButton, UnityButton(8)),
                mapping("R3 button", RightStickButton, UnityButton(9)),
            ],
            analog_mappings: vec![
                mapping("left stick left", LeftStickLeft, UnityAnalog(0))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("left stick right", LeftStickRight, UnityAnalog(0))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("left stick up", LeftStickUp, UnityAnalog(1))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("left stick down", LeftStickDown, UnityAnalog(1))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("right stick left", RightStickLeft, UnityAnalog(3))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("right stick right", RightStickRight, UnityAnalog(3))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("right stick up", RightStickUp, UnityAnalog(4))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("right stick down", RightStickDown, UnityAnalog(4))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("left button", DPadLeft, UnityAnalog(5))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("right button", DPadRight, UnityAnalog(5))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("up button", DPadUp, UnityAnalog(6)).ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("down button", DPadDown, UnityAnalog(6))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("L2 button", LeftTrigger, UnityAnalog(7)),
                mapping("R2 button", RightTrigger, UnityAnalog(2)).inverted(),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_regex: &["controller"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn play_station4_steam_link_mac_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("PlayStation 4 Controller via Steam Link"),
            meta: Some("PlayStation 4 Controller on Mac via Steam Link"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("Cross", Action1, UnityButton(16)),
                mapping("Circle", Action2, UnityButton(17)),
                mapping("Square", Action3, UnityButton(18)),
                mapping("Triangle", Action4, UnityButton(19)),
                mapping("Left Bumper", LeftBumper, UnityButton(13)),
                mapping("Right Bumper", RightBumper, UnityButton(14)),
                mapping("Share", Share, UnityButton(10)),
                mapping("Options", Options, UnityButton(9)),
                mapping("DPad Up", DPadUp, UnityButton(5)),
                mapping("DPad Down", DPadDown, UnityButton(6)),
                mapping("DPad Left", DPadLeft, UnityButton(7)),
                mapping("DPad Right", DPadRight, UnityButton(8)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(11)),
                mapping("Right Stick Button", RightStickButton, UnityButton(12)),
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
        joystick_names: &["Microsoft StreamingGamePad-1"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn play_station4_win_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("PlayStation 4 Controller"),
            meta: Some("PlayStation 4 Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::PlayStation4,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("Cross", Action1, UnityButton(1)),
                mapping("Circle", Action2, UnityButton(2)),
                mapping("Square", Action3, UnityButton(0)),
                mapping("Triangle", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Share", Share, UnityButton(8)),
                mapping("Options", Options, UnityButton(9)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(10)),
                mapping("Right Stick Button", RightStickButton, UnityButton(11)),
                mapping("System", System, UnityButton(12)),
                mapping("TouchPad Button", TouchPadButton, UnityButton(13)),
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
                mapping("Left Trigger", LeftTrigger, UnityAnalog(3))
                    .ranges(InputRange::MINUS_ONE_TO_ONE, InputRange::ZERO_TO_ONE)
                    .ignoring_the_first_zero(),
                mapping("Right Trigger", RightTrigger, UnityAnalog(4))
                    .ranges(InputRange::MINUS_ONE_TO_ONE, InputRange::ZERO_TO_ONE)
                    .ignoring_the_first_zero(),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Wireless Controller", "DUALSHOCK®4 USB Wireless Adaptor"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn play_station_vita_psm_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("PlayStation Mobile"),
            meta: Some("PlayStation Mobile on Vita"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::PlayStationVita,
            include_platforms: &["PSM UNITY FOR PSM", "PSM ON PS VITA", "PS VITA", "PSP2OS"],
            button_mappings: vec![
                mapping("Cross", Action1, UnityButton(0)),
                mapping("Circle", Action2, UnityButton(1)),
                mapping("Square", Action3, UnityButton(2)),
                mapping("Triangle", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Select", Select, UnityButton(6)),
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
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["PS Vita"],
        ..UnityInputDeviceProfile::new()
    }
}
