#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Visibility {
    #[default]
    Public,
    FriendsOnly,
    Private,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorkshopMapWrapper {
    pub author_id: u64,
    pub level_name: String,
    pub description: String,
    pub date_time: String,
    pub publish_id: u64,
    pub preview_file_data: Option<Vec<u8>>,
    pub visibility: Visibility,
}
