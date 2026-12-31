use glam::Vec3;
use sf_physics::casts::{direction, overlap, thick_ray};
use sf_physics::math::{self, Transform};
use sf_physics::{Form, Scene};

struct Obstacle {
    form: Form,
    place: Transform,
    layer: u8,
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

impl Obstacles {
    pub fn of(scene: &Scene) -> Self {
        let solid = scene.shapes_here().filter(|(shape, _)| !shape.is_trigger);
        let all = solid.map(|(shape, place)| Obstacle { form: shape.form.clone(), place, layer: shape.layer });
        Self { all: all.collect() }
    }

    pub fn first_between(&self, from: Vec3, to: Vec3, ball: Ball) -> Option<Met> {
        let way = to - from;
        if way == Vec3::ZERO {
            return None;
        }
        let (along, reach) = (direction(given(way)), way.length());
        let in_the_way = self.all.iter().filter(|own| ball.layers >> own.layer & 1 == 1);
        let hits = in_the_way.filter_map(|own| {
            let hit = thick_ray(&own.form, &own.place, given(from), along, reach, ball.radius);
            let hit = hit.map(|hit| Met { at: hit.point.to_array().into(), facing: hit.normal.to_array().into() });
            hit.or_else(|| if ball.notices_what_it_is_in { own.around(from, ball.radius) } else { None })
        });
        hits.min_by(|one, other| one.at.distance_squared(from).total_cmp(&other.at.distance_squared(from)))
    }
}

impl Obstacle {
    /// The engine turns a particle that begins inside a wall away from the nearest surface, which leads further in.
    fn around(&self, center: Vec3, radius: f32) -> Option<Met> {
        const DEEPER_IS_NOT_NOTICED: f32 = -1.0;
        const ON_THE_SURFACE: f32 = 0.00001;
        let found = overlap(&self.form, &self.place, given(center), radius)?;
        let at = Vec3::from(found.point.to_array());
        let away = center - at;
        let facing = if away.length() <= ON_THE_SURFACE { Vec3::Y } else { away.normalize() };
        (found.distance > DEEPER_IS_NOT_NOTICED).then_some(Met { at, facing })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WALL: u8 = 25;
    const BALL: Ball = Ball { radius: 0.1, layers: 1 << WALL, notices_what_it_is_in: true };

    fn a_wall() -> Obstacles {
        let form = Form::Box { half: given(Vec3::new(5.0, 18.0, 7.5)) };
        let place = Transform { rotation: math::Quat::IDENTITY, position: given(Vec3::ZERO) };
        Obstacles { all: vec![Obstacle { form, place, layer: WALL }] }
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
    fn inside_only_the_outermost_part_of_a_wall_is_noticed() {
        assert!(meets(-7.0, BALL).is_some());
        assert!(meets(-6.5, BALL).is_none());
        assert!(meets(-7.0, Ball { notices_what_it_is_in: false, ..BALL }).is_none());
    }
}
