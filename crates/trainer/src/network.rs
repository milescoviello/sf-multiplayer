use serde::{Deserialize, Serialize};

const LANES: usize = 16;

#[derive(Clone, Copy, Debug, Default)]
pub struct Sparse<'a> {
    pub columns: &'a [u16],
    pub values: &'a [f32],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shape {
    pub inputs: usize,
    pub hidden: [usize; 2],
    pub outputs: usize,
}

impl Shape {
    fn layers(self) -> [[usize; 2]; 3] {
        let [first, second] = self.hidden;
        [[self.inputs, first], [first, second], [second, self.outputs]]
    }

    fn starts(self) -> [usize; 3] {
        let [first, second, _] = self.layers().map(|[from, to]| (from + 1) * to);
        [0, first, first + second]
    }

    pub fn count_of_weights(self) -> usize {
        self.layers().iter().map(|[from, to]| (from + 1) * to).sum()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Network {
    pub shape: Shape,
    pub weights: Vec<f32>,
}

#[derive(Clone, Debug, Default)]
pub struct Activations {
    first: Vec<f32>,
    second: Vec<f32>,
    pub outputs: Vec<f32>,
    errors: [Vec<f32>; 2],
}

impl Activations {
    pub fn of(shape: Shape) -> Self {
        let [first, second] = shape.hidden;
        let zeros = |count| vec![0.0; count];
        Self {
            first: zeros(first),
            second: zeros(second),
            outputs: zeros(shape.outputs),
            errors: [zeros(first), zeros(second)],
        }
    }
}

fn add_scaled(to: &mut [f32], from: &[f32], factor: f32) {
    for (to, from) in to.iter_mut().zip(from) {
        *to += from * factor;
    }
}

fn dot(one: &[f32], other: &[f32]) -> f32 {
    let (ones, others) = (one.as_chunks::<LANES>(), other.as_chunks::<LANES>());
    let mut sums = [0.0; LANES];
    for (one, other) in ones.0.iter().zip(others.0) {
        for lane in 0..LANES {
            sums[lane] += one[lane] * other[lane];
        }
    }
    let rest: f32 = ones.1.iter().zip(others.1).map(|(one, other)| one * other).sum();
    sums.iter().sum::<f32>() + rest
}

fn rectify(values: &mut [f32]) {
    for value in values {
        *value = value.max(0.0);
    }
}

impl Network {
    pub fn new(shape: Shape, random: &mut fastrand::Rng) -> Self {
        const FIRST_OUTPUTS_ARE_THE_SAME_FOR_ALL: f32 = 0.01;
        let mut weights = vec![0.0; shape.count_of_weights()];
        let scales = [1.0, 1.0, FIRST_OUTPUTS_ARE_THE_SAME_FOR_ALL];
        for ((start, [from, to]), scale) in shape.starts().into_iter().zip(shape.layers()).zip(scales) {
            const ACTIVE_INPUTS: f32 = 128.0;
            let spread = scale * (2.0 / (from as f32).min(ACTIVE_INPUTS)).sqrt();
            for weight in &mut weights[start..start + from * to] {
                *weight = spread * normal(random);
            }
        }
        Self { shape, weights }
    }

    pub fn move_toward(&mut self, other: &Self, share: f32) {
        for (own, other) in self.weights.iter_mut().zip(&other.weights) {
            *own += (other - *own) * share;
        }
    }

    pub fn forward(&self, input: Sparse, into: &mut Activations) {
        let Self { shape, weights } = self;
        let ([to_first, to_second, to_outputs], [[inputs, first], [_, second], [_, outputs]]) =
            (shape.starts(), shape.layers());
        into.first.copy_from_slice(&weights[to_first + inputs * first..][..first]);
        for (column, value) in input.columns.iter().zip(input.values) {
            add_scaled(&mut into.first, &weights[to_first + usize::from(*column) * first..][..first], *value);
        }
        rectify(&mut into.first);
        into.second.copy_from_slice(&weights[to_second + first * second..][..second]);
        for (row, value) in into.first.iter().enumerate().filter(|(_, value)| **value > 0.0) {
            add_scaled(&mut into.second, &weights[to_second + row * second..][..second], *value);
        }
        rectify(&mut into.second);
        into.outputs.copy_from_slice(&weights[to_outputs + second * outputs..][..outputs]);
        for (row, value) in into.second.iter().enumerate().filter(|(_, value)| **value > 0.0) {
            add_scaled(&mut into.outputs, &weights[to_outputs + row * outputs..][..outputs], *value);
        }
    }

    pub fn add_the_gradient(&self, input: Sparse, at: &mut Activations, errors: &[f32], gradient: &mut [f32]) {
        let Self { shape, weights } = self;
        let ([to_first, to_second, to_outputs], [[inputs, first], [_, second], [_, outputs]]) =
            (shape.starts(), shape.layers());
        let [first_errors, second_errors] = &mut at.errors;
        add_scaled(&mut gradient[to_outputs + second * outputs..][..outputs], errors, 1.0);
        for (row, value) in at.second.iter().enumerate() {
            second_errors[row] = 0.0;
            if *value > 0.0 {
                let place = to_outputs + row * outputs;
                second_errors[row] = dot(&weights[place..][..outputs], errors);
                add_scaled(&mut gradient[place..][..outputs], errors, *value);
            }
        }
        add_scaled(&mut gradient[to_second + first * second..][..second], second_errors, 1.0);
        for (row, value) in at.first.iter().enumerate() {
            first_errors[row] = 0.0;
            if *value > 0.0 {
                let place = to_second + row * second;
                first_errors[row] = dot(&weights[place..][..second], second_errors);
                add_scaled(&mut gradient[place..][..second], second_errors, *value);
            }
        }
        add_scaled(&mut gradient[to_first + inputs * first..][..first], first_errors, 1.0);
        for (column, value) in input.columns.iter().zip(input.values) {
            add_scaled(&mut gradient[to_first + usize::from(*column) * first..][..first], first_errors, *value);
        }
    }
}

fn normal(random: &mut fastrand::Rng) -> f32 {
    let length = (-2.0 * (1.0 - random.f32()).ln()).sqrt();
    length * (std::f32::consts::TAU * random.f32()).cos()
}

#[cfg(test)]
mod tests {
    use super::{Activations, Network, Shape, Sparse};

    const SHAPE: Shape = Shape { inputs: 20, hidden: [18, 17], outputs: 5 };

    fn loss(network: &Network, input: Sparse, wanted: &[f32]) -> f64 {
        let mut at = Activations::of(SHAPE);
        network.forward(input, &mut at);
        at.outputs.iter().zip(wanted).map(|(out, wanted)| f64::from(out * wanted)).sum()
    }

    #[test]
    fn the_gradient_says_how_the_outputs_change() {
        const STEP: f32 = 1e-2;
        let mut random = fastrand::Rng::with_seed(7);
        let mut network = Network::new(SHAPE, &mut random);
        network.weights.iter_mut().for_each(|weight| *weight += 0.1 * (random.f32() - 0.5));
        let (columns, values) = ([0, 3, 4, 19], [0.5, -1.0, 2.0, 0.25]);
        let input = Sparse { columns: &columns, values: &values };
        let errors = [1.0, -0.5, 0.25, 2.0, -1.0];
        let mut at = Activations::of(SHAPE);
        network.forward(input, &mut at);
        let mut gradient = vec![0.0; SHAPE.count_of_weights()];
        network.add_the_gradient(input, &mut at, &errors, &mut gradient);
        for place in (0..gradient.len()).step_by(7) {
            let before = network.weights[place];
            network.weights[place] = before + STEP;
            let more = loss(&network, input, &errors);
            network.weights[place] = before - STEP;
            let less = loss(&network, input, &errors);
            network.weights[place] = before;
            let measured = (more - less) / f64::from(2.0 * STEP);
            assert!(
                (measured - f64::from(gradient[place])).abs() < 0.02,
                "{place}: {measured} and {}",
                gradient[place]
            );
        }
    }
}
