//! A song's key as a value: read from a Camelot code or a musical key,
//! written as either, and ordered round the Camelot wheel.

use std::cmp::Ordering;

/// Spelled as DJs usually do, by pitch class from C.
const MAJOR_KEYS: [&str; 12] = [
    "C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];
const MINOR_KEYS: [&str; 12] = [
    "Cm", "C#m", "Dm", "Ebm", "Em", "Fm", "F#m", "Gm", "Abm", "Am", "Bbm", "Bm",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MusicalKey {
    /// Pitch class, from 0 for C to 11 for B.
    tonic: u8,
    major: bool,
}

impl MusicalKey {
    pub fn new(tonic: u8, major: bool) -> Self {
        Self {
            tonic: tonic % 12,
            major,
        }
    }

    /// Every key, round the Camelot wheel: 1A, 1B, 2A and so on to 12B.
    pub fn all() -> impl Iterator<Item = Self> {
        (1..=12).flat_map(|hour| [false, true].map(|major| Self::at_hour(hour, major)))
    }

    /// Read "8A", "Am", "G#m" or "A minor"; `None` when `words` are no key.
    pub fn read(words: &str) -> Option<Self> {
        let words = words.trim();
        read_camelot(words).or_else(|| read_musical(words))
    }

    /// Its Camelot code, such as "8A".
    pub fn camelot(self) -> String {
        format!("{}{}", self.hour(), if self.major { 'B' } else { 'A' })
    }

    /// Its musical key, such as "Am", always spelled the same.
    pub fn musical(self) -> &'static str {
        let names = if self.major { MAJOR_KEYS } else { MINOR_KEYS };
        names[usize::from(self.tonic)]
    }

    pub fn is_major(self) -> bool {
        self.major
    }

    /// The number on the Camelot wheel, from 1 to 12.
    ///
    /// The wheel is the circle of fifths renumbered so that adjacent numbers
    /// are a fifth apart: 8B is C major, 9B is G major, and each number's A
    /// slot is the relative minor of its B slot (8A is A minor, the relative
    /// minor of C). So a minor key borrows the number of its relative major,
    /// which is three semitones above its own tonic.
    pub fn hour(self) -> u8 {
        let relative_major = if self.major {
            self.tonic
        } else {
            (self.tonic + 3) % 12
        };
        // A fifth is 7 semitones, and 7 is its own inverse mod 12, so this
        // counts the fifths up from C.
        let fifths = relative_major * 7 % 12;
        (fifths + 7) % 12 + 1
    }

    fn at_hour(hour: u8, major: bool) -> Self {
        let relative_major = (hour + 4) * 7 % 12;
        let tonic = if major {
            relative_major
        } else {
            relative_major + 9
        };
        Self::new(tonic, major)
    }
}

/// Round the wheel: 1A, 1B, 2A and so on to 12B.
impl Ord for MusicalKey {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.hour(), self.major).cmp(&(other.hour(), other.major))
    }
}

impl PartialOrd for MusicalKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn read_camelot(words: &str) -> Option<MusicalKey> {
    let (hour, major) = match words.strip_suffix(['A', 'a']) {
        Some(hour) => (hour, false),
        None => (words.strip_suffix(['B', 'b'])?, true),
    };
    if !hour.chars().all(|digit| digit.is_ascii_digit()) {
        return None;
    }
    let hour = hour.parse().ok()?;
    (1..=12)
        .contains(&hour)
        .then(|| MusicalKey::at_hour(hour, major))
}

fn read_musical(words: &str) -> Option<MusicalKey> {
    let mut rest = words.chars();
    let natural = match rest.next()?.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let after_letter = rest.as_str();
    let (tonic, mode) = if let Some(mode) = after_letter.strip_prefix(['#', '♯']) {
        (natural + 1, mode)
    } else if let Some(mode) = after_letter.strip_prefix(['b', '♭']) {
        (natural + 11, mode)
    } else {
        (natural, after_letter)
    };
    Some(MusicalKey::new(tonic, read_is_major(mode.trim_start())?))
}

fn read_is_major(mode: &str) -> Option<bool> {
    match mode {
        "" => Some(true),
        "m" => Some(false),
        _ => match mode.to_lowercase().as_str() {
            "maj" | "major" => Some(true),
            "min" | "minor" => Some(false),
            _ => None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHEEL: [(&str, &str); 24] = [
        ("1A", "Abm"),
        ("1B", "B"),
        ("2A", "Ebm"),
        ("2B", "F#"),
        ("3A", "Bbm"),
        ("3B", "Db"),
        ("4A", "Fm"),
        ("4B", "Ab"),
        ("5A", "Cm"),
        ("5B", "Eb"),
        ("6A", "Gm"),
        ("6B", "Bb"),
        ("7A", "Dm"),
        ("7B", "F"),
        ("8A", "Am"),
        ("8B", "C"),
        ("9A", "Em"),
        ("9B", "G"),
        ("10A", "Bm"),
        ("10B", "D"),
        ("11A", "F#m"),
        ("11B", "A"),
        ("12A", "C#m"),
        ("12B", "E"),
    ];

    fn key(words: &str) -> MusicalKey {
        MusicalKey::read(words).unwrap()
    }

    #[test]
    fn every_camelot_code_has_its_musical_key() {
        for (camelot, musical) in WHEEL {
            assert_eq!(key(camelot).musical(), musical, "{camelot}");
        }
    }

    #[test]
    fn every_musical_key_has_its_camelot_code() {
        for (camelot, musical) in WHEEL {
            assert_eq!(key(musical).camelot(), camelot, "{musical}");
        }
    }

    #[test]
    fn all_keys_go_round_the_wheel() {
        let codes: Vec<_> = MusicalKey::all().map(MusicalKey::camelot).collect();

        assert_eq!(codes, WHEEL.map(|(camelot, _)| camelot));
    }

    #[test]
    fn another_spelling_is_the_same_key() {
        let spellings = [
            ("G#m", "Abm"),
            ("Dbm", "C#m"),
            ("D#m", "Ebm"),
            ("A#", "Bb"),
            ("Gb", "F#"),
            ("Cb", "B"),
            ("B#", "C"),
            ("A♭m", "Abm"),
            ("F♯", "F#"),
            ("A minor", "Am"),
            ("C maj", "C"),
            ("Bbmin", "Bbm"),
            ("am", "Am"),
            (" Am ", "Am"),
        ];
        for (spelling, musical) in spellings {
            assert_eq!(key(spelling).musical(), musical, "{spelling}");
        }
    }

    #[test]
    fn a_camelot_code_reads_in_small_letters_and_with_a_leading_zero() {
        for spelling in ["8a", "08A"] {
            assert_eq!(key(spelling).camelot(), "8A", "{spelling}");
        }
    }

    #[test]
    fn words_that_are_not_a_key_are_not_read() {
        for words in ["", "atonal", "0A", "13B", "+8A", "8", "H", "Bass", "8m"] {
            assert_eq!(MusicalKey::read(words), None, "{words}");
        }
    }

    #[test]
    fn keys_are_ordered_round_the_wheel() {
        let mut keys: Vec<_> = WHEEL
            .iter()
            .rev()
            .map(|(camelot, _)| key(camelot))
            .collect();

        keys.sort();

        let codes: Vec<_> = keys.into_iter().map(MusicalKey::camelot).collect();
        assert_eq!(codes, WHEEL.map(|(camelot, _)| camelot));
    }
}
