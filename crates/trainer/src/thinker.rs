use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, channel, sync_channel};
use std::time::{Duration, Instant};

use crate::actions::{Choice, draw};
use crate::aim::{Aims, aims};
use crate::arena::Arena;
use crate::bot::{Bot, Brain};
use crate::foresight::Foresight;
use crate::rollout::Mind;

pub struct Moment {
    pub arena: Arena,
    pub choices: Vec<Choice>,
    pub aims: Vec<Aims>,
    pub seconds: f32,
    pub is_new: bool,
}

struct Question {
    number: u64,
    moment: Moment,
    seat: usize,
}

struct Answer {
    number: u64,
    choice: Option<Choice>,
    took: Duration,
}

pub struct Thinker {
    bot: Arc<Bot>,
    mind: Box<Mind>,
    questions: SyncSender<Question>,
    answers: Receiver<Answer>,
    asked: u64,
    has_asked: bool,
    patience: Patience,
    pub punctuality: Punctuality,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Punctuality {
    pub in_time: u32,
    pub late: u32,
}

pub fn think_about(
    Moment { mut arena, choices, aims, seconds, is_new }: Moment,
    seat: usize,
    brain: &Brain,
    foresight: &Foresight,
    mind: &mut Mind,
    random: &mut fastrand::Rng,
) -> Option<Choice> {
    if !arena.pass(&choices, &aims, seconds, is_new) || !arena.is_alive(seat) {
        return None;
    }
    arena.note(&choices);
    Some(foresight.choose(&arena, seat, brain, mind, random).0)
}

// An answer that comes after the next decision is worth nothing, and one thought up early starts from a guess: planning a whole
// decision ahead lost 34 to 86 against planning from what happens now, 12 ms ahead 44 to 55. How long it takes depends on the machine, the map and the
// count of fighters, 9 to 65 ms on the same one.
#[derive(Clone, Copy, Debug)]
struct Patience {
    seconds_per_decision: f32,
    usually_takes: f32,
    goes_on_for: f32,
    share: f32,
}

impl Patience {
    const MOST_OF_A_DECISION: f32 = 0.8;
    const FORGETS: f32 = 0.02;

    fn note(&mut self, took: Duration) {
        const LEAST: f32 = 0.25;
        const WINS_BACK: f32 = 1.05;
        let took = took.as_secs_f32();
        self.usually_takes = took.max(self.usually_takes + (took - self.usually_takes) * Self::FORGETS);
        let fits = Self::MOST_OF_A_DECISION * self.seconds_per_decision / took.max(1e-4);
        self.share = (self.share * fits.min(WINS_BACK)).clamp(LEAST, 1.0);
    }

    fn note_the_end(&mut self, went_on_for: Duration) {
        let went_on_for = went_on_for.as_secs_f32();
        self.goes_on_for = went_on_for.max(self.goes_on_for + (went_on_for - self.goes_on_for) * Self::FORGETS);
    }

    // The futures look at the clock between two of their decisions, and 16 copies of a map with 500 bodies take a while to go.
    fn allows(&self, seconds: f32) -> Duration {
        const SPARE: f32 = 1.25;
        const A_MOMENT: f32 = 0.001;
        const LEAST: f32 = 0.3;
        Duration::from_secs_f32((seconds - SPARE * self.goes_on_for - A_MOMENT).max(LEAST * seconds))
    }

    fn begins_before(&self) -> f32 {
        const SPARE: f32 = 1.25;
        const A_MOMENT: f32 = 0.002;
        (SPARE * self.usually_takes + A_MOMENT).min(self.seconds_per_decision)
    }

    fn shorten(&self, usual: Foresight) -> Foresight {
        const FEWEST: usize = 2;
        let of = |count: usize| ((count as f32 * self.share).round() as usize).max(FEWEST);
        Foresight { ideas: of(usual.ideas), forced_ideas: of(usual.forced_ideas), ..usual }
    }
}

impl Thinker {
    pub fn new(bot: Arc<Bot>, foresight: Foresight, seed: u64) -> Self {
        let (questions, asked) = sync_channel::<Question>(1);
        // Room for only one would hold back the answer after a late one, and with it all that follow.
        let (says, answers) = channel();
        let thinks = Arc::clone(&bot);
        let seconds_per_decision = bot.about.settings.seconds_per_decision();
        let patience =
            Patience { seconds_per_decision, usually_takes: seconds_per_decision, goes_on_for: 0.0, share: 1.0 };
        std::thread::spawn(move || {
            let (mut mind, mut random) = (Mind::of(thinks.about.shapes), fastrand::Rng::with_seed(seed));
            let mut patience = patience;
            for Question { number, moment, seat } in asked {
                let began = Instant::now();
                let until = began + patience.allows(moment.seconds);
                let foresight = Foresight { until: Some(until), ..patience.shorten(foresight) };
                let choice = think_about(moment, seat, &thinks.brain, &foresight, &mut mind, &mut random);
                let took = began.elapsed();
                patience.note(took);
                patience.note_the_end(until.elapsed());
                if says.send(Answer { number, choice, took }).is_err() {
                    return;
                }
            }
        });
        Self {
            mind: Box::new(Mind::of(bot.about.shapes)),
            bot,
            questions,
            answers,
            asked: 0,
            has_asked: false,
            patience,
            punctuality: Punctuality::default(),
        }
    }

    pub fn is_time_to_begin(&self, seconds_left_in_the_next_frame: f32) -> bool {
        !self.has_asked && seconds_left_in_the_next_frame <= self.patience.begins_before()
    }

