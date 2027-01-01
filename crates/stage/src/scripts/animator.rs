use sf_maps::animation::{AnimationEvent, Animator as Own, Clip, Moves, Stretch, Switch, Track, Transition};
use sf_maps::{Call, NodeId};
use sf_physics::blend::{blended, blended_rotation};
use sf_physics::math::{Vec3, vec3};
use sf_physics::unity::{Local, from_animated_degrees, stored_rotation};

use super::Script;
use crate::local;
use crate::moment::Moment;

#[derive(Clone, Copy)]
struct Playing {
    state: usize,
    rounds: f32,
}

#[derive(Clone, Copy)]
struct Fade {
    to: Playing,
    share: f32,
    seconds: f32,
}

#[derive(Clone, Copy)]
struct AnimationType {
    node: usize,
    moves: Moves,
    usual: Local,
}

#[derive(Clone, Copy)]
struct Switched {
    node: usize,
    is_usually_on: bool,
}

#[derive(Clone)]
pub struct Animator {
    own: Own,
    flag: bool,
    now: Playing,
    fade: Option<Fade>,
    animated: Vec<AnimationType>,
    switched: Vec<Switched>,
}

fn value(stretches: &[Stretch], at: f32) -> f32 {
    let now = stretches.iter().rev().find(|stretch| stretch.from <= at).or(stretches.first());
    now.map_or(0.0, |Stretch { from, cubic: [a, b, c, d] }| {
        let passed = at - from;
        ((a * passed + b) * passed + c) * passed + d
    })
}

fn share_beyond(exit_time: f32, before: f32, now: f32) -> Option<f32> {
    if exit_time > 1.0 {
        return (before < exit_time && exit_time <= now).then_some(now - exit_time);
    }
    let is_passed = |round: &f32| before - round < exit_time && exit_time <= now - round;
    [before.trunc(), now.trunc()].into_iter().find(is_passed).map(|round| now - round - exit_time)
}

impl Animator {
    pub fn new(own: &Own, moment: &mut Moment) -> Self {
        let mut animated: Vec<AnimationType> = Vec::new();
        for track in own.states.iter().flat_map(|state| &state.clip.tracks) {
            let (node, moves) = (track.node as usize, track.moves);
            if !animated.iter().any(|other| (other.node, other.moves) == (node, moves)) {
                animated.push(AnimationType { node, moves, usual: local(&moment.tree.nodes[node]) });
            }
        }
        let is_usually_on = |node: usize| moment.tree.nodes[node].active;
        let switched = own.switched_nodes().into_iter().map(|node| node as usize);
        let switched = switched.map(|node| Switched { node, is_usually_on: is_usually_on(node) }).collect();
        let now = Playing { state: own.starts_in, rounds: 0.0 };
        let animator = Self { own: own.clone(), flag: own.flag, now, fade: None, animated, switched };
        animator.show(moment);
        animator
    }

    fn clip(&self, state: usize) -> &Clip {
        &self.own.states[state].clip
    }

    fn begin(&self, Transition { to, needs_flag, exit_time, seconds }: &Transition, before: f32) -> Option<Fade> {
        if needs_flag.is_some_and(|flag| flag != self.flag) {
            return None;
        }
        let beyond = exit_time.map_or(Some(0.0), |exit_time| share_beyond(exit_time, before, self.now.rounds))?;
        let passed = self.clip(self.now.state).seconds * beyond;
        let to = Playing { state: *to, rounds: passed / self.clip(*to).seconds };
        Some(Fade { to, share: if *seconds == 0.0 { 1.0 } else { passed / seconds }, seconds: *seconds })
    }

    fn step(&mut self, seconds: f32) {
        let before = self.now.rounds;
        self.now.rounds += seconds / self.clip(self.now.state).seconds;
        self.fade = if let Some(Fade { to, share, seconds: lasts }) = self.fade {
            let rounds = to.rounds + seconds / self.clip(to.state).seconds;
            Some(Fade { to: Playing { rounds, ..to }, share: share + seconds / lasts, seconds: lasts })
        } else {
            self.own.states[self.now.state].transitions.iter().find_map(|next| self.begin(next, before))
        };
        if let Some(over) = self.fade.take_if(|fade| fade.share >= 1.0) {
            self.now = over.to;
        }
    }

    fn sample(&self, Playing { state, rounds }: Playing, animated: &AnimationType) -> Option<Vec3> {
        let clip = self.clip(state);
        let at = rounds.fract() * clip.seconds;
        let is_own = |track: &&Track| (track.node as usize, track.moves) == (animated.node, animated.moves);
        let [x, y, z] = &clip.tracks.iter().find(is_own)?.axes;
        Some(vec3(value(x, at), value(y, at), value(z, at)))
    }

