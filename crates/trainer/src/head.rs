use std::sync::Arc;

use crate::actions::{Choice, draw_decisively};
use crate::aim::{Aims, aims};
use crate::arena::Arena;
use crate::bot::Bot;
use crate::foresight::Foresight;
use crate::rivals::Rival;
use crate::rollout::Mind;
use crate::settings::Settings;
use crate::sparring::sparring;
use crate::thinker::{Moment, Punctuality, Thinker, think_about};

#[derive(Clone, Debug)]
pub enum Fighter {
    Bot(Arc<Bot>),
    Decisive(Arc<Bot>, f32),
    ThinkingAhead(Arc<Bot>, Foresight),
    ThinkingAside(Arc<Bot>, Foresight),
    ThinkingLate(Arc<Bot>, Foresight, f32),
    Sparring,
    Instinct,
    Rivals,
    Gunner,
}

pub enum Head {
    Bot(Arc<Bot>, Box<Mind>, f32),
    ThinkingAhead(Arc<Bot>, Box<Mind>, Foresight),
    ThinkingAside(Thinker),
    ThinkingLate(Arc<Bot>, Box<Mind>, Foresight, f32, Option<Choice>),
    Sparring,
    Instinct,
    Rival(Box<Rival>, fn(&mut fastrand::Rng) -> Rival),
}

impl Fighter {
    pub fn settings(&self) -> Option<Settings> {
        match self {
            Self::Bot(bot) | Self::Decisive(bot, _) | Self::ThinkingAhead(bot, _) | Self::ThinkingAside(bot, _) => {
                Some(bot.about.settings)
            }
            Self::ThinkingLate(bot, ..) => Some(bot.about.settings),
            Self::Sparring | Self::Instinct | Self::Rivals | Self::Gunner => None,
        }
    }
}

impl Head {
    pub fn of(fighter: &Fighter) -> Self {
        match fighter {
            Fighter::Bot(bot) => Self::Bot(Arc::clone(bot), Box::new(Mind::of(bot.about.shapes)), 1.0),
            Fighter::Decisive(bot, decisiveness) => {
                Self::Bot(Arc::clone(bot), Box::new(Mind::of(bot.about.shapes)), *decisiveness)
            }
            Fighter::ThinkingAhead(bot, foresight) => {
                Self::ThinkingAhead(Arc::clone(bot), Box::new(Mind::of(bot.about.shapes)), *foresight)
            }
            Fighter::ThinkingAside(bot, foresight) => {
                Self::ThinkingAside(Thinker::new(Arc::clone(bot), *foresight, fastrand::u64(..)))
            }
            Fighter::ThinkingLate(bot, foresight, lead) => {
                Self::ThinkingLate(Arc::clone(bot), Box::new(Mind::of(bot.about.shapes)), *foresight, *lead, None)
            }
            Fighter::Sparring => Self::Sparring,
            Fighter::Instinct => Self::Instinct,
            Fighter::Rivals => Self::rival(Rival::draw),
            Fighter::Gunner => Self::rival(Rival::gunner),
        }
    }

    fn rival(draw: fn(&mut fastrand::Rng) -> Rival) -> Self {
        Self::Rival(Box::new(draw(&mut fastrand::Rng::new())), draw)
    }

    pub fn begin_a_fight(&mut self, random: &mut fastrand::Rng) {
        if let Self::Rival(rival, draw) = self {
            **rival = draw(random);
        }
    }

    // In a comparison nothing takes time, so planning begins a fixed time before the next decision.
    pub fn foresee(
        &mut self,
        arena: &Arena,
        seat: usize,
        (choices, aims): (&[Choice], &[Aims]),
        random: &mut fastrand::Rng,
    ) {
        let Self::ThinkingLate(bot, mind, foresight, lead, next) = self else { return };
        let mut ahead = arena.clone();
        let first = arena.whole_frames_in(arena.seconds_per_decision() - *lead);
        let passes = ahead.pass(choices, aims, first, true);
        *next = None;
        if passes {
            let rest = arena.seconds_per_decision() - first;
            let moment = Moment { is_new: first <= 0.0, ..ahead.moment((choices, aims), seat, rest) };
            *next = think_about(moment, seat, &bot.brain, foresight, mind, random);
        }
    }

    pub fn punctuality(&self) -> Punctuality {
        if let Self::ThinkingAside(thinker) = self { thinker.punctuality } else { Punctuality::default() }
    }

    pub fn is_time_to_begin(&self, seconds_left_in_the_next_frame: f32) -> bool {
        matches!(self, Self::ThinkingAside(thinker) if thinker.is_time_to_begin(seconds_left_in_the_next_frame))
    }

    pub fn begin(&mut self, moment: Moment, seat: usize) {
        if let Self::ThinkingAside(thinker) = self {
            thinker.begin(moment, seat);
        }
    }

    pub fn choose(&mut self, arena: &Arena, seat: usize, random: &mut fastrand::Rng) -> (Choice, Aims) {
        match self {
            Self::Bot(bot, mind, decisiveness) => {
                let aims = arena.look(seat, &mut mind.features);
                (draw_decisively(mind.think(&bot.brain.mover, arena.urge(seat)), *decisiveness, random), aims)
            }
            Self::ThinkingAhead(bot, mind, foresight) => foresight.choose(arena, seat, &bot.brain, mind, random),
            Self::ThinkingAside(thinker) => thinker.choose(arena, seat, random),
            Self::ThinkingLate(bot, mind, _, _, next) => {
                let choice = next.take().unwrap_or_else(|| {
                    arena.look(seat, &mut mind.features);
                    draw_decisively(mind.think(&bot.brain.mover, arena.urge(seat)), 1.0, random)
                });
                (choice, aims(&arena.game, seat))
            }
            Self::Rival(rival, _) => rival.choose(arena, seat),
            Self::Sparring => sparring(&arena.game, &arena.eyes, seat),
            Self::Instinct => {
                let urge = arena.urge(seat);
                (urge.within_the_rules(urge.instinct), aims(&arena.game, seat))
            }
        }
    }
}
