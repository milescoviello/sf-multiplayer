use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::exception::Result;
use super::triangulation_point::VERTEX_CODE_DEFAULT_PRECISION;
use super::{DTSweepContext, Rect2D, TriangleRef};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriangulationMode {
    Unconstrained,
    Constrained,
    Polygon,
}

#[derive(Debug)]
pub struct Settings {
    pub file_name: RefCell<Option<String>>,
    pub display_flip_x: Cell<bool>,
    pub display_flip_y: Cell<bool>,
    pub display_rotate: Cell<f32>,
    pub precision: Cell<f64>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            file_name: RefCell::default(),
            display_flip_x: Cell::default(),
            display_flip_y: Cell::default(),
            display_rotate: Cell::default(),
            precision: Cell::new(VERTEX_CODE_DEFAULT_PRECISION),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Parent {
    pub(super) settings: Rc<Settings>,
    pub(super) mode: TriangulationMode,
}

pub trait Triangulatable {
    fn as_parent(&self) -> Parent {
        Parent { settings: self.settings().clone(), mode: self.triangulation_mode() }
    }

    fn triangles(&self) -> Result<Option<&[TriangleRef]>>;

    fn triangulation_mode(&self) -> TriangulationMode;

    fn settings(&self) -> &Rc<Settings>;

    fn file_name(&self) -> Option<String> {
        self.settings().file_name.borrow().clone()
    }

    fn set_file_name(&mut self, value: Option<&str>) {
        self.settings().file_name.replace(value.map(str::to_owned));
    }

    fn display_flip_x(&self) -> bool {
        self.settings().display_flip_x.get()
    }

    fn set_display_flip_x(&mut self, value: bool) {
        self.settings().display_flip_x.set(value);
    }

    fn display_flip_y(&self) -> bool {
        self.settings().display_flip_y.get()
    }

    fn set_display_flip_y(&mut self, value: bool) {
        self.settings().display_flip_y.set(value);
    }

    fn display_rotate(&self) -> f32 {
        self.settings().display_rotate.get()
    }

    fn set_display_rotate(&mut self, value: f32) {
        self.settings().display_rotate.set(value);
    }

    fn precision(&self) -> f64 {
        self.settings().precision.get()
    }

    fn set_precision(&mut self, value: f64) {
        self.settings().precision.set(value);
    }

    fn bounds(&self) -> &Rect2D;

    fn min_x(&self) -> f64 {
        self.bounds().min_x()
    }

    fn max_x(&self) -> f64 {
        self.bounds().max_x()
    }

    fn min_y(&self) -> f64 {
        self.bounds().min_y()
    }

    fn max_y(&self) -> f64 {
        self.bounds().max_y()
    }

    fn prepare(&mut self, tcx: &mut DTSweepContext) -> Result<()>;

    fn add_triangle(&mut self, t: TriangleRef) -> Result<()>;

    fn add_triangles(&mut self, list: &[TriangleRef]) -> Result<()>;

    fn clear_triangles(&mut self) -> Result<()>;

    fn keep_alive(&mut self, triangles: Vec<TriangleRef>);
}
