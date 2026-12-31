use gilrs::ev::EventType;
use gilrs::{GamepadId, Gilrs, GilrsBuilder};
use glam::Vec2;
use sf_incontrol::{DeviceChange, DeviceId, InputManager, Platform};
use sf_xinputdotnetpure::RawState;

use crate::gamepad::raw_state_of;
use crate::unity_input::UnityInput;

#[derive(Debug)]
pub struct Inputs {
    pub manager: InputManager,
    pub unity: UnityInput,
    pub under_the_mouse: Vec2,
    pads: Option<Pads>,
    detached: Vec<DeviceId>,
}

impl Inputs {
    pub fn with_pads() -> Self {
        let pads = Pads::open().inspect_err(|error| eprintln!("no gamepads: {error}")).ok();
        Self { pads, ..Self::without_pads() }
    }

    pub fn without_pads() -> Self {
        let unity = UnityInput::default();
        let manager = InputManager::new(Platform::new("Windows 10", 0), &unity);
        Self { manager, unity, under_the_mouse: Vec2::ZERO, pads: None, detached: vec![] }
    }

    pub fn begin_a_frame(&mut self, seconds: f32) {
        if let Some(pads) = &mut self.pads {
            self.unity.plug_in(pads.states());
        }
        self.unity.begin_a_frame(seconds);
        self.manager.update_internal(&self.unity).expect("only controllers of the native library can fail");
        self.detached.extend(self.manager.take_device_changes().into_iter().filter_map(|change| match change {
            DeviceChange::Detached(id) => Some(id),
            DeviceChange::Attached(_) | DeviceChange::ActiveDeviceChanged(_) => None,
        }));
    }

    pub fn take_detached(&mut self) -> Vec<DeviceId> {
        std::mem::take(&mut self.detached)
    }
}

#[derive(Debug)]
struct Pads {
    gilrs: Gilrs,
    places: [Option<GamepadId>; 4],
}

impl Pads {
    fn open() -> Result<Self, Box<gilrs::Error>> {
        let builder = GilrsBuilder::new().add_included_mappings(false).add_env_mappings(false);
        let mut own = Self { gilrs: builder.build().map_err(Box::new)?, places: [None; 4] };
        let there: Vec<GamepadId> = own.gilrs.gamepads().map(|(id, _)| id).collect();
        for id in there {
            own.connect(id);
        }
        Ok(own)
    }

    fn connect(&mut self, id: GamepadId) {
        if !self.places.contains(&Some(id))
            && let Some(free) = self.places.iter_mut().find(|place| place.is_none())
        {
            *free = Some(id);
        }
    }

    fn states(&mut self) -> [Option<RawState>; 4] {
        while let Some(event) = self.gilrs.next_event() {
            match event.event {
                EventType::Connected => self.connect(event.id),
                EventType::Disconnected => {
                    for place in self.places.iter_mut().filter(|place| **place == Some(event.id)) {
                        *place = None;
                    }
                }
                _ => {}
            }
        }
        self.places.map(|place| place.map(|id| raw_state_of(&self.gilrs.gamepad(id))))
    }
}
