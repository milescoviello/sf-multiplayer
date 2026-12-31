use std::f64::consts::PI;
use std::rc::Rc;

use sf_poly2tri::{
    DTSweepConstraint, DelaunayTriangle, P2T, Point2D, Point2DList, PointGenerator, PointList, PointRef, PolyOperation,
    Polygon, PolygonGenerator, PolygonOperationContext, PolygonPoint, PolygonSet, PolygonUtil, Result,
    SplitComplexPolygonNode, TriangleRef, Triangulatable, TriangulationPoint, remainder,
};
use sf_runtime::math;

use crate::answers::{Answers, compare};
use crate::dice::Dice;
use crate::points::{seed, walk};
use crate::texts::{Place, all, all_or_nothing, f, found, i, l, m, maybe, n, order, p, r, say, t, u, w, works, y};

fn triangles(dice: &mut Dice, told: &mut Answers) {
    let place = Place::choose(dice);
    let points = place.cloud(dice, 5, 5);
    let is_a_fan = dice.chance();
    let all = dice.some(4, 4, |dice, at| {
        let at = at as usize;
        let corners =
            if is_a_fan { [0, 1 + at % 4, 1 + (at + 1) % 4] } else { [(); 3].map(|()| dice.roll(5) as usize) };
        let [one, two, three] = corners.map(|index| points[index].clone());
        DelaunayTriangle::new(one, two, three)
    });
    if dice.chance() {
        DTSweepConstraint::new_for_the_sweep(&dice.of(&points), &dice.of(&points)).expect("two points");
    }
    for _ in 0..25 {
        let (own, other) = (dice.of(&all), dice.of(&all));
        let (p_, q) = (dice.of(&points), dice.of(&points));
        let index = dice.roll(4) as usize;
        let what = if dice.roll(8) == 0 { 0 } else { 1 + dice.roll(13) };
        let flag = dice.chance();
        let changed = change_triangle(what, [&own, &other], &all, [&p_, &q], index, flag);
        works(told, &format!("triangle {what}"), &changed);
        say!(told, t(Some(&own), &all), t(Some(&other), &all), own);
        tell_of(&own, &other, &all, [&p_, &q], index, told);
    }
}

fn tell_of(
    own: &TriangleRef,
    other: &TriangleRef,
    all: &[TriangleRef],
    [p_, q]: [&PointRef; 2],
    index: usize,
    told: &mut Answers,
) {
    let t = |own: Option<TriangleRef>| t(own.as_ref(), all);
    let places = || Ok([own.index_of(p_)?, own.index_cw_from(p_)?, own.index_ccw_from(p_)?]);
    let places = places().map(|[at, cw, ccw]| say!(told, at, cw, ccw));
    works(told, "index", &places);
    say!(told, y(own.contains(p_)), i(own.edge_index(p_, q)));
    let beside = || {
        let points = [own.point_cw_from(p_)?, own.point_ccw_from(p_)?].map(|point| p(&point)).join(" ");
        let triangles = [own.neighbor_cw_from(p_)?, own.neighbor_ccw_from(p_)?, own.neighbor_across_from(p_)?];
        Ok(format!("{points} {}", triangles.map(t).join(" ")))
    };
    let beside = beside().map(|text| told.say(text));
    works(told, "beside", &beside);
    let neighbor = own.neighbor_ccw_from(p_).map(|triangle| told.say(t(triangle)));
    works(told, "neighbor", &neighbor);
    let opposite = own.opposite_point(other, p_).map(|point| told.say(p(&point)));
    works(told, "opposite", &opposite);
    let flags = || {
        Ok([
            own.get_constrained_edge_ccw(p_)?,
            own.get_constrained_edge_cw(p_)?,
            own.get_constrained_edge_across(p_)?,
            own.get_delaunay_edge_ccw(p_)?,
            own.get_delaunay_edge_cw(p_)?,
            own.get_delaunay_edge_across(p_)?,
        ])
    };
    let flags = flags().map(|flags| told.say(flags.map(y).join(" ")));
    works(told, "flags", &flags);
    let size = own.area().and_then(|area| Ok((area, own.centroid()?)));
    let size = size.map(|(area, middle)| say!(told, n(area), p(&middle)));
    works(told, "size", &size);
    let edges = [&|| own.get_edge(index) as Result<_>, &|| own.get_edge_ccw(p_), &|| own.get_edge_cw(p_), &|| {
        own.get_edge_across(p_)
    }] as [&dyn Fn() -> Result<Option<Rc<DTSweepConstraint>>>; 4];
    let edges = edges.iter().try_for_each(|edge| edge().map(|edge| told.say(found(edge.as_ref()))));
    works(told, "edges", &edges);
}

