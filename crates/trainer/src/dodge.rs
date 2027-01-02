use sf_game::Game;
use sf_physics::math::{Vec3, vec3};

use crate::actions::Choice;
use crate::aim::STRAIGHT_UP;
use crate::instinct::{LEFT, RIGHT, ahead};
use crate::outcome::fighter_in;
use crate::view::{RAYS_AROUND, Solid, View, hip};

const ACROSS: usize = 0;
const JUMPS: usize = 2;
const PUNCHES: usize = 3;
const BLOCKS: usize = 5;
const TARGET: usize = 6;
const LOOKS_AHEAD_SECONDS: f32 = 0.65;

struct Runner {
    at: Vec3,
    velocity: Vec3,
    floor: f32,
    can_jump: bool,
}

impl Runner {
    fn of(game: &Game, view: &View, seat: usize) -> Self {
        const HIP_ABOVE_GROUND: f32 = 1.2;
        const JUST_LEFT_THE_GROUND: f32 = 0.2;
        const BETWEEN_JUMPS: f32 = 0.3;
        let (at, velocity) = hip(game, seat);
        let info = &fighter_in(game, seat).info;
        let down = view.rays[seat][RAYS_AROUND / 2].distance;
        let can_jump = info.since_grounded < JUST_LEFT_THE_GROUND && info.since_jumped > BETWEEN_JUMPS;
        Self { at, velocity, floor: at.y - (down - HIP_ABOVE_GROUND).max(0.0), can_jump }
    }

    // A run reaches 8.4, a jump goes 2.9 high and is back after 0.8 seconds.
    fn seconds_until_harm(&self, dangers: &[&Solid], [across, jumps]: [u8; 2]) -> f32 {
        const STEP: f32 = 0.05;
        const RUNS: f32 = 8.5;
        const SPEEDS_UP: f32 = 50.0;
        const LEAPS: f32 = 15.0;
        const FALLS: f32 = 38.0;
        let wanted = [0.0, RUNS, -RUNS][usize::from(across)];
        let (mut at, Vec3 { y: mut up, z: mut along, .. }) = (self.at, self.velocity);
        if jumps == 1 && self.can_jump {
            up = LEAPS;
        }
        let mut seconds = 0.0;
        while seconds < LOOKS_AHEAD_SECONDS {
            seconds += STEP;
            along += (wanted - along).clamp(-SPEEDS_UP * STEP, SPEEDS_UP * STEP);
            up -= FALLS * STEP;
            at = vec3(0.0, (at.y + up * STEP).max(self.floor), at.z + along * STEP);
            if dangers.iter().any(|danger| hurts(danger, at, seconds)) {
                return seconds;
            }
        }
        f32::INFINITY
    }
}

fn hurts(danger: &Solid, body: Vec3, seconds: f32) -> bool {
    const FROM_THE_FEET_TO_THE_HEAD: [f32; 3] = [-0.9, 0.0, 0.8];
    const TOO_CLOSE: f32 = 0.8;
    FROM_THE_FEET_TO_THE_HEAD.into_iter().any(|up| {
        let part = body + vec3(0.0, up, 0.0);
        let way = danger.velocity_at(danger.nearest_to(part)) * seconds;
        (danger.nearest_to(part - way) + way - part).magnitude() < TOO_CLOSE
    })
}

fn dangers_around(view: &View, seat: usize, at: Vec3) -> impl Iterator<Item = &Solid> {
    const DEEPEST_FALL: f32 = 8.0;
    // Whoever lets go in the middle of a leap over a pit of spikes lands in it: 91 of 107 fights on one map.
    let below = view.rays[seat][RAYS_AROUND / 2];
    let lands_safely = !below.is_deadly && below.distance < DEEPEST_FALL;
    view.dangers.iter().filter(move |danger| danger.is_on && (lands_safely || danger.moves()) && is_near(danger, at))
}

fn is_near(danger: &Solid, at: Vec3) -> bool {
    const NEAR: f32 = 8.0;
    (danger.nearest_to(at) - at).magnitude() < NEAR
}

// The network ran on into lasers before which the instinct had stopped: its rays do not show them. As a rule it cannot break, on
// five maps with lasers 91.2 instead of 86.9 % of 1,194 fights are won. Spikes that stand still it sees, and the rule overrated
// them: on a map full of them 45 instead of 13 of 90 fights between equal bots never ended.
pub fn ways_that_hurt(game: &Game, view: &View, seat: usize) -> [bool; 3] {
    let runner = Runner::of(game, view, seat);
    let dangers = dangers_around(view, seat, runner.at).filter(|danger| danger.is_a_beam || danger.moves());
    let dangers: Vec<&Solid> = dangers.collect();
    if dangers.is_empty() {
        return [false; 3];
    }
    let hurts = [0, LEFT, RIGHT].map(|across| [0, 1].map(|jumps| runner.seconds_until_harm(&dangers, [across, jumps])));
    let hurts = hurts.map(|[running, jumping]| running.max(jumping) <= LOOKS_AHEAD_SECONDS);
    if hurts.contains(&false) { hurts } else { [false; 3] }
}

