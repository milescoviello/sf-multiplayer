use crate::InputControlSource::{UnityAnalog, UnityButton, UnityKeyCode};
use crate::InputControlType::{
    Action1, Action2, Action3, Action4, Analog0, Analog1, Back, DPadDown, DPadLeft, DPadRight, DPadUp, Home,
    LeftBumper, LeftStickButton, LeftTrigger, Menu, Options, Pause, RightBumper, RightStickButton, RightTrigger,
    Select, Start, TiltX, TiltY, TiltZ, TouchPadXAxis, TouchPadYAxis,
};
use crate::input_control_mapping::{
    d_pad_down_mapping, d_pad_down_mapping2, d_pad_left_mapping, d_pad_right_mapping, d_pad_up_mapping,
    d_pad_up_mapping2, left_stick_down_mapping, left_stick_left_mapping, left_stick_right_mapping,
    left_stick_up_mapping, mapping, right_stick_down_mapping, right_stick_left_mapping, right_stick_right_mapping,
    right_stick_up_mapping,
};
use crate::{InputDeviceClass, InputDeviceProfile, InputDeviceStyle, KeyCode, UnityInputDeviceProfile};

pub fn air_flo_wired_ps3_mac_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Air Flo Wired PS3 Controller"),
            meta: Some("Air Flo Wired PS3 Controller on Mac"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::PlayStation3,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("Cross", Action1, UnityButton(1)),
                mapping("Circle", Action2, UnityButton(2)),
                mapping("Square", Action3, UnityButton(0)),
                mapping("Triangle", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Trigger", LeftTrigger, UnityButton(6)),
                mapping("Right Trigger", RightTrigger, UnityButton(7)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(10)),
                mapping("Right Stick Button", RightStickButton, UnityButton(11)),
                mapping("Select", Select, UnityButton(8)),
                mapping("Start", Start, UnityButton(9)),
                mapping("Home", Home, UnityButton(12)),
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
        joystick_names: &["BDA PS3 Airflo wired controller"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn air_flo_wired_ps3_profile_win() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Air Flo Wired PS3 Controller"),
            meta: Some("Air Flo Wired PS3 Controller on Windows"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::PlayStation3,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("Cross", Action1, UnityButton(1)),
                mapping("Circle", Action2, UnityButton(2)),
                mapping("Square", Action3, UnityButton(0)),
                mapping("Triangle", Action4, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Left Trigger", LeftTrigger, UnityButton(6)),
                mapping("Right Trigger", RightTrigger, UnityButton(7)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(10)),
                mapping("Right Stick Button", RightStickButton, UnityButton(11)),
                mapping("Select", Select, UnityButton(8)),
                mapping("Start", Start, UnityButton(9)),
                mapping("Home", Home, UnityButton(12)),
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
        joystick_names: &["PS3 Airflo wired controller"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn amazon_fire_tv_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Amazon Fire Controller"),
            meta: Some("Amazon Fire Controller on Amazon Fire TV"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::AmazonFireTv,
            include_platforms: &["Amazon AFT", "Android"],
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
                mapping("Menu", Menu, UnityKeyCode(&[KeyCode::Menu])),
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
        joystick_names: &["Amazon Fire Game Controller"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn amazon_fire_tv_remote_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Amazon Fire TV Remote"),
            meta: Some("Amazon Fire TV Remote on Amazon Fire TV"),
            device_class: InputDeviceClass::Remote,
            device_style: InputDeviceStyle::AmazonFireTv,
            include_platforms: &["Amazon AFT"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("Back", Back, UnityKeyCode(&[KeyCode::Escape])),
                mapping("Menu", Menu, UnityKeyCode(&[KeyCode::Menu])),
            ],
            analog_mappings: vec![
                d_pad_left_mapping(UnityAnalog(4)),
                d_pad_right_mapping(UnityAnalog(4)),
                d_pad_up_mapping(UnityAnalog(5)),
                d_pad_down_mapping(UnityAnalog(5)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["", "Amazon Fire TV Remote"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn android_tv_amazon_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Android TV Controller"),
            meta: Some("Android TV Controller on Amazon Fire TV"),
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
        joystick_names: &["Gamepad"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn android_tv_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Android TV Controller"),
            meta: Some("Android TV Controller on Android TV"),
            device_class: InputDeviceClass::Controller,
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
                mapping("Start", Start, UnityButton(12)),
                mapping("Back", Back, UnityKeyCode(&[KeyCode::Escape])),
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
        joystick_names: &["Gamepad"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn android_tv_remote_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Android TV Remote"),
            meta: Some("Android TV Remote on Android TV"),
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
        joystick_names: &["", "touch-input", "navigation-input"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn apple_m_fi_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Apple MFi Controller"),
            meta: Some("Apple MFi Controller on iOS"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::AppleMFi,
            include_platforms: &["iPhone", "iPad"],
            lower_dead_zone: 0.05,
            upper_dead_zone: 0.95,
            button_mappings: vec![
                mapping("A", Action1, UnityButton(14)),
                mapping("B", Action2, UnityButton(13)),
                mapping("X", Action3, UnityButton(15)),
                mapping("Y", Action4, UnityButton(12)),
                mapping("DPad Up", DPadUp, UnityButton(4)),
                mapping("DPad Down", DPadDown, UnityButton(6)),
                mapping("DPad Left", DPadLeft, UnityButton(7)),
                mapping("DPad Right", DPadRight, UnityButton(5)),
                mapping("Left Bumper", LeftBumper, UnityButton(8)),
                mapping("Right Bumper", RightBumper, UnityButton(9)),
                mapping("Pause", Pause, UnityButton(0)),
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
                mapping("Left Trigger", LeftTrigger, UnityAnalog(10)),
                mapping("Right Trigger", RightTrigger, UnityAnalog(11)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        last_resort_regex: Some(""),
        ..UnityInputDeviceProfile::new()
    }
}

pub fn apple_tv_controller_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Apple TV Controller"),
            meta: Some("Apple TV Controller on tvOS"),
            device_class: InputDeviceClass::Controller,
            device_style: InputDeviceStyle::AppleMFi,
            include_platforms: &["AppleTV"],
            lower_dead_zone: 0.05,
            upper_dead_zone: 0.95,
            button_mappings: vec![
                mapping("A", Action1, UnityButton(14)),
                mapping("B", Action2, UnityButton(13)),
                mapping("X", Action3, UnityButton(15)),
                mapping("Y", Action4, UnityButton(12)),
                mapping("DPad Up", DPadUp, UnityButton(4)),
                mapping("DPad Down", DPadDown, UnityButton(6)),
                mapping("DPad Left", DPadLeft, UnityButton(7)),
                mapping("DPad Right", DPadRight, UnityButton(5)),
                mapping("Left Bumper", LeftBumper, UnityButton(8)),
                mapping("Right Bumper", RightBumper, UnityButton(9)),
                mapping("Menu", Menu, UnityButton(0)),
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
                mapping("Left Trigger", LeftTrigger, UnityAnalog(10)),
                mapping("Right Trigger", RightTrigger, UnityAnalog(11)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_regex: &["controller", "basic", "extended"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn apple_tv_remote_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Apple TV Remote"),
            meta: Some("Apple TV Remote on tvOS"),
            device_class: InputDeviceClass::Remote,
            device_style: InputDeviceStyle::AppleMFi,
            include_platforms: &["AppleTV"],
            lower_dead_zone: 0.05,
            upper_dead_zone: 0.95,
            button_mappings: vec![
                mapping("TouchPad Click", Action1, UnityButton(14)),
                mapping("Play/Pause", Action2, UnityButton(15)),
                mapping("Menu", Menu, UnityButton(0)),
            ],
            analog_mappings: vec![
                left_stick_left_mapping(UnityAnalog(0)),
                left_stick_right_mapping(UnityAnalog(0)),
                left_stick_up_mapping(UnityAnalog(1)),
                left_stick_down_mapping(UnityAnalog(1)),
                mapping("TouchPad X", TouchPadXAxis, UnityAnalog(0)).raw(),
                mapping("TouchPad Y", TouchPadYAxis, UnityAnalog(1)).raw(),
                mapping("Orientation X", TiltX, UnityAnalog(15)).passive(),
                mapping("Orientation Y", TiltY, UnityAnalog(16)).passive(),
                mapping("Orientation Z", TiltZ, UnityAnalog(17)).passive(),
                mapping("Acceleration X", Analog0, UnityAnalog(18)).passive(),
                mapping("Acceleration Y", Analog1, UnityAnalog(19)).passive(),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_regex: &["Remote"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn buffalo_classic_amazon_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Buffalo Class Gamepad"),
            meta: Some("Buffalo Class Gamepad on Amazon Fire TV"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Amazon AFT"],
            button_mappings: vec![
                mapping("A", Action2, UnityButton(15)),
                mapping("B", Action1, UnityButton(16)),
                mapping("X", Action4, UnityButton(17)),
                mapping("Y", Action3, UnityButton(18)),
                mapping("Left Bumper", LeftBumper, UnityButton(19)),
            ],
            analog_mappings: vec![
                d_pad_left_mapping(UnityAnalog(0)),
                d_pad_right_mapping(UnityAnalog(0)),
                d_pad_up_mapping(UnityAnalog(1)),
                d_pad_down_mapping(UnityAnalog(1)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["USB,2-axis 8-button gamepad  "],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn buffalo_classic_mac_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("iBuffalo Classic Controller"),
            meta: Some("iBuffalo Classic Controller on Mac"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["OS X"],
            button_mappings: vec![
                mapping("A", Action2, UnityButton(0)),
                mapping("B", Action1, UnityButton(1)),
                mapping("X", Action4, UnityButton(2)),
                mapping("Y", Action3, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Select", Select, UnityButton(6)),
                mapping("Start", Start, UnityButton(7)),
            ],
            analog_mappings: vec![
                d_pad_left_mapping(UnityAnalog(0)),
                d_pad_right_mapping(UnityAnalog(0)),
                d_pad_up_mapping(UnityAnalog(1)),
                d_pad_down_mapping(UnityAnalog(1)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &[" USB,2-axis 8-button gamepad"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn buffalo_classic_win_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Buffalo Class Gamepad"),
            meta: Some("Buffalo Class Gamepad on Windows"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Windows"],
            button_mappings: vec![
                mapping("A", Action2, UnityButton(0)),
                mapping("B", Action1, UnityButton(1)),
                mapping("X", Action4, UnityButton(2)),
                mapping("Y", Action3, UnityButton(3)),
                mapping("Left Bumper", LeftBumper, UnityButton(4)),
                mapping("Right Bumper", RightBumper, UnityButton(5)),
                mapping("Select", Select, UnityButton(6)),
                mapping("Start", Start, UnityButton(7)),
            ],
            analog_mappings: vec![
                d_pad_left_mapping(UnityAnalog(0)),
                d_pad_right_mapping(UnityAnalog(0)),
                d_pad_up_mapping(UnityAnalog(1)),
                d_pad_down_mapping(UnityAnalog(1)),
            ],
            ..InputDeviceProfile::of_a_joystick()
        },
        joystick_names: &["USB,2-axis 8-button gamepad  "],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn droid_box_ps3_android_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("DroidBOX GPD XD PlayON - PS3 Mode"),
            meta: Some("DroidBOX GPD XD PlayON - PS3 Mode on Android"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Android"],
            button_mappings: vec![
                mapping("Cross", Action1, UnityButton(0)),
                mapping("Circle", Action2, UnityButton(1)),
                mapping("Square", Action3, UnityButton(2)),
                mapping("Triangle", Action4, UnityButton(3)),
                mapping("Start", Start, UnityButton(10)),
                mapping("Select", Select, UnityButton(11)),
                mapping("L1", LeftBumper, UnityButton(4)),
                mapping("L2", LeftTrigger, UnityButton(6)),
                mapping("L3", LeftStickButton, UnityButton(8)),
                mapping("R1", RightBumper, UnityButton(5)),
                mapping("R2", RightTrigger, UnityButton(7)),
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
        joystick_names: &["PLAYSTATION(R)3"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn droid_box_xbox_android_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("DroidBOX GPD XD PlayON - Xbox Mode"),
            meta: Some("DroidBOX GPD XD PlayON - Xbox Mode on Android"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Android"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Start", Start, UnityButton(10)),
                mapping("Select", Select, UnityButton(11)),
                mapping("L1", LeftBumper, UnityButton(4)),
                mapping("L2", LeftTrigger, UnityButton(6)),
                mapping("L3", LeftStickButton, UnityButton(8)),
                mapping("R1", RightBumper, UnityButton(5)),
                mapping("R2", RightTrigger, UnityButton(7)),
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
        joystick_names: &["XBOX"],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn executioner_x_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Executioner X Controller"),
            meta: Some("Executioner X Controller"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Windows", "OS X"],
            button_mappings: vec![
                mapping("3", Action1, UnityButton(2)),
                mapping("2", Action2, UnityButton(1)),
                mapping("4", Action3, UnityButton(3)),
                mapping("1", Action4, UnityButton(0)),
                mapping("Left Bumper", LeftBumper, UnityButton(6)),
                mapping("Right Bumper", RightBumper, UnityButton(7)),
                mapping("Start", Start, UnityButton(11)),
                mapping("Options", Options, UnityButton(8)),
                mapping("Left Trigger", LeftTrigger, UnityButton(4)),
                mapping("Right Trigger", RightTrigger, UnityButton(5)),
                mapping("Left Stick Button", LeftStickButton, UnityButton(9)),
                mapping("Right Stick Button", RightStickButton, UnityButton(10)),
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
        joystick_names: &["Zeroplus PS Vibration Feedback Converter", "Zeroplus PS Vibration Feedback Converter "],
        ..UnityInputDeviceProfile::new()
    }
}

pub fn fix_xbg301_android_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("FIX XBG-301"),
            meta: Some("FIX XBG-301 on Android"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Android"],
            button_mappings: vec![
                mapping("A", Action1, UnityButton(0)),
                mapping("B", Action2, UnityButton(1)),
                mapping("X", Action3, UnityButton(2)),
                mapping("Y", Action4, UnityButton(3)),
                mapping("Select", Select, UnityButton(11)),
                mapping("Home", Home, UnityButton(12)),
                mapping("Start", Start, UnityButton(10)),
                mapping("L1", LeftBumper, UnityButton(4)),
                mapping("L2", LeftTrigger, UnityButton(5)),
                mapping("R1", RightBumper, UnityButton(6)),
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
        joystick_names: &["FIX ALL IN ONE-AN  ", "FIX ALL IN ONE-AN "],
        last_resort_regex: Some("FIX ALL IN ONE-AN"),
        ..UnityInputDeviceProfile::new()
    }
}

pub fn flare_android_profile() -> UnityInputDeviceProfile {
    UnityInputDeviceProfile {
        profile: InputDeviceProfile {
            name: Some("Flare Controller"),
            meta: Some("Flare Controller on Flare"),
            device_class: InputDeviceClass::Controller,
            include_platforms: &["Android"],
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
        joystick_names: &["MTK BT HID"],
        ..UnityInputDeviceProfile::new()
    }
}
