use crate::boxes;
use crate::capsule;
use crate::manifold::{Contact, Manifold};
use crate::math::Transform;
use crate::round;
use crate::scene::Form;
use crate::solids;

pub fn between(
    manifold: &mut Manifold,
    [a, b]: [&Form; 2],
    [place_a, place_b]: [&Transform; 2],
    reach: f32,
) -> Vec<Contact> {
    if a.rank() > b.rank() {
        let found = between(manifold, [b, a], [place_b, place_a], reach);
        return found.into_iter().map(|contact| Contact { normal: -contact.normal, ..contact }).collect();
    }
    let places = [place_a, place_b];
    match (a, b) {
        (Form::Box { half: half_a }, Form::Box { half: half_b }) => {
            boxes::contacts(manifold, [*half_a, *half_b], places, reach)
        }
        (Form::Sphere { radius }, Form::Box { half }) => {
            round::sphere_and_box(place_a.position, *radius, place_b, *half, reach).into_iter().collect()
        }
        (Form::Sphere { radius: a }, Form::Sphere { radius: b }) => {
            round::two_spheres([place_a.position, place_b.position], [*a, *b], reach).into_iter().collect()
        }
        (Form::Sphere { radius }, Form::Capsule(capsule)) => {
            capsule::sphere_and_capsule(place_a.position, *radius, *capsule, place_b, reach).into_iter().collect()
        }
        (Form::Sphere { radius }, Form::Hull(solid)) => {
            capsule::sphere_and_hull(manifold, *radius, solid, places, reach).into_iter().collect()
        }
        (Form::Capsule(a), Form::Capsule(b)) => capsule::two_capsules([*a, *b], places, reach),
        (Form::Capsule(capsule), Form::Box { half }) => {
            capsule::capsule_and_box(manifold, *capsule, *half, places, reach)
        }
        (Form::Capsule(capsule), Form::Hull(solid)) => {
            capsule::capsule_and_hull(manifold, *capsule, solid, places, reach)
        }
        (Form::Box { half }, Form::Hull(solid)) => solids::box_and_hull(manifold, *half, solid, places, reach),
        (Form::Hull(a), Form::Hull(b)) => solids::two_hulls(manifold, [a, b], places, reach),
        _ => unreachable!("sorted by rank"),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::between;
    use crate::capsule::Capsule;
    use crate::cook::Convex;
    use crate::hull::Solid;
    use crate::manifold::Manifold;
    use crate::math::{Quat, Transform, Vec3, vec3};
    use crate::scene::Form;

    struct Words<'a>(std::str::SplitWhitespace<'a>);

    impl Words<'_> {
        fn number(&mut self) -> f32 {
            f32::from_bits(u32::from_str_radix(self.0.next().expect("a word"), 16).expect("8 hex digits"))
        }

        fn count(&mut self) -> usize {
            self.0.next().expect("a word").parse().expect("a count")
        }

        fn vector(&mut self) -> Vec3 {
            vec3(self.number(), self.number(), self.number())
        }

        fn place(&mut self) -> Transform {
            let rotation = Quat { x: self.number(), y: self.number(), z: self.number(), w: self.number() };
            Transform { rotation, position: self.vector() }
        }

        fn form(&mut self) -> Form {
            match self.0.next() {
                Some("sphere") => Form::Sphere { radius: self.number() },
                Some("capsule") => Form::Capsule(Capsule { radius: self.number(), half_height: self.number() }),
                Some("box") => Form::Box { half: self.vector() },
                Some("hull") => {
                    let scale = self.vector();
                    let points: Vec<Vec3> = (0..self.count()).map(|_| self.vector()).collect();
                    Form::Hull(Arc::new(Solid::new(Convex::of(&points).expect("a hull"), scale)))
                }
                other => panic!("no shape {other:?}"),
            }
        }
    }

    #[test]
    fn shapes_that_move_past_each_other_touch_as_in_the_game() {
        const REACH: f32 = 0.02;
        let mut pair = None;
        for (index, line) in include_str!("../tests/contacts.txt").lines().enumerate() {
            let mut words = Words(line.split_whitespace());
            if words.0.next() == Some("pair") {
                pair = Some(([words.form(), words.form()], Manifold::default()));
                continue;
            }
            let ([a, b], manifold) = pair.as_mut().expect("a pair first");
            let places = [words.place(), words.place()];
            let bits = |v: f32| if v == 0.0 { 0 } else { v.to_bits() };
            let found = between(manifold, [a, b], [&places[0], &places[1]], REACH);
            let found: Vec<[u32; 7]> = found
                .iter()
                .map(|contact| {
                    let (p, n) = (contact.point, contact.normal);
                    [p.x, p.y, p.z, n.x, n.y, n.z, contact.separation].map(bits)
                })
                .collect();
            let wanted: Vec<[u32; 7]> = (0..words.count()).map(|_| [0; 7].map(|_| bits(words.number()))).collect();
            assert_eq!(found, wanted, "line {}", index + 1);
        }
    }
}
