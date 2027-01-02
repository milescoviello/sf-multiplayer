use crate::bounds::around_hull;
use crate::capsule::Capsule;
use crate::contacts;
use crate::hull::Solid;
use crate::manifold::Manifold;
use crate::math::{Mat33, Quat, Transform, Vec3, vec3};
use crate::scene::Form;
use crate::simplex::{self, Corner};
use crate::sse;

const ON_THE_EDGE: f32 = 0.00001;
const STARTS_THIS_FAR_AWAY: f32 = 10.0;
const HARDLY_LONG: f32 = 1e-6;
const PAST_THE_ENDS: f32 = 1e-3;
const GROWTH: f32 = 1.01;
const NO_DIRECTION: f32 = 1e-9;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub distance: f32,
    pub point: Vec3,
    pub normal: Vec3,
}

#[derive(Clone, Copy)]
struct Line {
    ends: [Vec3; 2],
    radius: f32,
}

impl Line {
    fn of(capsule: Capsule, place: &Transform) -> Self {
        let half = basis_x(place.rotation) * capsule.half_height;
        Self { ends: [place.position + half, place.position - half], radius: capsule.radius }
    }

    fn share_and_squared_distance(&self, point: Vec3) -> (f32, f32) {
        let whole = self.ends[1] - self.ends[0];
        let away = point - self.ends[0];
        let along = away.dot(whole);
        if along <= 0.0 {
            return (0.0, away.magnitude_squared());
        }
        let squared = whole.magnitude_squared();
        if along >= squared {
            return (1.0, (away - whole).magnitude_squared());
        }
        let share = along / squared;
        (share, (away - whole * share).magnitude_squared())
    }

    fn nearest(&self, point: Vec3) -> Vec3 {
        self.ends[0] + (self.ends[1] - self.ends[0]) * self.share_and_squared_distance(point).0
    }
}

fn unit(v: Vec3) -> Vec3 {
    let length = v.magnitude();
    if length > 0.0 { v * (1.0 / length) } else { v }
}

/// The game's scripts add up in 64 bits, its engine in 32, and each makes the direction unit length: another order
/// moves the hit by some last bits.
pub fn direction(toward: Vec3) -> Vec3 {
    let [x, y, z] = toward.to_array().map(|part| f64::from(part) * f64::from(part));
    let length = ((x + y + z) as f32).sqrt();
    let once = toward.map(|part| part / length);
    let length = once.magnitude();
    once.map(|part| part / length)
}

pub fn ray(form: &Form, place: &Transform, from: Vec3, along: Vec3, reach: f32) -> Option<Hit> {
    let hit = match form {
        Form::Box { half } => ray_box(*half, place, from, along)?,
        Form::Sphere { radius } => ray_sphere(from, along, reach, place.position, *radius)?,
        Form::Capsule(capsule) => ray_capsule(&Line::of(*capsule, place), from, along)?,
        Form::Hull(solid) => ray_hull(solid, place, from, along, reach)?,
    };
    (hit.distance > 0.0 && hit.distance <= reach).then_some(hit)
}

fn ray_box(half: Vec3, place: &Transform, from: Vec3, along: Vec3) -> Option<Hit> {
    let origin = place.rotation.rotate_inverse(from - place.position).to_array();
    let direction = place.rotation.rotate_inverse(along).to_array();
    let half = half.to_array();
    let mut reached = [-1.0_f32; 3];
    let mut point = origin;
    for axis in 0..3 {
        let side = if origin[axis] < -half[axis] {
            -half[axis]
        } else if origin[axis] > half[axis] {
            half[axis]
        } else {
            continue;
        };
        point[axis] = side;
        if direction[axis].to_bits() != 0 {
            reached[axis] = (side - origin[axis]) / direction[axis];
        }
    }
    let mut face = 0;
    for axis in 1..3 {
        if reached[axis] > reached[face] {
            face = axis;
        }
    }
    let distance = reached[face];
    if distance.is_sign_negative() {
        return None;
    }
    for axis in (0..3).filter(|axis| *axis != face) {
        point[axis] = origin[axis] + distance * direction[axis];
        if point[axis] < -half[axis] - ON_THE_EDGE || point[axis] > half[axis] + ON_THE_EDGE {
            return None;
        }
    }
    let mut normal = [0.0; 3];
    normal[face] = 1.0_f32.copysign(point[face]);
    let normal = place.rotation.rotate(Vec3::from_array(normal));
    Some(Hit { distance, point: place.point(Vec3::from_array(point)), normal })
}

