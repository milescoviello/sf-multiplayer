use super::Art;
use crate::extract::hierarchy::{Hierarchy, MadeLater};
use crate::extract::start_scene::reference;
use crate::managed::Record;
use crate::unity::{Pointer, Result, fail};

const MAPS_PER_PAGE: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LabeledToggle {
    pub toggle: usize,
    pub text: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CategoryRow {
    pub category: LabeledToggle,
    pub panel: usize,
    pub cells: Vec<LabeledToggle>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SelectionPage {
    pub rows: Vec<CategoryRow>,
    pub selector: usize,
    pub category_active_color: [f32; 4],
    pub category_deactive_color: [f32; 4],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MapPage {
    pub page: SelectionPage,
    pub go_right_arrow: usize,
    pub go_left_arrow: usize,
    pub random_order_maps_toggle: usize,
    pub info_text: usize,
}

struct Handler<'a> {
    art: &'a Art,
    branch: &'a Hierarchy,
    at: Pointer,
    settings: Record,
}

impl Handler<'_> {
    fn element(&self, name: &str) -> Result<usize> {
        let owner = self.branch.owner(&self.art.files, &self.at, reference(&self.settings, name)?)?;
        owner.map_or_else(|| fail(format!("{name} is not in the menu")), Ok)
    }

    fn page(&self, tag: &str, cells_in: impl Fn(usize) -> Vec<usize>) -> Result<SelectionPage> {
        let is_a_row = |node: &usize| self.branch.script(*node, tag).is_some();
        let rows = self.branch.active_descendants(0).into_iter().filter(is_a_row);
        Ok(SelectionPage {
            rows: rows.map(|row| self.row(row, &cells_in)).collect::<Result<_>>()?,
            selector: self.element("m_Selector")?,
            category_active_color: self.settings.vector("m_CategoryActiveColor")?,
            category_deactive_color: self.settings.vector("m_CategoryDeactiveColor")?,
        })
    }

    fn row(&self, row: usize, cells_in: impl Fn(usize) -> Vec<usize>) -> Result<CategoryRow> {
        let child = |name: &str| {
            let child = self.branch.child(row, name);
            child.map_or_else(|| fail(format!("a row of switches has no {name}")), Ok)
        };
        let cells = cells_in(child("Grid")?).into_iter();
        let cells = cells.filter(|cell| self.branch.script(*cell, "Toggle").is_some());
        Ok(CategoryRow {
            category: self.labeled(child("Toggle")?)?,
            panel: child("Panel")?,
            cells: cells.map(|cell| self.labeled(cell)).collect::<Result<_>>()?,
        })
    }

    fn labeled(&self, toggle: usize) -> Result<LabeledToggle> {
        Ok(LabeledToggle { toggle, text: self.text_in(toggle)? })
    }

    fn text_in(&self, element: usize) -> Result<usize> {
        let mut open = vec![element];
        while let Some(node) = open.pop() {
            if self.branch.script(node, "TextMeshProUGUI").is_some() {
                return Ok(node);
            }
            open.extend(self.branch.nodes[node].children.iter().rev());
        }
        fail("a switch without words")
    }
}

impl Art {
    fn handler<'a>(&'a self, main: &Hierarchy, branch: &'a Hierarchy, name: &str) -> Result<Handler<'a>> {
        let at = main.find_script(name)?.1.at.clone();
        let settings = self.settings.read(&self.files, &at)?.values;
        Ok(Handler { art: self, branch, at, settings })
    }

    pub(super) fn cells_of_the_map_page(&self, main: &Hierarchy) -> Result<MadeLater> {
        let transform = |node: usize| main.nodes[node].components[0].at.clone();
        let cell = self.handler(main, main, "MapSelectionHandler")?.element("m_MapCell")?;
        let rows = (0..main.nodes.len()).filter(|node| main.script(*node, "MapCategoryTAG").is_some());
        let grids = rows.filter_map(|row| main.child(row, "Grid"));
        Ok(grids.map(|grid| (transform(grid).key(), vec![transform(cell); MAPS_PER_PAGE])).collect())
    }

    pub(super) fn weapon_page(&self, main: &Hierarchy, branch: &Hierarchy) -> Result<SelectionPage> {
        self.handler(main, branch, "WeaponSelectionHandler")?
            .page("WeaponCategoryTAG", |grid| branch.active_descendants(grid))
    }

    pub(super) fn map_page(&self, main: &Hierarchy, branch: &Hierarchy) -> Result<MapPage> {
        let handler = self.handler(main, branch, "MapSelectionHandler")?;
        Ok(MapPage {
            page: handler.page("MapCategoryTAG", |grid| branch.nodes[grid].children.clone())?,
            go_right_arrow: handler.element("m_GoRightArrow")?,
            go_left_arrow: handler.element("m_GoLeftArrow")?,
            random_order_maps_toggle: handler.element("m_RandomOrderMapsToggle")?,
            info_text: handler.text_in(handler.element("m_PreviewUI")?)?,
        })
    }
}
