use std::collections::HashSet;

const FIRST_FROM_THE_END: u16 = 65_534;

/// Clients hand out no ids themselves, but the game picks its next one by counting what is already registered, so the
/// numbers have to come out the same way.
#[derive(Default)]
pub struct Ids {
    used: HashSet<u16>,
}

impl Ids {
    pub fn reserve(&mut self, id: u16) {
        self.used.insert(id);
    }

    pub fn next(&mut self) -> u16 {
        let mut id = self.used.len() as u16;
        while !self.used.insert(id) {
            id = id.wrapping_add(1);
        }
        id
    }

    pub fn next_from_the_end(&mut self) -> u16 {
        let mut id = FIRST_FROM_THE_END;
        while !self.used.insert(id) {
            id -= 1;
        }
        id
    }
}
