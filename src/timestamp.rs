use chrono::{Utc, FixedOffset, DateTime, Local};

pub fn new() -> String {
    // IST = UTC + 5:30
    let ist = FixedOffset::east_opt(5 * 3600 + 30 * 60).unwrap();
    let now = Utc::now().with_timezone(&ist);
    now.format("%Y%m%dT%H%M%S%6f").to_string()
}

pub fn format_time(time: std::time::SystemTime) -> String {
    let datetime: DateTime<Local> = time.into();

    datetime.format("%-d %B %Y - %-I:%M%p").to_string()
}