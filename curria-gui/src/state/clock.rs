/// `1:12:40`, or `42:10` for less than an hour.
pub fn clock_words(whole_secs: u64) -> String {
    let (hours, minutes, seconds) = (whole_secs / 3600, whole_secs / 60 % 60, whole_secs % 60);
    match hours {
        0 => format!("{minutes}:{seconds:02}"),
        _ => format!("{hours}:{minutes:02}:{seconds:02}"),
    }
}
