//! All contacts between the same two bodies share one constraint, and everything that never moves is one body. Only a held
//! body is another one to the solver in each of its contacts, so those are never put together.

use crate::friction::Surface;
use crate::manifold::Contact;
use crate::math::Vec3;

const SAME_SIDE: f32 = 0.995;
const MOST_SIDES: usize = 6;
const MOST_POINTS: usize = 6;
const CORNERS: usize = 4;
const AS_DEEP: f32 = 0.001;

#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub contact: Contact,
    pub surfaces: [Surface; 2],
}

impl Point {
    pub fn surface(&self) -> Surface {
        self.surfaces[0].with(self.surfaces[1])
    }
}

struct Side {
    normal: Vec3,
    surfaces: [Surface; 2],
    depth: f32,
    points: Vec<usize>,
}

pub fn merged(points: &[Point]) -> Vec<Point> {
    let mut sides = sides(points);
    sides.sort_by(|one, other| one.depth.total_cmp(&other.depth));
    let mut kept: Vec<usize> = sides.iter().take(MOST_SIDES).flat_map(|side| most_telling(points, side)).collect();
    kept.sort_unstable();
    kept.dedup();
    kept.into_iter().map(|index| points[index]).collect()
}

fn sides(points: &[Point]) -> Vec<Side> {
    let mut sides: Vec<Side> = Vec::new();
    let mut stretches: Vec<usize> = Vec::new();
    for (index, Point { contact, surfaces }) in points.iter().enumerate() {
        let is_same = |side: &Side| side.surfaces == *surfaces && side.normal.dot(contact.normal) >= SAME_SIDE;
        let found = stretches.iter().rev().copied().find(|side| is_same(&sides[*side]));
        let side = found.unwrap_or(sides.len());
        if found.is_none() {
            sides.push(Side { normal: contact.normal, surfaces: *surfaces, depth: contact.separation, points: vec![] });
        }
        if stretches.last() != Some(&side) {
            stretches.push(side);
            sides[side].depth = sides[side].depth.min(contact.separation);
        }
        sides[side].points.push(index);
    }
    sides
}

fn most_telling(points: &[Point], side: &Side) -> Vec<usize> {
    if side.points.len() <= MOST_POINTS {
        return side.points.clone();
    }
    let place = |index: usize| points[index].contact.point;
    let most = |start: usize, of: &dyn Fn(Vec3) -> f32| {
        let further = |(best, most), index: &usize| {
            let value = of(place(*index));
            if value > most { (*index, value) } else { (best, most) }
        };
        side.points.iter().fold((start, 0.0), further).0
    };
    let first = most(0, &Vec3::magnitude_squared);
    let start = place(first);
    let second = most(first, &|point| (start - point).magnitude_squared());
    let across = (start - place(second)).cross(side.normal);
    let third = most(second, &|point| (point - start).dot(across));
    let fourth = most(third, &|point| (point - start).dot(-across));
    let corners = [first, second, third, fourth];

    let depth = |index: usize| points[index].contact.separation;
    let mut deepest = corners.map(|index| (index, depth(index) - AS_DEEP));
    for index in &side.points {
        let away = |corner: usize| (place(corners[corner]) - place(*index)).magnitude_squared();
        let nearest = (1..CORNERS).fold(0, |best, corner| if away(best) > away(corner) { corner } else { best });
        if deepest[nearest].1 > depth(*index) {
            deepest[nearest] = (*index, depth(*index));
        }
    }
    let mut kept: Vec<usize> = deepest.iter().map(|(index, _)| *index).collect();
    let mut left: Vec<usize> = side.points.iter().copied().filter(|index| !kept.contains(index)).collect();
    left.sort_by(|one, other| depth(*one).total_cmp(&depth(*other)));
    kept.extend(left.into_iter().take(MOST_POINTS - CORNERS));
    kept
}
