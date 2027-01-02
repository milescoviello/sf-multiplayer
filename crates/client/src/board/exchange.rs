use sf_maps::draw::{Art, Screen};

use super::Board;
use super::live::Live;

impl Board {
    pub fn exchange(&mut self, art: &Art, screen: Screen, places_before: &[Option<usize>]) {
        self.exchange_with(Self::new(art, screen), places_before);
    }

    fn exchange_with(&mut self, mut new: Self, before: &[Option<usize>]) {
        let now = |old: usize| before.iter().position(|own| *own == Some(old));
        new.states = new.screen.elements.iter().map(Live::of).collect();
        for (element, old) in before.iter().enumerate().filter_map(|(own, old)| Some((own, (*old)?))) {
            let (own, was) = (&mut new.screen.elements[element], &self.screen.elements[old]);
            let mut state = self.states[old].clone();
            let (now, then) = (own.frame.unwrap_or_default(), was.frame.unwrap_or_default());
            let laid_out = &new.states[element].rect;
            let moved = |now: [f32; 2], then: [f32; 2]| now.map(f32::to_bits) != then.map(f32::to_bits);
            let (has_moved, has_grown) = (moved(now.position, then.position), moved(now.size, then.size));
            if has_moved {
                state.rect.anchored = laid_out.anchored;
            }
            if has_grown {
                state.rect.size = laid_out.size;
            }
            if !has_moved && !has_grown {
                new.places_of_the_file[element] = self.places_of_the_file[old];
            }
            new.states[element] = state;
            (own.label, own.picture) = (was.label.clone(), was.picture);
            if let (Some(own), Some(was)) = (&mut own.button, &was.button) {
                own.is_interactable = was.is_interactable;
            }
        }
        for own in &mut new.scrolling {
            let same = self.scrolling.iter().find(|was| before[own.element()] == Some(was.element()));
            if let Some(was) = same {
                *own = was.go_on_with(own.settings());
            }
        }
        new.reactions = self.reactions.with_numbers(now);
        new.typed = self.typed.take().and_then(|own| own.with_number(now));
        for element in new.buttons_in(0) {
            if before[element].is_none() && new.is_seen(element) {
                new.on_enable(element);
            }
        }
        new.wake(self.frame);
        (new.frame, new.is_unfinished) = (self.frame, self.is_unfinished);
        (new.hangs_from, new.stands_at) = (std::mem::take(&mut self.hangs_from), self.stands_at.take());
        *self = new;
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use sf_maps::draw::{Element, Label, Screen};

    use crate::board::Board;
    use crate::invented_screen::{button, element, label};

    fn screen(names: &[&str]) -> Screen {
        let elements = names.iter().map(|name| Element {
            button: Some(button(0)),
            label: Some(Label { text: "text".into(), ..label() }),
            ..element((*name != "all").then_some(0), name)
        });
        Screen { elements: elements.collect(), ..Screen::default() }
    }

    #[test]
    fn what_stays_goes_on_when_other_elements_come() {
        let mut board = Board::with(screen(&["all", "old", "stays"]), &[], HashMap::new());
        board.write_text(2, "written");
        board.show(2, false);
        board.set_interactable(2, false);
        let new = Board::with(screen(&["all", "new", "stays"]), &[], HashMap::new());
        board.exchange_with(new, &[Some(0), None, Some(2)]);
        assert_eq!((board.name(1), board.label(1).map(|own| own.text.as_str())), ("new", Some("text")));
        assert_eq!(board.label(2).map(|own| own.text.as_str()), Some("written"));
        assert!(!board.is_on(2) && !board.is_interactable(2) && board.is_on(1));
        assert_eq!(board.enabled_selectables(), [0, 1]);
    }
}
