use serde::{Deserialize, Serialize};
use sf_maps::UnityRandom;

use crate::actions::{Choice, Trigger, draw};
use crate::aim::Aims;
use crate::arena::{Arena, no_aims};
use crate::network::Network;
use crate::rollout::Mind;
use crate::training::in_parallel;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Foresight {
    pub ideas: usize,
    pub forced_ideas: usize,
    pub tries_of_each: usize,
    pub decisions_ahead: usize,
    pub decisions_held: usize,
    pub threads: usize,
    pub most_frames_a_second: f32,
}

impl Foresight {
    pub fn read(text: &str) -> Option<Self> {
        let numbers: Vec<usize> = text.split(',').map(|part| part.parse().ok()).collect::<Option<_>>()?;
        let [ideas, forced_ideas, tries_of_each, decisions_ahead, decisions_held, frames] = numbers[..] else {
            return None;
        };
        let most_frames_a_second = frames as f32;
        Some(Self {
            ideas,
            forced_ideas,
            tries_of_each,
            decisions_ahead,
            decisions_held,
            threads: 1,
            most_frames_a_second,
        })
    }
}

impl Default for Foresight {
    fn default() -> Self {
        Self {
            ideas: 8,
            forced_ideas: 4,
            tries_of_each: 2,
            decisions_ahead: 12,
            decisions_held: 1,
            threads: 1,
            most_frames_a_second: 120.0,
        }
    }
}

const THROWS: usize = 4;
const BLOCKS: usize = 5;
const PUNCHES: usize = 3;
const JUMPS: usize = 2;

#[derive(Clone, Copy, Debug)]
pub struct Idea {
    pub choice: Choice,
    pub times_drawn: u32,
    pub worth: f32,
}

pub struct Decision {
    pub ideas: Vec<Idea>,
    pub aims: Aims,
}

impl Decision {
    pub fn best(&self) -> Choice {
        let best = self.ideas.iter().max_by(|one, other| one.worth.total_cmp(&other.worth));
        best.map_or_else(Choice::default, |idea| idea.choice)
    }
}

struct Situation<'a> {
    now: Arena,
    seat: usize,
    network: &'a Network,
}

struct Plan {
    choice: Choice,
    seed: u64,
    arena: Arena,
    worth: f32,
}

impl Foresight {
    pub fn choose(
        &self,
        arena: &Arena,
        seat: usize,
        network: &Network,
        mind: &mut Mind,
        random: &mut fastrand::Rng,
    ) -> (Choice, Aims) {
        let decision = self.plan(arena, seat, network, mind, random);
        (decision.best(), decision.aims)
    }

    pub fn plan(
        &self,
        arena: &Arena,
        seat: usize,
        network: &Network,
        mind: &mut Mind,
        random: &mut fastrand::Rng,
    ) -> Decision {
        let aims = arena.look(seat, &mut mind.features);
        let mut ideas = self.ideas(arena, seat, network, mind, random);
        let mut now = arena.clone();
        now.eyes.routes.keep_the_ground();
        now.pass_at_most(self.most_frames_a_second);
        let situation = Situation { now, seat, network };
        self.try_out(&mut ideas, &situation, random);
        Decision { ideas, aims }
    }

    fn try_out(&self, ideas: &mut [Idea], Situation { now, seat, network }: &Situation, random: &mut fastrand::Rng) {
        let tries = self.tries_of_each.max(1);
        // Every idea meets the same luck, so what is left between them is their own doing.
        let lucks: Vec<u64> = (0..tries).map(|_| random.u64(..)).collect();
        let with_every_luck = ideas.iter().flat_map(|idea| lucks.iter().map(|seed| (idea.choice, *seed)));
        let mut plans: Vec<Plan> =
            with_every_luck.map(|(choice, seed)| Plan { choice, seed, arena: now.clone(), worth: 0.0 }).collect();
        in_parallel(&mut plans, self.threads.max(1), |plan| self.play_on(plan, *seat, network));
        for (idea, plans) in ideas.iter_mut().zip(plans.chunks(tries)) {
            idea.worth = plans.iter().map(|plan| plan.worth).sum::<f32>() / tries as f32;
        }
    }

    fn ideas(
        &self,
        arena: &Arena,
        seat: usize,
        network: &Network,
        mind: &mut Mind,
        random: &mut fastrand::Rng,
    ) -> Vec<Idea> {
        let urge = arena.urge(seat);
        let (logits, _) = mind.think(network, urge);
        let mut ideas: Vec<Idea> = Vec::with_capacity(self.ideas + self.forced_ideas);
        for place in 0..self.ideas.max(1) + self.forced_ideas {
            let mut choice = draw(logits, random).0;
            let is_drawn = place < self.ideas.max(1);
            if !is_drawn {
                match (place - self.ideas.max(1)) % 4 {
                    0 => choice = urge.instinct,
                    1 if urge.trigger != Trigger::Rests => (choice.0[BLOCKS], choice.0[PUNCHES]) = (0, 1),
                    1 => choice.0[BLOCKS] = 0,
                    2 if urge.may_throw => choice.0[THROWS] = 1,
                    2 => (choice.0[BLOCKS], choice.0[PUNCHES]) = (1, 0),
                    _ => choice.0[JUMPS] = 1 - choice.0[JUMPS],
                }
            }
            match ideas.iter_mut().find(|idea| idea.choice == choice) {
                Some(known) => known.times_drawn += u32::from(is_drawn),
                None => ideas.push(Idea { choice, times_drawn: u32::from(is_drawn), worth: 0.0 }),
            }
        }
        ideas
    }

    fn play_on(&self, plan: &mut Plan, seat: usize, network: &Network) {
        let ahead = &mut plan.arena;
        let mut random = fastrand::Rng::with_seed(plan.seed);
        let mut mind = Mind::of(network);
        // What the game draws by chance next is nothing a player could know.
        ahead.game.stage.random = UnityRandom::new(random.i32(..));
        let mut discount = 1.0;
        for decision in 0..self.decisions_ahead {
            let mut choices = vec![Choice::default(); ahead.players];
            let mut aims = no_aims(ahead.players);
            for player in 0..ahead.players {
                if ahead.is_alive(player) {
                    aims[player] = ahead.look(player, &mut mind.features);
                    choices[player] = draw(mind.think(network, ahead.urge(player)).0, &mut random).0;
                }
            }
            if decision < self.decisions_held.max(1) {
                choices[seat] = plan.choice;
            }
            let turn = ahead.step(&choices, &aims);
            plan.worth += discount * turn.rewards[seat];
            discount *= ahead.discount();
            if turn.ending.is_some() || !ahead.is_alive(seat) {
                return;
            }
        }
        ahead.look(seat, &mut mind.features);
        plan.worth += discount * mind.think(network, ahead.urge(seat)).1;
    }
}
