use sf_maps::editor::CustomLevel;

#[derive(Clone, Debug)]
pub struct CustomLevelWrapper {
    pub level_data: CustomLevel,
    pub publish_id: u64,
}

impl CustomLevelWrapper {
    pub fn new(level_data: CustomLevel, publish_id: u64) -> Self {
        Self { level_data, publish_id }
    }
}