pub fn dodge(game: &Game, view: &View, seat: usize, Choice(mut acts): Choice) -> Choice {
    let runner = Runner::of(game, view, seat);
    let thrown = view.thrown.iter().filter(|thrown| is_near(thrown, runner.at));
    let dangers: Vec<&Solid> = dangers_around(view, seat, runner.at).chain(thrown).collect();
    let wish = [acts[ACROSS], acts[JUMPS]];
    let harm = |way: [u8; 2]| runner.seconds_until_harm(&dangers, way);
    if dangers.is_empty() || harm(wish) > LOOKS_AHEAD_SECONDS {
        return Choice(acts);
    }
    let back = if wish[0] == LEFT { RIGHT } else { LEFT };
    let ways = [[wish[0], 1 - wish[1]], [0, 0], [back, 0], [back, 1], [0, 1], [3 - back, 0], [3 - back, 1]];
    let leads_into_a_pit = |across: u8| across != 0 && across != wish[0] && ahead(&view.rays[seat], across).0;
    let mut best = (harm(wish), wish);
    for way in ways.into_iter().filter(|[across, _]| !leads_into_a_pit(*across)) {
        let seconds = harm(way);
        if seconds > best.0 {
            best = (seconds, way);
        }
    }
    if best.1 != wish {
        [acts[ACROSS], acts[JUMPS]] = best.1;
        acts[PUNCHES] = 0;
        if usize::from(acts[TARGET]) == STRAIGHT_UP {
            acts[BLOCKS] = 0;
        }
    }
    Choice(acts)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use sf_game::Game;
    use sf_game::invented::files;
    use sf_physics::Form;
    use sf_physics::math::{Quat, Transform, Vec3, vec3};

    use super::{dodge, ways_that_hurt};
    use crate::actions::Choice;
    use crate::instinct::LEFT;
    use crate::starts::Starts;
    use crate::view::{RAYS_AROUND, Solid, View, hip};

    fn a_fight() -> (Game, View) {
        let random = &mut fastrand::Rng::with_seed(3);
        let starts = Starts::new(&Arc::new(files()), &[(2, 1)], 1, random).expect("starts");
        let mut game = starts.choose(2, random).expect("a fight");
        let view = View::of(&mut game);
        (game, view)
    }

    fn beam(at: Vec3, was_at: Option<Vec3>) -> Solid {
        const SECONDS: f32 = 0.1;
        let place = |position: Vec3| Transform { position, rotation: Quat::IDENTITY };
        Solid {
            form: Form::Box { half: vec3(0.1, 4.0, 0.1) },
            place: place(at),
            velocity: Vec3::ZERO,
            is_on: true,
            is_a_beam: true,
            was_at: was_at.map(|before| (place(before), SECONDS)),
        }
    }

    #[test]
    fn a_runner_does_not_run_into_a_beam_and_runs_on_when_it_is_off() {
        let (game, mut view) = a_fight();
        let runs = Choice([LEFT, 0, 0, 1, 0, 0, 0, 0]);
        view.dangers = vec![beam(hip(&game, 0).0 + vec3(0.0, 0.0, 2.5), None)];
        let Choice(acts) = dodge(&game, &view, 0, runs);
        assert!(acts[0] != LEFT && acts[3] == 0, "{acts:?}");
        view.dangers[0].is_on = false;
        assert_eq!(dodge(&game, &view, 0, runs), runs);
    }

    #[test]
    fn a_way_into_a_beam_hurts_and_when_all_do_none_is_forbidden() {
        let (game, mut view) = a_fight();
        let from = hip(&game, 0).0;
        assert_eq!(ways_that_hurt(&game, &view, 0), [false; 3]);
        view.dangers = vec![beam(from + vec3(0.0, 0.0, 2.5), None)];
        assert_eq!(ways_that_hurt(&game, &view, 0), [false, true, false]);
        view.dangers[0].is_a_beam = false;
        assert_eq!(ways_that_hurt(&game, &view, 0), [false; 3], "spikes that stand still are in the rays");
        view.dangers = vec![beam(from, None)];
        assert_eq!(ways_that_hurt(&game, &view, 0), [false; 3]);
    }

    #[test]
    fn a_beam_that_goes_off_for_a_moment_still_counts_and_one_that_was_never_on_does_not() {
        let (game, mut view) = a_fight();
        view.dangers = vec![beam(hip(&game, 0).0 + vec3(0.0, 0.0, 2.5), None); 2];
        view.dangers[1].is_on = false;
        let mut later = view.clone();
        later.dangers[0].is_on = false;
        later.follow(&view, 0.03);
        assert_eq!([later.dangers[0].is_on, later.dangers[1].is_on], [true, false]);
    }

    #[test]
    fn whoever_stands_goes_out_of_the_way_of_a_beam_that_sweeps_but_not_of_one_that_stands() {
        let (game, mut view) = a_fight();
        let from = hip(&game, 0).0;
        let (stands, near) = (Choice::default(), from + vec3(0.0, 0.0, -2.0));
        view.dangers = vec![beam(near, None)];
        assert_eq!(dodge(&game, &view, 0, stands), stands);
        view.dangers = vec![beam(near, Some(near + vec3(0.0, 0.0, -0.6)))];
        assert_eq!(view.dangers[0].velocity_at(near).z.round() as i32, 6);
        let Choice(acts) = dodge(&game, &view, 0, stands);
        assert!(acts[0] == LEFT, "it comes from the right: {acts:?}");
    }

    #[test]
    fn a_leap_over_spikes_goes_on() {
        let (game, mut view) = a_fight();
        let leaps = Choice([LEFT, 0, 1, 1, 0, 1, 5, 0]);
        view.dangers = vec![beam(hip(&game, 0).0 + vec3(0.0, 0.0, 1.5), None)];
        assert_ne!(dodge(&game, &view, 0, leaps), leaps);
        view.rays[0][RAYS_AROUND / 2].is_deadly = true;
        assert_eq!(dodge(&game, &view, 0, leaps), leaps);
    }
}