fn change_triangle(
    what: u32,
    [own, other]: [&TriangleRef; 2],
    all: &[TriangleRef],
    [p, q]: [&PointRef; 2],
    index: usize,
    flag: bool,
) -> Result<()> {
    match what {
        0 => own.clear(),
        1 => {
            own.clear_neighbors();
            Ok(())
        }
        2 => own.clear_neighbor(other),
        3 => own.legalize(p, q.clone()),
        4 => own.mark_neighbor_edges(),
        5 => own.mark_edge(other),
        6 => own.mark_edges_of(all),
        7 => own.mark_constrained_edge_at(index),
        8 => own.mark_constrained_edge(p, q),
        9 => own.mark_constrained_edge_of(&*DTSweepConstraint::new_for_the_sweep(p, q)?),
        10 => {
            own.set_is_interior(flag);
            own.set_edge_is_delaunay(index, flag)
        }
        11 => {
            own.set_constrained_edge_ccw(p, flag)?;
            own.set_constrained_edge_cw(q, flag)?;
            own.set_constrained_edge_across(p, !flag)
        }
        12 => {
            own.set_delaunay_edge_ccw(p, flag)?;
            own.set_delaunay_edge_cw(q, flag)?;
            own.set_delaunay_edge_across(p, !flag)
        }
        _ => own.mark_neighbor(other),
    }
}

#[test]
fn delaunay_triangle() {
    compare("DelaunayTriangle", triangles);
}

pub fn shape(place: Place, dice: &mut Dice) -> Vec<PointRef> {
    if dice.one_in(3) {
        return place.ring(dice, 2, 7);
    }
    let ([left, low], [width, height]) = (place.pair(dice), place.pair(dice));
    let (right, high) = (left + width + 1.0, low + height + 1.0);
    let mut points: Vec<PointRef> =
        [[left, low], [right, low], [right, high], [left, high]].map(|[x, y]| Rc::new(Point2D::new(x, y))).into();
    if !dice.chance() {
        points.reverse();
    }
    points
}

fn turned(points: &[PointRef], dice: &mut Dice) -> Vec<PointRef> {
    let by = dice.roll(points.len() as u32) as usize;
    let mut turned: Vec<PointRef> =
        (0..points.len()).map(|at| Rc::new(Point2D::copy_of(&points[(at + by) % points.len()]))).collect();
    if !dice.chance() {
        turned.reverse();
    }
    turned
}

fn clipped(points: Option<Vec<PointRef>>) -> String {
    points.map_or_else(|| "nothing".into(), |points| all(&points))
}

