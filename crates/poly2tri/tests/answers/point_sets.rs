use std::rc::Rc;

use sf_poly2tri::{
    AdvancingFront, AdvancingFrontNode, ConstrainedPointSet, Contour, DTSweep, DTSweepContext, DelaunayTriangle,
    Exception, P2T, Point2D, Point2DList, PointList, PointRef, PointSet, Result, TriangleRef, Triangulatable,
    TriangulationAlgorithm, TriangulationConstraint, TriangulationPoint,
};

use crate::answers::{Answers, compare};
use crate::dice::Dice;
use crate::points::{seed, walk};
use crate::texts::{Place, all, e, found, i, l, m, maybe, n, order, p, say, t, works, y};
use crate::triangulations::{bounds, copied, set_the_settings, settings, shape, star, tell_the_triangles};

trait SetOfPoints: PointList + Triangulatable {
    fn set(&mut self) -> &mut PointSet;

    fn add_points(&mut self, points: &[PointRef]) -> Result<bool>;
}

impl SetOfPoints for PointSet {
    fn set(&mut self) -> &mut PointSet {
        self
    }

    fn add_points(&mut self, points: &[PointRef]) -> Result<bool> {
        Self::add_points(self, points)
    }
}

impl SetOfPoints for ConstrainedPointSet {
    fn set(&mut self) -> &mut PointSet {
        self
    }

    fn add_points(&mut self, points: &[PointRef]) -> Result<bool> {
        Self::add_points(self, points)
    }
}

fn change_once(
    own: &mut dyn SetOfPoints,
    what: u32,
    at: usize,
    point: &PointRef,
    place: Place,
    dice: &mut Dice,
    told: &mut Answers,
) -> Result<()> {
    match what {
        0 | 1 => own.add(point.clone())?,
        2 => own.add(Rc::new(Point2D::new(1.0, 2.0)))?,
        3 => own.set().insert_point(at, point.clone())?,
        4 => own.insert(at, point.clone())?,
        5 | 6 => told.say(y(own.remove(point))),
        7 => own.remove_at(at),
        8 => own.list_mut().set_item(at, point.clone())?,
        9 => told.say(y(own.add_points(&place.cloud(dice, 0, 3))?)),
        10 => {
            let points = place.ring(dice, 0, 3);
            own.add_range_in_order(&points, order(dice))?;
        }
        _ => own.add_range(&Point2DList::of(&place.cloud(dice, 0, 3)))?,
    }
    Ok(())
}

fn change_set(own: &mut dyn SetOfPoints, place: Place, dice: &mut Dice, told: &mut Answers) {
    for _ in 0..6 {
        let count = own.list().count() as u32;
        let point = if count > 0 && dice.one_in(3) {
            own.list().points()[dice.roll(count) as usize].clone()
        } else {
            let [x, y] = place.pair(dice).map(|value| value * 1.5 - 1.0);
            TriangulationPoint::at(x, y)
        };
        let (at, what) = (dice.roll(count + 1) as usize, dice.roll(12));
        let changed = change_once(own, what, at, &point, place, dice, told);
        works(told, &format!("change {what}"), &changed);
        let known = own.set().try_get_point(point.x(), point.y());
        let list = own.list();
        let place = i(list.index_of(&point));
        say!(told, l(list), place, y(list.contains(&point)), y(known.is_some()), maybe(known.as_ref()));
    }
    told.say(bounds(own.set()));
    told.say(copied(own.list(), dice));
}

#[test]
fn point_set() {
    compare("PointSet", |dice, told| {
        let place = Place::choose(dice);
        let mut own = PointSet::new(&place.cloud(dice, 1, 6)).expect("points");
        let has = y(own.triangles().expect("a list or none").is_none());
        let mode = m(own.triangulation_mode());
        say!(told, l(&own), own.count(), mode, has, "nothing", n(own.precision()), y(own.initialize()));
        change_set(&mut own, place, dice, told);
        walk(&own, told);
        set_the_settings(&mut own, place, dice);
        own.set_precision(f64::from(dice.roll(4)));
        told.say(settings(&own));
        works(told, "triangle", &own.add_triangle(one_triangle()));
        works(told, "triangles", &own.add_triangles(&[]));
        works(told, "clear", &own.clear_triangles());
    });
}

