use std::rc::Rc;

use sf_poly2tri::{
    Edge, EdgeIntersectInfo, Exception, FixedArray3, FixedBitArray3, LineRules, MathUtil, Point2D, Point2DList,
    PointList, PointOnEdgeException, PolygonError, PolygonPoint, Rect2D, Result, SplitComplexPolygonNode,
    TriangulationConstraint, TriangulationPoint, TriangulationUtil, WindingOrderType,
};
use sf_runtime::{Random, math};

use crate::answers::{Answers, compare, list};
use crate::dice::Dice;
use crate::texts::{
    Place, TOLERANCES, all_or_nothing, e, f, failure, found, i, l, maybe, n, number, o, order, p, r, say, w, works, y,
};

const SIZES: [f64; 4] = [1.0, 1e-7, 1e12, 1e17];

pub fn seed(dice: &mut Dice) -> Random {
    Random::new(dice.roll(1_000_000) as i32 - 500_000)
}

#[test]
fn random_numbers_are_those_of_the_game() {
    compare("Random", |dice, told| {
        let mut random = seed(dice);
        for _ in 0..100 {
            say!(told, n(random.next_double()));
        }
    });
}

#[test]
fn angles_have_the_bits_of_the_game() {
    compare("Math", |dice, told| {
        let (x, y) = (number(dice), number(dice));
        let share = f64::from(dice.roll(2001) as i32 - 1000) / 1000.0;
        let waves = [math::sin(x), math::cos(x), math::sin(x * 1e9), math::cos(y * 1e-5)].map(n).join(" ");
        say!(told, waves, n(math::atan2(y, x)), n(math::atan2(share, y)));
        say!(told, n(math::asin(share)), n(math::acos(share)));
    });
}

#[test]
fn math_util() {
    compare("MathUtil", |dice, told| {
        let a = number(dice);
        let mut both = [a, if dice.one_in(4) { a } else { number(dice) }];
        let [_, b] = both;
        let (c, tolerance) = (number(dice), dice.of(&TOLERANCES));
        let is_near = MathUtil::are_values_equal_within(a, b, tolerance);
        let is_between = MathUtil::is_value_between(a, b, c, tolerance);
        say!(told, y(MathUtil::are_values_equal(a, b)), y(is_near), y(is_between));
        let precision = f64::from(dice.roll(8) as i32 - 2);
        say!(told, n(MathUtil::round_with_precision(a, precision)), n(MathUtil::clamp(a, b, c)));
        let [one, other] = &mut both;
        MathUtil::swap(one, other);
        say!(told, n(both[0]), n(both[1]));
        let bytes = dice.some(0, 9, |dice, _| dice.roll(256) as u8);
        say!(told, MathUtil::jenkins32_hash(&bytes, dice.roll(100_000)));
    });
}

#[test]
fn point2d() {
    compare("Point2D", |dice, told| {
        let a = Place::Anywhere.point(dice);
        let b = if dice.one_in(4) { Rc::new(Point2D::copy_of(&a)) } else { Place::Anywhere.point(dice) };
        let c = Place::Anywhere.point(dice);
        let (a, b, c) = (&*a, &*b, &*c);
        let (size, more) = (number(dice), number(dice));
        let large = Point2D::new(size * dice.of(&SIZES), more * dice.of(&SIZES));
        say!(told, p(&Point2D::origin()), a, large, f(a.xf()), f(a.yf()));
        let is_near = a.equals_within(b, dice.of(&TOLERANCES));
        say!(told, y(a.equals_object(b)), y(a.equals(b)), y(is_near), "no", a.compare_to(b) as i32);
        say!(told, y(a < b), y(a > b), y(a <= b), y(a >= b));
        let sizes = [a.magnitude(), a.magnitude_squared(), a.magnitude_reciprocal(), a.dot(b), a.cross(b)];
        say!(told, sizes.map(n).join(" "));
        say!(told, n(a.dot(b)), n(a.cross(b)));
        let changes: [&dyn Fn(&Point2D); 22] = [
            &|own| own.set_to(b),
            &|own| own.set(size, more),
            &|own| own.add(b),
            &|own| own.add_scalar(size),
            &|own| own.subtract(b),
            &|own| own.subtract_scalar(size),
            &|own| own.multiply(b),
            &|own| own.multiply_scalar(size),
            &|own| own.divide(b),
            &|own| own.divide_scalar(size),
            &Point2D::negate,
            &Point2D::normalize,
            &|own| own.clamp(b, c),
            &Point2D::abs,
            &Point2D::reciprocal,
            &|own| own.translate(b),
            &|own| own.translate_by(size, more),
            &|own| own.scale(b),
            &|own| own.scale_scalar(size),
            &|own| own.scale_by(size, more),
            &|own| own.rotate(size),
            &|own| own.rotate_degrees(size),
        ];
        for (index, change) in changes.iter().enumerate() {
            let own = Point2D::copy_of(a);
            change(&own);
            say!(told, index, p(&own));
        }
        let [low, high] = [Point2D::min(a, b), Point2D::max(a, b)];
        say!(
            told,
            list([&Point2D::clamped(a, b, c), &low, &high, &Point2D::abs_of(a), &Point2D::reciprocal_of(a)].map(p))
        );
        say!(told, p(&Point2D::perpendicular(a, size)), p(&Point2D::perpendicular_from(size, a)));
        let made = [a + b, a + size, a - b, a - size, a * b, a * size, size * a, a / b, a / size, -a];
        say!(told, list(made.iter().map(p)));
    });
}