#[test]
fn polygon_util() {
    compare("PolygonUtil", |dice, told| {
        let place = Place::choose(dice);
        let first = shape(place, dice);
        let second = if dice.one_in(8) { turned(&first, dice) } else { shape(place, dice) };
        let (one, two) = (Point2DList::of(&first), Point2DList::of(&second));
        let is_the_same = PolygonUtil::polygons_are_same2d(&first, &second);
        let is_in = PolygonUtil::point_in_polygon2d(&first, &dice.of::<PointRef>(&second));
        say!(told, w(PolygonUtil::calculate_winding_order(&first)), y(is_the_same), y(is_in));
        let [a, b] = [(&*first, one.bounding_box()), (&*second, two.bounding_box())];
        say!(told, y(PolygonUtil::polygons_intersect2d(a, b)), y(PolygonUtil::polygon_contains_polygon(a, b)));
        say!(told, y(PolygonUtil::polygon_contains_polygon_by(a, b, false)));
        told.say(clipped(PolygonUtil::clip_polygon_to_edge2d(&second[0], &second[1], &first)));
        let clip = PolygonUtil::clip_polygon_to_polygon(&first, &second).map(|points| told.say(clipped(points)));
        works(told, "clip", &clip);
        let made = [
            ("union", PolygonUtil::polygon_union(&one, &two)),
            ("intersect", PolygonUtil::polygon_intersect(&one, &two)),
            ("subtract", PolygonUtil::polygon_subtract(&one, &two)),
        ];
        for (what, made) in made {
            let made = made.map(|(error, list)| say!(told, u(error), l(&list)));
            works(told, what, &made);
        }
        let operations = PolyOperation(dice.roll(8));
        let made = PolygonUtil::polygon_operation_on(operations, &one, &two).map(|context| {
            told.say(u(context.error));
            for key in [1, 2, 4] {
                if let Some(list) = context.output.get(&key) {
                    say!(told, key, l(list));
                }
            }
        });
        works(told, "operation", &made);
        let mut context = PolygonOperationContext::default();
        let made = PolygonUtil::polygon_operation(&mut context).map(|error| told.say(u(error)));
        works(told, "operation", &made);
        context.clear();
        let made = PolygonUtil::polygon_operation(&mut context)
            .map(|error| say!(told, u(error), i(context.starting_index), l(context.union())));
        works(told, "operation", &made);
        let angle = context.vector_angle(&first[0], &second[0]);
        say!(told, y(context.point_in_polygon_angle(&second[0], &one)), n(angle));
    });
}

#[test]
fn split_complex_polygon_node() {
    compare("SplitComplexPolygonNode", |dice, told| {
        let place = Place::choose(dice);
        let nodes = dice.some(6, 6, |dice, _| SplitComplexPolygonNode::new(place.tri(dice)));
        let or_nothing =
            |node: Option<Rc<SplitComplexPolygonNode>>| node.map_or_else(|| "nothing".into(), |node| node.to_string());
        for _ in 0..20 {
            let (a, b) = (dice.of(&nodes), dice.of(&nodes));
            let index = dice.roll(4) as usize;
            match dice.roll(10) {
                0 => a.remove_connection(&b),
                1 => a.remove_connection_by_index(index),
                2 => {
                    if dice.one_in(4) {
                        a.clear_connections();
                    }
                }
                3 => a.set_position(Some(place.tri(dice))),
                _ => a.add_connection(&b),
            }
            let is_same = [*a == *b, *a != *b, *a == *b, *a == *b, false, a.is_connected_to(&b)].map(y).join(" ");
            say!(told, a, a.num_connected(), is_same, maybe(a.position().ok().as_ref()));
            let connection = a.item(index).map(|node| told.say(node));
            works(told, "connection", &connection);
            let rightest = a.get_rightest_connection(&b).map(|node| told.say(or_nothing(node)));
            works(told, "rightest", &rightest);
            let from = Point2D::new(index as f64 - 1.0, 0.0);
            let rightest = a.get_rightest_connection_from(&from).map(|node| told.say(or_nothing(node)));
            works(told, "rightest", &rightest);
            told.say(remainder(index as i32 - 7, 1 + index as i32));
        }
        for node in &nodes {
            node.clear_connections();
        }
        let empty = SplitComplexPolygonNode::default();
        let is_itself = std::ptr::from_ref(&empty);
        say!(told, y(empty == *nodes[0]), y(empty.eq(&empty)), "no", y(is_itself.is_null()), "yes");
    });
}

