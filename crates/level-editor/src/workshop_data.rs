#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkshopData {
    pub is_new: bool,
    pub published_file_id: u64,
    pub directory_path: String,
    pub path: String,
    pub preview_image_path: String,
    pub level_name: String,
    pub description: String,
}

impl Default for WorkshopData {
    fn default() -> Self {
        Self {
            is_new: true,
            published_file_id: 0,
            directory_path: String::new(),
            path: String::new(),
            preview_image_path: String::new(),
            level_name: String::new(),
            description: String::new(),
        }
    }
}