fn rectangle(dice: &mut Dice) -> Rect2D {
    let mut own = Rect2D::default();
    if dice.one_in(8) {
        return own;
    }
    let ([left, right], [low, high]) = (Place::Anywhere.pair(dice), Place::Anywhere.pair(dice));
    if dice.chance() {
        own.set(left, right, low, high);
    } else {
        own.set_min_x(left);
        own.set_max_x(right);
        own.set_min_y(low);
        own.set_max_y(high);
    }
    own
}

#[test]
fn rect2d() {
    compare("Rect2D", |dice, told| {
        let (a, mut b) = (rectangle(dice), rectangle(dice));
        if dice.one_in(4) {
            b.set_to(&a);
        }
        let at = Place::Anywhere.point(dice);
        let at = &*at;
        let (s, t, tolerance) = (number(dice), number(dice), dice.of(&TOLERANCES));
        let sides = [a.left(), a.right(), a.top(), a.bottom(), a.width(), a.height()].map(n).join(" ");
        say!(told, r(&a), r(&b), sides, y(a.is_empty()));
        let is_near = a.equals_within(&b, tolerance);
        say!(told, y(a.equals(&b)), y(a.equals(&b)), y(is_near), "no", y(a.is_normalized()));
        let holds = [
            a.contains(at.x(), at.y()),
            a.contains_point(at),
            a.contains_rect(&b),
            a.contains_inclusive(at.x(), at.y()),
            a.contains_inclusive_within(at.x(), at.y(), tolerance),
        ];
        say!(told, holds.map(y).join(" "));
        let holds = [
            a.contains_point_inclusive(at),
            a.contains_point_inclusive_within(at, tolerance),
            a.contains_rect_inclusive(&b),
            a.contains_rect_inclusive_within(&b, tolerance),
            a.intersects(&b),
        ];
        say!(told, holds.map(y).join(" "));
        say!(told, p(&a.get_center()), y(TriangulationUtil::rects_intersect(&a, &b)));
        for index in 0..13 {
            let mut own = Rect2D::default();
            own.set_to(&a);
            match index {
                0 => own.clear(),
                1 => own.set_to(&b),
                2 => own.set(s, t, at.x(), at.y()),
                3 => own.set_size(s, t),
                4 => own.normalize(),
                5 => own.add_point(at),
                6 => own.inflate(s, t),
                7 => own.inflate_sides([s, t, at.x(), at.y()]),
                8 => own.offset(s, t),
                9 => own.set_position(s, t),
                10 => say!(told, y(own.intersection(&a, &b))),
                11 => own.union(&a, &b),
                _ => {
                    own.set_left(s);
                    own.set_right(t);
                    own.set_top(at.x());
                    own.set_bottom(at.y());
                }
            }
            say!(told, index, r(&own));
        }
    });
}