#[test]
fn points_become_the_triangles_of_the_game() {
    compare("P2T.PointSet", |dice, told| {
        let place = Place::choose(dice);
        let mut own = PointSet::new(&place.cloud(dice, 1, 14)).expect("points");
        told.say(l(&own));
        if works(told, "set", &P2T::triangulate(&mut own)) {
            tell_the_triangles(told, "set", &own);
        }
    });
}

fn edges(cloud: &[PointRef], dice: &mut Dice, most: u32) -> Vec<Rc<TriangulationConstraint>> {
    dice.some(0, most, |dice, _| {
        let start = dice.of(cloud);
        Rc::new(TriangulationConstraint::new(&start, &dice.of(cloud)).expect("two points"))
    })
}

fn constraints(own: &ConstrainedPointSet) -> String {
    let text = |edge: &Rc<TriangulationConstraint>| format!("{}={}", edge.constraint_code(), e(Some(edge)));
    let all: Vec<String> = own.get_constraint_enumerator().map(text).collect();
    format!("{} {}", own.get_num_constraints(), all.join(" "))
}

fn constrained(cloud: &[PointRef], dice: &mut Dice) -> Result<ConstrainedPointSet> {
    match dice.roll(3) {
        0 => ConstrainedPointSet::new(cloud),
        1 => ConstrainedPointSet::with_constraints(cloud, &edges(cloud, dice, 3)),
        _ => {
            let index = |dice: &mut Dice, _| if dice.one_in(20) { 9 } else { dice.roll(cloud.len() as u32) as usize };
            ConstrainedPointSet::with_indices(cloud, &dice.some(0, 4, index))
        }
    }
}

fn new_constrained(cloud: &[PointRef], dice: &mut Dice, told: &mut Answers) -> Option<ConstrainedPointSet> {
    let made = constrained(cloud, dice);
    let is_made = made.as_ref().map(|_| ()).map_err(Clone::clone);
    works(told, "new", &is_made);
    made.ok()
}

#[test]
fn constrained_point_set() {
    compare("ConstrainedPointSet", |dice, told| {
        let place = Place::choose(dice);
        let cloud = place.cloud(dice, 3, 6);
        let Some(mut own) = new_constrained(&cloud, dice, told) else { return };
        say!(told, l(own.list()), constraints(&own), m(own.triangulation_mode()));
        change_set(&mut own, place, dice, told);
        let added = own.add_constraints(&edges(&cloud, dice, 3)).map(|is_added| say!(told, y(is_added), "no"));
        works(told, "constraints", &added);
        let start = place.tri(dice);
        let edge = Rc::new(TriangulationConstraint::new(&start, &place.tri(dice)).expect("two points"));
        let added = own.add_constraint(edge).map(|is_added| say!(told, y(is_added), "no"));
        works(told, "constraint", &added);
        let code = TriangulationConstraint::constraint_code_of(cloud.first(), cloud.get(1)).expect("two points");
        told.say(found(own.try_get_constraint(code).as_ref()));
        say!(told, l(own.list()), constraints(&own));
    });
}

fn c(own: &Contour) -> String {
    let below: Vec<String> = own.get_hole_enumerator().map(c).collect();
    let holes = [own.get_num_holes(), own.get_num_holes_below(false), own.get_num_holes_below(true)];
    format!("{own} {} {} {{{}}}", l(own), holes.map(|count| count.to_string()).join(" "), below.join(" "))
}

fn add_holes(own: &mut ConstrainedPointSet, place: Place, dice: &mut Dice, told: &mut Answers) {
    for index in (1..=dice.roll(4)).rev() {
        let points = if dice.one_in(3) { star([5.0, 4.0], 3.0, dice, 3, 6) } else { shape(place, dice) };
        let points: Vec<PointRef> = points.iter().map(|at| TriangulationPoint::at(at.x(), at.y())).collect();
        let added = own.add_hole(&points, &format!("hole {index}")).map(|is_added| told.say(y(is_added)));
        works(told, "hole", &added);
    }
}

fn holes(own: &ConstrainedPointSet, told: &mut Answers) {
    for hole in (0..).map_while(|index| own.get_hole(index)) {
        told.say(c(hole));
    }
    let holes = own.get_actual_holes();
    let names: Vec<&str> = holes.iter().map(|hole| hole.name()).collect();
    say!(told, own.get_num_holes(), holes.len(), names.join(" "), "yes");
}

