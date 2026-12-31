use sf_game::workshop::Workshop;

pub trait Steam: Workshop {
    fn create_item(&mut self);
    fn start_item_update(&mut self, item: u64) -> u64;
    fn set_item_title(&mut self, update: u64, title: &str);
    fn set_item_description(&mut self, update: u64, description: &str);
    fn set_item_content(&mut self, update: u64, path: &str);
    fn set_item_preview(&mut self, update: u64, path: &str);
    fn submit_item_update(&mut self, update: u64, change_note: &str);
    fn activate_game_overlay_to_web_page(&mut self, url: &str);
}