fn ray_hull(solid: &Solid, place: &Transform, from: Vec3, along: Vec3, reach: f32) -> Option<Hit> {
    const LEVEL: f32 = 1e-7;
    const BEFORE_THE_END: f32 = 1e-5;
    let shrink = solid.scale.map(|part| 1.0 / part);
    let turned = Mat33::from_quat(place.rotation.conjugate());
    let columns = turned.columns.map(|column| column.multiply(shrink));
    let moved = -place.rotation.rotate_inverse(place.position);
    let rotate = |v: Vec3| columns[0] * v.x + columns[1] * v.y + columns[2] * v.z;
    let (origin, direction) = (rotate(from) + moved.multiply(shrink), rotate(along));
    let (mut entry, mut exit) = (-f32::MAX, f32::MAX);
    let mut entered = None;
    for face in &solid.convex.hull.faces {
        let above = face.normal.dot(origin) + face.offset;
        let steep = face.normal.dot(direction);
        let distance = -(above * (1.0 / steep));
        if steep > LEVEL {
            exit = exit.min(distance);
        } else if steep < -LEVEL {
            if distance > entry {
                (entry, entered) = (distance, Some(face.normal));
            }
        } else if above > 0.0 {
            return None;
        }
    }
    if entry >= exit || entry >= reach - BEFORE_THE_END {
        return None;
    }
    let point = place.point((origin + direction * entry).multiply(solid.scale));
    let normal = entered?;
    Some(Hit { distance: entry, point, normal: unit(Vec3::from_array(columns.map(|column| column.dot(normal)))) })
}

fn ray_sphere(from: Vec3, along: Vec3, reach: f32, center: Vec3, radius: f32) -> Option<Hit> {
    let (distance, point) = distance_to_sphere(from, along, reach, center, radius)?;
    Some(Hit { distance, point, normal: unit(point - center) })
}

/// Starts close to the ball: from far away the squares lose too many digits.
fn distance_to_sphere(from: Vec3, along: Vec3, reach: f32, center: Vec3, radius: f32) -> Option<(f32, Vec3)> {
    let skipped = ((from - center).magnitude() - radius - STARTS_THIS_FAR_AWAY).max(0.0);
    let (from, reach) = (from + along * skipped, reach - skipped);
    let offset = center - from;
    let ahead = along.dot(offset);
    let (squared, radius_squared) = (offset.dot(offset), radius * radius);
    if squared <= radius_squared {
        return Some((skipped, from));
    }
    if ahead <= 0.0 || ahead - reach > radius {
        return None;
    }
    let depth = radius_squared - (squared - ahead * ahead);
    if depth < 0.0 {
        return None;
    }
    let distance = ahead - depth.sqrt();
    (distance <= reach).then(|| (distance + skipped, from + along * distance))
}

fn ray_capsule(line: &Line, from: Vec3, along: Vec3) -> Option<Hit> {
    let distance = distance_to_capsule(line, from, along)?;
    let point = from + along * distance;
    Some(Hit { distance, point, normal: unit(point - line.nearest(point)) })
}

fn distance_to_capsule(line: &Line, from: Vec3, along: Vec3) -> Option<f32> {
    let away = line.share_and_squared_distance(from).1.sqrt() - line.radius;
    if away <= 0.0 {
        return Some(0.0);
    }
    let skipped = if away > STARTS_THIS_FAR_AWAY { away - STARTS_THIS_FAR_AWAY } else { 0.0 };
    let crossings = capsule_crossings(line, from + along * skipped, along);
    let nearest = crossings.into_iter().reduce(|first, second| if first < second { first } else { second })?;
    Some(nearest + skipped)
}

