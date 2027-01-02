use std::time::Instant;

use sf_maps::UnityRandom;

use crate::actions::{Choice, draw};
use crate::aim::Aims;
use crate::arena::{Arena, no_aims};
use crate::bot::Brain;
use crate::instinct::Drive;
use crate::rollout::Mind;
use crate::training::in_parallel_from;
use crate::weapons::kicks;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foresight {
    pub ideas: usize,
    pub forced_ideas: usize,
    pub plans: usize,
    pub tries_of_each: usize,
    pub decisions_ahead: usize,
    pub decisions_held: usize,
    pub threads: usize,
    pub most_frames_a_second: f32,
    pub until: Option<Instant>,
}

impl Foresight {
    pub fn read(text: &str) -> Option<Self> {
        let numbers: Vec<usize> = text.split(',').map(|part| part.parse().ok()).collect::<Option<_>>()?;
        let [ideas, forced_ideas, plans, tries_of_each, decisions_ahead, decisions_held, frames] = numbers[..] else {
            return None;
        };
        let most_frames_a_second = frames as f32;
        Some(Self {
            ideas,
            forced_ideas,
            plans,
            tries_of_each,
            decisions_ahead,
            decisions_held,
            threads: 1,
            most_frames_a_second,
            until: None,
        })
    }
}

impl Default for Foresight {
    fn default() -> Self {
        Self {
            ideas: 4,
            forced_ideas: 4,
            plans: 6,
            tries_of_each: 2,
            decisions_ahead: 8,
            decisions_held: 1,
            threads: 1,
            most_frames_a_second: 1000.0,
            until: None,
        }
    }
}

const THROWS: usize = 4;
const BLOCKS: usize = 5;
const PUNCHES: usize = 3;
const JUMPS: usize = 2;
const PLANS_ON_THE_RECOIL: [Drive; 3] = [Drive::UpOnTheRecoil, Drive::ToTheEnemyOnTheRecoil, Drive::AwayOnTheRecoil];
const PLANS: [Drive; 6] = [
    Drive::WhatHelpsMost,
    Drive::AwayFromTheEnemy,
    Drive::ToTheEnemy,
    Drive::Upward,
    Drive::OnGuard,
    Drive::FromTheAir,
];

#[derive(Clone, Copy, Debug)]
pub struct Idea {
    pub choice: Choice,
    pub plan: Option<Drive>,
    pub worth: f32,
}

pub struct Decision {
    pub ideas: Vec<Idea>,
    pub aims: Aims,
}

impl Decision {
    pub fn best(&self) -> Choice {
        let best = self.ideas.iter().rev().max_by(|one, other| one.worth.total_cmp(&other.worth));
        best.map_or_else(Choice::default, |idea| idea.choice)
    }
}

struct Situation<'a> {
    now: Arena,
    seat: usize,
    brain: &'a Brain,
}

struct Future {
    choice: Choice,
    plan: Option<Drive>,
    seed: u64,
    others: Option<Drive>,
    worth: Option<f32>,
}

impl Foresight {
    pub fn choose(
        &self,
        arena: &Arena,
        seat: usize,
        brain: &Brain,
        mind: &mut Mind,
        random: &mut fastrand::Rng,
    ) -> (Choice, Aims) {
        let decision = self.plan(arena, seat, brain, mind, random);
        (decision.best(), decision.aims)
    }

    pub fn plan(
        &self,
        arena: &Arena,
        seat: usize,
        brain: &Brain,
        mind: &mut Mind,
        random: &mut fastrand::Rng,
    ) -> Decision {
        let aims = arena.look(seat, &mut mind.features);
        let mut ideas = self.ideas(arena, seat, brain, mind, random);
        let mut now = arena.clone();
        now.eyes.routes.keep_the_ways();
        now.eyes.guess_the_choices_of_others(&arena.game, seat, arena.seconds_per_decision());
        now.pass_at_most(self.most_frames_a_second);
        let situation = Situation { now, seat, brain };
        self.try_out(&mut ideas, situation, random);
        Decision { ideas, aims }
    }

