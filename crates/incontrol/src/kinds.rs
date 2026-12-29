#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputDeviceClass {
    #[default]
    Unknown,
    Keyboard,
    Mouse,
    Controller,
    Remote,
    FlightStick,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputDeviceStyle {
    #[default]
    Unknown,
    Xbox360,
    XboxOne,
    PlayStation2,
    PlayStation3,
    PlayStation4,
    PlayStationVita,
    PlayStationMove,
    Ouya,
    Steam,
    AppleMFi,
    AmazonFireTv,
    NvidiaShield,
    NintendoNes,
    NintendoSnes,
    Nintendo64,
    NintendoWii,
    NintendoWiiU,
    NintendoSwitch,
    Vive,
    Oculus,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NativeDeviceDriverType {
    #[default]
    Unknown,
    Hid,
    Usb,
    Bluetooth,
    XInput,
    DirectInput,
    RawInput,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NativeDeviceTransportType {
    #[default]
    Unknown,
    Usb,
    Bluetooth,
}