fn capsule_crossings(line: &Line, from: Vec3, along: Vec3) -> Vec<f32> {
    let whole = line.ends[1] - line.ends[0];
    let length = whole.magnitude();
    if length <= HARDLY_LONG {
        let farthest = line.ends.map(|end| (from - end).magnitude_squared());
        let reach = (farthest[0].max(farthest[1]) + line.radius) * 2.0;
        let crossing = distance_to_sphere(from, along, reach, line.ends[0], line.radius);
        return crossing.map(|(distance, _)| distance).into_iter().collect();
    }
    let axis = whole * (1.0 / length);
    let side = across(axis);
    let other = unit(axis.cross(side));
    let local = |v: Vec3| vec3(side.dot(v), other.dot(v), axis.dot(v));
    let turned = local(along);
    let speed = turned.magnitude();
    let per_speed = if speed == 0.0 { 0.0 } else { 1.0 / speed };
    let (d, p) = (turned * per_speed, local(from - line.ends[0]));
    let crossings = if d.z.abs() >= 1.0 - f32::EPSILON || speed < f32::EPSILON {
        crossings_from_the_end(along.dot(axis), line.radius * line.radius - p.x * p.x - p.y * p.y, p.z, length)
    } else {
        crossings_from_the_side(d, p, line.radius, length)
    };
    crossings.into_iter().map(|distance| distance * per_speed).collect()
}

fn across(axis: Vec3) -> Vec3 {
    if axis.x.abs() >= axis.y.abs() {
        let scale = 1.0 / (axis.x * axis.x + axis.z * axis.z).sqrt();
        vec3(-axis.z * scale, 0.0, axis.x * scale)
    } else {
        let scale = 1.0 / (axis.y * axis.y + axis.z * axis.z).sqrt();
        vec3(0.0, axis.z * scale, -axis.y * scale)
    }
}

fn crossings_from_the_side(d: Vec3, p: Vec3, radius: f32, length: f32) -> Vec<f32> {
    let square = d.x * d.x + d.y * d.y;
    let half_slope = p.x * d.x + p.y * d.y;
    let rest = p.x * p.x + p.y * p.y - radius * radius;
    let depth = half_slope * half_slope - square * rest;
    let height = |distance: f32| p.z + distance * d.z;
    if depth < 0.0 {
        return vec![];
    }
    let mut found = Vec::with_capacity(2);
    if depth > 0.0 {
        let (root, inverse) = (depth.sqrt(), 1.0 / square);
        let on_the_wall = -PAST_THE_ENDS..=length + PAST_THE_ENDS;
        let both = [(-half_slope - root) * inverse, (-half_slope + root) * inverse];
        found.extend(both.into_iter().filter(|distance| on_the_wall.contains(&height(*distance))));
    } else {
        let distance = -half_slope / square;
        if (0.0..=length).contains(&height(distance)) {
            return vec![distance];
        }
    }
    let (low_slope, low_rest) = (half_slope + p.z * d.z, rest + p.z * p.z);
    let (high_slope, high_rest) = (low_slope - d.z * length, low_rest + length * (length - 2.0 * p.z));
    let low = cap_crossings(low_slope, low_rest).into_iter().filter(|distance| height(*distance) <= 0.0);
    let high = cap_crossings(high_slope, high_rest).into_iter().filter(|distance| height(*distance) >= length);
    found.extend(low.chain(high));
    found.truncate(2);
    found
}

fn cap_crossings(half_slope: f32, rest: f32) -> Vec<f32> {
    let depth = half_slope * half_slope - rest;
    if depth > 0.0 {
        vec![-half_slope - depth.sqrt(), -half_slope + depth.sqrt()]
    } else if depth == 0.0 {
        vec![-half_slope]
    } else {
        vec![]
    }
}

fn crossings_from_the_end(toward: f32, depth: f32, height: f32, length: f32) -> Vec<f32> {
    if depth < 0.0 || toward == 0.0 {
        return vec![];
    }
    let root = depth.sqrt();
    if toward < 0.0 {
        vec![height + root, -(length - height + root)]
    } else {
        vec![-(height + root), length - height + root]
    }
}

pub fn thick_ray(form: &Form, place: &Transform, from: Vec3, along: Vec3, reach: f32, radius: f32) -> Option<Hit> {
    let clip = clipped(form, place, from, along, reach, radius)?;
    let shift = along * clip.skipped;
    let nearer = Transform { position: place.position - shift, ..*place };
    let hit = ball_against(form, &nearer, from, along, clip.length, radius)?;
    Some(Hit { distance: hit.distance + clip.skipped, point: hit.point + shift, ..hit })
}

