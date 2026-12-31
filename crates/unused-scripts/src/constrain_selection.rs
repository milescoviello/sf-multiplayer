#[derive(Clone, Copy, Debug, Default)]
pub struct ConstrainSelectionToChildren {
    pub is_active: bool,
    last_accepted_game_object: Option<usize>,
    waits: Option<Waits>,
}

#[derive(Clone, Copy, Debug)]
struct Waits {
    to: Option<usize>,
}

impl ConstrainSelectionToChildren {
    pub fn update(&mut self, selected: &mut Option<usize>, is_below: impl Fn(usize) -> bool) {
        let Some(own) = selected.filter(|_| self.is_active) else { return };
        if is_below(own) {
            self.last_accepted_game_object = Some(own);
        } else {
            self.select(self.last_accepted_game_object, selected);
        }
    }

    pub fn select(&mut self, to: Option<usize>, selected: &mut Option<usize>) {
        *selected = None;
        self.waits = Some(Waits { to });
    }

    pub fn end_of_frame(&mut self, selected: &mut Option<usize>) {
        if let Some(Waits { to }) = self.waits.take() {
            *selected = to;
        }
    }
}
