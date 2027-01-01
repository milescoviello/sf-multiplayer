use sf_maps::draw::{Click, EventTriggerType, Navigation, Neighbours, Trigger};

use super::Board;

impl Board {
    pub fn add_listener(&mut self, element: usize, method: &str) {
        if let Some(button) = &mut self.screen.elements[element].button {
            button.on_click.push(Click { element: Some(element), method: method.into(), flag: false, number: 0 });
        }
    }

    pub fn set_triggers(&mut self, element: usize, triggers: &[(EventTriggerType, &str)]) {
        let trigger = |&(event, method): &(EventTriggerType, &str)| Trigger {
            event,
            calls: vec![Click { element: Some(element), method: method.into(), flag: false, number: 0 }],
        };
        self.screen.elements[element].triggers = Some(triggers.iter().map(trigger).collect());
    }

    pub fn neighbours_mut(&mut self, element: usize) -> Option<&mut Neighbours> {
        match &mut self.screen.elements[element].button.as_mut()?.navigation {
            Navigation::Explicit(neighbours) => Some(neighbours),
            Navigation::None | Navigation::Automatic { .. } => None,
        }
    }
}
