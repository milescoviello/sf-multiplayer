use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};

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

impl Thinker {
    pub fn new(bot: Arc<Bot>, foresight: Foresight, waits: bool, seed: u64) -> Self {
        let (questions, asked) = sync_channel::<Question>(1);
        let (says, answers) = sync_channel(1);
        let thinks = Arc::clone(&bot);
        std::thread::spawn(move || {
            let (mut mind, mut random) = (Mind::of(&thinks.network), fastrand::Rng::with_seed(seed));
            for question in asked {
                if says.send(answer(question, &thinks, &foresight, &mut mind, &mut random)).is_err() {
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
