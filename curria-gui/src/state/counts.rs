pub fn songs(count: usize) -> String {
    counted(count, "song")
}

/// `1 change`, `1,011 songs`.
pub fn counted(count: usize, noun: &str) -> String {
    if count == 1 {
        format!("1 {noun}")
    } else {
        format!("{} {noun}s", with_thousands(count))
    }
}

/// `1st`, `12th`, `1,003rd`.
pub fn ordinal(place: usize) -> String {
    let ending = match (place % 100, place % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    format!("{}{ending}", with_thousands(place))
}

pub fn with_thousands(count: usize) -> String {
    let digits = count.to_string();
    let groups: Vec<_> = digits
        .as_bytes()
        .rchunks(3)
        .rev()
        .map(String::from_utf8_lossy)
        .collect();
    groups.join(",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_counts_are_grouped_in_thousands() {
        assert_eq!(with_thousands(94), "94");
        assert_eq!(with_thousands(1011), "1,011");
        assert_eq!(with_thousands(1200345), "1,200,345");
    }

    #[test]
    fn one_song_is_not_songs() {
        assert_eq!(songs(1), "1 song");
        assert_eq!(songs(0), "0 songs");
    }
}
