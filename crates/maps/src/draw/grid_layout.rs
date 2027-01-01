use super::Art;
use super::screen::{Element, Frame, rects_of};
use crate::extract::hierarchy::Hierarchy;
use crate::managed::{Record, Value};
use crate::unity::{Result, fail};

struct GridLayoutGroup {
    cell_size: [f32; 2],
    spacing: [f32; 2],
}

impl GridLayoutGroup {
    fn of(settings: &Record) -> Result<Self> {
        let begins_in_the_corner = ["m_ChildAlignment", "m_StartCorner", "m_StartAxis", "m_Constraint"]
            .into_iter()
            .map(|name| Ok(settings.integer(name)? == 0))
            .collect::<Result<Vec<_>>>()?;
        let is_padded = !matches!(settings.get("m_Padding")?, Value::Integers(padding) if padding == &[0; 4]);
        if is_padded || begins_in_the_corner.contains(&false) {
            return fail("a grid that is filled in another way than along the lines from the upper left corner");
        }
        Ok(Self { cell_size: settings.vector("m_CellSize")?, spacing: settings.vector("m_Spacing")? })
    }

    fn cells(&self, width: f32, count: usize) -> impl Iterator<Item = [f32; 2]> {
        const ROUNDING: f32 = 0.001;
        let steps = [0, 1].map(|axis| self.cell_size[axis] + self.spacing[axis]);
        let columns = ((width + self.spacing[0] + ROUNDING) / steps[0]).floor().max(1.0) as usize;
        (0..count).map(move |cell| [steps[0] * (cell % columns) as f32, steps[1] * (cell / columns) as f32])
    }

    fn frame(&self, [from_the_left, from_the_top]: [f32; 2], pivot: [f32; 2]) -> Frame {
        const UPPER_LEFT: [f32; 2] = [0.0, 1.0];
        let [width, height] = self.cell_size;
        Frame {
            anchors: [UPPER_LEFT; 2],
            position: [from_the_left + width * pivot[0], -from_the_top - height * (1.0 - pivot[1])],
            size: self.cell_size,
            pivot,
        }
    }
}

impl Art {
    pub(super) fn grid_layouts(&self, hierarchy: &Hierarchy, elements: &mut [Element]) -> Result<()> {
        let rects = rects_of(elements);
        for (index, raw) in hierarchy.nodes.iter().enumerate() {
            let Some(part) = hierarchy.script(index, "GridLayoutGroup") else { continue };
            if raw.children.is_empty() || !part.is_enabled()? {
                continue;
            }
            let grid = GridLayoutGroup::of(&self.settings.read(&self.files, &part.at)?.values)?;
            let (low, high) = rects[index];
            for (child, at) in raw.children.iter().zip(grid.cells(high[0] - low[0], raw.children.len())) {
                let pivot = elements[*child].frame.unwrap_or_default().pivot;
                elements[*child].frame = Some(grid.frame(at, pivot));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::GridLayoutGroup;

    #[test]
    fn cells_fill_the_lines_from_the_upper_left_corner() {
        let grid = GridLayoutGroup { cell_size: [150.0, 42.0], spacing: [0.0, 4.0] };
        let cells: Vec<_> = grid.cells(449.9995, 4).collect();
        assert_eq!(cells, [[0.0, 0.0], [150.0, 0.0], [300.0, 0.0], [0.0, 46.0]]);
        assert_eq!(grid.cells(10.0, 2).last(), Some([0.0, 46.0]));
        let frame = grid.frame([150.0, 46.0], [0.5, 0.25]);
        assert_eq!((frame.anchors, frame.position, frame.size), ([[0.0, 1.0]; 2], [225.0, -77.5], [150.0, 42.0]));
    }
}
