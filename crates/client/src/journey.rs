use glam::Vec3;
use sf_maps::draw::Travel;
use sf_maps::{Animated, StateCurve, evaluate};

pub const NEW_MAP_COMES_AFTER: f32 = 1.1;
const OLD_MAP_GOES_AFTER: f32 = 1.0;
const SHRINKS_FOR: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Underway {
    pub map: Option<Vec3>,
    pub players: f32,
    pub size_of_things: f32,
}

pub struct Journey {
    travel: Travel,
}

impl Journey {
    pub fn new(travel: Travel) -> Self {
        Self { travel }
    }

    fn slid(&self, curve: &StateCurve, since: f32) -> Vec3 {
        let value = evaluate(&curve.curve, (since / curve.duration).min(1.0)) * curve.multiplier;
        let from = self.travel.starts_at;
        let along = |axis: usize| if self.travel.map.axes[axis] { value + from[axis] } else { from[axis] };
        debug_assert_eq!(self.travel.map.animates, Animated::Position);
        Vec3::new(along(0), along(1), along(2))
    }

    pub fn after(&self, since: f32, leaves_a_level: bool) -> Underway {
        let is_new = since >= NEW_MAP_COMES_AFTER;
        let map = if is_new {
            Some(self.slid(&self.travel.map.second, since - NEW_MAP_COMES_AFTER))
        } else {
            (leaves_a_level && since < OLD_MAP_GOES_AFTER).then(|| self.slid(&self.travel.map.first, since))
        };
        let players = evaluate(&self.travel.players, (since / self.travel.players_seconds).min(1.0));
        Underway { map, players, size_of_things: (1.0 - since / SHRINKS_FOR).max(0.0) }
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;
    use sf_maps::draw::Travel;
    use sf_maps::{Animated, Curve, Key, StateAnimation, StateCurve};

    use super::Journey;

    fn line(from: f32, to: f32) -> Curve {
        let slope = to - from;
        let key = |time: f32, value: f32| Key { time, value, slope_in: slope, slope_out: slope };
        Curve { keys: vec![key(0.0, from), key(1.0, to)] }
    }

    #[test]
    fn the_old_map_leaves_to_the_right_and_the_new_one_comes_from_there() {
        let state = |from: f32, to: f32| StateCurve { curve: line(from, to), duration: 1.0, multiplier: 40.0 };
        let map = StateAnimation {
            animates: Animated::Position,
            starts_in_first: true,
            rect_scale: false,
            scale_with_time_scale: true,
            dont_play_for: 0.0,
            axes: [false, false, true],
            first: state(1.0, 0.0),
            second: state(0.0, 1.0),
        };
        let travel = Travel { map, starts_at: [0.0, 0.0, -40.0], players: line(0.0, 1.0), players_seconds: 2.0 };
        let journey = Journey::new(travel);
        let map = |since: f32| journey.after(since, true).map;
        assert_eq!((map(0.0), map(0.5), map(1.05)), (Some(Vec3::ZERO), Some(Vec3::NEG_Z * 20.0), None));
        assert_eq!((map(1.1), map(3.0)), (Some(Vec3::NEG_Z * 40.0), Some(Vec3::ZERO)));
        assert_eq!(journey.after(0.0, false).map, None);
        let halfway = journey.after(1.0, true);
        assert_eq!((halfway.players, halfway.size_of_things), (0.5, 0.0));
    }
}