/// Without the cut to the box around a shape that a cast through the scene begins with. The engine asks for particles this way.
pub fn ball_against(form: &Form, place: &Transform, from: Vec3, along: Vec3, reach: f32, radius: f32) -> Option<Hit> {
    let hit = match form {
        Form::Box { half } => {
            let side = |part: f32, half: f32| if part > 0.0 { half } else { -half };
            let outermost = |v: Vec3| vec3(side(v.x, half.x), side(v.y, half.y), side(v.z, half.z));
            thick_ray_solid(&outermost, place, from, along, reach, radius)?
        }
        Form::Sphere { radius: own } => thick_ray_ball(place.position, *own, from, along, reach, radius)?,
        Form::Capsule(capsule) => thick_ray_line(&Line::of(*capsule, place), from, along, reach, radius)?,
        Form::Hull(solid) => {
            let outermost = |toward| solid.hull.corners[solid.hull.farthest(toward)];
            let hit = thick_ray_solid(&outermost, place, from, along, reach, radius)?;
            Hit { normal: sse::normalized(hit.normal), ..hit }
        }
    };
    (hit.distance > 0.0).then_some(hit)
}

pub fn overlap(form: &Form, place: &Transform, center: Vec3, radius: f32) -> Option<Hit> {
    let ball = Form::Sphere { radius };
    let own_place = Transform { rotation: Quat::IDENTITY, position: center };
    let touches = contacts::between(&mut Manifold::default(), [&ball, form], [&own_place, place], 0.0);
    let deepest = touches.into_iter().min_by(|one, other| one.separation.total_cmp(&other.separation))?;
    if let Form::Box { half } = form
        && let Some(hit) = depth_below_the_edges(*half, place, center, radius)
    {
        return Some(hit);
    }
    let point = center - deepest.normal * (deepest.separation + radius);
    Some(Hit { distance: deepest.separation, point, normal: deepest.normal })
}

/// Near the surface the engine measures how deep a ball is in a box from a smaller box with round edges.
fn depth_below_the_edges(half: Vec3, place: &Transform, center: Vec3, radius: f32) -> Option<Hit> {
    const ROUNDED_SHARE: f32 = 0.15;
    let rounded = half.x.min(half.y).min(half.z) * ROUNDED_SHARE;
    let own = sse::rotate(place.rotation.conjugate(), center - place.position);
    let within = |part: f32, half: f32| part.clamp(rounded - half, half - rounded);
    let away = own - vec3(within(own.x, half.x), within(own.y, half.y), within(own.z, half.z));
    let apart = away.magnitude();
    if apart == 0.0 {
        return None;
    }
    let normal = sse::rotate(place.rotation, away * (1.0 / apart));
    let distance = (apart - (radius + rounded)).min(0.0);
    Some(Hit { distance, point: center - normal * (radius + distance), normal })
}

struct Clip {
    skipped: f32,
    length: f32,
}

fn clipped(form: &Form, place: &Transform, from: Vec3, along: Vec3, reach: f32, radius: f32) -> Option<Clip> {
    let mut center = place.position;
    let extents = match form {
        Form::Box { half } => {
            let [x, y, z] = Mat33::from_quat(place.rotation).columns;
            ((x * half.x).map(f32::abs) + (y * half.y).map(f32::abs)) + (z * half.z).map(f32::abs)
        }
        Form::Sphere { radius } => vec3(*radius, *radius, *radius),
        Form::Capsule(capsule) => basis_x(place.rotation).map(|part| part.abs() * capsule.half_height + capsule.radius),
        Form::Hull(solid) => {
            let extents;
            (center, extents) = around_hull(place, solid);
            extents
        }
    };
    let own = bounds(from, vec3(radius, radius, radius));
    let own = bounds(own.0, own.1 * GROWTH);
    let other = bounds(center, extents);
    let whole = ((own.1 + other.1) * GROWTH).to_array();
    let (start, direction) = ((own.0 - other.0).to_array(), along.to_array());
    let (mut near, mut far) = (0.0_f32, reach);
    for axis in 0..3 {
        let per_way = 1.0 / direction[axis].abs().max(NO_DIRECTION).copysign(direction[axis]);
        let first = (-whole[axis] - start[axis]) * per_way;
        let last = (whole[axis] - start[axis]) * per_way;
        near = near.max(first.min(last));
        far = far.min(first.max(last));
    }
    if near > far {
        return None;
    }
    let starts_closer = near > STARTS_THIS_FAR_AWAY && !matches!(form, Form::Hull(_));
    let skipped = if starts_closer { near - STARTS_THIS_FAR_AWAY } else { 0.0 };
    Some(Clip { skipped, length: far - skipped })
}

