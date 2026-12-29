use crate::InputControlSource::{NativeAnalog, NativeButton};
use crate::InputControlType::{
    Action1, Action2, Action3, Action4, Back, DPadDown, DPadLeft, DPadRight, DPadUp, LeftBumper, LeftStickButton,
    LeftStickDown, LeftStickLeft, LeftStickRight, LeftStickUp, LeftTrigger, Menu, Options, RightBumper,
    RightStickButton, RightStickDown, RightStickLeft, RightStickRight, RightStickUp, RightTrigger, Select, Share,
    Start, System, TouchPadButton, View,
};
use crate::input_control_mapping::{
    left_stick_down_mapping, left_stick_left_mapping, left_stick_right_mapping, left_stick_up_mapping,
    left_trigger_mapping, mapping, right_stick_down_mapping, right_stick_left_mapping, right_stick_right_mapping,
    right_stick_up_mapping, right_trigger_mapping,
};
use crate::{
    InputDeviceClass, InputDeviceProfile, InputDeviceStyle, InputRange, NativeInputDeviceMatcher,
    NativeInputDeviceProfile, usb,
};

pub fn buffalo_classic_mac_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("iBuffalo Classic Controller"),
            meta: Some("iBuffalo Classic Controller on Mac"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("B", Action1, NativeButton(1)),
                mapping("A", Action2, NativeButton(0)),
                mapping("Y", Action3, NativeButton(3)),
                mapping("X", Action4, NativeButton(2)),
                mapping("Left Bumper", LeftBumper, NativeButton(4)),
                mapping("Right Bumper", RightBumper, NativeButton(5)),
                mapping("Select", Select, NativeButton(6)),
                mapping("Start", Start, NativeButton(7)),
            ],
            analog_mappings: vec![
                mapping("DPad Left", DPadLeft, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Up", DPadUp, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![NativeInputDeviceMatcher {
            vendor_id: Some(1411),
            product_id: Some(8288),
            version_number: Some(256),
            ..NativeInputDeviceMatcher::ANY
        }],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn logitech_f310_mode_d_mac_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Logitech F310 Controller"),
            meta: Some("Logitech F310 Controller on Mac"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Xbox360,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("A", Action1, NativeButton(1)),
                mapping("B", Action2, NativeButton(2)),
                mapping("X", Action3, NativeButton(0)),
                mapping("Y", Action4, NativeButton(3)),
                mapping("DPad Up", DPadUp, NativeButton(12)),
                mapping("DPad Down", DPadDown, NativeButton(13)),
                mapping("DPad Left", DPadLeft, NativeButton(14)),
                mapping("DPad Right", DPadRight, NativeButton(15)),
                mapping("Left Bumper", LeftBumper, NativeButton(4)),
                mapping("Right Bumper", RightBumper, NativeButton(5)),
                mapping("Left Trigger", LeftTrigger, NativeButton(6)),
                mapping("Right Trigger", RightTrigger, NativeButton(7)),
                mapping("Left Stick Button", LeftStickButton, NativeButton(10)),
                mapping("Right Stick Button", RightStickButton, NativeButton(11)),
                mapping("Back", Back, NativeButton(8)),
                mapping("Start", Start, NativeButton(9)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(NativeAnalog(0)),
                left_stick_right_mapping(NativeAnalog(0)),
                left_stick_up_mapping(NativeAnalog(1)),
                left_stick_down_mapping(NativeAnalog(1)),
                right_stick_left_mapping(NativeAnalog(2)),
                right_stick_right_mapping(NativeAnalog(2)),
                right_stick_up_mapping(NativeAnalog(3)),
                right_stick_down_mapping(NativeAnalog(3)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![usb(1133, 49686)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn logitech_f510_mode_d_mac_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Logitech F510 Controller"),
            meta: Some("Logitech F510 Controller on Mac"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Xbox360,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("A", Action1, NativeButton(1)),
                mapping("B", Action2, NativeButton(2)),
                mapping("X", Action3, NativeButton(0)),
                mapping("Y", Action4, NativeButton(3)),
                mapping("DPad Up", DPadUp, NativeButton(12)),
                mapping("DPad Down", DPadDown, NativeButton(13)),
                mapping("DPad Left", DPadLeft, NativeButton(14)),
                mapping("DPad Right", DPadRight, NativeButton(15)),
                mapping("Left Bumper", LeftBumper, NativeButton(4)),
                mapping("Right Bumper", RightBumper, NativeButton(5)),
                mapping("Left Trigger", LeftTrigger, NativeButton(6)),
                mapping("Right Trigger", RightTrigger, NativeButton(7)),
                mapping("Left Stick Button", LeftStickButton, NativeButton(10)),
                mapping("Right Stick Button", RightStickButton, NativeButton(11)),
                mapping("Back", Back, NativeButton(8)),
                mapping("Start", Start, NativeButton(9)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(NativeAnalog(0)),
                left_stick_right_mapping(NativeAnalog(0)),
                left_stick_up_mapping(NativeAnalog(1)),
                left_stick_down_mapping(NativeAnalog(1)),
                right_stick_left_mapping(NativeAnalog(2)),
                right_stick_right_mapping(NativeAnalog(2)),
                right_stick_up_mapping(NativeAnalog(3)),
                right_stick_down_mapping(NativeAnalog(3)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![usb(1133, 49688)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn logitech_f710_mode_d_mac_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Logitech F710 Controller"),
            meta: Some("Logitech F710 Controller on Mac"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Xbox360,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("A", Action1, NativeButton(1)),
                mapping("B", Action2, NativeButton(2)),
                mapping("X", Action3, NativeButton(0)),
                mapping("Y", Action4, NativeButton(3)),
                mapping("DPad Up", DPadUp, NativeButton(12)),
                mapping("DPad Down", DPadDown, NativeButton(13)),
                mapping("DPad Left", DPadLeft, NativeButton(14)),
                mapping("DPad Right", DPadRight, NativeButton(15)),
                mapping("Left Bumper", LeftBumper, NativeButton(4)),
                mapping("Right Bumper", RightBumper, NativeButton(5)),
                mapping("Left Trigger", LeftTrigger, NativeButton(6)),
                mapping("Right Trigger", RightTrigger, NativeButton(7)),
                mapping("Left Stick Button", LeftStickButton, NativeButton(10)),
                mapping("Right Stick Button", RightStickButton, NativeButton(11)),
                mapping("Back", Back, NativeButton(8)),
                mapping("Start", Start, NativeButton(9)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(NativeAnalog(0)),
                left_stick_right_mapping(NativeAnalog(0)),
                left_stick_up_mapping(NativeAnalog(1)),
                left_stick_down_mapping(NativeAnalog(1)),
                right_stick_left_mapping(NativeAnalog(2)),
                right_stick_right_mapping(NativeAnalog(2)),
                right_stick_up_mapping(NativeAnalog(3)),
                right_stick_down_mapping(NativeAnalog(3)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![usb(1133, 49689)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn play_station3_mac_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("PlayStation 3 Controller"),
            meta: Some("PlayStation 3 Controller on Mac"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::PlayStation3,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("Cross", Action1, NativeButton(14)),
                mapping("Circle", Action2, NativeButton(13)),
                mapping("Square", Action3, NativeButton(15)),
                mapping("Triangle", Action4, NativeButton(12)),
                mapping("DPad Up", DPadUp, NativeButton(4)),
                mapping("DPad Down", DPadDown, NativeButton(6)),
                mapping("DPad Left", DPadLeft, NativeButton(7)),
                mapping("DPad Right", DPadRight, NativeButton(5)),
                mapping("Left Bumper", LeftBumper, NativeButton(10)),
                mapping("Right Bumper", RightBumper, NativeButton(11)),
                mapping("Left Stick Button", LeftStickButton, NativeButton(1)),
                mapping("Right Stick Button", RightStickButton, NativeButton(2)),
                mapping("Select", Select, NativeButton(0)),
                mapping("Start", Start, NativeButton(3)),
                mapping("System", System, NativeButton(16)),
                mapping("Left Trigger", LeftTrigger, NativeButton(8)),
                mapping("Right Trigger", RightTrigger, NativeButton(9)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(NativeAnalog(0)),
                left_stick_right_mapping(NativeAnalog(0)),
                left_stick_up_mapping(NativeAnalog(1)),
                left_stick_down_mapping(NativeAnalog(1)),
                right_stick_left_mapping(NativeAnalog(2)),
                right_stick_right_mapping(NativeAnalog(2)),
                right_stick_up_mapping(NativeAnalog(3)),
                right_stick_down_mapping(NativeAnalog(3)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![usb(1356, 616)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn play_station4_mac_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("PlayStation 4 Controller"),
            meta: Some("PlayStation 4 Controller on Mac"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::PlayStation4,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("Cross", Action1, NativeButton(1)),
                mapping("Circle", Action2, NativeButton(2)),
                mapping("Square", Action3, NativeButton(0)),
                mapping("Triangle", Action4, NativeButton(3)),
                mapping("DPad Up", DPadUp, NativeButton(14)),
                mapping("DPad Down", DPadDown, NativeButton(15)),
                mapping("DPad Left", DPadLeft, NativeButton(16)),
                mapping("DPad Right", DPadRight, NativeButton(17)),
                mapping("Left Bumper", LeftBumper, NativeButton(4)),
                mapping("Right Bumper", RightBumper, NativeButton(5)),
                mapping("Left Stick Button", LeftStickButton, NativeButton(10)),
                mapping("Right Stick Button", RightStickButton, NativeButton(11)),
                mapping("Share", Share, NativeButton(8)),
                mapping("Options", Options, NativeButton(9)),
                mapping("System", System, NativeButton(12)),
                mapping("Touchpad Button", TouchPadButton, NativeButton(13)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(NativeAnalog(0)),
                left_stick_right_mapping(NativeAnalog(0)),
                left_stick_up_mapping(NativeAnalog(1)),
                left_stick_down_mapping(NativeAnalog(1)),
                right_stick_left_mapping(NativeAnalog(2)),
                right_stick_right_mapping(NativeAnalog(2)),
                right_stick_up_mapping(NativeAnalog(3)),
                right_stick_down_mapping(NativeAnalog(3)),
                left_trigger_mapping(NativeAnalog(4)),
                right_trigger_mapping(NativeAnalog(5)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![usb(1356, 1476), usb(1356, 2508), usb(1356, 2976)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn xbox360_driver_mac_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: None,
            meta: None,
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::Xbox360,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("A", Action1, NativeButton(11)),
                mapping("B", Action2, NativeButton(12)),
                mapping("X", Action3, NativeButton(13)),
                mapping("Y", Action4, NativeButton(14)),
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
                mapping("Guide", System, NativeButton(10)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(NativeAnalog(0)),
                left_stick_right_mapping(NativeAnalog(0)),
                left_stick_up_mapping(NativeAnalog(1)),
                left_stick_down_mapping(NativeAnalog(1)),
                right_stick_left_mapping(NativeAnalog(2)),
                right_stick_right_mapping(NativeAnalog(2)),
                right_stick_up_mapping(NativeAnalog(3)),
                right_stick_down_mapping(NativeAnalog(3)),
                left_trigger_mapping(NativeAnalog(4)),
                right_trigger_mapping(NativeAnalog(5)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        ..NativeInputDeviceProfile::new()
    }
}

pub fn xbox_one_driver_mac_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: None,
            meta: None,
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::XboxOne,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("A", Action1, NativeButton(11)),
                mapping("B", Action2, NativeButton(12)),
                mapping("X", Action3, NativeButton(13)),
                mapping("Y", Action4, NativeButton(14)),
                mapping("DPad Up", DPadUp, NativeButton(0)),
                mapping("DPad Down", DPadDown, NativeButton(1)),
                mapping("DPad Left", DPadLeft, NativeButton(2)),
                mapping("DPad Right", DPadRight, NativeButton(3)),
                mapping("Left Bumper", LeftBumper, NativeButton(8)),
                mapping("Right Bumper", RightBumper, NativeButton(9)),
                mapping("Left Stick Button", LeftStickButton, NativeButton(6)),
                mapping("Right Stick Button", RightStickButton, NativeButton(7)),
                mapping("View", View, NativeButton(5)),
                mapping("Menu", Menu, NativeButton(4)),
                mapping("Guide", System, NativeButton(10)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(NativeAnalog(0)),
                left_stick_right_mapping(NativeAnalog(0)),
                left_stick_up_mapping(NativeAnalog(1)),
                left_stick_down_mapping(NativeAnalog(1)),
                right_stick_left_mapping(NativeAnalog(2)),
                right_stick_right_mapping(NativeAnalog(2)),
                right_stick_up_mapping(NativeAnalog(3)),
                right_stick_down_mapping(NativeAnalog(3)),
                left_trigger_mapping(NativeAnalog(4)),
                right_trigger_mapping(NativeAnalog(5)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        ..NativeInputDeviceProfile::new()
    }
}

pub fn eight_bitdo_nes30_pro_bt_mac_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("8Bitdo NES30 Pro Controller"),
            meta: Some("8Bitdo NES30 Pro Controller on Mac"),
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
                mapping("DPad Up", DPadUp, NativeButton(16)),
                mapping("DPad Down", DPadDown, NativeButton(17)),
                mapping("DPad Left", DPadLeft, NativeButton(18)),
                mapping("DPad Right", DPadRight, NativeButton(19)),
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
                mapping("Right Stick Left", RightStickLeft, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Right", RightStickRight, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Up", RightStickUp, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Down", RightStickDown, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![usb(14368, 9)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn eight_bitdo_nes30_pro_usb_mac_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("8Bitdo NES30 Pro Controller"),
            meta: Some("8Bitdo NES30 Pro Controller on Mac"),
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
                mapping("DPad Up", DPadUp, NativeButton(15)),
                mapping("DPad Down", DPadDown, NativeButton(16)),
                mapping("DPad Left", DPadLeft, NativeButton(17)),
                mapping("DPad Right", DPadRight, NativeButton(18)),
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
                mapping("Right Stick Left", RightStickLeft, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Right", RightStickRight, NativeAnalog(2))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Up", RightStickUp, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("Right Stick Down", RightStickDown, NativeAnalog(3))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![usb(8194, 36864)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn eight_bitdo_sfc30_mac_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("8Bitdo SFC30 Controller"),
            meta: Some("8Bitdo SFC30 Controller on Mac"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::NintendoSnes,
            button_mappings: vec![
                mapping("A", Action2, NativeButton(0)),
                mapping("B", Action1, NativeButton(1)),
                mapping("X", Action4, NativeButton(3)),
                mapping("Y", Action3, NativeButton(4)),
                mapping("L", LeftBumper, NativeButton(6)),
                mapping("R", RightBumper, NativeButton(7)),
                mapping("Select", Select, NativeButton(10)),
                mapping("Start", Start, NativeButton(11)),
            ],
            analog_mappings: vec![
                mapping("DPad Left", DPadLeft, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Up", DPadUp, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![usb(10256, 9), usb(4661, 43809)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn eight_bitdo_snes30_mac_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("8Bitdo SNES30 Controller"),
            meta: Some("8Bitdo SNES30 Controller on Mac"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::NintendoSnes,
            button_mappings: vec![
                mapping("A", Action2, NativeButton(0)),
                mapping("B", Action1, NativeButton(1)),
                mapping("X", Action4, NativeButton(3)),
                mapping("Y", Action3, NativeButton(4)),
                mapping("L", LeftBumper, NativeButton(6)),
                mapping("R", RightBumper, NativeButton(7)),
                mapping("Select", Select, NativeButton(10)),
                mapping("Start", Start, NativeButton(11)),
            ],
            analog_mappings: vec![
                mapping("DPad Left", DPadLeft, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Right", DPadRight, NativeAnalog(0))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Up", DPadUp, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_MINUS_ONE, InputRange::ZERO_TO_ONE),
                mapping("DPad Down", DPadDown, NativeAnalog(1))
                    .ranges(InputRange::ZERO_TO_ONE, InputRange::ZERO_TO_ONE),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        matchers: vec![usb(10272, 9), usb(4661, 43808)],
        ..NativeInputDeviceProfile::new()
    }
}

pub fn xtr55_g2_mac_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("SAILI Simulator XTR5.5 G2 FMS Controller"),
            meta: Some("SAILI Simulator XTR5.5 G2 FMS Controller on OS X"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["OS X"],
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

pub fn xtrg2_mac_native_profile() -> NativeInputDeviceProfile {
    NativeInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("KMODEL Simulator XTR G2 FMS Controller"),
            meta: Some("KMODEL Simulator XTR G2 FMS Controller on OS X"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["OS X"],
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