#[test]
fn split_complex_polygon() {
    compare("SplitComplexPolygon", |dice, told| {
        let own = Point2DList::of(&Place::choose(dice).ring(dice, 3, 8));
        let epsilon = if dice.chance() { own.epsilon() } else { 0.01 };
        told.say(l(&own));
        let split = PolygonUtil::split_complex_polygon(&own, epsilon);
        let split = split.map(|parts| parts.iter().for_each(|part| told.say(l(part))));
        works(told, "split", &split);
    });
}

fn corner(place: Place, dice: &mut Dice) -> PointRef {
    let [x, y] = place.pair(dice);
    PolygonPoint::at(x, y)
}

fn links(own: &Polygon) -> String {
    let link = |point: &PointRef| match point.as_polygon_point() {
        Ok(corner) => format!("{}<{}", maybe(corner.previous().as_ref()), maybe(corner.next().as_ref())),
        Err(_) => "none".into(),
    };
    own.points().iter().map(link).collect::<Vec<_>>().join(" ")
}

fn change_polygon(
    own: &mut Polygon,
    corners: &[PointRef],
    place: Place,
    dice: &mut Dice,
    told: &mut Answers,
) -> Result<()> {
    match dice.roll(10) {
        0 | 2 => own.add(corner(place, dice)),
        1 => own.add(place.tri(dice)),
        3 => own.add(Rc::new(Point2D::new(1.5, 1.5))),
        4 => {
            let at = dice.roll(own.count() as u32 + 1) as usize;
            own.insert(at, place.tri(dice))
        }
        5 => own.remove_point(&dice.of::<PointRef>(corners)),
        6 => {
            told.say(y(own.remove(&dice.of::<PointRef>(corners))));
            Ok(())
        }
        7 => {
            let points = dice.some(0, 3, |dice, _| corner(place, dice));
            own.add_points(&points, order(dice))
        }
        8 => {
            let points = place.cloud(dice, 0, 3);
            own.add_points(&points, order(dice))
        }
        _ => {
            let at = dice.roll(own.count() as u32 + 1) as usize;
            own.set_item(at, place.tri(dice))
        }
    }
}

pub fn set_the_settings(own: &mut dyn Triangulatable, place: Place, dice: &mut Dice) {
    own.set_file_name(Some("file"));
    own.set_display_flip_x(dice.chance());
    own.set_display_flip_y(dice.chance());
    own.set_display_rotate(place.number(dice) as f32);
}

pub fn settings(own: &dyn Triangulatable) -> String {
    let name = own.file_name().unwrap_or_else(|| "nothing".into());
    let flips = [own.display_flip_x(), own.display_flip_y()].map(y).join(" ");
    format!("{name} {flips} {} {}", f(own.display_rotate()), n(own.precision()))
}

pub fn bounds(own: &dyn Triangulatable) -> String {
    let sides = [own.min_x(), own.max_x(), own.min_y(), own.max_y()].map(n).join(" ");
    format!("{sides} {}", r(own.bounds()))
}

pub fn copied(own: &Point2DList, dice: &mut Dice) -> String {
    let mut copy = vec![None; 4];
    own.copy_to(&mut copy, dice.roll(4) as usize);
    all_or_nothing(copy)
}

