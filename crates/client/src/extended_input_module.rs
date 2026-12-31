use std::collections::BTreeMap;

use crate::event_system::PointerEventData;

pub const MOUSE_LEFT_ID: i32 = -1;

#[derive(Clone, Debug, Default)]
pub struct ExtendedInputModule {
    pointers: BTreeMap<i32, PointerEventData>,
}

impl ExtendedInputModule {
    pub fn get_pointer_event_data(&mut self, pointer_id: i32) -> &mut PointerEventData {
        self.pointers.entry(pointer_id).or_default()
    }
}
