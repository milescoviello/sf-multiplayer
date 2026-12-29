use crate::InputControlSource::{UnityAnalog, UnityButton, UnityKeyCode, UnityMouseAxis, UnityMouseButton};
use crate::InputControlType::{
    Action1, Action2, Action3, Action4, Back, DPadDown, DPadLeft, DPadRight, DPadUp, Home, LeftBumper, LeftStickButton,
    LeftTrigger, Menu, RightBumper, RightStickButton, RightTrigger, Select, Start, System, TouchPadButton,
    TouchPadXAxis, TouchPadYAxis,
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

pub fn mad_catz_ctrlr_amazon_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Mad Catz C.T.R.L.R Controller"),
            meta: Some("Mad Catz C.T.R.L.R Controller on Amazon Fire TV"),
            device_class: InputDeviceClass::Controller,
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
        joystick_names: &["Mad Catz C.T.R.L.R "],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn mad_catz_ctrlr_android_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Mad Catz C.T.R.L.R Controller"),
            meta: Some("Mad Catz C.T.R.L.R Controller on Android"),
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
        joystick_names: &["Mad Catz C.T.R.L.R "],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn mad_catz_micro_ctrlr_amazon_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Mad Catz Micro C.T.R.L.R Controller"),
            meta: Some("Mad Catz Micro C.T.R.L.R Controller on Amazon Fire TV"),
            device_class: InputDeviceClass::Controller,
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
        joystick_names: &["Mad Catz Micro C.T.R.L.R"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn max_fire_blaze5_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("MaxFire Blaze5"),
            meta: Some("MaxFire Blaze5 Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("1", Action1, UnityButton(0)),
                mapping("2", Action2, UnityButton(1)),
                mapping("3", Action3, UnityButton(2)),
                mapping("4", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Start", Start, UnityButton(7)),
                mapping("Select", Select, UnityButton(6)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(8)),
                mapping("Right Stick Button", RightStickButton, UnityButton(9)),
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
                mapping("Left Trigger", LeftTrigger, UnityAnalog(8))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Trigger", RightTrigger, UnityAnalog(9))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Controller (MaxFire Blaze5)"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn moga_hero_power_android_profile() -> UnityInputDeviceProfile {
    let mut profile = UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Moga Hero Power"),
            meta: Some("Moga Hero Power on Android"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Android"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Start", Start, UnityButton(10)),
                mapping("L1", LeftBumper, UnityButton(4)),
                mapping("R1", RightBumper, UnityButton(5)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(8)),
                mapping("Right Stick Button", RightStickButton, UnityButton(9)),
            ],
            analog_mappings: vec![
                left_trigger_mapping(UnityAnalog(12)),
                right_trigger_mapping(UnityAnalog(11)),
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
        joystick_names: &["Moga 2 HID"],
        ..UnityInputDeviceProfile::new()
    };
    profile.profile.analog_mappings[0].source_range = InputRange::ZERO_TO_ONE;
    profile.profile.analog_mappings[1].source_range = InputRange::ZERO_TO_ONE;
    profile
}

pub fn moga_pro_android_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Moga Pro"),
            meta: Some("Moga Pro on Android"),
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
                mapping("Left Trigger", LeftTrigger, UnityAnalog(12))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Trigger", RightTrigger, UnityAnalog(11))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Moga Pro HID", "Fire Bluetooth HID"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn moga_pro_linux_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Moga Pro"),
            meta: Some("Moga Pro on Linux"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Linux"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(7)),
                mapping("Right Stick Button", RightStickButton, UnityButton(8)),
                mapping("Start", Start, UnityButton(6)),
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
                mapping("Left Trigger", LeftTrigger, UnityAnalog(5)),
                mapping("Right Trigger", RightTrigger, UnityAnalog(4)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Moga Pro HID"],
        max_unity_version: VersionInfo::new(4, 9, 0, 0),
        ..UnityInputDeviceProfile::new()
    }
}

pub fn moga_pro_mac_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Moga Pro"),
            meta: Some("Moga Pro on Mac"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(8)),
                mapping("Right Stick Button", RightStickButton, UnityButton(9)),
                mapping("Back", Select, UnityButton(6)),
                mapping("Start", Start, UnityButton(7)),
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
        joystick_names: &["Unknown Moga Pro HID"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn moga_pro_power_android_profile() -> UnityInputDeviceProfile {
    let mut profile = UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Moga Pro Power"),
            meta: Some("Moga Pro Power on Android"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Android"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Start", Start, UnityButton(10)),
                mapping("L1", LeftBumper, UnityButton(4)),
                mapping("R1", RightBumper, UnityButton(5)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(8)),
                mapping("Right Stick Button", RightStickButton, UnityButton(9)),
            ],
            analog_mappings: vec![
                left_trigger_mapping(UnityAnalog(12)),
                right_trigger_mapping(UnityAnalog(11)),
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
        joystick_names: &["Moga Pro 2 HID"],
        ..UnityInputDeviceProfile::new()
    };
    profile.profile.analog_mappings[0].source_range = InputRange::ZERO_TO_ONE;
    profile.profile.analog_mappings[1].source_range = InputRange::ZERO_TO_ONE;
    profile
}

pub fn moga_pro_win_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Moga Pro Controller"),
            meta: Some("Moga Pro Controller on Windows"),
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
                mapping("Back", Select, UnityButton(6)),
                mapping("Start", Start, UnityButton(7)),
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
        joystick_names: &["Android Controller Gen-2(ACC)"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn n_vidia_shield_android_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("NVIDIA Shield Controller"),
            meta: Some("NVIDIA Shield Controller on Android"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::NvidiaShield,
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
        joystick_names: &["nvidia_Corporation nvidia_joypad"],
        joystick_regex: &["NVIDIA Corporation NVIDIA Controller"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn n_vidia_shield_win10_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("NVIDIA Shield Controller"),
            meta: Some("NVIDIA Shield Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::NvidiaShield,
            exclude_platforms: &["Windows 7", "Windows 8"],
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(9)),
                mapping("B", Action2, UnityButton(8)),
                mapping("X", Action3, UnityButton(7)),
                mapping("Y", Action4, UnityButton(6)),
                mapping("Left Bumper", LeftBumper, UnityButton(5)),
                mapping("Right Bumper", RightBumper, UnityButton(4)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(3)),
                mapping("Right Stick Button", RightStickButton, UnityButton(2)),
                mapping("Back", Back, UnityButton(11)),
                mapping("Start", Start, UnityButton(0)),
                mapping("System", System, UnityButton(12)),
                mapping("Home", Home, UnityButton(10)),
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
                d_pad_up_mapping2(UnityAnalog(5)),
                d_pad_down_mapping2(UnityAnalog(5)),
                mapping("Left Trigger", LeftTrigger, UnityAnalog(6)),
                mapping("Right Trigger", RightTrigger, UnityAnalog(7)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_regex: &["NVIDIA Controller"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn n_vidia_shield_win_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("NVIDIA Shield Controller"),
            meta: Some("NVIDIA Shield Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::NvidiaShield,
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
        joystick_regex: &["NVIDIA Controller"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn natec_genesis_p44_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Natec Genesis P44 Controller"),
            meta: Some("Natec Genesis P44 Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("Cross", Action1, UnityButton(1)),
                mapping("Circle", Action2, UnityButton(2)),
                mapping("Square", Action3, UnityButton(0)),
                mapping("Triangle", Action4, UnityButton(3)),
                mapping("L", LeftBumper, UnityButton(4)),
                mapping("R", RightBumper, UnityButton(5)),
                mapping("LL", LeftTrigger, UnityButton(6)),
                mapping("RR", RightTrigger, UnityButton(7)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(10)),
                mapping("Right Stick Button", RightStickButton, UnityButton(11)),
                mapping("Select", Select, UnityButton(8)),
                mapping("Start", Start, UnityButton(9)),
                mapping("Menu", Menu, UnityButton(12)),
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
        joystick_names: &["EX10 GAMEPAD"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn nexus_player_mac_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Nexus Player Controller"),
            meta: Some("Nexus Player Controller on OS X"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(6)),
                mapping("Right Stick Button", RightStickButton, UnityButton(7)),
                mapping("System", System, UnityButton(8)),
                mapping("Back", Back, UnityButton(9)),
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
        joystick_names: &["Unknown Gamepad"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn nexus_player_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Nexus Player Controller"),
            meta: Some("Nexus Player Controller on Android"),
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
                mapping("Back", Back, UnityKeyCode(&[KeyCode::Escape])),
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
        joystick_names: &["ASUS Gamepad"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn nexus_player_remote_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Nexus Player Remote"),
            meta: Some("Nexus Player Remote"),
            device_class: InputDeviceClass::Remote,
            include_platforms: &["Android"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("Back", Back, UnityKeyCode(&[KeyCode::Escape])),
            ],
            analog_mappings: vec![
                d_pad_left_mapping(UnityAnalog(4)),
                d_pad_right_mapping(UnityAnalog(4)),
                d_pad_up_mapping(UnityAnalog(5)),
                d_pad_down_mapping(UnityAnalog(5)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Google Nexus Remote"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn nexus_player_win_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Nexus Player Controller"),
            meta: Some("Nexus Player Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(10)),
                mapping("B", Action2, UnityButton(9)),
                mapping("X", Action3, UnityButton(8)),
                mapping("Y", Action4, UnityButton(7)),
                mapping("Left Bumper", LeftBumper, UnityButton(6)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(4)),
                mapping("Right Stick Button", RightStickButton, UnityButton(3)),
                mapping("Back", Select, UnityButton(1)),
                mapping("Start", Start, UnityButton(0)),
                mapping("System", System, UnityButton(2)),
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
                d_pad_up_mapping2(UnityAnalog(5)),
                d_pad_down_mapping2(UnityAnalog(5)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["GamePad"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn nyko_play_pad_pro_amazon_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Nyko PlayPad Pro"),
            meta: Some("Nyko PlayPad Pro on Amazon Fire TV"),
            device_class: InputDeviceClass::Controller,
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
                mapping("Menu", Menu, UnityButton(10)),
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
                mapping("Left Trigger", LeftTrigger, UnityAnalog(12)),
                mapping("Right Trigger", RightTrigger, UnityAnalog(11)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["NYKO PLAYPAD PRO"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn ouya_amazon_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("OUYA Controller"),
            meta: Some("OUYA Controller on Amazon Fire TV"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Ouya,
            include_platforms: &["Amazon AFT"],
            lower_dead_zone: 0.3,
            button_mappings: vec![
                mapping("O", Action1, UnityButton(0)),
                mapping("A", Action2, UnityButton(1)),
                mapping("U", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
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
                mapping("Left Trigger", LeftTrigger, UnityAnalog(12)),
                mapping("Right Trigger", RightTrigger, UnityAnalog(11)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["OUYA Game Controller"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn ouya_linux_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("OUYA Controller"),
            meta: Some("OUYA Controller on Linux"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Ouya,
            include_platforms: &["Linux"],
            lower_dead_zone: 0.3,
            button_mappings: vec![
                mapping("O", Action1, UnityButton(0)),
                mapping("A", Action2, UnityButton(3)),
                mapping("U", Action3, UnityButton(1)),
                mapping("Y", Action4, UnityButton(2)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(6)),
                mapping("Right Stick Button", RightStickButton, UnityButton(7)),
                mapping("System", System, UnityKeyCode(&[KeyCode::Menu])),
                mapping("TouchPad Button", TouchPadButton, UnityMouseButton(0)),
                mapping("DPad Left", DPadLeft, UnityButton(10)),
                mapping("DPad Right", DPadRight, UnityButton(11)),
                mapping("DPad Up", DPadUp, UnityButton(8)),
                mapping("DPad Down", DPadDown, UnityButton(9)),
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
                mapping("Left Trigger", LeftTrigger, UnityAnalog(2)),
                mapping("Right Trigger", RightTrigger, UnityAnalog(5)),
                mapping("TouchPad X Axis", TouchPadXAxis, UnityMouseAxis("mouse x")).raw(),
                mapping("TouchPad Y Axis", TouchPadYAxis, UnityMouseAxis("mouse y")).raw(),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["OUYA Game Controller"],
        max_unity_version: VersionInfo::new(4, 9, 0, 0),
        ..UnityInputDeviceProfile::new()
    }
}

pub fn ouya_win_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("OUYA Controller"),
            meta: Some("OUYA Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Ouya,
            include_platforms: &["Windows"],
            lower_dead_zone: 0.3,
            button_mappings: vec![
                mapping("O", Action1, UnityButton(0)),
                mapping("A", Action2, UnityButton(3)),
                mapping("U", Action3, UnityButton(1)),
                mapping("Y", Action4, UnityButton(2)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(6)),
                mapping("Right Stick Button", RightStickButton, UnityButton(7)),
                mapping("DPad Up", DPadUp, UnityButton(8)),
                mapping("DPad Down", DPadDown, UnityButton(9)),
                mapping("DPad Left", DPadLeft, UnityButton(10)),
                mapping("DPad Right", DPadRight, UnityButton(11)),
                mapping("System", System, UnityButton(14)),
                mapping("TouchPad Button", TouchPadButton, UnityMouseButton(0)),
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
                mapping("Left Trigger", LeftTrigger, UnityAnalog(2))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Trigger", RightTrigger, UnityAnalog(5))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("TouchPad X Axis", TouchPadXAxis, UnityMouseAxis("mouse x")).raw(),
                mapping("TouchPad Y Axis", TouchPadYAxis, UnityMouseAxis("mouse y")).raw(),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["OUYA Game Controller"],
        ..UnityInputDeviceProfile::new()
    }
}
