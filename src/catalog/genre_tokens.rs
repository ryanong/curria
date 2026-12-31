//! The genre field as a list of tokens. Sync, import review and write-back
//! all read it through here, so matching and rewriting never disagree.

const SEPARATORS: [char; 3] = [';', ',', '/'];
const JOINER: &str = "; ";

/// The tokens of a genre field, trimmed, in order, empty ones dropped.
pub fn split(genre: &str) -> Vec<String> {
    genre
        .split(SEPARATORS)
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .map(str::to_string)
        .collect()
}

/// Whether `name` would be read back as more than one token.
pub fn has_separator(name: &str) -> bool {
    name.contains(SEPARATORS)
}

/// What two tokens share when they are the same token: no capitals, no
/// surrounding spaces.
pub fn key(token: &str) -> String {
    token.trim().to_lowercase()
}

pub fn same(a: &str, b: &str) -> bool {
    key(a) == key(b)
}

/// The genre field holding these tokens.
pub fn join<S: AsRef<str>>(tokens: &[S]) -> String {
    tokens
        .iter()
        .map(AsRef::as_ref)
        .collect::<Vec<_>>()
        .join(JOINER)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_on_every_separator() {
        assert_eq!(
            split("Deep House; Tribal, afro / "),
            ["Deep House", "Tribal", "afro"]
        );
    }

    #[test]
    fn drops_empty_tokens() {
        assert_eq!(split(" ;, /House;;"), ["House"]);
    }

    #[test]
    fn tokens_in_other_capitals_are_the_same() {
        assert!(same("deep", " DEEP "));
        assert_eq!(key("Deep"), "deep");
    }

    #[test]
    fn joins_with_a_semicolon_and_space() {
        assert_eq!(join(&["Deep House", "FLOWING"]), "Deep House; FLOWING");
    }
}