fn bounds(center: Vec3, extents: Vec3) -> (Vec3, Vec3) {
    let (low, high) = (center - extents, center + extents);
    ((low + high) * 0.5, (high - low) * 0.5)
}

fn basis_x(q: Quat) -> Vec3 {
    let (x2, w2) = (q.x * 2.0, q.w * 2.0);
    vec3((q.w * w2) - 1.0 + q.x * x2, (q.z * w2) + q.y * x2, (-q.y * w2) + q.z * x2)
}

fn thick_ray_ball(center: Vec3, own: f32, from: Vec3, along: Vec3, reach: f32, radius: f32) -> Option<Hit> {
    let both = own + radius;
    let motion = along * reach;
    let moved = (from + motion) - from;
    let apart = from - center;
    let square = moved.dot(moved);
    let slope = 2.0 * moved.dot(apart);
    let rest = apart.dot(apart) - both * both;
    let depth = slope * slope - 4.0 * square * rest;
    if rest <= 0.0 || depth < 0.0 {
        return None;
    }
    let share = (-slope - depth.sqrt()) * (1.0 / (2.0 * square));
    if !(0.0..=1.0).contains(&share) {
        return None;
    }
    let normal = unit((from + motion * share) - center);
    Some(Hit { distance: share * reach, point: center + normal * own, normal })
}

fn thick_ray_line(line: &Line, from: Vec3, along: Vec3, reach: f32, radius: f32) -> Option<Hit> {
    let both = line.radius + radius;
    if line.share_and_squared_distance(from).1 < both * both {
        return None;
    }
    let whole = line.ends[1] - line.ends[0];
    let (half, middle, back) = (whole * 0.5, (line.ends[0] + line.ends[1]) * 0.5, -along);
    let (low, high) = (from - half, from + half);
    let mut distance = reach;
    let mut found = false;
    for ends in [[low, low], [low, high], [high, high]] {
        if let Some(share) = distance_to_capsule(&Line { ends, radius: both }, middle, back)
            && (0.0..=distance).contains(&share)
        {
            (distance, found) = (share, true);
        }
    }
    if !found {
        return None;
    }
    let stopped = from - back * distance;
    let away = line.ends[0] - stopped;
    let share = (-whole.dot(away) / whole.dot(whole)).clamp(0.0, 1.0);
    let nearest = line.ends[0] + whole * share;
    let point = (stopped * line.radius + nearest * radius) * (1.0 / both);
    Some(Hit { distance, point, normal: unit(stopped - nearest) })
}

fn thick_ray_solid(
    outermost: &dyn Fn(Vec3) -> Vec3,
    place: &Transform,
    from: Vec3,
    along: Vec3,
    reach: f32,
    radius: f32,
) -> Option<Hit> {
    let back = place.rotation.conjugate();
    let ball = sse::rotate(back, from - place.position);
    let travel = sse::rotate(back, -(along * reach));
    let mut sweep = Sweep::new(outermost, ball, travel);
    let (on_ball, normal) = sweep.run(radius)?;
    let distance = reach * sweep.share;
    let point = along * distance + sse::point(place, on_ball - normal * radius);
    Some(Hit { distance, point, normal: sse::rotate(place.rotation, normal) })
}

struct Sweep<'a> {
    outermost: &'a dyn Fn(Vec3) -> Vec3,
    ball: Vec3,
    travel: Vec3,
    share: f32,
    moved: Vec3,
    corners: Vec<Corner>,
}

enum Advance {
    Never,
    Closer,
    Stays,
}

