use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};
use std::time::{Duration, Instant};

use crate::actions::{Choice, draw};
use crate::aim::{Aims, aims};
use crate::arena::{Arena, no_aims};
use crate::bot::Bot;
use crate::foresight::Foresight;
use crate::rollout::Mind;

struct Question {
    arena: Arena,
    seat: usize,
    choice: Choice,
}

pub struct Thinker {
    bot: Arc<Bot>,
    mind: Box<Mind>,
    questions: SyncSender<Question>,
    answers: Receiver<Choice>,
    is_busy: bool,
    waits: bool,
}

fn answer(question: Question, bot: &Bot, foresight: &Foresight, mind: &mut Mind, random: &mut fastrand::Rng) -> Choice {
    let Question { mut arena, seat, choice } = question;
    let (mut choices, mut aims) = (vec![Choice::default(); arena.players], no_aims(arena.players));
    for player in 0..arena.players {
        if arena.is_alive(player) {
            aims[player] = arena.look(player, &mut mind.features);
            choices[player] = draw(mind.think(&bot.network, arena.urge(player)).0, random).0;
        }
    }
    choices[seat] = choice;
    let is_over = arena.step(&choices, &aims).ending.is_some();
    if is_over || !arena.is_alive(seat) { choice } else { foresight.choose(&arena, seat, &bot.network, mind, random).0 }
}

// An answer that comes after the next decision is worth nothing, and how long one takes depends on the machine, the map and
// the count of fighters: 9 to 65 ms on the same one.
struct Patience {
    usual: Foresight,
    share: f32,
}

impl Patience {
    fn foresight(&self) -> Foresight {
        const FEWEST: usize = 2;
        let of = |count: usize| ((count as f32 * self.share).round() as usize).max(FEWEST);
        Foresight { ideas: of(self.usual.ideas), forced_ideas: of(self.usual.forced_ideas), ..self.usual }
    }

    fn note(&mut self, took: Duration, may_take: Duration) {
        const AIMS_FOR: f32 = 0.7;
        const LEAST: f32 = 0.25;
        const MOST: f32 = 2.0;
        const PATIENCE: f32 = 0.2;
        let fits = AIMS_FOR * may_take.as_secs_f32() / took.as_secs_f32().max(1e-4);
        let step = if fits < 1.0 { fits } else { 1.0 + PATIENCE * (fits - 1.0).min(1.0) };
        self.share = (self.share * step).clamp(LEAST, MOST);
    }
}

impl Thinker {
    pub fn new(bot: Arc<Bot>, foresight: Foresight, waits: bool, seed: u64) -> Self {
        let (questions, asked) = sync_channel::<Question>(1);
        let (says, answers) = sync_channel(1);
        let thinks = Arc::clone(&bot);
        std::thread::spawn(move || {
            let (mut mind, mut random) = (Mind::of(&thinks.network), fastrand::Rng::with_seed(seed));
            let may_take = Duration::from_secs_f32(thinks.about.settings.seconds_per_decision());
            let mut patience = Patience { usual: foresight, share: 1.0 };
            for question in asked {
                let began = Instant::now();
                let answer = answer(question, &thinks, &patience.foresight(), &mut mind, &mut random);
                if !waits {
                    patience.note(began.elapsed(), may_take);
                }
                if says.send(answer).is_err() {
                    return;
                }
            }
        });
        Self { mind: Box::new(Mind::of(&bot.network)), bot, questions, answers, is_busy: false, waits }
    }

    pub fn choose(&mut self, arena: &Arena, seat: usize, random: &mut fastrand::Rng) -> (Choice, Aims) {
        let waits = self.waits && self.is_busy;
        let answer = if waits { self.answers.recv().map_err(TryRecvError::from) } else { self.answers.try_recv() };
        let thought = match answer {
            Ok(choice) => {
                self.is_busy = false;
                Some(choice)
            }
            Err(TryRecvError::Empty | TryRecvError::Disconnected) => None,
        };
        let choice = thought.unwrap_or_else(|| {
            arena.look(seat, &mut self.mind.features);
            draw(self.mind.think(&self.bot.network, arena.urge(seat)).0, random).0
        });
        if !self.is_busy {
            self.is_busy = self.questions.try_send(Question { arena: arena.clone(), seat, choice }).is_ok();
        }
        (choice, aims(&arena.game, seat))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::Patience;
    use crate::foresight::Foresight;

    #[test]
    fn it_thinks_less_as_soon_as_it_is_late_and_more_again_when_there_is_time() {
        let may_take = Duration::from_millis(33);
        let mut patience = Patience { usual: Foresight::default(), share: 1.0 };
        patience.note(Duration::from_millis(65), may_take);
        let hurried = patience.foresight();
        assert!(hurried.ideas <= 4 && hurried.forced_ideas == 2, "{hurried:?}");
        (0..20).for_each(|_| patience.note(Duration::from_millis(5), may_take));
        assert_eq!(patience.foresight().ideas, 2 * Foresight::default().ideas);
    }
}
