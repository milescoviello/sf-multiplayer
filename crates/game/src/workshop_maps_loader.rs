use crate::workshop_map_wrapper::WorkshopMapWrapper;

#[derive(Clone, Debug, Default)]
pub struct WorkshopMapsLoader {
    pub is_downloading: bool,
    pub last_map_needed_downloading: bool,
    pub loaded_custom_levels: Vec<WorkshopMapWrapper>,
}
