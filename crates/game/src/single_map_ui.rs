use crate::map_selection_handler::{Navigation, ToggleUI};
use crate::map_wrapper::MapType;
use crate::workshop_map_wrapper::WorkshopMapWrapper;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SingleMapUI {
    pub is_locally_active: bool,
    pub map_name: String,
    pub category_name: String,
    pub map_index: String,
    pub date_time: String,
    pub map_type_enum: MapType,
    pub custom_wrapper: Option<WorkshopMapWrapper>,
    pub map_toggle: Option<ToggleUI>,
    pub image_data: Option<Vec<u8>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LocalWorkshopWrapper {
    pub map_name: String,
    pub map_path: String,
    pub image_data: Option<Vec<u8>>,
    pub created_on: String,
}

impl SingleMapUI {
    pub fn of_the_game(map_name: String, category: &str, load_index: u32, is_on: bool) -> Self {
        Self {
            is_locally_active: is_on,
            map_name,
            category_name: category.to_owned(),
            map_index: load_index.to_string(),
            ..Self::default()
        }
    }

    pub fn of_the_workshop(wrapper: WorkshopMapWrapper, category: &str, is_on: bool) -> Self {
        Self {
            is_locally_active: is_on,
            map_name: wrapper.level_name.clone(),
            category_name: category.to_owned(),
            map_index: wrapper.publish_id.to_string(),
            date_time: wrapper.date_time.clone(),
            map_type_enum: MapType::CustomOnline,
            custom_wrapper: Some(wrapper),
            ..Self::default()
        }
    }

    pub fn on_this_computer(level: LocalWorkshopWrapper, category: &str, is_on: bool) -> Self {
        Self {
            is_locally_active: is_on,
            map_name: level.map_name,
            category_name: category.to_owned(),
            map_index: level.map_path,
            date_time: level.created_on,
            map_type_enum: MapType::CustomLocal,
            image_data: level.image_data,
            ..Self::default()
        }
    }

    pub fn get_image_data(&self) -> Option<&Vec<u8>> {
        match &self.custom_wrapper {
            Some(wrapper) => wrapper.preview_file_data.as_ref(),
            None => self.image_data.as_ref(),
        }
    }

    pub fn add_toggle(&mut self) {
        self.map_toggle = Some(ToggleUI { is_on: self.is_locally_active, navigation: Navigation::default() });
    }
}
