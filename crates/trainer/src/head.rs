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
use crate::thinker::Thinker;

#[derive(Clone, Debug)]
pub enum Fighter {
    Bot(Arc<Bot>),
    Decisive(Arc<Bot>, f32),
    ThinkingAhead(Arc<Bot>, Foresight),
    ThinkingAside { bot: Arc<Bot>, foresight: Foresight, waits: bool },
    Sparring,
    Instinct,
    Rivals,
    Gunner,
}

pub enum Head {
    Bot(Arc<Bot>, Box<Mind>, f32),
    ThinkingAhead(Arc<Bot>, Box<Mind>, Foresight),
    ThinkingAside(Thinker),
    Sparring,
    Instinct,
    Rival(Box<Rival>, fn(&mut fastrand::Rng) -> Rival),
}

impl Fighter {
    pub fn settings(&self) -> Option<Settings> {
        match self {
            Self::Bot(bot) | Self::Decisive(bot, _) | Self::ThinkingAhead(bot, _) | Self::ThinkingAside { bot, .. } => {
                Some(bot.about.settings)
            }
            Self::Sparring | Self::Instinct | Self::Rivals | Self::Gunner => None,
        }
    }
}

impl Head {
    pub fn of(fighter: &Fighter) -> Self {
        match fighter {
            Fighter::Bot(bot) => Self::Bot(Arc::clone(bot), Box::new(Mind::of(&bot.network)), 1.0),
            Fighter::Decisive(bot, decisiveness) => {
                Self::Bot(Arc::clone(bot), Box::new(Mind::of(&bot.network)), *decisiveness)
            }
            Fighter::ThinkingAhead(bot, foresight) => {
                Self::ThinkingAhead(Arc::clone(bot), Box::new(Mind::of(&bot.network)), *foresight)
            }
            Fighter::ThinkingAside { bot, foresight, waits } => {
                Self::ThinkingAside(Thinker::new(Arc::clone(bot), *foresight, *waits, fastrand::u64(..)))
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

    pub fn choose(&mut self, arena: &Arena, seat: usize, random: &mut fastrand::Rng) -> (Choice, Aims) {
        match self {
            Self::Bot(bot, mind, decisiveness) => {
                let aims = arena.look(seat, &mut mind.features);
                (draw_decisively(mind.think(&bot.network, arena.urge(seat)).0, *decisiveness, random), aims)
            }
            Self::ThinkingAhead(bot, mind, foresight) => foresight.choose(arena, seat, &bot.network, mind, random),
            Self::ThinkingAside(thinker) => thinker.choose(arena, seat, random),
            Self::Rival(rival, _) => rival.choose(arena, seat),
            Self::Sparring => sparring(&arena.game, &arena.eyes, seat),
            Self::Instinct => {
                let urge = arena.urge(seat);
                (urge.within_the_rules(urge.instinct), aims(&arena.game, seat))
            }
        }
    }
}
