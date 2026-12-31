#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StickValue {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GamePadThumbSticks {
    pub left: StickValue,
    pub right: StickValue,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GamePadTriggers {
    pub left: f32,
    pub right: f32,
}
