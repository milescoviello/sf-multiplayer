use std::collections::HashMap;

use glam::{Mat3, Quat, Vec3};
use sf_physics::casts::{ball_against, direction, overlap};
use sf_physics::math::{self, Transform};
use sf_physics::{Form, Scene, ShapeId};

#[derive(Clone)]
struct Obstacle {
    form: Form,
    place: Transform,
    layer: u8,
    bounds: [Vec3; 2],
    wakes_as: Option<usize>,
}

/// Particles ask for what is in their way beside the physics, so whether they are drawn never changes a fight.
#[derive(Default)]
pub struct Obstacles {
    all: Vec<Obstacle>,
}

#[derive(Clone, Copy)]
pub struct Ball {
    pub radius: f32,
    pub layers: u32,
    pub notices_what_it_is_in: bool,
}

#[derive(Debug)]
pub struct Met {
    pub at: Vec3,
    pub facing: Vec3,
}

fn given(place: Vec3) -> math::Vec3 {
    math::Vec3::from_array(place.to_array())
}

fn taken(place: math::Vec3) -> Vec3 {
    place.to_array().into()
}

fn bounds(form: &Form, place: &Transform) -> [Vec3; 2] {
    let math::Quat { x, y, z, w } = place.rotation;
    let turn = Mat3::from_quat(Quat::from_xyzw(x, y, z, w));
    let around = |half: Vec3| [-half, half];
    let [low, high] = match form {
        Form::Sphere { radius } => around(Vec3::splat(*radius)),
        Form::Capsule(capsule) => around(turn.x_axis.abs() * capsule.half_height + capsule.radius),
        Form::Box { half } => around(turn.abs() * taken(*half)),
        Form::Hull(solid) => {
            let corners = || solid.hull.corners.iter().map(|corner| turn * taken(*corner));
            [corners().fold(Vec3::INFINITY, Vec3::min), corners().fold(Vec3::NEG_INFINITY, Vec3::max)]
        }
    };
    [low, high].map(|corner| corner + taken(place.position))
}

impl Obstacles {
    pub fn of(scene: &Scene) -> Self {
        Self::with_turns(scene, &HashMap::new())
    }

    pub fn with_turns(scene: &Scene, turns: &HashMap<ShapeId, usize>) -> Self {
        let solid = scene.shapes_here().filter(|(_, shape, _)| !shape.is_trigger);
        let all = solid.map(|(id, shape, place)| Obstacle {
            wakes_as: turns.get(&id).copied(),
            ..Obstacle::new(shape.form.clone(), place, shape.layer)
        });
        Self { all: all.collect() }
    }

    /// When a map is switched on again, its parts wake one after the other. What comes warmed up flies through those without a
    /// body that wake after it.
    #[must_use]
    pub fn awake_before(&self, turn: usize) -> Self {
        let is_awake = |own: &&Obstacle| own.wakes_as.is_none_or(|own| own < turn);
        Self { all: self.all.iter().filter(is_awake).cloned().collect() }
    }

    pub fn first_between(&self, from: Vec3, to: Vec3, ball: Ball) -> Option<Met> {
        let way = to - from;
        if way == Vec3::ZERO {
            return None;
        }
        let (along, reach) = (direction(given(way)), way.length());
        let swept = [from.min(to) - ball.radius, from.max(to) + ball.radius];
        let in_the_way = self.all.iter().filter(|own| ball.layers >> own.layer & 1 == 1 && own.is_near(swept));
        let hits = in_the_way.filter_map(|own| {
            let hit = ball_against(&own.form, &own.place, given(from), along, reach, ball.radius);
            let hit = hit.map(|hit| Met { at: taken(hit.point), facing: taken(hit.normal) });
            hit.or_else(|| if ball.notices_what_it_is_in { own.around(from, ball.radius) } else { None })
        });
        hits.min_by(|one, other| one.at.distance_squared(from).total_cmp(&other.at.distance_squared(from)))
    }
}

#[cfg(test)]
impl FromIterator<(Form, Transform)> for Obstacles {
    fn from_iter<Forms: IntoIterator<Item = (Form, Transform)>>(forms: Forms) -> Self {
        Self { all: forms.into_iter().map(|(form, place)| Obstacle::new(form, place, 0)).collect() }
    }
}

