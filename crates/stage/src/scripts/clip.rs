use sf_maps::animation::{Clip, Moves, Stretch};
use sf_physics::math::vec3;
use sf_physics::unity::{Local, from_animated_degrees};

use super::Script;
use crate::level::Moment;
use crate::local;

#[derive(Clone)]
pub struct Player {
    clip: Clip,
    rounds: f32,
}

fn value(stretches: &[Stretch], at: f32) -> f32 {
    let now = stretches.iter().rev().find(|stretch| stretch.from <= at).or(stretches.first());
    now.map_or(0.0, |Stretch { from, cubic: [a, b, c, d] }| {
        let passed = at - from;
        ((a * passed + b) * passed + c) * passed + d
    })
}

impl Player {
    pub fn new(clip: &Clip, moment: &mut Moment) -> Self {
        let player = Self { clip: clip.clone(), rounds: 0.0 };
        player.show(moment);
        player
    }

    fn show(&self, moment: &mut Moment) {
        let at = self.rounds.fract() * self.clip.seconds;
        for track in &self.clip.tracks {
            let node = track.node as usize;
            let [x, y, z] = [0, 1, 2].map(|axis: usize| value(&track.axes[axis], at));
            let (now, to) = (local(&moment.tree.nodes[node]), vec3(x, y, z));
            moment.write_to(
                node,
                match track.moves {
                    Moves::Position => Local { position: to, ..now },
                    Moves::Degrees => Local { rotation: from_animated_degrees(to), ..now },
                    Moves::Scale => Local { scale: to, ..now },
                },
            );
        }
    }
}

impl Script for Player {
    fn on_enable(&mut self, _: &mut Moment) {
        self.rounds = 0.0;
    }

    fn play_clips(&mut self, moment: &mut Moment) {
        self.rounds += moment.seconds / self.clip.seconds;
        self.show(moment);
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::animation::Stretch;

    use super::value;

    #[test]
    fn a_curve_counts_from_the_start_of_its_stretch() {
        let first = Stretch { from: f32::MIN, cubic: [0.0, 0.0, 0.0, 7.0] };
        let rising = Stretch { from: 1.0, cubic: [1.0, 2.0, 3.0, 4.0] };
        assert_eq!([0.5, 1.0, 3.0].map(|at| value(&[first, rising], at)), [7.0, 4.0, 26.0]);
    }
}