    pub fn begin(&mut self, moment: Moment, seat: usize) {
        let number = self.asked + 1;
        if self.questions.try_send(Question { number, moment, seat }).is_ok() {
            (self.asked, self.has_asked) = (number, true);
        }
    }

    fn answer(&mut self) -> Option<Choice> {
        let mut thought = None;
        while let Ok(Answer { number, choice, took }) = self.answers.try_recv() {
            self.patience.note(took);
            thought = choice.filter(|_| self.has_asked && number == self.asked);
        }
        self.has_asked = false;
        thought
    }

    pub fn choose(&mut self, arena: &Arena, seat: usize, random: &mut fastrand::Rng) -> (Choice, Aims) {
        let thought = self.answer();
        let Punctuality { in_time, late } = &mut self.punctuality;
        *if thought.is_some() { in_time } else { late } += 1;
        let choice = thought.unwrap_or_else(|| {
            arena.look(seat, &mut self.mind.features);
            draw(self.mind.think(&self.bot.brain.mover, arena.urge(seat)), random).0
        });
        (choice, aims(&arena.game, seat))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use sf_game::invented::files;

    use super::{Patience, Thinker};
    use crate::actions::Choice;
    use crate::arena::{Arena, no_aims};
    use crate::bot::{About, Bot, Brain, Shapes};
    use crate::eyes::Eyes;
    use crate::foresight::Foresight;
    use crate::rollout::Mind;
    use crate::settings::Settings;
    use crate::starts::Starts;

    #[test]
    fn an_answer_that_comes_late_does_not_make_the_next_one_late() {
        let random = &mut fastrand::Rng::with_seed(3);
        let game = Starts::new(&Arc::new(files()), &[(2, 1)], 1, random).and_then(|starts| starts.choose(2, random));
        let arena = Arena::around(game.expect("a fight"), &Settings::default(), Eyes::default(), 60.0, 5);
        let settings = Settings { hidden: [4, 4], hidden_of_the_judge: [4, 4], ..Settings::default() };
        let shapes = Shapes::of(&settings);
        let about = About { shapes, settings, round: 0, decisions: 0, rating: 0.0 };
        let bot = Bot { about, brain: Brain::new(shapes, random) };
        let short = Foresight {
            ideas: 1,
            forced_ideas: 0,
            plans: 0,
            tries_of_each: 1,
            decisions_ahead: 1,
            ..Foresight::default()
        };
        let mut thinker = Thinker::new(Arc::new(bot), short, 1);
        let begin = |thinker: &mut Thinker| {
            thinker.begin(arena.clone().moment((&[Choice::default(); 2], &no_aims(2)), 0, 1.0 / 60.0), 0);
        };
        begin(&mut thinker);
        assert!(thinker.answer().is_none(), "nobody is that fast");
        for _ in 0..3 {
            std::thread::sleep(Duration::from_millis(300));
            begin(&mut thinker);
            std::thread::sleep(Duration::from_millis(300));
            assert!(thinker.answer().is_some());
        }
    }

    #[test]
    fn it_thinks_less_when_it_is_late_and_begins_as_late_as_it_can() {
        let mut patience =
            Patience { seconds_per_decision: 1.0 / 30.0, usually_takes: 1.0 / 30.0, goes_on_for: 0.0, share: 1.0 };
        patience.note(Duration::from_millis(65));
        let hurried = patience.shorten(Foresight::default());
        assert!(hurried.ideas <= 4 && hurried.forced_ideas == 2, "{hurried:?}");
        assert!(patience.begins_before() > 0.033, "as soon as the last decision is made");
        (0..300).for_each(|_| patience.note(Duration::from_millis(7)));
        assert_eq!(patience.shorten(Foresight::default()).ideas, Foresight::default().ideas);
        assert!((0.008..0.013).contains(&patience.begins_before()), "{patience:?}");
        patience.note(Duration::from_millis(14));
        assert!(patience.begins_before() > 0.018, "one slow answer is enough to begin earlier");
    }

    #[test]
    fn it_stops_early_enough_for_what_still_comes_after_the_end() {
        let mut patience = Patience { seconds_per_decision: 0.033, usually_takes: 0.033, goes_on_for: 0.0, share: 1.0 };
        assert!(patience.allows(0.03) > Duration::from_millis(28));
        patience.note_the_end(Duration::from_millis(8));
        assert!(patience.allows(0.03) < Duration::from_millis(20), "{patience:?}");
        assert!(patience.allows(0.008) > Duration::from_millis(2), "a little time is always left");
        (0..300).for_each(|_| patience.note_the_end(Duration::ZERO));
        assert!(patience.allows(0.03) > Duration::from_millis(28), "{patience:?}");
    }

    #[test]
    fn without_any_time_the_first_idea_of_the_network_counts() {
        let random = &mut fastrand::Rng::with_seed(3);
        let game = Starts::new(&Arc::new(files()), &[(2, 1)], 1, random).and_then(|starts| starts.choose(2, random));
        let arena = Arena::around(game.expect("a fight"), &Settings::default(), Eyes::default(), 60.0, 5);
        let settings = Settings { hidden: [4, 4], hidden_of_the_judge: [4, 4], ..Settings::default() };
        let brain = Brain::new(Shapes::of(&settings), random);
        let late = Foresight { until: Some(Instant::now()), ..Foresight::default() };
        let decision = late.plan(&arena, 0, &brain, &mut Mind::of(brain.shapes()), random);
        assert!(decision.ideas.iter().all(|idea| idea.worth == f32::NEG_INFINITY));
        assert_eq!(decision.best(), decision.ideas[0].choice);
    }
}
