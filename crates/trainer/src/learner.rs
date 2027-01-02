use crate::actions::{HEADS, LOGITS, usual_shares, write_the_shares};
use crate::bot::{Brain, Shapes};
use crate::network::{Activations, Network, Shape};
use crate::rollout::Samples;
use crate::settings::LearningSettings;

#[derive(Clone, Debug, PartialEq)]
pub struct Learner {
    pub brain: Brain,
    pub steady: Brain,
    pub mover: Moments,
    pub judge: Moments,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Moments {
    pub means: Vec<f32>,
    pub squares: Vec<f32>,
    pub steps: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lesson {
    pub policy: f64,
    pub value: f64,
    pub habit: f64,
    pub change: f64,
    count: f64,
}

impl Lesson {
    fn add(&mut self, other: Self) {
        self.policy += other.policy;
        self.value += other.value;
        self.habit += other.habit;
        self.change += other.change;
        self.count += other.count;
    }

    fn mean(self) -> Self {
        let share = 1.0 / self.count.max(1.0);
        Self {
            policy: self.policy * share,
            value: self.value * share,
            habit: self.habit * share,
            change: self.change * share,
            count: self.count,
        }
    }
}

struct Pupil {
    at: Activations,
    gradient: Vec<f32>,
    errors: Vec<f32>,
}

impl Pupil {
    fn of(shape: Shape) -> Self {
        Self {
            at: Activations::of(shape),
            gradient: vec![0.0; shape.count_of_weights()],
            errors: vec![0.0; shape.outputs],
        }
    }
}

struct Worker {
    mover: Pupil,
    judge: Pupil,
}

impl Worker {
    fn of(shapes: Shapes) -> Self {
        Self { mover: Pupil::of(shapes.mover), judge: Pupil::of(shapes.judge) }
    }

    fn study(
        &mut self,
        brain: &Brain,
        samples: &[&Samples],
        chosen: &[(u32, u32)],
        (mean, spread): (f32, f32),
        settings: &LearningSettings,
    ) -> Lesson {
        self.mover.gradient.fill(0.0);
        self.judge.gradient.fill(0.0);
        let mut lesson = Lesson::default();
        for (table, index) in chosen {
            let (samples, index) = (samples[*table as usize], *index as usize);
            let moves = self.mover.study_a_choice(&brain.mover, samples, index, (mean, spread), settings);
            lesson.add(Lesson { value: self.judge.study_a_worth(&brain.judge, samples, index), ..moves });
        }
        lesson
    }
}

impl Pupil {
    fn study_a_choice(
        &mut self,
        network: &Network,
        samples: &Samples,
        index: usize,
        (mean, spread): (f32, f32),
        settings: &LearningSettings,
    ) -> Lesson {
        let input = samples.input(index);
        network.forward(input, &mut self.at);
        let advantage = (samples.advantages[index] - mean) / spread;
        let usual = usual_shares(samples.urges[index]);
        for (output, usual) in self.at.outputs.iter_mut().zip(&usual) {
            *output += usual.max(f32::MIN_POSITIVE).ln();
        }
        let chosen = (samples.choices[index].0, samples.log_shares[index], &usual);
        let lesson = write_the_errors(&self.at.outputs, chosen, advantage, settings, &mut self.errors);
        network.add_the_gradient(input, &mut self.at, &self.errors, &mut self.gradient);
        lesson
    }

    fn study_a_worth(&mut self, network: &Network, samples: &Samples, index: usize) -> f64 {
        let input = samples.input(index);
        network.forward(input, &mut self.at);
        let miss = self.at.outputs[0] - samples.worths_learned[index];
        self.errors[0] = miss;
        network.add_the_gradient(input, &mut self.at, &self.errors, &mut self.gradient);
        f64::from(miss * miss)
    }
}

fn write_the_errors(
    outputs: &[f32],
    (choice, old_log_share, first): ([u8; HEADS.len()], f32, &[f32; LOGITS]),
    advantage: f32,
    settings: &LearningSettings,
    errors: &mut [f32],
) -> Lesson {
    let mut shares = [0.0; LOGITS];
    let (mut start, mut log_share, mut habit) = (0, 0.0, 0.0);
    let mut away = [0.0; HEADS.len()];
    for (head, size) in HEADS.into_iter().enumerate() {
        let own = &mut shares[start..start + size];
        write_the_shares(&outputs[start..start + size], own);
        log_share += own[usize::from(choice[head])].max(f32::MIN_POSITIVE).ln();
        let logs = own
            .iter()
            .zip(&first[start..])
            .map(|(share, first)| share * (share.max(f32::MIN_POSITIVE) / first.max(f32::MIN_POSITIVE)).ln());
        away[head] = logs.sum();
        habit += away[head];
        start += size;
    }
    let change = log_share - old_log_share;
    let ratio = change.clamp(-20.0, 20.0).exp();
    let clipped = ratio.clamp(1.0 - settings.clip, 1.0 + settings.clip);
    let is_free = ratio * advantage <= clipped * advantage;
    let push = if is_free { -advantage * ratio } else { 0.0 };
    let mut start = 0;
    for (head, size) in HEADS.into_iter().enumerate() {
        for place in 0..size {
            let share = shares[start + place];
            let is_chosen = f32::from(u8::from(place == usize::from(choice[head])));
            let from_first =
                (share.max(f32::MIN_POSITIVE) / first[start + place].max(f32::MIN_POSITIVE)).ln() - away[head];
            let goes_back = settings.exploration * share * from_first;
            errors[start + place] = push * (is_chosen - share) + goes_back;
        }
        start += size;
    }
    Lesson {
        policy: f64::from(-(ratio * advantage).min(clipped * advantage)),
        value: 0.0,
        habit: f64::from(habit),
        change: f64::from(ratio - 1.0 - change),
        count: 1.0,
    }
}

fn mean_and_spread(samples: &[&Samples]) -> (f32, f32) {
    let all = || samples.iter().flat_map(|own| &own.advantages).map(|own| f64::from(*own));
    let count = samples.iter().map(|own| own.len()).sum::<usize>().max(1) as f64;
    let mean = all().sum::<f64>() / count;
    let square = all().map(|own| (own - mean).powi(2)).sum::<f64>() / count;
    (mean as f32, (square.sqrt() + 1e-8) as f32)
}

impl Learner {
    pub fn new(brain: Brain) -> Self {
        let Shapes { mover, judge } = brain.shapes();
        Self { steady: brain.clone(), brain, mover: Moments::of(mover), judge: Moments::of(judge) }
    }

    pub fn learn(
        &mut self,
        samples: &[&Samples],
        settings: &LearningSettings,
        threads: usize,
        random: &mut fastrand::Rng,
    ) -> Lesson {
        let whitening = mean_and_spread(samples);
        let numbers = |(table, own): (usize, &&Samples)| (0..own.len() as u32).map(move |index| (table as u32, index));
        let mut order: Vec<(u32, u32)> = samples.iter().enumerate().flat_map(numbers).collect();
        let mut workers: Vec<Worker> = (0..threads).map(|_| Worker::of(self.brain.shapes())).collect();
        let mut lessons = Lesson::default();
        for _ in 0..settings.passes {
            random.shuffle(&mut order);
            let mut pass = Lesson::default();
            for batch in order.chunks(settings.batch) {
                let brain = &self.brain;
                let shares = batch.chunks(batch.len().div_ceil(threads));
                let parts: Vec<Lesson> = std::thread::scope(|scope| {
                    let study = |(worker, chosen)| {
                        let worker: &mut Worker = worker;
                        scope.spawn(move || worker.study(brain, samples, chosen, whitening, settings))
                    };
                    let running: Vec<_> = workers.iter_mut().zip(shares).map(study).collect();
                    running.into_iter().map(|one| one.join().expect("the arithmetic never fails")).collect()
                });
                let busy = &workers[..parts.len()];
                let gradient = add_up(busy, |worker| &worker.mover.gradient, batch.len(), threads);
                self.mover.step(&mut self.brain.mover, &gradient, settings.rate, settings.largest_gradient);
                let gradient = add_up(busy, |worker| &worker.judge.gradient, batch.len(), threads);
                let rate = settings.rate_of_the_judge;
                self.judge.step(&mut self.brain.judge, &gradient, rate, settings.largest_gradient);
                for part in parts {
                    pass.add(part);
                }
            }
            lessons = pass.mean();
            if lessons.change > f64::from(settings.largest_change) {
                break;
            }
        }
        lessons
    }

    pub fn settle(&mut self, rounds: u64, settings: &LearningSettings) {
        let share = 1.0 / rounds.clamp(1, settings.rounds_averaged) as f32;
        self.steady.move_toward(&self.brain, share);
    }
}

impl Moments {
    fn of(shape: Shape) -> Self {
        let zeros = vec![0.0; shape.count_of_weights()];
        Self { means: zeros.clone(), squares: zeros, steps: 0 }
    }

    fn step(&mut self, network: &mut Network, gradient: &[f32], rate: f32, largest_gradient: f32) {
        const KEEPS_MEANS: f32 = 0.9;
        const KEEPS_SQUARES: f32 = 0.999;
        const SMALLEST: f32 = 1e-5;
        self.steps += 1;
        let length = gradient.iter().map(|own| f64::from(*own).powi(2)).sum::<f64>().sqrt() as f32;
        let shrink = (largest_gradient / length.max(1e-12)).min(1.0);
        let warm = |keeps: f32| 1.0 - keeps.powi(self.steps.min(1 << 20) as i32);
        let (mean_warm, square_warm) = (warm(KEEPS_MEANS), warm(KEEPS_SQUARES));
        let moments = self.means.iter_mut().zip(&mut self.squares);
        for ((weight, gradient), (mean, square)) in network.weights.iter_mut().zip(gradient).zip(moments) {
            let gradient = gradient * shrink;
            *mean = *mean * KEEPS_MEANS + gradient * (1.0 - KEEPS_MEANS);
            *square = *square * KEEPS_SQUARES + gradient * gradient * (1.0 - KEEPS_SQUARES);
            *weight -= rate * (*mean / mean_warm) / ((*square / square_warm).sqrt() + SMALLEST);
        }
    }
}

fn add_up(workers: &[Worker], of: fn(&Worker) -> &Vec<f32>, count: usize, threads: usize) -> Vec<f32> {
    let length = of(&workers[0]).len();
    let mut sum = vec![0.0; length];
    let (part, share) = (length.div_ceil(threads), 1.0 / count as f32);
    std::thread::scope(|scope| {
        for (index, sums) in sum.chunks_mut(part).enumerate() {
            scope.spawn(move || {
                for worker in workers {
                    for (sum, own) in sums.iter_mut().zip(&of(worker)[index * part..]) {
                        *sum += own * share;
                    }
                }
            });
        }
    });
    sum
}

#[cfg(test)]
mod tests {
    use super::{Learner, write_the_errors};
    use crate::actions::{Choice, LOGITS, Urge, draw, usual_shares};
    use crate::bot::{Brain, Shapes};
    use crate::network::{Activations, Network, Shape};
    use crate::rollout::Samples;
    use crate::settings::LearningSettings;

    fn loss(outputs: &[f32], choice: [u8; 8], advantage: f32, settings: &LearningSettings) -> f64 {
        let mut errors = [0.0; LOGITS];
        let lesson =
            write_the_errors(outputs, (choice, -8.0, &usual_shares(Urge::default())), advantage, settings, &mut errors);
        lesson.policy + f64::from(settings.exploration) * lesson.habit
    }

    #[test]
    fn the_errors_say_how_the_loss_changes() {
        const STEP: f32 = 1e-3;
        let settings = LearningSettings { clip: 0.9, exploration: 0.1, ..LearningSettings::default() };
        let mut random = fastrand::Rng::with_seed(3);
        let mut outputs: Vec<f32> = (0..LOGITS).map(|_| random.f32() - 0.5).collect();
        let (choice, advantage) = ([1, 2, 0, 1, 0, 1, 5, 3], 0.7);
        let mut errors = vec![0.0; LOGITS];
        let usual = usual_shares(Urge::default());
        write_the_errors(&outputs, (choice, -8.0, &usual), advantage, &settings, &mut errors);
        for place in 0..LOGITS {
            let before = outputs[place];
            outputs[place] = before + STEP;
            let more = loss(&outputs, choice, advantage, &settings);
            outputs[place] = before - STEP;
            let less = loss(&outputs, choice, advantage, &settings);
            outputs[place] = before;
            let measured = (more - less) / f64::from(2.0 * STEP);
            assert!((measured - f64::from(errors[place])).abs() < 5e-3, "{place}: {measured} and {}", errors[place]);
        }
    }

    #[test]
    fn the_steady_bot_is_the_mean_of_the_ones_so_far_and_then_follows_slowly() {
        let shape = Shape { inputs: 1, hidden: [1, 1], outputs: 1 };
        let brain = |weight| {
            let network = Network { shape, weights: vec![weight; shape.count_of_weights()] };
            Brain { mover: network.clone(), judge: network }
        };
        let settings = LearningSettings { rounds_averaged: 2, ..LearningSettings::default() };
        let mut learner = Learner::new(brain(9.0));
        for (round, (weight, wanted)) in [(4.0, 4.0), (2.0, 3.0), (5.0, 4.0)].into_iter().enumerate() {
            learner.brain = brain(weight);
            learner.settle(round as u64 + 1, &settings);
            assert_eq!(learner.steady, brain(wanted));
        }
    }

    #[test]
    fn it_learns_which_button_to_press_for_what_it_sees_and_what_that_is_worth() {
        let shape = |outputs| Shape { inputs: 4, hidden: [16, 16], outputs };
        let shapes = Shapes { mover: shape(LOGITS), judge: shape(1) };
        let mut random = fastrand::Rng::with_seed(9);
        let mut learner = Learner::new(Brain::new(shapes, &mut random));
        let settings =
            LearningSettings { rate: 3e-3, rate_of_the_judge: 3e-3, batch: 256, ..LearningSettings::default() };
        let (mut at, mut worth) = (Activations::of(shapes.mover), Activations::of(shapes.judge));
        let mut share_of_right_ones = 0.0;
        for _ in 0..60 {
            let mut samples = Samples::default();
            let mut right = 0;
            for _ in 0..512 {
                let seen = random.usize(..2);
                let mut features = [0.0; 4];
                features[seen] = 1.0;
                let mut own = Samples::default();
                own.push(&features, Urge::default(), Choice::default(), 0.0, 0.0);
                learner.brain.mover.forward(own.input(0), &mut at);
                learner.brain.judge.forward(own.input(0), &mut worth);
                for (output, usual) in at.outputs.iter_mut().zip(usual_shares(Urge::default())) {
                    *output += usual.max(f32::MIN_POSITIVE).ln();
                }
                let (choice, log_share) = draw(&at.outputs, &mut random);
                let is_right = usize::from(choice.0[2]) == seen;
                right += usize::from(is_right);
                let place = samples.push(&features, Urge::default(), choice, log_share, worth.outputs[0]);
                samples.worths_learned[place] = f32::from(u8::from(is_right));
                samples.advantages[place] = samples.worths_learned[place] - worth.outputs[0];
            }
            share_of_right_ones = right as f32 / 512.0;
            learner.learn(&[&samples], &settings, 3, &mut random);
        }
        assert!(share_of_right_ones > 0.95, "{share_of_right_ones}");
        assert!((worth.outputs[0] - share_of_right_ones).abs() < 0.1, "{} of {share_of_right_ones}", worth.outputs[0]);
    }
}
