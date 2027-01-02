use super::Art;
use crate::extract::hierarchy::Hierarchy;
use crate::extract::start_scene::reference;
use crate::managed::Record;
use crate::unity::{Pointer, Result, fail};

const ELASTIC: i64 = 1;
const HIDES_ITSELF_AND_GIVES_ROOM: i64 = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scrollbar {
    pub element: usize,
    pub handle: usize,
    pub axis: usize,
    pub is_reversed: bool,
    pub value: f32,
    pub size: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollView {
    pub element: usize,
    pub content: usize,
    pub viewport: usize,
    pub bars: [Scrollbar; 2],
    pub spacing: [f32; 2],
    pub elasticity: f32,
    pub deceleration_rate: f32,
    pub sensitivity: f32,
}

impl Art {
    pub(super) fn scroll_views(&self, branch: &Hierarchy) -> Result<Vec<ScrollView>> {
        let all = (0..branch.nodes.len()).filter_map(|node| Some((node, branch.script(node, "ScrollRect")?)));
        all.map(|(element, part)| self.scroll_view(branch, element, &part.at)).collect()
    }

    fn inside(&self, branch: &Hierarchy, (node, at): (usize, &Pointer), own: &Record, field: &str) -> Result<usize> {
        let found = branch.owner_beside(node, &self.files, at, reference(own, field)?)?;
        found.map_or_else(|| fail(format!("a scroll view without its {field}")), Ok)
    }

    fn scroll_view(&self, branch: &Hierarchy, element: usize, at: &Pointer) -> Result<ScrollView> {
        let own = self.settings.read(&self.files, at)?.values;
        let moves = own.flag("m_Horizontal")? && own.flag("m_Vertical")? && own.flag("m_Inertia")?;
        let visibility =
            [own.integer("m_HorizontalScrollbarVisibility")?, own.integer("m_VerticalScrollbarVisibility")?];
        if !moves || own.integer("m_MovementType")? != ELASTIC || visibility != [HIDES_ITSELF_AND_GIVES_ROOM; 2] {
            return fail("a scroll view that moves in another way");
        }
        let inside = |field: &str| self.inside(branch, (element, at), &own, field);
        let bar = |field: &str| self.scrollbar(branch, inside(field)?);
        Ok(ScrollView {
            element,
            content: inside("m_Content")?,
            viewport: inside("m_Viewport")?,
            bars: [bar("m_HorizontalScrollbar")?, bar("m_VerticalScrollbar")?],
            spacing: [own.number("m_HorizontalScrollbarSpacing")?, own.number("m_VerticalScrollbarSpacing")?],
            elasticity: own.number("m_Elasticity")?,
            deceleration_rate: own.number("m_DecelerationRate")?,
            sensitivity: own.number("m_ScrollSensitivity")?,
        })
    }

    fn scrollbar(&self, branch: &Hierarchy, element: usize) -> Result<Scrollbar> {
        let Some(part) = branch.script(element, "Scrollbar") else { return fail("a scroll view with another bar") };
        let own = self.settings.read(&self.files, &part.at)?.values;
        let direction = own.integer("m_Direction")?;
        if own.integer("m_NumberOfSteps")? > 1 {
            return fail("a scrollbar that moves in steps");
        }
        Ok(Scrollbar {
            element,
            handle: self.inside(branch, (element, &part.at), &own, "m_HandleRect")?,
            axis: (direction / 2) as usize,
            is_reversed: direction % 2 == 1,
            value: own.number("m_Value")?,
            size: own.number("m_Size")?,
        })
    }
}
