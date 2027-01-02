use sf_game::workshop::{Friends, ItemDetails, ItemState, Items, Workshop};
use sf_level_editor::publishing::Steam;

pub struct WithoutSteam;

impl Items for WithoutSteam {
    fn item_state(&self, _: u64) -> ItemState {
        ItemState::NONE
    }

    fn download_item(&mut self, _: u64, _: bool) -> bool {
        false
    }
}

impl Workshop for WithoutSteam {
    fn is_initialized(&self) -> bool {
        false
    }

    fn app_id(&self) -> u32 {
        0
    }

    fn subscribed_items(&self) -> Vec<u64> {
        vec![]
    }

    fn subscribe_item(&mut self, _: u64) {}

    fn unsubscribe_item(&mut self, _: u64) {}

    fn query_details(&mut self, _: &[u64]) {}

    fn query_result(&mut self, _: u64, _: u32) -> Option<ItemDetails> {
        None
    }

    fn download_file(&mut self, _: u64, _: u32) {}

    fn read_file(&mut self, _: u64, _: usize) -> Vec<u8> {
        vec![]
    }
}

impl Friends for WithoutSteam {
    fn request_user_information(&mut self, _: u64, _: bool) -> bool {
        false
    }

    fn get_friend_persona_name(&self, _: u64) -> String {
        String::new()
    }

    fn get_persona_name(&self) -> String {
        String::new()
    }
}

impl Steam for WithoutSteam {
    fn create_item(&mut self) {
        unreachable!("the editor asks first whether Steam runs");
    }

    fn start_item_update(&mut self, _: u64) -> u64 {
        unreachable!("the editor asks first whether Steam runs");
    }

    fn set_item_title(&mut self, _: u64, _: &str) {
        unreachable!("the editor asks first whether Steam runs");
    }

    fn set_item_description(&mut self, _: u64, _: &str) {
        unreachable!("the editor asks first whether Steam runs");
    }

    fn set_item_content(&mut self, _: u64, _: &str) {
        unreachable!("the editor asks first whether Steam runs");
    }

    fn set_item_preview(&mut self, _: u64, _: &str) {
        unreachable!("the editor asks first whether Steam runs");
    }

    fn submit_item_update(&mut self, _: u64, _: &str) {
        unreachable!("the editor asks first whether Steam runs");
    }

    fn activate_game_overlay_to_web_page(&mut self, _: &str) {
        unreachable!("the editor asks first whether Steam runs");
    }
}
