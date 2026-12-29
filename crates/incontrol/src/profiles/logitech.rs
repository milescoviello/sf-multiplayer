use crate::InputControlSource::{UnityAnalog, UnityButton, UnityKeyCode};
use crate::InputControlType::{
    Action1, Action2, Action3, Action4, Analog0, Back, Button0, Button1, DPadDown, DPadLeft, DPadRight, DPadUp,
    LeftBumper, LeftStickButton, LeftTrigger, RightBumper, RightStickButton, RightTrigger, Select, Start, System,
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

pub fn logitech_f310_linux_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Logitech F310 Controller"),
            meta: Some("Logitech F310 Controller on Linux"),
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
                mapping("Start", Start, UnityButton(7)),
                mapping("Back", Select, UnityButton(6)),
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
        joystick_names: &["Logitech Gamepad F310"],
        max_unity_version: VersionInfo::new(4, 9, 0, 0),
        ..UnityInputDeviceProfile::new()
    }
}

pub fn logitech_f310_mode_d_mac_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Logitech F310 Controller"),
            meta: Some("Logitech F310 Controller on Mac (Mode D)"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Xbox360,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(1)),
                mapping("B", Action2, UnityButton(2)),
                mapping("X", Action3, UnityButton(0)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(10)),
                mapping("Right Stick Button", RightStickButton, UnityButton(11)),
                mapping("Back", Back, UnityButton(8)),
                mapping("Start", Start, UnityButton(9)),
                mapping("Left Trigger", LeftTrigger, UnityButton(6)),
                mapping("Right Trigger", RightTrigger, UnityButton(7)),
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
        joystick_names: &["Logitech Logitech Dual Action"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn logitech_f310_mode_d_win_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Logitech F310 Controller"),
            meta: Some("Logitech F310 Controller on Windows (DirectInput Mode)"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Xbox360,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(1)),
                mapping("B", Action2, UnityButton(2)),
                mapping("X", Action3, UnityButton(0)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(10)),
                mapping("Right Stick Button", RightStickButton, UnityButton(11)),
                mapping("Back", Back, UnityButton(8)),
                mapping("Start", Start, UnityButton(9)),
                mapping("Left Trigger", LeftTrigger, UnityButton(6)),
                mapping("Right Trigger", RightTrigger, UnityButton(7)),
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
        joystick_names: &["Logitech Dual Action"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn logitech_f310_mode_x_mac_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Logitech F310 Controller"),
            meta: Some("Logitech F310 Controller on Mac (Mode X)"),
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
        joystick_names: &["Logitech Gamepad F310"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn logitech_f310_mode_x_win_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Logitech F310 Controller"),
            meta: Some("Logitech F310 Controller on Windows (XInput Mode)"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Xbox360,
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
        joystick_names: &["Controller (Gamepad F310)"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn logitech_f510_linux_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Logitech F510 Controller"),
            meta: Some("Logitech F510 Controller on Linux"),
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
                mapping("Start", Start, UnityButton(7)),
                mapping("Back", Select, UnityButton(6)),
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
        joystick_names: &["Logitech Gamepad F510"],
        max_unity_version: VersionInfo::new(4, 9, 0, 0),
        ..UnityInputDeviceProfile::new()
    }
}

pub fn logitech_f510_mode_d_mac_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Logitech F510 Controller"),
            meta: Some("Logitech F510 Controller on Mac (Mode D)"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Xbox360,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(1)),
                mapping("B", Action2, UnityButton(2)),
                mapping("X", Action3, UnityButton(0)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Back", Back, UnityButton(8)),
                mapping("Start", Start, UnityButton(9)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(10)),
                mapping("Right Stick Button", RightStickButton, UnityButton(11)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Trigger", LeftTrigger, UnityButton(6)),
                mapping("Right Trigger", RightTrigger, UnityButton(7)),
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
        joystick_names: &["Logitech Logitech RumblePad 2 USB"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn logitech_f510_mode_d_win_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Logitech F510 Controller"),
            meta: Some("Logitech F510 Controller on Windows (DirectInput Mode)"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Xbox360,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(1)),
                mapping("B", Action2, UnityButton(2)),
                mapping("X", Action3, UnityButton(0)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(10)),
                mapping("Right Stick Button", RightStickButton, UnityButton(11)),
                mapping("Back", Back, UnityButton(8)),
                mapping("Start", Start, UnityButton(9)),
                mapping("Left Trigger", LeftTrigger, UnityButton(6)),
                mapping("Right Trigger", RightTrigger, UnityButton(7)),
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
        joystick_names: &["Logitech RumblePad 2 USB"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn logitech_f510_mode_x_mac_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Logitech F510 Controller"),
            meta: Some("Logitech F510 Controller on Mac (Mode X)"),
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
        joystick_names: &["Logitech Rumble Gamepad F510"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn logitech_f510_mode_x_win_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Logitech F510 Controller"),
            meta: Some("Logitech F510 Controller on Windows (XInput Mode)"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Xbox360,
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
        joystick_names: &["Controller (Rumble Gamepad F510)"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn logitech_f710_linux_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Logitech F710 Controller"),
            meta: Some("Logitech F710 Controller on Linux"),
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
                mapping("Start", Start, UnityButton(7)),
                mapping("Back", Select, UnityButton(6)),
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
                d_pad_left_mapping(UnityAnalog(6)),
                d_pad_right_mapping(UnityAnalog(6)),
                d_pad_up_mapping(UnityAnalog(7)),
                d_pad_down_mapping(UnityAnalog(7)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Logitech Gamepad F710"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn logitech_f710_mac_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Logitech F710 Controller"),
            meta: Some("Logitech F710 Controller on Mac"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Xbox360,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(1)),
                mapping("B", Action2, UnityButton(2)),
                mapping("X", Action3, UnityButton(0)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Back", Back, UnityButton(8)),
                mapping("Start", Start, UnityButton(9)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(10)),
                mapping("Right Stick Button", RightStickButton, UnityButton(11)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Trigger", LeftTrigger, UnityButton(6)),
                mapping("Right Trigger", RightTrigger, UnityButton(7)),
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
        joystick_names: &["Logitech Logitech Cordless RumblePad 2"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn logitech_f710_mode_d_win_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Logitech F710 Controller"),
            meta: Some("Logitech F710 on Windows (DirectInput Mode)"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Xbox360,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(1)),
                mapping("B", Action2, UnityButton(2)),
                mapping("X", Action3, UnityButton(0)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Back", Back, UnityButton(8)),
                mapping("Start", Start, UnityButton(9)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(10)),
                mapping("Right Stick Button", RightStickButton, UnityButton(11)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Trigger", LeftTrigger, UnityButton(6)),
                mapping("Right Trigger", RightTrigger, UnityButton(7)),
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
        joystick_names: &["Logitech Cordless RumblePad 2"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn logitech_f710_mode_x_win_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Logitech F710 Controller"),
            meta: Some("Logitech F710 on Windows (XInput Mode)"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Xbox360,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Back", Back, UnityButton(6)),
                mapping("Start", Start, UnityButton(7)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(8)),
                mapping("Right Stick Button", RightStickButton, UnityButton(9)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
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
        joystick_names: &["Controller (Wireless Gamepad F710)"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn logitech_mode_d_amazon_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Logitech Controller"),
            meta: Some("Logitech Controller on Amazon Fire TV (Mode D)"),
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
                mapping("Left Trigger", LeftTrigger, UnityButton(6)),
                mapping("Right Trigger", RightTrigger, UnityButton(7)),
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
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["Logitech Logitech Cordless RumblePad 2"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn logitech_mode_x_amazon_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Logitech Controller"),
            meta: Some("Logitech Controller on Amazon Fire TV (Mode X)"),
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
        joystick_names: &["Generic X-Box pad"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn logitech_wing_man_win_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Logitech WingMan Controller"),
            meta: Some("Logitech WingMan Controller on Windows"),
            device_class: InputDeviceClass::FlightStick,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(1)),
                mapping("B", Action2, UnityButton(2)),
                mapping("C", Button0, UnityButton(2)),
                mapping("X", Action3, UnityButton(4)),
                mapping("Y", Action4, UnityButton(5)),
                mapping("Z", Button1, UnityButton(6)),
                mapping("Left Bumper", LeftBumper, UnityButton(7)),
                mapping("Right Bumper", RightBumper, UnityButton(8)),
                mapping("Left Trigger", LeftTrigger, UnityButton(10)),
                mapping("Right Trigger", RightTrigger, UnityButton(11)),
                mapping("Start", Start, UnityButton(9)),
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
                mapping("Throttle", Analog0, UnityAnalog(2)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["WingMan Cordless Gamepad"],
        ..UnityInputDeviceProfile::new()
    }
}