#[test]
fn points_edges_and_holes_become_the_triangles_of_the_game() {
    compare("P2T.ConstrainedPointSet", |dice, told| {
        let place = Place::choose(dice);
        let cloud = place.cloud(dice, 3, 9);
        let Some(mut own) = new_constrained(&cloud, dice, told) else { return };
        add_holes(&mut own, place, dice, told);
        holes(&own, told);
        let triangulated = P2T::triangulate(&mut own);
        if works(told, "constrained", &triangulated) {
            tell_the_triangles(told, "constrained", &own);
        }
        if let Err(Exception::StackOverflow) = triangulated {
            return;
        }
        say!(told, l(own.list()), constraints(&own));
        holes(&own, told);
    });
}

fn change_contour(
    own: &mut Contour,
    what: u32,
    at: usize,
    place: Place,
    dice: &mut Dice,
    told: &mut Answers,
) -> Result<()> {
    match what {
        0 => own.add(place.tri(dice)),
        1 => own.add(Place::Anywhere.point(dice)),
        2 => own.insert(at, place.tri(dice)),
        3 => own.insert(at, Place::Anywhere.point(dice)),
        4 => {
            let point = own.points().first().cloned().unwrap_or_else(|| place.tri(dice));
            told.say(y(own.remove(&point)));
            Ok(())
        }
        5 => own.set_item(at, place.tri(dice)),
        6 => {
            let points = place.cloud(dice, 0, 3);
            own.add_points(&points, order(dice))
        }
        7 => {
            let points = place.ring(dice, 0, 3);
            own.add_range_in_order(&points, order(dice))
        }
        _ => own.add_range(&Point2DList::of(&place.ring(dice, 0, 3))),
    }
}

#[test]
fn contour() {
    compare("Contour", |dice, told| {
        let place = Place::choose(dice);
        let mut random = seed(dice);
        let mut parent = PointSet::new(&place.cloud(dice, 3, 3)).expect("points");
        parent.set_file_name(Some("parent"));
        parent.set_precision(3.0);
        parent.set_display_flip_x(dice.chance());
        parent.set_display_rotate(0.5);
        let mut own = if dice.chance() {
            Contour::new(parent.as_parent())
        } else {
            let points = place.cloud(dice, 0, 6);
            Contour::with_points(&parent.as_parent(), &points, order(dice)).expect("points")
        };
        own.set_name("contour".into());
        told.say(c(&own));
        for _ in 0..4 {
            let (at, what) = (dice.roll(own.count() as u32 + 1) as usize, dice.roll(9));
            let changed = change_contour(&mut own, what, at, place, dice, told);
            works(told, &format!("change {what}"), &changed);
            told.say(l(&own));
        }
        let point = place.tri(dice);
        let is_in = y(own.is_point_inside_contour(&point));
        say!(told, i(own.index_of(&point)), y(own.contains(&point)), is_in, bounds(&own));
        told.say(copied(&own, dice));
        walk(&own, told);
        own.set_file_name(Some("other"));
        own.set_display_flip_x(true);
        own.set_display_flip_y(true);
        own.set_display_rotate(1.0);
        own.set_precision(1.0);
        say!(told, m(own.triangulation_mode()), settings(&own));
        if own.count() < 3 || own.get_area() > 1.0 {
            told.say(maybe(own.find_point_in_contour(&mut random).map(Rc::new).as_ref()));
        }
        works(told, "triangles", &own.triangles().map(|_| ()));
        works(told, "prepare", &own.prepare(&mut DTSweepContext::new()));
        works(told, "add", &own.add_triangle(one_triangle()));
        works(told, "add", &own.add_triangles(&[]));
        works(told, "clear", &own.clear_triangles());
    });
}

fn one_triangle() -> TriangleRef {
    let [one, two, three] = [0.0, 1.0, 2.0].map(|x| TriangulationPoint::at(x, x * x));
    DelaunayTriangle::new(one, two, three)
}

fn node(own: Option<&Rc<AdvancingFrontNode>>, all: &[TriangleRef]) -> String {
    let Some(own) = own else { return "nothing".into() };
    let has = [own.has_next(), own.has_prev()].map(|has| if has { "True" } else { "False" }).join(" ");
    format!("{} {} {has} {}", p(&own.point), n(own.value.get()), t(own.triangle().ok().as_ref(), all))
}

