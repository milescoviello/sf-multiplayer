use crate::bounds::around_hull;
use crate::gjk::{self, Block, Convex, Moved, Outcome, Support};
use crate::hull::Solid;
use crate::math::{Transform, Vec3};
use crate::sse::{self, Frame};

struct Dot(Vec3);

impl Convex for Dot {
    fn support(&self, _: Vec3) -> Support {
        Support { point: self.0, id: 0 }
    }

    fn corner(&self, _: usize) -> Vec3 {
        self.0
    }

    fn margin(&self) -> f32 {
        0.0
    }

    fn least_margin(&self) -> f32 {
        0.0
    }

    fn is_round(&self) -> bool {
        false
    }
}

impl Solid {
    pub fn around(&self, place: &Transform) -> (Vec3, Vec3) {
        around_hull(place, self)
    }

    pub fn distance(&self, place: &Transform, point: Vec3) -> f32 {
        let local = place.rotation.rotate_inverse(point - place.position);
        match gjk::nearest(&Dot(local), &self.whole(), local, f32::MAX, &mut vec![], false) {
            Outcome::Touching(nearest) => nearest.depth,
            Outcome::Apart | Outcome::Unsure | Outcome::Overlapping => 0.0,
        }
    }

    pub fn meets_box(&self, place: &Transform, half: Vec3, box_place: &Transform) -> bool {
        let to_own = Frame::of(&sse::relative(place, box_place));
        let block = Block { core: half, margin: 0.0, least_margin: 0.0 };
        let moved = Moved { shape: &block, frame: &to_own };
        let found = gjk::nearest(&moved, &self.whole(), to_own.position, 0.0, &mut vec![], false);
        !matches!(found, Outcome::Apart)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cook::Convex as Cooked;
    use crate::math::{Quat, vec3};

    #[test]
    fn a_hull_knows_what_is_near_it() {
        let corners = (0..8_u8).map(|corner| {
            let side = |bit: u8| if corner & bit == 0 { -1.0 } else { 1.0 };
            vec3(side(1), side(2), side(4))
        });
        let one = vec3(1.0, 1.0, 1.0);
        let solid = Solid::new(Cooked::of(&corners.collect::<Vec<_>>()).expect("a cube"), one);
        let at = |x: f32| Transform { rotation: Quat::IDENTITY, position: vec3(x, 0.0, 0.0) };
        let away = [1.5, 3.0, 5.0].map(|x| solid.distance(&at(1.0), vec3(x, 0.5, 0.25)));
        assert_eq!(away, [0.0, 1.0, 3.0]);
        assert_eq!([2.4, 2.6].map(|x| solid.meets_box(&at(x), one * 1.5, &at(0.0))), [true, false]);
        assert_eq!(solid.around(&at(3.0)), (vec3(3.0, 0.0, 0.0), one));
    }
}