    fn try_out(&self, ideas: &mut [Idea], Situation { now, seat, brain }: Situation, random: &mut fastrand::Rng) {
        let tries = self.tries_of_each.max(1);
        // Every idea meets the same luck, so what is left between them is their own doing.
        // The others are not copies of this bot: with one try in two against the instinct, 60 of 100 fights were won, 36 lost.
        let others = |place: usize| (place % 2 == 1).then_some(Drive::WhatHelpsMost);
        let lucks: Vec<(u64, Option<Drive>)> = (0..tries).map(|place| (random.u64(..), others(place))).collect();
        let first_tries_before_second_ones = lucks.iter().flat_map(|luck| ideas.iter().map(|idea| (*idea, *luck)));
        let future = |(Idea { choice, plan, .. }, (seed, others))| Future { choice, plan, seed, others, worth: None };
        let mut futures: Vec<Future> = first_tries_before_second_ones.map(future).collect();
        let threads = self.threads.max(1);
        in_parallel_from(now, &mut futures, threads, |now, future| {
            if !self.is_over() {
                self.play_on(future, now.clone(), seat, brain);
            }
        });
        let count = ideas.len();
        for (place, idea) in ideas.iter_mut().enumerate() {
            let worths: Vec<f32> =
                futures.iter().skip(place).step_by(count).filter_map(|future| future.worth).collect();
            idea.worth =
                if worths.is_empty() { f32::NEG_INFINITY } else { worths.iter().sum::<f32>() / worths.len() as f32 };
        }
    }

    fn is_over(&self) -> bool {
        self.until.is_some_and(|until| Instant::now() >= until)
    }

    fn ideas(
        &self,
        arena: &Arena,
        seat: usize,
        brain: &Brain,
        mind: &mut Mind,
        random: &mut fastrand::Rng,
    ) -> Vec<Idea> {
        let urge = arena.urge(seat);
        let logits = mind.think(&brain.mover, urge);
        let mut ideas: Vec<Idea> = Vec::with_capacity(self.ideas + self.forced_ideas);
        for place in 0..self.ideas.max(1) + self.forced_ideas {
            let mut choice = draw(logits, random).0;
            if place >= self.ideas.max(1) {
                match (place - self.ideas.max(1)) % 4 {
                    0 => choice = urge.instinct,
                    1 => (choice.0[BLOCKS], choice.0[PUNCHES]) = (0, 1),
                    2 if urge.may_throw => choice.0[THROWS] = 1,
                    2 => (choice.0[BLOCKS], choice.0[PUNCHES]) = (1, 0),
                    _ => choice.0[JUMPS] = 1 - choice.0[JUMPS],
                }
            }
            let choice = urge.within_the_rules(choice);
            if ideas.iter().all(|idea| idea.choice != choice) {
                ideas.push(Idea { choice, plan: None, worth: 0.0 });
            }
        }
        let rides = kicks(&arena.game, seat) && self.plans > 0;
        let more = PLANS_ON_THE_RECOIL.into_iter().filter(|_| rides);
        ideas.extend(PLANS.into_iter().take(self.plans).chain(more).map(|plan| {
            let choice = urge.as_planned(plan, arena.driven(plan, seat));
            Idea { choice, plan: Some(plan), worth: 0.0 }
        }));
        ideas
    }

