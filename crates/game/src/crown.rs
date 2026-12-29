#[derive(Clone, Copy, Debug, Default)]
pub struct Crown {
    pub crown_barrer: Option<usize>,
}

impl Crown {
    pub(crate) fn set_new_king(&mut self, player: usize) {
        self.crown_barrer = Some(player);
    }
}
