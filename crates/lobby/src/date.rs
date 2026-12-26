const SECONDS_PER_DAY: u32 = 86_400;
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// Days to a date by Howard Hinnant's `civil_from_days`.
fn date(days: u32) -> (u32, u32, u32) {
    let shifted = days + 719_468;
    let era = shifted / 146_097;
    let day_of_era = shifted % 146_097;
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 };
    (year_of_era + era * 400 + u32::from(month <= 2), month, day)
}

pub fn stamp(unix: u32) -> String {
    let (year, month, day) = date(unix / SECONDS_PER_DAY);
    let time = unix % SECONDS_PER_DAY;
    format!("{year:04}{month:02}{day:02}-{:02}{:02}{:02}", time / 3600, time / 60 % 60, time % 60)
}

pub fn label(stamp: &str) -> Option<String> {
    let (date, time) = stamp.split_once('-')?;
    let month: usize = date.get(4..6)?.parse().ok()?;
    let day: u32 = date.get(6..8)?.parse().ok()?;
    Some(format!("{} {day} {}:{}", MONTHS.get(month.checked_sub(1)?)?, time.get(0..2)?, time.get(2..4)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamps_are_utc_dates() {
        assert_eq!(stamp(0), "19700101-000000");
        assert_eq!(stamp(951_827_696), "20000229-123456");
        assert_eq!(stamp(1_794_220_131), "20261109-102851");
        assert_eq!(label("20261109-102531").as_deref(), Some("Nov 9 10:25"));
        assert_eq!(label("20261309-102531"), None);
    }
}
