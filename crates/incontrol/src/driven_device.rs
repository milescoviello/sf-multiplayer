use crate::{Input, InputDevice, Tick};

pub trait DrivenDevice: std::fmt::Debug {
    fn name(&self) -> &'static str;
    fn add_the_controls(&self, device: &mut InputDevice);
    fn update(&mut self, device: &mut InputDevice, input: &dyn Input, tick: Tick, delta_time: f32);
}

#[derive(Debug)]
pub(crate) struct Driven {
    pub device: InputDevice,
    pub by: Box<dyn DrivenDevice>,
}
