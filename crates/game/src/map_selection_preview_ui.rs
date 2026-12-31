use crate::single_weapon_cell_ui::SingleWeaponCellUI;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreviewTexture {
    Default,
    Loaded(Vec<u8>),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MapSelectionPreviewUI {
    pub image: Option<PreviewTexture>,
    pub info_text: String,
    current_map: Option<u64>,
}

impl MapSelectionPreviewUI {
    pub fn assign_new_preview(&mut self, texture: PreviewTexture, map: &SingleWeaponCellUI) {
        self.current_map = Some(map.id);
        self.image = Some(texture);
        self.assign_text(map);
    }

    fn assign_text(&mut self, map: &SingleWeaponCellUI) {
        let SingleWeaponCellUI { map_name, author, description, date_time, .. } = map;
        self.info_text = [map_name, author, description, date_time].map(String::as_str).join("\n");
    }

    pub fn text_updated(&mut self, map: &SingleWeaponCellUI) {
        if self.current_map == Some(map.id) {
            self.assign_text(map);
        }
    }
}