#[test]
fn polygon() {
    compare("Polygon", |dice, told| {
        let place = Place::choose(dice);
        let corners = dice.some(2, 6, |dice, _| corner(place, dice));
        dice.chance();
        let mut own = match Polygon::new(&corners) {
            Ok(own) => own,
            Err(failed) => {
                works(told, "new", &Err(failed));
                return;
            }
        };
        let has = [own.triangles().expect("a list or none").is_none(), own.holes().is_none()].map(y).join(" ");
        say!(told, l(&own), links(&own), m(own.triangulation_mode()), has, "nothing");
        for _ in 0..5 {
            let changed = change_polygon(&mut own, &corners, place, dice, told);
            works(told, "change", &changed);
            say!(told, l(&own), links(&own));
        }
        let point = place.tri(dice);
        let is_in = y(own.is_point_inside(&point));
        say!(told, i(own.index_of(&point)), y(own.contains(&point)), is_in, bounds(&own));
        told.say(copied(&own, dice));
        walk(&own, told);
        set_the_settings(&mut own, place, dice);
        own.set_precision(place.number(dice));
        told.say(settings(&own));
        let none = DelaunayTriangle::new(point.clone(), point.clone(), point);
        works(told, "triangle", &own.add_triangle(none));
        works(told, "triangles", &own.add_triangles(&[]));
        own.clear_triangles().expect("nothing to clear");
    });
}

pub fn star([x, y]: [f64; 2], size: f64, dice: &mut Dice, least: u32, most: u32) -> Vec<PointRef> {
    let far = dice.some(least, most, |dice, _| size * f64::from(2 + dice.roll(6)) / 7.0);
    let angle = |at: usize| 2.0 * PI * at as f64 / far.len() as f64;
    let point =
        |(at, far): (usize, &f64)| PolygonPoint::at(x + far * math::cos(angle(at)), y + far * math::sin(angle(at)));
    far.iter().enumerate().map(point).collect()
}

pub fn tell_the_triangles(told: &mut Answers, what: &str, own: &dyn Triangulatable) {
    let all = own.triangles().expect("a list").expect("triangles");
    say!(told, what, all.len());
    for triangle in all {
        told.say(t(Some(triangle), all));
    }
}

#[test]
fn a_polygon_falls_into_the_triangles_of_the_game() {
    compare("P2T.Polygon", |dice, told| {
        let place = Place::choose(dice);
        let is_a_star = !dice.one_in(4);
        let corners =
            if is_a_star { star([0.0; 2], 10.0, dice, 3, 14) } else { dice.some(3, 7, |dice, _| corner(place, dice)) };
        let mut own = Polygon::new(&corners).expect("enough corners");
        if is_a_star && dice.one_in(3) {
            own.add_hole(Polygon::new(&star([0.1, 0.2], 2.0, dice, 3, 6)).expect("enough corners"));
        }
        if is_a_star && dice.one_in(3) {
            own.add_steiner_point(TriangulationPoint::at(2.3, 0.4));
        }
        if is_a_star && dice.one_in(4) {
            own.add_steiner_points(&[TriangulationPoint::at(-2.2, 0.3), TriangulationPoint::at(0.3, 2.1)]);
        }
        if dice.one_in(8) {
            own.clear_steiner_points();
        }
        dice.chance();
        say!(told, l(&own), own.holes().map_or(0, <[Polygon]>::len), 1);
        let triangulated = if dice.chance() {
            P2T::triangulate(&mut own)
        } else {
            let mut set = PolygonSet::new(own);
            let triangulated = P2T::triangulate_set(&mut set);
            own = std::mem::take(&mut set.polygons_mut()[0]);
            triangulated
        };
        if works(told, "polygon", &triangulated) {
            tell_the_triangles(told, "polygon", &own);
        }
        own.clear_triangles().expect("a list or none");
    });
}

#[test]
fn generated_polygons_and_points() {
    compare("PolygonGenerator", |dice, told| {
        let mut random = seed(dice);
        let scale = f64::from(1 + dice.roll(100));
        let count = dice.roll(300) as usize;
        for generate in [PolygonGenerator::random_circle_sweep, PolygonGenerator::random_circle_sweep2] {
            let generated = generate(&mut random, scale, count).map(|own| told.say(l(&own)));
            works(told, "sweep", &generated);
        }
        told.say(all(&PointGenerator::uniform_distribution(&mut random, dice.roll(20) as usize, scale)));
        told.say(all(&PointGenerator::uniform_grid(1 + dice.roll(5) as usize, scale)));
    });
}