#[test]
fn fixed_arrays() {
    compare("FixedArray3", |dice, told| {
        let known = dice.some(4, 4, |dice, _| Rc::new(Point2D::new(f64::from(dice.roll(3)), 0.0)));
        let mut points = FixedArray3::default();
        let mut bits = FixedBitArray3::default();
        for turn in 0..12 {
            let at = if dice.roll(8) == 0 { 3 } else { dice.roll(3) as usize };
            let (point, bit) = (dice.of(&known), dice.chance());
            match dice.roll(5) {
                0 => {
                    let is_set = points.set_item(at, Some(point.clone())).and_then(|()| bits.set_item(at, bit));
                    works(told, "set", &is_set);
                }
                1 => {
                    let got = points.item(at).and_then(|point| Ok((point, bits.item(at)?)));
                    let got = got.map(|(point, bit)| say!(told, maybe(point.as_ref()), y(bit)));
                    works(told, "get", &got);
                }
                2 => {
                    points.clear_value(&point);
                    bits.clear_value(bit);
                }
                3 => {
                    if dice.one_in(3) {
                        points.clear();
                        bits.clear();
                    }
                }
                _ => {
                    points.set_item(turn % 3, Some(point.clone())).expect("a place");
                }
            }
            let [first, second] = [all_or_nothing(points.get_enumerator()), all_or_nothing(points.enumerate())];
            let [point_at, bit_at] = [i(points.index_of(&point)), i(bits.index_of(bit))];
            say!(told, y(points.contains(&point)), point_at, y(bits.contains(bit)), bit_at, first, second);
            say!(told, list(bits.get_enumerator().map(y)), list(bits.enumerate().map(y)));
        }
    });
}

#[test]
fn triangulation_util() {
    compare("TriangulationUtil", |dice, told| {
        let place = if dice.chance() { Place::choose(dice) } else { Place::Anywhere };
        let points = place.ring(dice, 4, 4);
        let [a, b, c, d] = [0, 1, 2, 3].map(|index| &*points[index]);
        let tolerance = dice.of(&TOLERANCES);
        let is_in = TriangulationUtil::smart_incircle(a, b, c, d);
        say!(told, y(is_in), y(TriangulationUtil::in_scan_area(a, b, c, d)), o(TriangulationUtil::orient2d(a, b, c)));
        let is_in_the_box = TriangulationUtil::point_in_bounding_box([a.x(), b.x(), a.y(), b.y()], c);
        say!(told, y(is_in_the_box), y(TriangulationUtil::point_on_line_segment2d(a, b, c, tolerance)));
        let [start, end, at] = [a, b, d].map(|point| [point.x(), point.y()]);
        let lies_there = TriangulationUtil::place_on_line_segment2d(start, end, at, tolerance);
        say!(told, y(lies_there), n(TriangulationUtil::li2d_dot_product(a, b)));
        let crossing = |dice: &mut Dice| (!dice.one_in(3)).then(Point2D::origin);
        let text = |point: &Option<Point2D>| point.as_ref().map_or_else(|| "nothing".into(), p);
        let found = crossing(dice);
        let [first_is_segment, second_is_segment, coincident_end_point_collisions] = [(); 3].map(|()| dice.chance());
        let rules = LineRules { first_is_segment, second_is_segment, coincident_end_point_collisions };
        let is_found = TriangulationUtil::lines_intersect2d_by([a, b], [c, d], rules, found.as_ref(), tolerance);
        say!(told, y(is_found), text(&found));
        let found = crossing(dice);
        let is_found = TriangulationUtil::lines_intersect2d([a, b], [c, d], found.as_ref(), tolerance);
        say!(told, y(is_found), text(&found));
        let found = crossing(dice);
        say!(told, y(TriangulationUtil::rays_intersect2d([a, b], [c, d], found.as_ref())), text(&found));
    });
}

