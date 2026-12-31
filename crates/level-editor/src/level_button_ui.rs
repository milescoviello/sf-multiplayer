use crate::dialouge_panel_ui::Deed;
use crate::scene::Thing;

#[derive(Clone, Debug)]
pub struct LevelButtonUI {
    pub thing: Thing,
    pub level_name_text: String,
    pub shows_the_workshop_icon: bool,
    pub on_click: Deed,
    pub on_delete: Deed,
}
