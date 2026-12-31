use super::coroutines::{Coroutines, Yield};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Played {
    PhysicsAnimation(usize),
    MoveAlongPathUsingForce(usize),
    CodeAnimation(usize),
    CodeStateAnimation(usize),
}

#[derive(Clone, Debug)]
pub struct PlayMoveAnimations {
    pub delay: f32,
    anims: usize,
    order: Vec<Played>,
    coroutines: Coroutines<usize>,
}

impl PlayMoveAnimations {
    pub fn start(delay: f32, [anims, animations, code_anims, code_state_anim]: [usize; 4]) -> Self {
        let order = (0..anims).map(Played::PhysicsAnimation);
        let order = order.chain((0..animations).map(Played::MoveAlongPathUsingForce));
        let order = order.chain((0..code_anims).map(Played::CodeAnimation));
        let order = order.chain((0..code_state_anim).map(Played::CodeStateAnimation)).collect();
        Self { delay, anims, order, coroutines: Coroutines::default() }
    }

    pub fn begin_a_frame(&mut self, seconds: f32) {
        self.coroutines.begin_a_frame(seconds);
    }

    pub fn go(&mut self) -> Option<Played> {
        self.play_things(0)
    }

    pub fn go_on(&mut self) -> Vec<Played> {
        let due = self.coroutines.due_after_the_updates();
        due.into_iter().filter_map(|next| self.play_things(next)).collect()
    }

    pub fn stop(&self) -> std::ops::Range<usize> {
        0..self.anims
    }

    fn play_things(&mut self, next: usize) -> Option<Played> {
        let played = *self.order.get(next)?;
        self.coroutines.wait(Yield::WaitForSeconds(self.delay), next + 1);
        Some(played)
    }
}
