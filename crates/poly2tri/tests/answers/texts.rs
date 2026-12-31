use std::rc::Rc;

use sf_poly2tri::{
    DelaunayTriangle, Exception, FixedBitArray3, Orientation, Point2D, Point2DList, PointRef, PolyUnionError, Rect2D,
    Result, TriangleRef, TriangulationConstraint, TriangulationMode, TriangulationPoint, WindingOrderType,
};

use crate::answers::Answers;
use crate::dice::Dice;

pub const TOLERANCES: [f64; 4] = [0.0, 1e-12, 0.01, 1.0];

macro_rules! say {
    ($told:expr, $($word:expr),+ $(,)?) => {
        $told.say([$($word.to_string()),+].join(" "))
    };
}
pub(crate) use say;

#[derive(Clone, Copy)]
pub enum Place {
    Grid,
    Fine,
    Anywhere,
}

impl Place {
    pub fn choose(dice: &mut Dice) -> Self {
        if dice.chance() { Self::Grid } else { Self::Fine }
    }

    pub fn number(self, dice: &mut Dice) -> f64 {
        match self {
            Self::Grid => f64::from(dice.roll(7)),
            Self::Fine => f64::from(dice.roll(1000)) / 37.0,
            Self::Anywhere => number(dice),
        }
    }

    pub fn pair(self, dice: &mut Dice) -> [f64; 2] {
        let x = self.number(dice);
        [x, self.number(dice)]
    }

    pub fn point(self, dice: &mut Dice) -> PointRef {
        let [x, y] = self.pair(dice);
        Rc::new(Point2D::new(x, y))
    }

    pub fn tri(self, dice: &mut Dice) -> PointRef {
        let [x, y] = self.pair(dice);
        TriangulationPoint::at(x, y)
    }

    pub fn ring(self, dice: &mut Dice, least: u32, most: u32) -> Vec<PointRef> {
        dice.some(least, most, |dice, _| self.point(dice))
    }

    pub fn cloud(self, dice: &mut Dice, least: u32, most: u32) -> Vec<PointRef> {
        dice.some(least, most, |dice, _| self.tri(dice))
    }
}

pub fn number(dice: &mut Dice) -> f64 {
    let whole = |dice: &mut Dice, sides: u32, middle: i32| f64::from(dice.roll(sides) as i32 - middle);
    match dice.roll(4) {
        0 => whole(dice, 9, 4),
        1 => whole(dice, 33, 16) / 4.0,
        2 => whole(dice, 2001, 1000) / 700.0,
        _ => whole(dice, 20001, 10000) * 0.37,
    }
}

pub fn order(dice: &mut Dice) -> WindingOrderType {
    dice.of(&[WindingOrderType::Cw, WindingOrderType::Ccw, WindingOrderType::Unknown])
}

pub fn n(value: f64) -> String {
    if value.is_nan() { "NaN".into() } else { format!("{:016x}", value.to_bits()) }
}

pub fn f(value: f32) -> String {
    format!("{:08x}", value.to_bits())
}

pub fn y(flag: bool) -> &'static str {
    crate::answers::yes(flag)
}

pub fn i(index: Option<usize>) -> i32 {
    index.map_or(-1, |index| index as i32)
}

pub fn p(point: &Point2D) -> String {
    format!("{}/{}", n(point.x()), n(point.y()))
}

pub fn maybe(point: Option<&PointRef>) -> String {
    point.map_or_else(|| "nothing".into(), |point| p(point))
}

pub fn all<'a>(points: impl IntoIterator<Item = &'a PointRef>) -> String {
    crate::answers::list(points.into_iter().map(|point| p(point)))
}

pub fn all_or_nothing(points: impl IntoIterator<Item = Option<PointRef>>) -> String {
    crate::answers::list(points.into_iter().map(|point| maybe(point.as_ref())))
}

pub fn r(own: &Rect2D) -> String {
    [own.min_x(), own.max_x(), own.min_y(), own.max_y()].map(n).join("/")
}

pub fn w(order: WindingOrderType) -> &'static str {
    match order {
        WindingOrderType::Cw => "CW",
        WindingOrderType::Ccw => "CCW",
        WindingOrderType::Unknown => "Unknown",
    }
}

pub fn o(orientation: Orientation) -> &'static str {
    match orientation {
        Orientation::Cw => "CW",
        Orientation::Ccw => "CCW",
        Orientation::Collinear => "Collinear",
    }
}

pub fn m(mode: TriangulationMode) -> &'static str {
    match mode {
        TriangulationMode::Unconstrained => "Unconstrained",
        TriangulationMode::Constrained => "Constrained",
        TriangulationMode::Polygon => "Polygon",
    }
}

pub fn u(error: PolyUnionError) -> &'static str {
    match error {
        PolyUnionError::None => "None",
        PolyUnionError::NoIntersections => "NoIntersections",
        PolyUnionError::Poly1InsidePoly2 => "Poly1InsidePoly2",
        PolyUnionError::InfiniteLoop => "InfiniteLoop",
    }
}

pub fn l(own: &Point2DList) -> String {
    format!("{} {} {} {}", all(own.points()), r(own.bounding_box()), w(own.winding_order()), n(own.epsilon()))
}

pub fn e(edge: Option<&Rc<TriangulationConstraint>>) -> String {
    edge.map_or_else(|| "nothing".into(), |edge| format!("{edge} {} {}", p(&edge.p()), p(&edge.q())))
}

pub fn found(edge: Option<&Rc<TriangulationConstraint>>) -> String {
    format!("{} {}", y(edge.is_some()), e(edge))
}

fn bits(own: FixedBitArray3) -> String {
    own.enumerate().map(|bit| if bit { '1' } else { '0' }).collect()
}

pub fn t(own: Option<&TriangleRef>, all: &[TriangleRef]) -> String {
    let Some(own) = own else { return "nothing".into() };
    let place = |beside: &TriangleRef| all.iter().position(|own| Rc::ptr_eq(own, beside));
    let neighbors = [0, 1, 2].map(|index| match own.neighbor(index).expect("three neighbors") {
        None => "-".into(),
        Some(beside) => place(&beside).map_or_else(|| "?".into(), |index| index.to_string()),
    });
    let flags = format!("{} {}", bits(own.edge_is_constrained()), bits(own.edge_is_delaunay()));
    let interior = if own.is_interior() { "in" } else { "out" };
    format!("{} {} {flags} {interior}", corners(own), neighbors.join(" "))
}

fn corners(own: &DelaunayTriangle) -> String {
    all_or_nothing([0, 1, 2].map(|index| own.point(index).ok()))
}

pub fn failure(failed: &Exception) -> String {
    match failed {
        Exception::Argument => "ArgumentException".into(),
        Exception::ArgumentNull => "ArgumentNullException".into(),
        Exception::ArgumentOutOfRange => "ArgumentOutOfRangeException".into(),
        Exception::IndexOutOfRange => "IndexOutOfRangeException".into(),
        Exception::InvalidCast => "InvalidCastException".into(),
        Exception::NullReference => "NullReferenceException".into(),
        Exception::NotImplemented(message) => format!("NotImplementedException {message}"),
        Exception::PointOnEdge(edge) => {
            format!("PointOnEdgeException {} {} {} {}", edge.message, p(&edge.a), p(&edge.b), p(&edge.c))
        }
        Exception::StackOverflow => "goes round for ever".into(),
        Exception::Says(message) => format!("Exception {message}"),
    }
}

pub fn works(told: &mut Answers, what: &str, result: &Result<()>) -> bool {
    if let Err(failed) = result {
        say!(told, what, failure(failed));
    }
    result.is_ok()
}
