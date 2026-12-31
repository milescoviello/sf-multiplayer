use crate::workshop::{FileDownloaded, ItemDetails, Workshop};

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

const SECONDS_OF_A_DAY: i64 = 24 * 60 * 60;

fn is_a_leap_year(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

pub(crate) fn to_short_date_string(unix_seconds: i64) -> String {
    let mut day = unix_seconds.div_euclid(SECONDS_OF_A_DAY);
    let mut year = 1970;
    let days_of = |year| if is_a_leap_year(year) { 366 } else { 365 };
    while day < 0 {
        year -= 1;
        day += days_of(year);
    }
    while day >= days_of(year) {
        day -= days_of(year);
        year += 1;
    }
    let february = if is_a_leap_year(year) { 29 } else { 28 };
    let mut month = 1;
    for days in [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30] {
        if day < days {
            break;
        }
        day -= days;
        month += 1;
    }
    format!("{month}/{}/{year}", day + 1)
}

impl WorkshopMapWrapper {
    pub fn new(details: ItemDetails, seconds_ahead_of_utc: i32, workshop: &mut impl Workshop) -> Self {
        workshop.download_file(details.preview_file, 0);
        let created = i64::from(details.created_in_unix_seconds) + i64::from(seconds_ahead_of_utc);
        Self {
            author_id: details.owner,
            level_name: details.title,
            description: details.description,
            date_time: to_short_date_string(created),
            publish_id: details.publish_id,
            preview_file_data: None,
            visibility: details.visibility,
        }
    }

    pub fn on_preview_image_downloaded(&mut self, file: Option<FileDownloaded>, workshop: &mut impl Workshop) {
        if let Some(FileDownloaded { file, is_ok: true, size_in_bytes }) = file {
            self.preview_file_data = Some(workshop.read_file(file, size_in_bytes));
        }
    }
}