    fn show(&self, moment: &mut Moment) {
        let playing = match self.fade {
            Some(Fade { to, share, .. }) if share > 0.0 => [Some((self.now, 1.0 - share)), Some((to, share))],
            _ => [Some((self.now, 1.0)), None],
        };
        for animated in &self.animated {
            let AnimationType { node, moves, usual } = *animated;
            let sampled = |(playing, weight)| Some((self.sample(playing, animated)?, weight));
            let parts = playing.map(|part| part.and_then(sampled));
            let turned = |(degrees, weight)| (from_animated_degrees(degrees), weight);
            let now = local(&moment.tree.nodes[node]);
            let to = match moves {
                Moves::Position => Local { position: blended(parts, usual.position), ..now },
                Moves::Scale => Local { scale: blended(parts, usual.scale), ..now },
                Moves::Degrees => {
                    let rotation = blended_rotation(parts.map(|part| part.map(turned)), usual.rotation);
                    Local { rotation: stored_rotation(rotation), ..now }
                }
            };
            moment.write_to(node, to);
        }
        self.switch(moment);
    }

    fn fire_animation_events(&self, moment: &mut Moment, before: Playing) {
        if before.state != self.now.state {
            return;
        }
        let node = moment.node as NodeId;
        for event in passed(self.clip(self.now.state), before.rounds, self.now.rounds) {
            moment.asked.push(Call { node, action: event.action });
        }
    }

    fn switch(&self, moment: &mut Moment) {
        let Clip { seconds, switches, swaps, .. } = self.clip(self.now.state);
        let at = self.now.rounds.fract() * seconds;
        for swap in swaps {
            moment.look_of(swap.node as usize).sprite = Some(value(&swap.sprite, at) as usize);
        }
        for Switched { node, is_usually_on } in &self.switched {
            let own = switches.iter().find(|switch: &&Switch| switch.node as usize == *node);
            let is_on = own.map_or(*is_usually_on, |switch| value(&switch.is_on, at) != 0.0);
            if is_on != moment.tree.nodes[*node].active {
                moment.set_active(*node, is_on);
            }
        }
    }
}

fn passed(clip: &Clip, before: f32, now: f32) -> impl Iterator<Item = &AnimationEvent> {
    let [before, now] = [before, now].map(|rounds| rounds * clip.seconds);
    clip.events.iter().filter(move |event| before < event.time && event.time <= now)
}

impl Script for Animator {
    fn on_enable(&mut self, _: &mut Moment) {
        (self.flag, self.fade) = (self.own.flag, None);
        self.now = Playing { state: self.own.starts_in, rounds: 0.0 };
    }

    fn set_flag(&mut self, is_on: bool) {
        self.flag = is_on;
    }

    fn play_clips(&mut self, moment: &mut Moment) {
        let before = self.now;
        self.step(moment.seconds);
        self.show(moment);
        self.fire_animation_events(moment, before);
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::CallAction;
    use sf_maps::animation::{AnimationEvent, Clip, Stretch};

    use super::{passed, share_beyond, value};

    #[test]
    fn a_curve_counts_from_the_start_of_its_stretch() {
        let first = Stretch { from: f32::MIN, cubic: [0.0, 0.0, 0.0, 7.0] };
        let rising = Stretch { from: 1.0, cubic: [1.0, 2.0, 3.0, 4.0] };
        assert_eq!([0.5, 1.0, 3.0].map(|at| value(&[first, rising], at)), [7.0, 4.0, 26.0]);
    }

    #[test]
    fn an_event_of_a_clip_comes_when_the_rounds_say_so_and_not_the_seconds() {
        const FRAME: f32 = 1.0 / 60.0;
        let event = AnimationEvent { time: 0.4, action: CallAction::PlayAnimation };
        let clip = Clip { seconds: 0.983_333_4, events: vec![event], ..Clip::default() };
        let mut rounds = 0.0;
        let frames = (1..60).filter(|_| {
            let before = rounds;
            rounds += FRAME / clip.seconds;
            passed(&clip, before, rounds).next().is_some()
        });
        assert_eq!(frames.collect::<Vec<_>>(), [25], "24 frames add up to more than 0.4 seconds, but not in rounds");
    }

    #[test]
    fn an_exit_is_passed_once_in_every_round() {
        let steps = [(0.5, 0.7), (0.7, 0.8), (0.8, 1.2), (1.7, 2.8), (0.8, 1.75)];
        let beyond = steps.map(|(before, now)| share_beyond(0.75, before, now));
        assert_eq!(beyond, [None, Some(0.8 - 0.75), None, Some(2.8 - 1.0 - 0.75), Some(0.0)]);
    }
}
