use crate::InputControlSource::{UnityAnalog, UnityButton};
use crate::InputControlType::{
    Action1, Action2, Action3, Action4, Back, DPadDown, DPadLeft, DPadRight, DPadUp, LeftBumper, LeftStickButton,
    LeftTrigger, Menu, RightBumper, RightStickButton, RightTrigger, Select, Start,
};
use crate::input_control_mapping::{
    d_pad_down_mapping, d_pad_left_mapping, d_pad_right_mapping, d_pad_up_mapping, left_stick_down_mapping,
    left_stick_left_mapping, left_stick_right_mapping, left_stick_up_mapping, mapping, right_stick_down_mapping,
    right_stick_left_mapping, right_stick_right_mapping, right_stick_up_mapping,
};
use crate::{InputDeviceClass, InputDeviceProfile, InputRange, UnityInputDeviceProfile, VersionInfo};

pub fn game_cube_win_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("GameCube Controller"),
            meta: Some("GameCube Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(1)),
                mapping("X", Action2, UnityButton(2)),
                mapping("B", Action3, UnityButton(0)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Start", Start, UnityButton(9)),
                mapping("Z", RightBumper, UnityButton(7)),
                mapping("L", LeftTrigger, UnityButton(4)),
                mapping("R", RightTrigger, UnityButton(5)),
                mapping("DPad Up", DPadUp, UnityButton(12)),
                mapping("DPad Down", DPadDown, UnityButton(14)),
                mapping("DPad Left", DPadLeft, UnityButton(15)),
                mapping("DPad Right", DPadRight, UnityButton(13)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(UnityAnalog(0)),
                left_stick_right_mapping(UnityAnalog(0)),
                left_stick_up_mapping(UnityAnalog(1)),
                left_stick_down_mapping(UnityAnalog(1)),
                right_stick_left_mapping(UnityAnalog(5)),
                right_stick_right_mapping(UnityAnalog(5)),
                right_stick_up_mapping(UnityAnalog(2)),
                right_stick_down_mapping(UnityAnalog(2)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["USB GamePad"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn game_sir_g3s_android_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("GameSir G3s"),
            meta: Some("GameSir G3s on Android"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Android"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Select", Select, UnityButton(11)),
                mapping("Start", Start, UnityButton(10)),
                mapping("L1", LeftBumper, UnityButton(4)),
                mapping("R1", RightBumper, UnityButton(5)),
                mapping("L2", LeftTrigger, UnityButton(6)),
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
        joystick_names: &["Gamesir-G3s"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn game_sir_g3w_android_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("GameSir G3w"),
            meta: Some("GameSir G3w on Android"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Android"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Select", Select, UnityButton(11)),
                mapping("Start", Start, UnityButton(10)),
                mapping("L1", LeftBumper, UnityButton(4)),
                mapping("R1", RightBumper, UnityButton(5)),
                mapping("L2", LeftTrigger, UnityButton(6)),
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
        joystick_names: &["Xiaoji Gamesir-G3w"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn game_sir_g4s_android_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("GameSir G4s"),
            meta: Some("GameSir G4s on Android"),
            include_platforms: &["Android"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Select", Select, UnityButton(11)),
                mapping("Start", Start, UnityButton(10)),
                mapping("L1", LeftBumper, UnityButton(4)),
                mapping("R1", RightBumper, UnityButton(5)),
                mapping("L2", LeftTrigger, UnityButton(6)),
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
        joystick_names: &["Gamesir-G4s"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn game_stick_linux_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("GameStick Controller"),
            meta: Some("GameStick Controller on Linux"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Linux"],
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
        joystick_names: &["GameStick Controller"],
        max_unity_version: VersionInfo::new(4, 9, 0, 0),
        ..UnityInputDeviceProfile::new()
    }
}

pub fn game_stick_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("GameStick Controller"),
            meta: Some("GameStick Controller on GameStick"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["GameStick"],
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
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &[
            "GameStick Controller 1",
            "GameStick Controller 2",
            "GameStick Controller 3",
            "GameStick Controller 4",
        ],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn generic_android_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Generic Controller"),
            meta: Some("Generic Controller on Android"),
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
        joystick_names: &["Broadcom Bluetooth HID"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn generic_black_berry_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Generic Gamepad"),
            meta: Some("Generic Gamepad on BlackBerry"),
            include_platforms: &["Blackberry"],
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
                right_stick_left_mapping(UnityAnalog(3)),
                right_stick_right_mapping(UnityAnalog(3)),
                right_stick_up_mapping(UnityAnalog(4)),
                right_stick_down_mapping(UnityAnalog(4)),
                d_pad_left_mapping(UnityAnalog(5)),
                d_pad_right_mapping(UnityAnalog(5)),
                d_pad_up_mapping(UnityAnalog(6)),
                d_pad_down_mapping(UnityAnalog(6)),
                mapping("Left Trigger", LeftTrigger, UnityAnalog(8))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Trigger", RightTrigger, UnityAnalog(9))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["BlackBerry Gamepad :: SteelSeries FREE"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn generic_linux_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Generic Controller"),
            meta: Some("Generic Controller on Linux"),
            include_platforms: &["Linux"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Back", Back, UnityButton(6)),
                mapping("Start", Start, UnityButton(7)),
                mapping("Menu", Menu, UnityButton(8)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(9)),
                mapping("Right Stick Button", RightStickButton, UnityButton(10)),
                mapping("DPad Left", DPadLeft, UnityButton(11)).inverted(),
                mapping("DPad Right", DPadRight, UnityButton(12)),
                mapping("DPad Up", DPadUp, UnityButton(13)).inverted(),
                mapping("DPad Down", DPadDown, UnityButton(14)),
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
        joystick_regex: &["."],
        min_unity_version: VersionInfo::new(5, 0, 0, 0),
        ..UnityInputDeviceProfile::new()
    }
}

pub fn green_throttle_atlas_android_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Green Throttle Atlas Controller"),
            meta: Some("Green Throttle Atlas Controller on Android"),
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
        joystick_names: &["Green Throttle Atlas"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn hama_black_force_win_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Hama Black Force Controller"),
            meta: Some("Hama Black Force Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("3", Action1, UnityButton(2)),
                mapping("2", Action2, UnityButton(1)),
                mapping("4", Action3, UnityButton(3)),
                mapping("1", Action4, UnityButton(0)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Trigger", LeftTrigger, UnityButton(6)),
                mapping("Right Trigger", RightTrigger, UnityButton(7)),
                mapping("B9", Select, UnityButton(8)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(10)),
                mapping("Right Stick Button", RightStickButton, UnityButton(11)),
                mapping("B10", Start, UnityButton(9)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(UnityAnalog(0)),
                left_stick_right_mapping(UnityAnalog(0)),
                left_stick_up_mapping(UnityAnalog(1)),
                left_stick_down_mapping(UnityAnalog(1)),
                right_stick_left_mapping(UnityAnalog(2)),
                right_stick_right_mapping(UnityAnalog(2)),
                right_stick_up_mapping(UnityAnalog(4)),
                right_stick_down_mapping(UnityAnalog(4)),
                d_pad_left_mapping(UnityAnalog(5)),
                d_pad_right_mapping(UnityAnalog(5)),
                d_pad_up_mapping(UnityAnalog(6)),
                d_pad_down_mapping(UnityAnalog(6)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Generic   USB  Joystick  "],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn ipega_pg9023_android_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("IPEGA PG-9023"),
            meta: Some("IPEGA PG-9023 on Android"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Android"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Select", Select, UnityButton(11)),
                mapping("Start", Start, UnityButton(10)),
                mapping("L1", LeftBumper, UnityButton(4)),
                mapping("L2", LeftTrigger, UnityButton(6)),
                mapping("R1", RightBumper, UnityButton(5)),
                mapping("R2", RightTrigger, UnityButton(7)),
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
        joystick_names: &["ipega Extending Game Controller"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn ipega_pg9025_android_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("IPEGA PG-9025"),
            meta: Some("IPEGA PG-9025 on Android"),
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
                mapping("Left Trigger", LeftTrigger, UnityAnalog(12)),
                mapping("Right Trigger", RightTrigger, UnityAnalog(11)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["ipega media gamepad controller"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn level_up_black_hawk_win_profile() -> UnityInputDeviceProfile {
    let mut profile = UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Level Up Black Hawk Controller"),
            meta: Some("Level Up Black Hawk Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("Cross", Action1, UnityButton(2)),
                mapping("Circle", Action2, UnityButton(1)),
                mapping("Square", Action3, UnityButton(3)),
                mapping("Triangle", Action4, UnityButton(0)),
                mapping("L1", LeftBumper, UnityButton(4)),
                mapping("R1", RightBumper, UnityButton(5)),
                mapping("L2", LeftTrigger, UnityButton(6)),
                mapping("R2", RightTrigger, UnityButton(7)),
                mapping("Select", Select, UnityButton(8)),
                mapping("Start", Start, UnityButton(9)),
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
        joystick_names: &["USB Joystick"],
        ..UnityInputDeviceProfile::new()
    };
    profile.profile.analog_mappings[10].source_range = InputRange::ZERO_TO_ONE;
    profile.profile.analog_mappings[11].source_range = InputRange::ZERO_TO_MINUS_ONE;
    profile
}