fn sweep(set: &mut dyn Triangulatable, is_watched: bool, told: &mut Answers) {
    let mut own = P2T::create_context(TriangulationAlgorithm::DTSweep);
    own.set_is_debug_enabled(is_watched);
    let TriangulationAlgorithm::DTSweep = own.algorithm();
    let is_watched = [own.is_debug_enabled(), own.debug_context().is_none()].map(y).join(" ");
    say!(told, "DTSweep", is_watched, m(own.triangulation_mode()), own.step_count());
    let prepared = own.prepare_triangulation(set);
    if !works(told, "prepare", &prepared) {
        return;
    }
    let ends = [&own.head, &own.tail].map(|point| maybe(point.as_ref())).join(" ");
    say!(told, m(own.triangulation_mode()), "yes", all(&own.points), ends);
    let head = own.head.clone().expect("a head");
    let located = own.locate_node(&head).map(|_| ());
    works(told, "front", &located);
    let triangulated = P2T::triangulate_context(&mut own);
    tell_the_state(told, "context", &triangulated, &own);
    tell_the_context(&mut own, &head, told);
    let node = AdvancingFrontNode::new(head);
    let removed = own.remove_node(&node);
    works(told, "node", &removed);
    let finalized = DTSweep::finalization_constraints(&mut own);
    tell_the_state(told, "constraints", &finalized, &own);
    own.clear();
    let is_clear = own.debug_context().is_none_or(|seen| {
        seen.primary_triangle.is_none() && seen.active_node.is_none() && seen.active_constraint.is_none()
    });
    say!(told, own.step_count(), own.points.len(), own.triangles.len(), y(is_clear));
}

fn tell_the_state(told: &mut Answers, what: &str, result: &Result<()>, own: &DTSweepContext) {
    if works(told, what, result) {
        tell_the_triangles(told, what, own.triangulatable().expect("what is triangulated"));
    }
}

fn tell_the_context(own: &mut DTSweepContext, head: &PointRef, told: &mut Answers) {
    let known = own.triangulatable().and_then(|set| set.triangles().ok().flatten()).unwrap_or_default().to_vec();
    let flags = [own.basin.left_highest, own.edge_event.right].map(y).join(" ");
    let edge = e(own.edge_event.constrained_edge.as_ref());
    say!(told, own.step_count(), own.triangles.len(), n(own.basin.width), flags, edge);
    let basin = [&own.basin.left_node, &own.basin.bottom_node, &own.basin.right_node];
    told.say(basin.map(|own| node(own.as_ref(), &known)).join(" "));
    own.debug(|seen| seen.active_point = Some(head.clone()));
    if let Some(seen) = own.debug_context() {
        let triangles = [&seen.primary_triangle, &seen.secondary_triangle].map(|own| t(own.as_ref(), &known)).join(" ");
        say!(told, y(seen.is_debug_context()), triangles, maybe(seen.active_point.as_ref()));
        say!(told, node(seen.active_node.as_ref(), &known), e(seen.active_constraint.as_ref()));
    }
}

#[test]
fn the_sweep_goes_through_the_states_of_the_game() {
    compare("DTSweepContext", |dice, told| {
        let place = Place::choose(dice);
        let is_watched = dice.chance();
        let mut set: Box<dyn Triangulatable> = if dice.chance() {
            Box::new(ConstrainedPointSet::new(&place.cloud(dice, 3, 8)).expect("points"))
        } else {
            Box::new(PointSet::new(&place.cloud(dice, 2, 8)).expect("points"))
        };
        sweep(&mut *set, is_watched, told);
    });
}

#[test]
fn advancing_front() {
    compare("AdvancingFront", |dice, told| {
        let place = Place::choose(dice);
        let mut at = dice.some(3, 7, |dice, _| place.number(dice));
        at.sort_by(f64::total_cmp);
        let points: Vec<PointRef> = at.iter().map(|x| TriangulationPoint::at(*x, 1.0)).collect();
        let nodes: Vec<_> = points.iter().cloned().map(AdvancingFrontNode::new).collect();
        for pair in nodes.windows(2) {
            pair[1].set_prev(Some(&pair[0]));
            pair[0].set_next(Some(&pair[1]));
        }
        let mut own = AdvancingFront::new(nodes[0].clone(), nodes[nodes.len() - 1].clone());
        told.say(&own);
        for _ in 0..8 {
            let point = if dice.one_in(6) { place.tri(dice) } else { dice.of(&points) };
            let (what, located) =
                if dice.chance() { ("node", own.locate_node(point.x())) } else { ("point", own.locate_point(&point)) };
            let located = located.map(|found| told.say(node(found.as_ref(), &[])));
            works(told, what, &located);
        }
    });
}
