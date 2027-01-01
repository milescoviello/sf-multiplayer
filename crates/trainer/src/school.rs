use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use crate::actions::Choice;
use crate::arena::{Arena, no_aims};
use crate::foresight::{Decision, Foresight};
use crate::network::Network;
use crate::rollout::{Mind, Samples};
use crate::starts::Starts;

#[derive(Clone, Debug, Default)]
pub struct Lessons {
    pub samples: Samples,
    pub ideas: Vec<Vec<(Choice, f32)>>,
}

pub struct Desk {
    arena: Arena,
    random: fastrand::Rng,
    pub written: Lessons,
}

#[derive(Default)]
pub struct Library {
    shelves: Vec<Arc<Lessons>>,
}

impl Desk {
    pub fn new(arena: Arena, seed: u64) -> Self {
        Self { arena, random: fastrand::Rng::with_seed(seed), written: Lessons::default() }
    }

    pub fn study(&mut self, network: &Network, starts: &Starts, foresight: &Foresight, decisions: usize) {
        let study = AssertUnwindSafe(|| self.think(network, starts, foresight, decisions));
        let is_whole = catch_unwind(study).is_ok_and(|done| done.is_ok());
        if !is_whole {
            self.written = Lessons::default();
            if self.arena.begin_again(starts).is_err() {
                eprintln!("a desk could not begin a new fight");
            }
        }
    }

    fn think(
        &mut self,
        network: &Network,
        starts: &Starts,
        foresight: &Foresight,
        decisions: usize,
    ) -> Result<(), String> {
        self.written = Lessons::default();
        let mut mind = Mind::of(network);
        for _ in 0..decisions {
            let players = self.arena.players;
            let (mut choices, mut aims) = (vec![Choice::default(); players], no_aims(players));
            for seat in (0..players).filter(|seat| self.arena.is_alive(*seat)).collect::<Vec<_>>() {
                let decision = foresight.plan(&self.arena, seat, network, &mut mind, &mut self.random);
                (choices[seat], aims[seat]) = (decision.best(), decision.aims);
                self.arena.look(seat, &mut mind.features);
                self.written.samples.push(&mind.features, self.arena.urge(seat), choices[seat], 0.0, 0.0);
                self.written.ideas.push(compared(&decision));
            }
            if self.arena.step(&choices, &aims).ending.is_some() {
                self.arena.begin_again(starts)?;
            }
        }
        Ok(())
    }
}

// What the network drew says how good it is now. Ideas from elsewhere are only taught when they beat that: it would hardly have
// drawn the others.
fn compared(decision: &Decision) -> Vec<(Choice, f32)> {
    let drawn = || decision.ideas.iter().filter(|idea| idea.times_drawn > 0);
    let count = drawn().map(|idea| idea.times_drawn).sum::<u32>().max(1) as f32;
    let mean = drawn().map(|idea| idea.worth * idea.times_drawn as f32).sum::<f32>() / count;
    let taught = decision.ideas.iter().filter(|idea| idea.times_drawn > 0 || idea.worth > mean);
    taught.map(|idea| (idea.choice, (idea.worth - mean) * idea.times_drawn.max(1) as f32 / count)).collect()
}

impl Lessons {
    fn is_empty(&self) -> bool {
        self.ideas.is_empty()
    }
}

impl Library {
    pub fn spread(&self) -> f32 {
        let all = || self.shelves.iter().flat_map(|lessons| &lessons.ideas);
        let squares: f64 = all().flatten().map(|(_, better)| f64::from(*better).powi(2)).sum();
        (squares / all().count().max(1) as f64).sqrt() as f32
    }

    pub fn keep(&mut self, lessons: impl Iterator<Item = Lessons>, most: usize) {
        self.shelves.extend(lessons.filter(|lessons| !lessons.is_empty()).map(Arc::new));
        while self.count() > most && self.shelves.len() > 1 {
            self.shelves.remove(0);
        }
    }

    pub fn count(&self) -> usize {
        self.shelves.iter().map(|lessons| lessons.samples.len()).sum()
    }

    pub fn pick(&self, count: usize, random: &mut fastrand::Rng) -> Vec<(Arc<Lessons>, usize)> {
        if self.shelves.is_empty() {
            return vec![];
        }
        let one = |_| {
            let lessons = &self.shelves[random.usize(..self.shelves.len())];
            (Arc::clone(lessons), random.usize(..lessons.samples.len()))
        };
        (0..count).map(one).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::compared;
    use crate::actions::Choice;
    use crate::foresight::{Decision, Idea};

    #[test]
    fn a_plan_is_taught_when_it_beats_what_the_network_drew_and_only_then() {
        let of = |jumps: u8, times_drawn: u32, worth: f32| Idea {
            choice: Choice([0, 0, jumps, 0, 0, 0, 0, 0]),
            drive: None,
            times_drawn,
            worth,
        };
        let decision = |ideas: Vec<Idea>| Decision { ideas, aims: crate::arena::no_aims(1)[0] };
        let lessons = compared(&decision(vec![of(0, 4, 1.0), of(1, 0, 3.0), of(1, 0, 0.5)]));
        let worth: Vec<f32> = lessons.iter().map(|(_, better)| *better).collect();
        assert_eq!(worth, [0.0, 0.5]);
    }
}
