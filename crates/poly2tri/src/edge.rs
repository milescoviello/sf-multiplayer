use super::PointRef;

#[derive(Clone, Debug, Default)]
pub struct Edge {
    pub edge_start: Option<PointRef>,
    pub edge_end: Option<PointRef>,
}

impl Edge {
    pub fn new(edge_start: PointRef, edge_end: PointRef) -> Self {
        Self { edge_start: Some(edge_start), edge_end: Some(edge_end) }
    }
}

#[derive(Clone, Debug)]
pub struct EdgeIntersectInfo {
    pub edge_one: Edge,
    pub edge_two: Edge,
    pub intersection_point: PointRef,
}

impl EdgeIntersectInfo {
    pub fn new(edge_one: Edge, edge_two: Edge, intersection_point: PointRef) -> Self {
        Self { edge_one, edge_two, intersection_point }
    }
}