fn edges_of_points(dice: &mut Dice, told: &mut Answers) -> Result<()> {
    let place = Place::choose(dice);
    let [x, y_] = Place::Anywhere.pair(dice);
    let precision = f64::from(dice.roll(9) as i32 - 1);
    let code = TriangulationPoint::create_vertex_code(x, y_, precision);
    say!(told, code, TriangulationPoint::with_precision(x, y_, precision));
    let points = place.cloud(dice, 5, 5);
    for _ in 0..10 {
        let (a, b) = (dice.of(&points), dice.of(&points));
        match dice.roll(5) {
            0 => a.set_x(place.number(dice)),
            1 => a.set_y(place.number(dice)),
            2 => {
                let [x, y] = place.pair(dice);
                a.set(x, y);
            }
            _ => say!(told, "edge", e(Some(&TriangulationConstraint::new_for_the_sweep(&a, &b)?))),
        }
        let own = a.as_triangulation_point()?;
        let is_same = [a.equals_object(&b), a.equals_object(&Point2D::copy_of(&a))].map(y).join(" ");
        say!(told, a, own.get_hash_code(), own.vertex_code(), y(own.has_edges()), own.edges().len(), is_same);
        say!(told, y(a.has_edge(Some(&b))), y(a.has_edge(None)), found(a.get_edge(Some(&b)).as_ref()), p(&a));
    }
    let own = Rc::new(TriangulationConstraint::new(&points[0], &points[1])?);
    let code = TriangulationConstraint::constraint_code_of(Some(&points[2]), Some(&points[3]))?;
    say!(told, e(Some(&own)), own.constraint_code(), code);
    own.set_p(dice.of(&[Some(&points[0]), Some(&points[2]), None]))?;
    own.set_q(dice.of(&[Some(&points[1]), Some(&points[3]), None]))?;
    points[0].set_x(place.number(dice));
    say!(told, e(Some(&own)));
    own.calculate_constraint_code()?;
    say!(told, e(Some(&own)));
    for (one, other) in [(None, Some(&points[0])), (Some(&points[0]), None)] {
        works(told, "code", &TriangulationConstraint::constraint_code_of(one, other).map(|_| ()));
    }
    let [a, b, c] = [0, 1, 2].map(|index| points[index].clone());
    told.say(failure(&Exception::PointOnEdge(PointOnEdgeException::new("on the edge", a, b, c))));
    let mut line = Edge::default();
    say!(told, maybe(line.edge_start.as_ref()), maybe(line.edge_end.as_ref()));
    line.edge_start = Some(points[0].clone());
    line.edge_end = Some(points[1].clone());
    let meeting = EdgeIntersectInfo::new(line, Edge::new(points[2].clone(), points[3].clone()), points[4].clone());
    let ends = [meeting.edge_one, meeting.edge_two].map(|edge| [edge.edge_start, edge.edge_end]);
    told.say(all_or_nothing(ends.into_iter().flatten().chain([Some(meeting.intersection_point)])));
    let corner = p(&PolygonPoint::at(points[0].x(), points[0].y()));
    say!(told, corner, corner);
    Ok(())
}

#[test]
fn triangulation_points() {
    compare("TriangulationPoint", |dice, told| edges_of_points(dice, told).expect("nothing fails"));
}

fn change(own: &mut Point2DList, place: Place, dice: &mut Dice, told: &mut Answers) -> Result<()> {
    let [x, y_] = place.pair(dice);
    let again = own.count() > 0 && dice.one_in(3);
    let point = if again { own.item(dice.roll(own.count() as u32) as usize)? } else { Rc::new(Point2D::new(x, y_)) };
    let at = dice.roll(own.count() as u32 + 1) as usize;
    match dice.roll(13) {
        0 => own.add(point)?,
        1 => own.insert(at, point)?,
        2 => say!(told, y(own.remove(&point))),
        3 => own.remove_at(at),
        4 => own.remove_range(at, dice.roll(3) as usize)?,
        5 => own.set_item(at, point)?,
        6 => own.set_winding_order(dice.of(&[WindingOrderType::Cw, WindingOrderType::Ccw])),
        7 => own.add_range(&Point2DList::of(&place.ring(dice, 0, 4)))?,
        8 => {
            let points = place.ring(dice, 0, 4);
            own.add_range_in_order(&points, order(dice))?;
        }
        9 => own.remove_duplicate_neighbor_points(),
        10 => own.simplify(),
        11 => own.simplify_by(dice.of(&TOLERANCES)),
        _ => own.merge_parallel_edges(dice.of(&TOLERANCES)),
    }
    Ok(())
}

pub fn walk(own: &Point2DList, told: &mut Answers) {
    let mut each = own.get_enumerator();
    for _ in 0..3 {
        say!(told, maybe(each.current()), maybe(each.current()), y(each.move_next()));
    }
    each.reset();
    told.say(maybe(each.current()));
}