impl<'a> Sweep<'a> {
    fn new(outermost: &'a dyn Fn(Vec3) -> Vec3, ball: Vec3, travel: Vec3) -> Self {
        let start = if sse::dot(ball, ball) > f32::EPSILON { ball } else { vec3(1.0, 0.0, 0.0) };
        let mut sweep = Self { outermost, ball, travel, share: 0.0, moved: Vec3::ZERO, corners: Vec::with_capacity(4) };
        sweep.add(sweep.corner(sse::normalized(start)));
        sweep
    }

    fn corner(&self, toward: Vec3) -> Vec3 {
        self.moved + (self.outermost)(toward)
    }

    fn add(&mut self, on_b: Vec3) {
        self.corners.push(Corner { on_a: self.ball, on_b, apart: self.ball - on_b, ids: [0; 2] });
    }

    fn run(&mut self, radius: f32) -> Option<(Vec3, Vec3)> {
        let mut closest = self.corners[0].apart;
        let mut squared = sse::dot(closest, closest);
        let mut normal = -closest;
        while squared > 0.0 {
            let (before, mut least) = (closest, squared);
            let toward = sse::normalized(-closest);
            match self.advance(toward, radius) {
                Advance::Never => return None,
                Advance::Closer => (least, normal) = (f32::MAX, -closest),
                Advance::Stays => {}
            }
            self.add(self.corner(-toward));
            closest = simplex::nearest(&mut self.corners);
            squared = sse::dot(closest, closest);
            if least <= squared {
                return Some((simplex::on_both(&self.corners, before)[0], -sse::normalized(normal)));
            }
            if squared <= radius * radius {
                break;
            }
        }
        let normal = if squared > 0.0 { -closest } else { normal };
        Some((simplex::on_both(&self.corners, closest)[0], -sse::normalized(normal)))
    }

    fn advance(&mut self, toward: Vec3, radius: f32) -> Advance {
        let gap = sse::dot(toward, -(self.ball - self.corner(-toward))) - radius;
        if gap <= 0.0 {
            return Advance::Stays;
        }
        let speed = sse::dot(toward, self.travel);
        if speed >= 0.0 {
            return Advance::Never;
        }
        let farther = self.share - gap / speed;
        if farther <= self.share {
            return Advance::Stays;
        }
        if farther > 1.0 {
            return Advance::Never;
        }
        let moved = self.travel * farther;
        let shift = moved - self.moved;
        (self.share, self.moved) = (farther, moved);
        for corner in &mut self.corners {
            corner.on_b += shift;
            corner.apart = corner.on_a - corner.on_b;
        }
        Advance::Closer
    }
}

#[cfg(test)]
mod tests {
    use super::overlap;
    use crate::Form;
    use crate::math::{Quat, Transform, vec3};

    const HAND: Transform = Transform {
        rotation: Quat { x: 0.146_437_54, y: 0.816_169, z: 0.131_534_35, w: -0.543_252_35 },
        position: vec3(0.087_927_78, -8.002_223, 1.869_681_5),
    };

    #[test]
    fn a_ball_that_starts_in_a_box_is_as_deep_as_in_the_engine() {
        let form = Form::Box { half: vec3(0.0775, 0.100_536_84, 0.089_287_29) };
        let recorded = [
            (
                (vec3(-0.062_798_49, -7.850_911_6, 1.871_436_5), 0.097_487_28),
                -0.002_870_231_9,
                vec3(0.019_175_343, -7.886_71, 1.902_276_9),
            ),
            ((vec3(0.0, -7.95, 1.95), 0.097_487_28), -0.063_391_39, vec3(0.012_508_593, -7.953_277, 1.918_451_3)),
            ((vec3(0.2, -7.9, 1.8), 0.06), -0.018_166_628, vec3(0.178_171_72, -7.929_747, 1.819_714_5)),
        ];
        for ((center, radius), distance, point) in recorded {
            let hit = overlap(&form, &HAND, center, radius).expect("it touches");
            assert!((hit.distance - distance).abs() < 1e-5, "{} for {distance}", hit.distance);
            assert!((hit.point - point).magnitude() < 1e-5, "{:?} for {point:?}", hit.point);
        }
        let core = overlap(&form, &HAND, HAND.position + vec3(0.001, 0.002, 0.0), 0.05).expect("the nearest side");
        assert!(core.distance < -0.1 && core.distance > -0.13, "{}", core.distance);
    }
}
