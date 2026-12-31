use crate::capsule::{Capsule, Segment};
use crate::epa;
use crate::gjk::{self, Block, Convex, Nearest, Outcome, Support};
use crate::math::{Quat, Transform, Vec3, vec3};
use crate::scene::Form;
use crate::simplex::{self, Corner};
use crate::solids::Crate;
use crate::sse::{self, Frame};
use crate::trig::sine;

const CORE_MARGIN_SHARE: f32 = 0.15;
const LEAST_MARGIN_SHARE: f32 = 0.05;
const CLOSE_ENOUGH_SHARE: f32 = 0.1;
const LOOKS_AS_FAR_AS_MARGINS: f32 = 100.0;
const NOT_FAST_SHARE: f32 = 0.75;
const STILL: f32 = 1e-6;
const WIDER: f32 = 1.1;
const SAME_TURN: f32 = 1e-16;

#[derive(Clone, Copy, Debug)]
pub struct Flight {
    pub from: Transform,
    pub to: Transform,
}

#[derive(Clone, Copy, Debug)]
pub struct Impact {
    pub share: f32,
    pub normal: Vec3,
    pub point: Vec3,
}

struct Placed<'a> {
    shape: &'a dyn Convex,
    frame: &'a Frame,
}

impl Convex for Placed<'_> {
    fn support(&self, direction: Vec3) -> Support {
        let found = self.shape.support(self.frame.rotate_inverse(direction));
        Support { point: self.frame.point(found.point), id: found.id }
    }

    fn corner(&self, id: usize) -> Vec3 {
        self.frame.point(self.shape.corner(id))
    }

    fn margin(&self) -> f32 {
        self.shape.margin()
    }

    fn least_margin(&self) -> f32 {
        self.shape.least_margin()
    }

    fn is_round(&self) -> bool {
        self.shape.is_round()
    }

    fn cut_off(&self, id: usize) -> f32 {
        self.shape.cut_off(id)
    }
}

impl Flight {
    pub fn way(&self) -> Vec3 {
        self.to.position - self.from.position
    }

    fn turned_from_the_start(&self) -> Transform {
        Transform { rotation: self.to.rotation, ..self.from }
    }

    pub fn place_at(&self, share: f32) -> Transform {
        let position = self.from.position * (1.0 - share) + self.to.position * share;
        Transform { position, rotation: turned(self.from.rotation, self.to.rotation, share) }
    }
}

fn turned(from: Quat, to: Quat, share: f32) -> Quat {
    let along = to.x * from.x + to.y * from.y + to.z * from.z + to.w * from.w;
    let (cosine, side) = if along < 0.0 { (-along, -1.0) } else { (along, 1.0) };
    let squared = 1.0 - cosine * cosine;
    if squared < SAME_TURN {
        return from;
    }
    let sine_of_it = squared.sqrt();
    let angle = f64::from(sine_of_it).atan2(f64::from(cosine)) as f32;
    let one_over = 1.0 / sine_of_it;
    let kept = sine((1.0 - share) * angle) * one_over;
    let new = sine(angle * share) * one_over * side;
    let blend = |from: f32, to: f32| from * kept + to * new;
    Quat { x: blend(from.x, to.x), y: blend(from.y, to.y), z: blend(from.z, to.z), w: blend(from.w, to.w) }
}

pub fn least_way(form: &Form) -> f32 {
    let inner = match form {
        Form::Sphere { radius } => *radius,
        Form::Capsule(capsule) => capsule.radius,
        Form::Box { half } => sse::smallest(*half),
        Form::Hull(solid) => sse::smallest(solid.scale) * solid.convex.inner_radius,
    };
    inner * NOT_FAST_SHARE
}