fn ask(own: &mut Point2DList, dice: &mut Dice, told: &mut Answers) {
    let is_own = own.count() > 0 && dice.chance();
    let point = if is_own {
        own.points()[dice.roll(own.count() as u32) as usize].clone()
    } else {
        Rc::new(Point2D::new(1.0, 1.0))
    };
    let around = [own.next_index(0), own.previous_index(1)].map(|index| index.to_string()).join(" ");
    let place = i(own.index_of(&point));
    say!(told, place, y(own.contains(&point)), around, w(own.calculate_winding_order()), n(own.calculate_epsilon()));
    let area = [own.get_signed_area(), own.get_area()].map(n).join(" ");
    let kind = [own.is_degenerate(), own.is_convex(), own.is_simple()].map(y).join(" ");
    say!(told, area, p(&own.get_centroid()), kind);
    let error = own.check_polygon();
    say!(told, error.0, l(own));
    own.calculate_bounds();
    say!(told, r(own.bounding_box()));
    let mut copy = vec![None; dice.roll(6) as usize];
    if !copy.is_empty() {
        let at = dice.roll(copy.len() as u32) as usize;
        own.copy_to(&mut copy, at);
    }
    say!(told, all_or_nothing(copy));
    let mut each = own.get_enumerator();
    for _ in 0..4 {
        say!(told, maybe(each.current()), maybe(each.current()), y(each.move_next()));
        if dice.one_in(5) {
            each.reset();
        }
    }
}

#[test]
fn point2d_list() {
    compare("Point2DList", |dice, told| {
        let place = Place::choose(dice);
        let points = place.ring(dice, 0, 7);
        let mut own = if dice.chance() {
            Point2DList::of(&points)
        } else {
            dice.chance();
            Point2DList::default()
        };
        say!(told, l(&own), own.count(), y(own.is_read_only()));
        for _ in 0..4 {
            let changed = change(&mut own, place, dice, told);
            if works(told, "change", &changed) {
                say!(told, l(&own));
            }
        }
        ask(&mut own, dice, told);
        let [x, y] = Place::Anywhere.pair(dice);
        let angle = number(dice);
        let text = |own: &Point2DList| list(own.points());
        own.translate(&Point2D::new(x, y));
        say!(told, text(&own));
        own.scale(&Point2D::new(y, x));
        say!(told, text(&own));
        own.rotate(angle);
        say!(told, text(&own), l(&own.clone()));
        let axis = own.project_to_axis(&Point2D::new(x, angle)).map(|ends| say!(told, ends.map(n).join(" ")));
        works(told, "axis", &axis);
        let errors =
            PolygonError(dice.roll(128)) | if dice.chance() { PolygonError::UNKNOWN } else { PolygonError::NONE };
        let errors = if dice.one_in(8) { PolygonError::NONE } else { errors };
        say!(told, errors.get_error_string());
        own.clear();
        say!(told, l(&own));
    });
}

#[test]
fn the_code_of_an_object_is_its_place() {
    compare("Poly2Tri.GetHashCode", |dice, answers| {
        let [across, up] = std::array::from_fn(|_| f64::from(dice.roll(9)));
        let points = [Point2D::new(across, up), Point2D::new(across, up)];
        let areas = [Rect2D::default(), Rect2D::default()];
        let nodes = [SplitComplexPolygonNode::default(), SplitComplexPolygonNode::default()];
        let mut tell = |[own, again, other]: [i32; 3], place: usize| {
            let is_its_place = own == (place as u32).wrapping_shl(3).wrapping_mul(2_654_435_761) as i32;
            say!(answers, y(is_its_place), y(own == again), y(own == other));
        };
        let [own, other] = &points;
        tell([own.get_hash_code(), own.get_hash_code(), other.get_hash_code()], std::ptr::from_ref(own).addr());
        let [own, other] = &areas;
        tell([own.get_hash_code(), own.get_hash_code(), other.get_hash_code()], std::ptr::from_ref(own).addr());
        let [own, other] = &nodes;
        tell([own.get_hash_code(), own.get_hash_code(), other.get_hash_code()], std::ptr::from_ref(own).addr());
    });
}
