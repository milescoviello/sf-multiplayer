//! Points and triangles are compared as in the original: `Rc::ptr_eq` where it asks for the same object, `equals_object`
//! where a list of the runtime looks for one.

mod advancing_front;
mod constrained_point_set;
mod contour;
mod delaunay_triangle;
mod dt_sweep;
mod dt_sweep_context;
mod dt_sweep_point_comparator;
mod edge;
mod exception;
mod fixed_array3;
mod fixed_bit_array3;
mod generators;
mod math_util;
mod p2t;
mod point2d;
mod point2d_enumerator;
mod point2d_list;
mod point_list;
mod point_set;
mod polygon;
mod polygon_operation_context;
mod polygon_point;
mod polygon_util;
mod rect2d;
mod split_complex_polygon_node;
mod triangulatable;
mod triangulation_constraint;
mod triangulation_point;
mod triangulation_util;

pub use advancing_front::{AdvancingFront, AdvancingFrontNode};
pub use constrained_point_set::ConstrainedPointSet;
pub use contour::Contour;
pub use delaunay_triangle::{DelaunayTriangle, TriangleRef};
pub use dt_sweep::DTSweep;
pub use dt_sweep_context::{
    DTSweepBasin, DTSweepContext, DTSweepDebugContext, DTSweepEdgeEvent, TriangulationAlgorithm,
};
pub use dt_sweep_point_comparator::DTSweepPointComparator;
pub use edge::{Edge, EdgeIntersectInfo};
pub use exception::{Exception, PointOnEdgeException, Result};
pub use fixed_array3::{FixedArray3, Same};
pub use fixed_bit_array3::FixedBitArray3;
pub use generators::{PointGenerator, PolygonGenerator};
pub use math_util::{EPSILON, MathUtil};
pub use p2t::P2T;
pub use point_list::PointList;
pub use point_set::PointSet;
pub use point2d::{Point2D, PointRef};
pub use point2d_enumerator::Point2DEnumerator;
pub use point2d_list::{ANGULAR_SLOP, LINEAR_SLOP, MAX_POLYGON_VERTICES, Point2DList, PolygonError, WindingOrderType};
pub use polygon::{Polygon, PolygonSet};
pub use polygon_operation_context::{PolygonOperationContext, Side};
pub use polygon_point::PolygonPoint;
pub use polygon_util::{PolyOperation, PolyUnionError, PolygonUtil};
pub use rect2d::Rect2D;
pub use split_complex_polygon_node::{SplitComplexPolygonNode, remainder};
pub use triangulatable::{Parent, Settings, Triangulatable, TriangulationMode};
pub use triangulation_constraint::{DTSweepConstraint, TriangulationConstraint};
pub use triangulation_point::{TriangulationPoint, VERTEX_CODE_DEFAULT_PRECISION};
pub use triangulation_util::{LineRules, Orientation, TriangulationUtil};