pub fn estimate([way_a, way_b]: [Vec3; 2], bounds: [[Vec3; 2]; 2]) -> Option<f32> {
    let [[end_a, half_a], [end_b, half_b]] = bounds.map(|[center, half]| [center, half * WIDER]);
    let (center_a, center_b) = (end_a - way_a, end_b - way_b);
    let (apart, both) = (center_a - center_b, half_a + half_b);
    if apart.x.abs() <= both.x && apart.y.abs() <= both.y && apart.z.abs() <= both.z {
        return Some(0.0);
    }
    let way = way_b - way_a;
    let (low_a, high_a) = (center_a - half_a, center_a + half_a);
    let (low_b, high_b) = (center_b - half_b, center_b + half_b);
    let (mut first, mut last) = (0.0_f32, 1.0_f32);
    for axis in 0..3 {
        let [way, low_a, high_a, low_b, high_b] = [way, low_a, high_a, low_b, high_b].map(|v| v.to_array()[axis]);
        if way < -STILL {
            if high_b < low_a {
                return None;
            }
            if high_a < low_b {
                first = ((high_a - low_b) / way).max(first);
            }
            if high_b > low_a {
                last = ((low_a - high_b) / way).min(last);
            }
        } else if way > STILL {
            if low_b > high_a {
                return None;
            }
            if high_b < low_a {
                first = ((low_a - high_b) / way).max(first);
            }
            if high_a > low_b {
                last = ((high_a - low_b) / way).min(last);
            }
        } else if high_b < low_a || low_b > high_a {
            return None;
        }
        if first > last {
            return None;
        }
    }
    Some(first)
}

struct Side<'a> {
    core: Box<dyn Convex + 'a>,
    whole: Box<dyn Convex + 'a>,
    radius: f32,
}

impl<'a> Side<'a> {
    fn of(form: &'a Form) -> Self {
        match form {
            Form::Sphere { radius } => Self::round(Capsule { radius: *radius, half_height: 0.0 }),
            Form::Capsule(capsule) => Self::round(*capsule),
            Form::Box { half } => {
                let least = sse::smallest(*half);
                let (margin, least_margin) = (least * CORE_MARGIN_SHARE, least * LEAST_MARGIN_SHARE);
                let core = Block { core: half.map(|part| part - margin), margin, least_margin };
                let whole = Block { core: *half, margin: 0.0, least_margin };
                Self { core: Box::new(Crate(core)), whole: Box::new(Crate(whole)), radius: 0.0 }
            }
            Form::Hull(solid) => Self { core: Box::new(solid.core()), whole: Box::new(solid.whole()), radius: 0.0 },
        }
    }

    fn round(capsule: Capsule) -> Self {
        Self {
            core: Box::new(Segment::in_flight(capsule)),
            whole: Box::new(Segment::in_flight(capsule)),
            radius: capsule.radius,
        }
    }

    fn slack(&self) -> f32 {
        if self.radius > 0.0 { 0.0 } else { self.whole.least_margin() }
    }
}

fn place_in_the_table_of_pairs(form: &Form) -> usize {
    match form {
        Form::Sphere { .. } => 0,
        Form::Capsule(_) => 1,
        Form::Box { .. } => 2,
        Form::Hull(_) => 3,
    }
}

pub fn impact([a, b]: [&Form; 2], [flight_a, flight_b]: [&Flight; 2]) -> Option<Impact> {
    if place_in_the_table_of_pairs(a) > place_in_the_table_of_pairs(b) {
        let found = meet([&Side::of(b), &Side::of(a)], [flight_b, flight_a])?;
        return Some(Impact { normal: -found.normal, ..found });
    }
    meet([&Side::of(a), &Side::of(b)], [flight_a, flight_b])
}

fn meet([a, b]: [&Side; 2], flights: [&Flight; 2]) -> Option<Impact> {
    let [place_a, place_b] = flights.map(Flight::turned_from_the_start);
    let to_b = Frame::of(&sse::relative(&place_b, &place_a));
    let back = place_b.rotation.conjugate();
    let way = sse::rotate(back, flights[1].way() - flights[0].way());
    let [core, whole] = [&a.core, &a.whole].map(|shape| Placed { shape: &**shape, frame: &to_b });
    let sweep = Sweep {
        a: &whole,
        b: &*b.whole,
        way,
        slack: a.slack().min(b.slack()) * CLOSE_ENOUGH_SHARE,
        around: a.radius + b.radius,
        share: 0.0,
        moved: Vec3::ZERO,
        corners: vec![],
    };
    let mut found = sweep.run(to_b.position)?;
    found.point -= found.normal * a.radius;
    if found.share == 0.0 {
        found = overlap([&core, &whole], [&*b.core, &*b.whole], [a.radius, b.radius], to_b.position)
            .unwrap_or(Impact { share: 0.0, normal: sse::normalized(-way), point: Vec3::ZERO });
    }
    let point = sse::point(&place_b, found.point) + flights[0].way() * found.share.max(0.0);
    Some(Impact { share: found.share, normal: sse::rotate(place_b.rotation, found.normal), point })
}

