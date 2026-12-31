use crate::actions::{HEADS, LOGITS, write_the_shares};
use crate::network::{Activations, Network};
use crate::rollout::Samples;
use crate::settings::LearningSettings;

#[derive(Clone, Debug, PartialEq)]
pub struct Learner {
    pub network: Network,
    pub means: Vec<f32>,
    pub squares: Vec<f32>,
    pub steps: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lesson {
    pub policy: f64,
    pub value: f64,
    pub entropy: f64,
    pub change: f64,
    count: f64,
}

impl Lesson {
    fn add(&mut self, other: Self) {
        self.policy += other.policy;
        self.value += other.value;
        self.entropy += other.entropy;
        self.change += other.change;
        self.count += other.count;
    }

    fn mean(self) -> Self {
        let share = 1.0 / self.count.max(1.0);
        Self {
            policy: self.policy * share,
            value: self.value * share,
            entropy: self.entropy * share,
            change: self.change * share,
            count: self.count,
        }
    }
}

struct Worker {
    at: Activations,
    gradient: Vec<f32>,
    errors: Vec<f32>,
}

impl Worker {
    fn study(
        &mut self,
        network: &Network,
        samples: &[&Samples],
        chosen: &[(u32, u32)],
        (mean, spread): (f32, f32),
        settings: &LearningSettings,
    ) -> Lesson {
        self.gradient.fill(0.0);
        let mut lesson = Lesson::default();
        for (table, index) in chosen {
            let (samples, index) = (samples[*table as usize], *index as usize);
            let input = samples.input(index);
            network.forward(input, &mut self.at);
            let advantage = (samples.advantages[index] - mean) / spread;
            let wanted = samples.advantages[index] + samples.worths[index];
            let choice = samples.choices[index].0;
            let old = samples.log_shares[index];
            lesson.add(write_the_errors(
                &self.at.outputs,
                (choice, old),
                (advantage, wanted),
                settings,
                &mut self.errors,
            ));
            network.add_the_gradient(input, &mut self.at, &self.errors, &mut self.gradient);
        }
        lesson
    }
}

fn write_the_errors(
    outputs: &[f32],
    (choice, old_log_share): ([u8; HEADS.len()], f32),
    (advantage, wanted): (f32, f32),
    settings: &LearningSettings,
    errors: &mut [f32],
) -> Lesson {
    let mut shares = [0.0; LOGITS];
    let (mut start, mut log_share, mut entropy) = (0, 0.0, 0.0);
    let mut entropies = [0.0; HEADS.len()];
    for (head, size) in HEADS.into_iter().enumerate() {
        let own = &mut shares[start..start + size];
        write_the_shares(&outputs[start..start + size], own);
        log_share += own[usize::from(choice[head])].max(f32::MIN_POSITIVE).ln();
        entropies[head] = -own.iter().map(|share| share * share.max(f32::MIN_POSITIVE).ln()).sum::<f32>();
        entropy += entropies[head];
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
            let evens_out = settings.entropy * share * (share.max(f32::MIN_POSITIVE).ln() + entropies[head]);
            errors[start + place] = push * (is_chosen - share) + evens_out;
        }
        start += size;
    }
    let miss = outputs[LOGITS] - wanted;
    errors[LOGITS] = 2.0 * settings.value * miss;
    Lesson {
        policy: f64::from(-(ratio * advantage).min(clipped * advantage)),
        value: f64::from(miss * miss),
        entropy: f64::from(entropy),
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
    pub fn new(network: Network) -> Self {
        let zeros = vec![0.0; network.weights.len()];
        Self { network, means: zeros.clone(), squares: zeros, steps: 0 }
    }

    pub fn learn(
        &mut self,
        samples: &[&Samples],
        settings: &LearningSettings,
        threads: usize,
        random: &mut fastrand::Rng,
    ) -> Lesson {
        let shape = self.network.shape;
        let whitening = mean_and_spread(samples);
        let numbers = |(table, own): (usize, &&Samples)| (0..own.len() as u32).map(move |index| (table as u32, index));
        let mut order: Vec<(u32, u32)> = samples.iter().enumerate().flat_map(numbers).collect();
        let mut workers: Vec<Worker> = (0..threads)
            .map(|_| Worker {
                at: Activations::of(shape),
                gradient: vec![0.0; shape.count_of_weights()],
                errors: vec![0.0; shape.outputs],
            })
            .collect();
        let mut lessons = Lesson::default();
        for _ in 0..settings.passes {
            random.shuffle(&mut order);
            let mut pass = Lesson::default();
            for batch in order.chunks(settings.batch) {
                let network = &self.network;
                let shares = batch.chunks(batch.len().div_ceil(threads));
                let parts: Vec<Lesson> = std::thread::scope(|scope| {
                    let study = |(worker, chosen)| {
                        let worker: &mut Worker = worker;
                        scope.spawn(move || worker.study(network, samples, chosen, whitening, settings))
                    };
                    let running: Vec<_> = workers.iter_mut().zip(shares).map(study).collect();
                    running.into_iter().map(|one| one.join().expect("the arithmetic never fails")).collect()
                });
                let gradient = add_up(&workers[..parts.len()], batch.len(), threads);
                self.step(&gradient, settings);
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

    fn step(&mut self, gradient: &[f32], settings: &LearningSettings) {
        const KEEPS_MEANS: f32 = 0.9;
        const KEEPS_SQUARES: f32 = 0.999;
        const SMALLEST: f32 = 1e-5;
        self.steps += 1;
        let length = gradient.iter().map(|own| f64::from(*own).powi(2)).sum::<f64>().sqrt() as f32;
        let shrink = (settings.largest_gradient / length.max(1e-12)).min(1.0);
        let warm = |keeps: f32| 1.0 - keeps.powi(self.steps.min(1 << 20) as i32);
        let (mean_warm, square_warm) = (warm(KEEPS_MEANS), warm(KEEPS_SQUARES));
        let moments = self.means.iter_mut().zip(&mut self.squares);
        for ((weight, gradient), (mean, square)) in self.network.weights.iter_mut().zip(gradient).zip(moments) {
            let gradient = gradient * shrink;
            *mean = *mean * KEEPS_MEANS + gradient * (1.0 - KEEPS_MEANS);
            *square = *square * KEEPS_SQUARES + gradient * gradient * (1.0 - KEEPS_SQUARES);
            *weight -= settings.rate * (*mean / mean_warm) / ((*square / square_warm).sqrt() + SMALLEST);
        }
    }
}

fn add_up(workers: &[Worker], count: usize, threads: usize) -> Vec<f32> {
    let length = workers[0].gradient.len();
    let mut sum = vec![0.0; length];
    let (part, share) = (length.div_ceil(threads), 1.0 / count as f32);
    std::thread::scope(|scope| {
        for (index, sums) in sum.chunks_mut(part).enumerate() {
            scope.spawn(move || {
                for worker in workers {
                    for (sum, own) in sums.iter_mut().zip(&worker.gradient[index * part..]) {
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
    use crate::actions::{Choice, LOGITS, draw};
    use crate::network::{Activations, Network, Shape};
    use crate::rollout::Samples;
    use crate::settings::LearningSettings;

    fn loss(outputs: &[f32], choice: [u8; 7], (advantage, wanted): (f32, f32), settings: &LearningSettings) -> f64 {
        let mut errors = [0.0; LOGITS + 1];
        let lesson = write_the_errors(outputs, (choice, -8.0), (advantage, wanted), settings, &mut errors);
        lesson.policy - f64::from(settings.entropy) * lesson.entropy + f64::from(settings.value) * lesson.value
    }

    #[test]
    fn the_errors_say_how_the_loss_changes() {
        const STEP: f32 = 1e-3;
        let settings = LearningSettings { clip: 0.9, entropy: 0.1, ..LearningSettings::default() };
        let mut random = fastrand::Rng::with_seed(3);
        let mut outputs: Vec<f32> = (0..=LOGITS).map(|_| random.f32() - 0.5).collect();
        let (choice, about) = ([1, 2, 0, 1, 0, 1, 5], (0.7, 0.3));
        let mut errors = vec![0.0; LOGITS + 1];
        write_the_errors(&outputs, (choice, -8.0), about, &settings, &mut errors);
        for place in 0..=LOGITS {
            let before = outputs[place];
            outputs[place] = before + STEP;
            let more = loss(&outputs, choice, about, &settings);
            outputs[place] = before - STEP;
            let less = loss(&outputs, choice, about, &settings);
            outputs[place] = before;
            let measured = (more - less) / f64::from(2.0 * STEP);
            assert!((measured - f64::from(errors[place])).abs() < 5e-3, "{place}: {measured} and {}", errors[place]);
        }
    }

    #[test]
    fn it_learns_which_button_to_press_for_what_it_sees() {
        let shape = Shape { inputs: 4, hidden: [16, 16], outputs: LOGITS + 1 };
        let mut random = fastrand::Rng::with_seed(9);
        let mut learner = Learner::new(Network::new(shape, &mut random));
        let settings = LearningSettings { rate: 3e-3, batch: 256, ..LearningSettings::default() };
        let mut at = Activations::of(shape);
        let mut share_of_right_ones = 0.0;
        for _ in 0..60 {
            let mut samples = Samples::default();
            let mut right = 0;
            for _ in 0..512 {
                let seen = random.usize(..2);
                let mut features = [0.0; 4];
                features[seen] = 1.0;
                let mut own = Samples::default();
                own.push(&features, Choice::default(), 0.0, 0.0);
                learner.network.forward(own.input(0), &mut at);
                let (choice, log_share) = draw(&at.outputs[..LOGITS], &mut random);
                let is_right = usize::from(choice.0[2]) == seen;
                right += usize::from(is_right);
                let worth = at.outputs[LOGITS];
                let place = samples.push(&features, choice, log_share, worth);
                samples.advantages[place] = f32::from(u8::from(is_right)) - worth;
            }
            share_of_right_ones = right as f32 / 512.0;
            learner.learn(&[&samples], &settings, 3, &mut random);
        }
        assert!(share_of_right_ones > 0.95, "{share_of_right_ones}");
    }
}
