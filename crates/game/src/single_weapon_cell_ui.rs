use sf_protocol::SteamId;

use crate::map_wrapper::MapType;
use crate::single_map_ui::SingleMapUI;
use crate::steam::{Steam, SteamRequest};

const RELEASE_OF_THE_GAME: &str = "2017/09/27";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SingleWeaponCellUI {
    pub image_data: Option<Vec<u8>>,
    pub map_index: String,
    pub map_name: String,
    pub description: String,
    pub author: String,
    pub date_time: String,
    pub(crate) id: u64,
    has_begun_to_wait_in_this_frame: bool,
    waits_for_the_name_of: Option<SteamId>,
}

impl SingleWeaponCellUI {
    pub fn init(id: u64, map: &SingleMapUI, steam: &Steam, requests: &mut Vec<SteamRequest>) -> Self {
        let mut own = Self {
            image_data: map.get_image_data().cloned(),
            map_index: map.map_index.clone(),
            map_name: map.map_name.clone(),
            description: String::new(),
            author: String::new(),
            date_time: get_date(map),
            id,
            has_begun_to_wait_in_this_frame: false,
            waits_for_the_name_of: None,
        };
        own.author = own.get_author(map, steam, requests);
        own
    }

    fn get_author(&mut self, map: &SingleMapUI, steam: &Steam, requests: &mut Vec<SteamRequest>) -> String {
        match (map.map_type_enum, &map.custom_wrapper) {
            (MapType::Landfall, _) => "LANDFALL".into(),
            (MapType::CustomLocal, _) => steam.get_friend_persona_name(steam.own).into(),
            (MapType::CustomOnline, Some(wrapper)) => {
                let author = SteamId(wrapper.author_id);
                if steam.request_user_information(author, requests) {
                    self.waits_for_the_name_of = Some(author);
                    self.waiting_for_love(steam, requests);
                    self.has_begun_to_wait_in_this_frame = true;
                }
                steam.get_friend_persona_name(author).into()
            }
            (MapType::CustomOnline, None) => "Unknown".into(),
        }
    }

    pub fn waiting_for_love(&mut self, steam: &Steam, requests: &mut Vec<SteamRequest>) -> bool {
        if std::mem::take(&mut self.has_begun_to_wait_in_this_frame) {
            return false;
        }
        let Some(user) = self.waits_for_the_name_of else { return false };
        if steam.request_user_information(user, requests) {
            return false;
        }
        self.waits_for_the_name_of = None;
        self.author = steam.get_friend_persona_name(user).into();
        true
    }
}

fn get_date(map: &SingleMapUI) -> String {
    match map.map_type_enum {
        MapType::Landfall => RELEASE_OF_THE_GAME.into(),
        MapType::CustomLocal | MapType::CustomOnline => map.date_time.clone(),
    }
}