/// For what touches already at the start the engine puts the depth of the overlap where the share of the way belongs.
fn overlap(a: [&dyn Convex; 2], b: [&dyn Convex; 2], radii: [f32; 2], toward: Vec3) -> Option<Impact> {
    let reach = (a[0].margin() + b[0].margin()) * LOOKS_AS_FAR_AS_MARGINS;
    let mut warm = vec![];
    let nearest = match gjk::nearest(a[0], b[0], toward, reach, &mut warm, true) {
        Outcome::Touching(nearest) => nearest,
        Outcome::Overlapping => {
            let (inner, _) = epa::deepest_of_whole(a[1], b[1], &warm)?;
            let depth = -(radii[1] + radii[0] - inner.depth);
            Nearest { depth, on_a: inner.on_a - inner.normal * radii[0], ..inner }
        }
        Outcome::Apart | Outcome::Unsure => return None,
    };
    Some(Impact { share: nearest.depth.min(0.0), normal: nearest.normal, point: nearest.on_a })
}

struct Sweep<'a> {
    a: &'a dyn Convex,
    b: &'a dyn Convex,
    way: Vec3,
    slack: f32,
    around: f32,
    share: f32,
    moved: Vec3,
    corners: Vec<Corner>,
}

impl Sweep<'_> {
    fn run(mut self, toward: Vec3) -> Option<Impact> {
        let (slack, near) = (self.slack, self.around + self.slack);
        let start = if sse::dot(toward, toward) > f32::EPSILON { toward } else { vec3(1.0, 0.0, 0.0) };
        self.look(sse::normalized(start));
        let mut closest = self.corners[0].apart;
        let mut squared = sse::dot(closest, closest);
        let (mut normal, mut before, mut shrinks) = (closest, closest, true);
        let mut goes_on = squared > slack * slack;
        while goes_on {
            let mut least = squared;
            before = closest;
            let unit = sse::normalized(closest);
            let on_a = self.a.support(-unit).point;
            let on_b = self.b.support(unit).point;
            let gap = sse::dot(-(on_a - (on_b + self.moved)), -unit) - near;
            if gap > 0.0 {
                let speed = sse::dot(-unit, self.way);
                if speed >= 0.0 {
                    return None;
                }
                let share = self.share - gap / speed;
                if share > self.share {
                    if share > 1.0 {
                        return None;
                    }
                    self.move_to(share);
                    (least, normal) = (f32::MAX, closest);
                }
            }
            self.add(on_a, on_b);
            closest = simplex::nearest(&mut self.corners);
            squared = sse::dot(closest, closest);
            shrinks = least > squared;
            goes_on = squared > near * near && shrinks;
        }
        let normal = if squared > slack * slack && shrinks { closest } else { normal };
        let last = if shrinks { closest } else { before };
        let [point, _] = simplex::on_both(&self.corners, last);
        Some(Impact { share: self.share, normal: sse::normalized(normal), point })
    }

    fn look(&mut self, along: Vec3) {
        let (on_a, on_b) = (self.a.support(-along).point, self.b.support(along).point);
        self.add(on_a, on_b);
    }

    fn add(&mut self, on_a: Vec3, on_b: Vec3) {
        self.corners.push(gjk::corner_of(on_a, on_b + self.moved, [0; 2]));
    }

    fn move_to(&mut self, share: f32) {
        let moved = self.way * share;
        let shift = moved - self.moved;
        for corner in &mut self.corners {
            corner.on_b += shift;
            corner.apart = corner.on_a - corner.on_b;
        }
        (self.share, self.moved) = (share, moved);
    }
}
