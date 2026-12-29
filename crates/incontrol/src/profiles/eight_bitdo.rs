use crate::InputControlSource::{UnityAnalog, UnityButton};
use crate::InputControlType::{
    Action1, Action2, Action3, Action4, DPadDown, DPadLeft, DPadRight, DPadUp, LeftBumper, LeftStickButton,
    LeftStickDown, LeftStickLeft, LeftStickRight, LeftStickUp, LeftTrigger, RightBumper, RightStickButton,
    RightStickDown, RightStickLeft, RightStickRight, RightStickUp, RightTrigger, Select, Start,
};
use crate::input_control_mapping::{
    d_pad_down_mapping, d_pad_left_mapping, d_pad_right_mapping, d_pad_up_mapping, left_stick_down_mapping,
    left_stick_left_mapping, left_stick_right_mapping, left_stick_up_mapping, mapping, right_stick_down_mapping,
    right_stick_left_mapping, right_stick_right_mapping, right_stick_up_mapping,
};
use crate::{InputDeviceClass, InputDeviceProfile, InputDeviceStyle, InputRange, UnityInputDeviceProfile};

pub fn eight_bitdo_fc30_pro_android_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("8Bitdo FC30 Pro"),
            meta: Some("8Bitdo FC30 Pro on Android"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::NintendoNes,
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
        joystick_names: &["8Bitdo FC30 Pro"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn eight_bitdo_nes30_pro_android_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("8Bitdo NES30 Pro Controller"),
            meta: Some("8Bitdo NES30 Pro Controller on Android"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::NintendoNes,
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
        joystick_names: &["8Bitdo NES30 Pro"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn eight_bitdo_nes30_pro_mac_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("8Bitdo NES30 Pro Controller"),
            meta: Some("8Bitdo NES30 Pro Controller on Mac"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::NintendoNes,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("A", Action2, UnityButton(0)),
                mapping("B", Action1, UnityButton(1)),
                mapping("X", Action4, UnityButton(3)),
                mapping("Y", Action3, UnityButton(4)),
                mapping("L1", LeftBumper, UnityButton(6)),
                mapping("R1", RightBumper, UnityButton(7)),
                mapping("L2", LeftTrigger, UnityButton(8)),
                mapping("R2", RightTrigger, UnityButton(9)),
                mapping("Select", Select, UnityButton(10)),
                mapping("Start", Start, UnityButton(11)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(13)),
                mapping("Right Stick Button", RightStickButton, UnityButton(14)),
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
                mapping("Right Stick Left", RightStickLeft, UnityAnalog(2))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Right", RightStickRight, UnityAnalog(2))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Up", RightStickUp, UnityAnalog(3))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Down", RightStickDown, UnityAnalog(3))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Left", DPadLeft, UnityAnalog(4))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, UnityAnalog(4))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Up", DPadUp, UnityAnalog(5))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, UnityAnalog(5)).ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Unknown 8Bitdo NES30 Pro", "8Bitdo NES30 Pro   8Bitdo NES30 Pro"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn eight_bitdo_nes30_pro_windows_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("8Bitdo NES30 Pro Controller"),
            meta: Some("8Bitdo NES30 Pro Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::NintendoNes,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("A", Action2, UnityButton(0)),
                mapping("B", Action1, UnityButton(1)),
                mapping("X", Action4, UnityButton(3)),
                mapping("Y", Action3, UnityButton(4)),
                mapping("L1", LeftBumper, UnityButton(6)),
                mapping("R1", RightBumper, UnityButton(7)),
                mapping("L2", LeftTrigger, UnityButton(8)),
                mapping("R2", RightTrigger, UnityButton(9)),
                mapping("Select", Select, UnityButton(10)),
                mapping("Start", Start, UnityButton(11)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(13)),
                mapping("Right Stick Button", RightStickButton, UnityButton(14)),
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
                mapping("Right Stick Left", RightStickLeft, UnityAnalog(2))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Right", RightStickRight, UnityAnalog(2))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Up", RightStickUp, UnityAnalog(3))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Down", RightStickDown, UnityAnalog(3))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Left", DPadLeft, UnityAnalog(4))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, UnityAnalog(4))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Up", DPadUp, UnityAnalog(5)).ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, UnityAnalog(5))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["8Bitdo NES30 Pro", "Bluetooth Wireless Controller   "],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn eight_bitdo_sfc30_android_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("8Bitdo SFC30 Controller"),
            meta: Some("8Bitdo SFC30 Controller on Android"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::NintendoSnes,
            include_platforms: &["Android"],
            button_mappings: vec![
                mapping("A", Action2, UnityButton(0)),
                mapping("B", Action1, UnityButton(1)),
                mapping("X", Action4, UnityButton(2)),
                mapping("Y", Action3, UnityButton(3)),
                mapping("L", LeftBumper, UnityButton(4)),
                mapping("R", RightBumper, UnityButton(5)),
                mapping("Select", Select, UnityButton(11)),
                mapping("Start", Start, UnityButton(10)),
            ],
            analog_mappings: vec![
                mapping("DPad Left", DPadLeft, UnityAnalog(0))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, UnityAnalog(0))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Up", DPadUp, UnityAnalog(1))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, UnityAnalog(1)).ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["8Bitdo SFC30 GamePad"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn eight_bitdo_sfc30_mac_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("8Bitdo SFC30 Controller"),
            meta: Some("8Bitdo SFC30 Controller on Mac"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::NintendoSnes,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("A", Action2, UnityButton(0)),
                mapping("B", Action1, UnityButton(1)),
                mapping("X", Action4, UnityButton(3)),
                mapping("Y", Action3, UnityButton(4)),
                mapping("L", LeftBumper, UnityButton(6)),
                mapping("R", RightBumper, UnityButton(7)),
                mapping("Select", Select, UnityButton(10)),
                mapping("Start", Start, UnityButton(11)),
            ],
            analog_mappings: vec![
                mapping("DPad Left", DPadLeft, UnityAnalog(0))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, UnityAnalog(0))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Up", DPadUp, UnityAnalog(1))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, UnityAnalog(1)).ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Unknown 8Bitdo SFC30 GamePad", "SFC30              SFC30 Joystick"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn eight_bitdo_sfc30_windows_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("8Bitdo SFC30 Controller"),
            meta: Some("8Bitdo SFC30 Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::NintendoSnes,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("A", Action2, UnityButton(0)),
                mapping("B", Action1, UnityButton(1)),
                mapping("X", Action4, UnityButton(3)),
                mapping("Y", Action3, UnityButton(4)),
                mapping("L", LeftTrigger, UnityButton(6)),
                mapping("R", RightTrigger, UnityButton(7)),
                mapping("Select", Select, UnityButton(10)),
                mapping("Start", Start, UnityButton(11)),
            ],
            analog_mappings: vec![
                mapping("DPad Left", DPadLeft, UnityAnalog(0))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, UnityAnalog(0))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Up", DPadUp, UnityAnalog(1))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, UnityAnalog(1)).ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["SFC30 Joystick"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn eight_bitdo_snes30_android_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("8Bitdo SNES30 Controller"),
            meta: Some("8Bitdo SNES30 Controller on Android"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::NintendoSnes,
            include_platforms: &["Android"],
            button_mappings: vec![
                mapping("A", Action2, UnityButton(0)),
                mapping("B", Action1, UnityButton(1)),
                mapping("X", Action4, UnityButton(2)),
                mapping("Y", Action3, UnityButton(3)),
                mapping("L", LeftBumper, UnityButton(4)),
                mapping("R", RightBumper, UnityButton(5)),
                mapping("Select", Select, UnityButton(11)),
                mapping("Start", Start, UnityButton(10)),
            ],
            analog_mappings: vec![
                mapping("DPad Left", DPadLeft, UnityAnalog(0))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, UnityAnalog(0))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Up", DPadUp, UnityAnalog(1))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, UnityAnalog(1)).ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["8Bitdo SNES30 GamePad"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn eight_bitdo_snes30_mac_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("8Bitdo SNES30 Controller"),
            meta: Some("8Bitdo SNES30 Controller on Mac"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::NintendoSnes,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("A", Action2, UnityButton(0)),
                mapping("B", Action1, UnityButton(1)),
                mapping("X", Action4, UnityButton(3)),
                mapping("Y", Action3, UnityButton(4)),
                mapping("L", LeftBumper, UnityButton(6)),
                mapping("R", RightBumper, UnityButton(7)),
                mapping("Select", Select, UnityButton(10)),
                mapping("Start", Start, UnityButton(11)),
            ],
            analog_mappings: vec![
                mapping("DPad Left", DPadLeft, UnityAnalog(0))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, UnityAnalog(0))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Up", DPadUp, UnityAnalog(1))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, UnityAnalog(1)).ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Unknown 8Bitdo SNES30 GamePad", "SNES30             SNES30 Joy    "],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn eight_bitdo_snes30_windows_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("8Bitdo SNES30 Controller"),
            meta: Some("8Bitdo SNES30 Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::NintendoSnes,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("A", Action2, UnityButton(0)),
                mapping("B", Action1, UnityButton(1)),
                mapping("X", Action4, UnityButton(3)),
                mapping("Y", Action3, UnityButton(4)),
                mapping("L", LeftTrigger, UnityButton(6)),
                mapping("R", RightTrigger, UnityButton(7)),
                mapping("Select", Select, UnityButton(10)),
                mapping("Start", Start, UnityButton(11)),
            ],
            analog_mappings: vec![
                mapping("DPad Left", DPadLeft, UnityAnalog(0))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, UnityAnalog(0))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Up", DPadUp, UnityAnalog(1))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, UnityAnalog(1)).ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["SNES30 Joy    "],
        ..UnityInputDeviceProfile::new()
    }
}
