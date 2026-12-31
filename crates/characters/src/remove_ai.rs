use sf_stage::{Coroutines, Yield};

const WAITS: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaves {
    TurnsItsCollidersOff,
    IsDestroyed,
}

#[derive(Clone, Debug)]
pub struct RemoveAI {
    coroutines: Coroutines<Leaves>,
}

impl RemoveAI {
    pub fn start() -> Self {
        let mut coroutines = Coroutines::default();
        coroutines.wait(Yield::WaitForSeconds(WAITS), Leaves::TurnsItsCollidersOff);
        Self { coroutines }
    }

    pub fn remove_me(&mut self, seconds: f32) -> Option<Leaves> {
        self.coroutines.begin_a_frame(seconds);
        let leaves = self.coroutines.due_after_the_updates().pop()?;
        if leaves == Leaves::TurnsItsCollidersOff {
            self.coroutines.wait(Yield::WaitForSeconds(WAITS), Leaves::IsDestroyed);
        }
        Some(leaves)
    }

    pub fn is_waiting(&self) -> bool {
        self.coroutines.how_many_wait() > 0
    }
}
