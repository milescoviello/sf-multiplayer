use super::exception::Result;
use super::{DTSweep, DTSweepContext, PolygonSet, Triangulatable, TriangulationAlgorithm};

pub struct P2T;

impl P2T {
    pub fn triangulate_set(ps: &mut PolygonSet) -> Result<()> {
        ps.polygons_mut().iter_mut().try_for_each(|polygon| Self::triangulate(polygon))
    }

    pub fn triangulate(t: &mut dyn Triangulatable) -> Result<()> {
        Self::triangulate_with(TriangulationAlgorithm::default(), t)
    }

    pub fn create_context<'a>(_: TriangulationAlgorithm) -> DTSweepContext<'a> {
        DTSweepContext::new()
    }

    pub fn triangulate_with(algorithm: TriangulationAlgorithm, t: &mut dyn Triangulatable) -> Result<()> {
        let mut context = Self::create_context(algorithm);
        context.prepare_triangulation(t)?;
        Self::triangulate_context(&mut context)
    }

    pub fn triangulate_context(tcx: &mut DTSweepContext) -> Result<()> {
        DTSweep::triangulate(tcx)
    }
}
