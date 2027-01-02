use sf_physics::math::{Vec3, vec3};
use sf_physics::script::{distance, turn_vector};
use sf_physics::unity::Object;

const FORWARD: Vec3 = vec3(0.0, 0.0, 1.0);
pub const FARTHEST: f32 = 50.0;

pub struct LaserSpecialBehaviour;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shines {
    pub length: f32,
    pub target_position: Vec3,
}

impl LaserSpecialBehaviour {
    pub fn looks(own: &Object) -> Vec3 {
        turn_vector(own.place().rotation, FORWARD)
    }

    pub fn late_update(own: &Object, hit: Option<Vec3>) -> Shines {
        let place = own.place();
        let length = hit.map_or(FARTHEST, |hit| distance(place.position, hit));
        Shines { length, target_position: place.position + Self::looks(own) * length }
    }
}