impl Obstacle {
    fn new(form: Form, place: Transform, layer: u8) -> Self {
        Self { bounds: bounds(&form, &place), form, place, layer, wakes_as: None }
    }

    fn is_near(&self, [low, high]: [Vec3; 2]) -> bool {
        const LAST_DIGITS: f32 = 0.001;
        let [lowest, highest] = self.bounds;
        low.cmple(highest + LAST_DIGITS).all() && high.cmpge(lowest - LAST_DIGITS).all()
    }

    /// The engine turns a particle that begins inside a wall away from the nearest surface, which leads further in.
    fn around(&self, center: Vec3, radius: f32) -> Option<Met> {
        const DEEPER_IS_NOT_NOTICED: f32 = -1.0;
        const ON_THE_SURFACE: f32 = 0.00001;
        let found = overlap(&self.form, &self.place, given(center), radius)?;
        let at = taken(found.point);
        let away = center - at;
        let facing = if away.length() <= ON_THE_SURFACE { Vec3::Y } else { away.normalize() };
        (found.distance > DEEPER_IS_NOT_NOTICED).then_some(Met { at, facing })
    }
}

#[cfg(test)]
mod tests {
    use sf_physics::Capsule;

    use super::*;

    const WALL: u8 = 25;
    const BALL: Ball = Ball { radius: 0.1, layers: 1 << WALL, notices_what_it_is_in: true };

    fn a_wall() -> Obstacles {
        let form = Form::Box { half: given(Vec3::new(5.0, 18.0, 7.5)) };
        let place = Transform { rotation: math::Quat::IDENTITY, position: given(Vec3::ZERO) };
        Obstacles { all: vec![Obstacle::new(form, place, WALL)] }
    }

    fn meets(z: f32, ball: Ball) -> Option<Met> {
        let from = Vec3::new(0.0, 0.0, z);
        a_wall().first_between(from, from + Vec3::Z * 0.2, ball)
    }

    #[test]
    fn a_ball_stops_when_its_side_touches() {
        let met = meets(-7.75, BALL).expect("the wall begins a ball's radius ahead");
        assert!((met.at.z + 7.5).abs() < 1e-4 && met.facing.z < -0.999, "{} {}", met.at, met.facing);
        assert!(meets(-7.75, Ball { radius: 0.0, ..BALL }).is_none());
        assert!(meets(-7.75, Ball { layers: 1, ..BALL }).is_none());
    }

    #[test]
    fn the_bounds_go_around_a_turned_shape() {
        let half_turn = std::f32::consts::FRAC_1_SQRT_2;
        let place = Transform {
            rotation: math::Quat { x: 0.0, y: 0.0, z: half_turn, w: half_turn },
            position: given(Vec3::new(1.0, 2.0, 3.0)),
        };
        let around = |form: Form| {
            let [low, high] = bounds(&form, &place);
            assert!(((low + high) * 0.5).abs_diff_eq(Vec3::new(1.0, 2.0, 3.0), 1e-5));
            (high - low) * 0.5
        };
        assert!(
            around(Form::Box { half: given(Vec3::new(5.0, 1.0, 2.0)) }).abs_diff_eq(Vec3::new(1.0, 5.0, 2.0), 1e-5)
        );
        let capsule = Form::Capsule(Capsule { radius: 0.5, half_height: 2.0 });
        assert!(around(capsule).abs_diff_eq(Vec3::new(0.5, 2.5, 0.5), 1e-5));
        assert!(around(Form::Sphere { radius: 0.5 }).abs_diff_eq(Vec3::splat(0.5), 1e-5));
    }

    #[test]
    fn inside_only_the_outermost_part_of_a_wall_is_noticed() {
        let just_inside = meets(-7.0, BALL).expect("the rounded edge");
        assert!((just_inside.at.z + 7.5).abs() < 1e-5 && just_inside.facing == Vec3::Z, "{just_inside:?}");
        assert!(meets(-6.65, BALL).is_some(), "below the rounded edge");
        assert!(meets(-6.5, BALL).is_none());
        assert!(meets(-7.0, Ball { notices_what_it_is_in: false, ..BALL }).is_none());
    }
}