    fn play_on(&self, future: &mut Future, mut ahead: Arena, seat: usize, brain: &Brain) {
        let mut random = fastrand::Rng::with_seed(future.seed);
        let mut mind = Mind::of(brain.shapes());
        // What the game draws by chance next is nothing a player could know.
        ahead.game.stage.random = UnityRandom::new(random.i32(..));
        let (mut discount, mut worth) = (1.0, 0.0);
        let goes_on = |player: usize| {
            let is_one = future.others.is_some() && player != seat && ahead.are_people[player];
            is_one.then(|| Choice::of_somebody_who_goes_on(&ahead.game, player, ahead.seconds_per_decision()))
        };
        let go_on: Vec<Option<Choice>> = (0..ahead.players).map(goes_on).collect();
        for decision in 0..self.decisions_ahead {
            if decision > 0 && self.is_over() {
                break;
            }
            let mut choices = vec![Choice::default(); ahead.players];
            let mut aims = no_aims(ahead.players);
            for player in 0..ahead.players {
                if ahead.is_alive(player) {
                    aims[player] = ahead.look(player, &mut mind.features);
                    let urge = ahead.urge(player);
                    let plan = if player == seat { future.plan } else { future.others };
                    choices[player] = match (go_on[player], plan) {
                        (Some(as_before), _) => as_before,
                        (None, Some(plan)) => urge.as_planned(plan, ahead.driven(plan, player)),
                        (None, None) => draw(mind.think(&brain.mover, urge), &mut random).0,
                    };
                }
            }
            if decision < self.decisions_held.max(1) {
                choices[seat] = future.choice;
            }
            let turn = ahead.step(&choices, &aims);
            worth += discount * turn.rewards[seat];
            discount *= ahead.discount();
            if turn.ending.is_some() || !ahead.is_alive(seat) {
                future.worth = Some(worth);
                return;
            }
        }
        future.worth = Some(worth + discount * worth_of(&ahead, seat, brain, &mut mind));
    }
}

// What one of two wins the other loses, and the judge errs in another way from the other side. Both sides together know better who
// wins, a correlation of 0.30 instead of 0.28, and won 252 to 218 fights against one alone.
fn worth_of(arena: &Arena, seat: usize, brain: &Brain, mind: &mut Mind) -> f32 {
    let mut of = |seat: usize| {
        arena.look(seat, &mut mind.features);
        mind.worth(&brain.judge)
    };
    let own = of(seat);
    let mut others = (0..arena.players).filter(|other| *other != seat && arena.is_alive(*other));
    let (Some(other), None) = (others.next(), others.next()) else { return own };
    f32::midpoint(own, -of(other) - arena.promise(other) - arena.promise(seat))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use sf_game::invented::files;

    use super::worth_of;
    use crate::actions::Choice;
    use crate::arena::{Arena, no_aims};
    use crate::bot::{Brain, Shapes};
    use crate::eyes::Eyes;
    use crate::rollout::Mind;
    use crate::settings::Settings;
    use crate::starts::Starts;

    #[test]
    fn what_a_position_is_worth_to_one_of_two_it_costs_the_other() {
        let random = &mut fastrand::Rng::with_seed(3);
        let settings = Settings { hidden: [4, 4], hidden_of_the_judge: [8, 8], ..Settings::default() };
        let mut brain = Brain::new(Shapes::of(&settings), random);
        brain.judge.weights.iter_mut().for_each(|weight| *weight += 0.1 * random.f32());
        let sums = [2, 3].map(|players| {
            let starts = Starts::new(&Arc::new(files()), &[(players, 1)], 1, random).expect("starts");
            let game = starts.choose(players, random).expect("a fight");
            let mut arena = Arena::around(game, &settings, Eyes::default(), 60.0, 5);
            arena.step(&vec![Choice::default(); players], &no_aims(players));
            let mut mind = Mind::of(brain.shapes());
            let [one, other] = [0, 1].map(|seat| worth_of(&arena, seat, &brain, &mut mind) + arena.promise(seat));
            assert!((one - other).abs() > 1e-4, "{one} and {other}");
            (one + other).abs()
        });
        assert!(sums[0] < 1e-4, "two: {sums:?}");
        assert!(sums[1] > 1e-4, "among three nobody's loss is the gain of one: {sums:?}");
    }
}
