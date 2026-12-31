use sf_physics::math::{Quat, Vec3};
use sf_stage::{PhysicsAnimation, PlayMoveAnimations, Played, Surroundings};

use crate::code_animation::curve;
use crate::dice::Dice;
use crate::level_selection::start;
use crate::physics_animation::tell;
use crate::{Answers, compare, list, yes};

const AROUND: Surroundings = Surroundings { place: Vec3::ZERO, rotation: Quat::IDENTITY, target: None };

struct Things {
    pushes: Vec<PhysicsAnimation>,
    can_play: Vec<bool>,
    is_playing: Vec<bool>,
    state1: Vec<bool>,
}

impl Things {
    fn of_chance(dice: &mut Dice) -> Self {
        let count = |dice: &mut Dice| dice.some(0, 2, |_, _| ()).len();
        let pushes = count(dice);
        let pushes = (0..pushes).map(|_| PhysicsAnimation::new(curve(dice), 0.01, 0.0)).collect();
        let can_play = vec![false; count(dice)];
        let is_playing = vec![false; count(dice)];
        for _ in &is_playing {
            curve(dice);
        }
        Self { pushes, can_play, is_playing, state1: vec![true; count(dice)] }
    }

    fn play(&mut self, answers: &mut Answers, played: Played) {
        match played {
            Played::PhysicsAnimation(index) => {
                self.pushes[index].play(&AROUND);
                tell(answers, &mut self.pushes[index]);
            }
            Played::MoveAlongPathUsingForce(index) => self.can_play[index] = true,
            Played::CodeAnimation(index) => self.is_playing[index] = true,
            Played::CodeStateAnimation(index) => self.state1[index] = !self.state1[index],
        }
    }

    fn tell(&self, answers: &mut Answers) {
        let all = |own: &[bool]| list(own.iter().map(|own| yes(*own)));
        let done: Vec<bool> = self.pushes.iter().map(PhysicsAnimation::is_done).collect();
        answers.say(format_args!("{} {}", all(&done), all(&self.can_play)));
        answers.say(format_args!("{} {}", all(&self.is_playing), all(&self.state1)));
    }
}

#[test]
fn everything_below_an_object_is_played_in_turn_as_in_the_game() {
    compare("PlayMoveAnimations", |dice, answers| {
        start(dice);
        let delay = dice.of(&[0.0, 0.05, 0.2]);
        let mut things = Things::of_chance(dice);
        let kinds = [things.pushes.len(), things.can_play.len(), things.is_playing.len(), things.state1.len()];
        let mut own = PlayMoveAnimations::start(delay, kinds);
        for _ in 0..30 {
            let seconds = dice.of(&[1.0, 2.0, 3.0]) / 64.0;
            own.begin_a_frame(seconds);
            for push in &mut things.pushes {
                push.begin_a_frame(seconds);
            }
            if dice.one_in(9)
                && let Some(played) = own.go()
            {
                things.play(answers, played);
            }
            if dice.one_in(9) {
                for stopped in own.stop() {
                    things.pushes[stopped].stop();
                }
            }
            for push in &mut things.pushes {
                push.go_on(&AROUND);
                tell(answers, push);
            }
            for played in own.go_on() {
                things.play(answers, played);
            }
            things.tell(answers);
        }
    });
}
