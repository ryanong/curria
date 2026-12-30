//! The search syntax: wanted words, and unwanted terms marked with a minus.

/// A query as typed, split into what the user wants and what they do not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedQuery {
    /// The text to encode for the wanted sound; empty if every term is unwanted.
    pub wanted: String,
    pub unwanted: Vec<String>,
}

/// How an unwanted term was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unwanted {
    /// The name of a personal tag: its tracks are excluded.
    Tag(String),
    /// The name of a saved sound tag: its songs are excluded.
    SoundTag(String),
    /// Anything else: tracks that sound like it rank lower.
    Sound(String),
}

impl ParsedQuery {
    /// Split `query` at its unwanted terms: a minus at the start of the query
    /// or after whitespace, directly before a word or a double-quoted phrase.
    /// An unclosed quote runs to the end. Any other minus is ordinary text.
    pub fn parse(query: &str) -> Self {
        let mut wanted = String::new();
        let mut unwanted = Vec::new();
        let mut rest = query;
        let mut at_term_start = true;

        while let Some(next) = rest.chars().next() {
            if at_term_start && let Some((term, after)) = split_unwanted_term(rest) {
                unwanted.push(term.to_string());
                rest = after;
            } else {
                wanted.push(next);
                rest = &rest[next.len_utf8()..];
            }
            at_term_start = next.is_whitespace();
        }

        if unwanted.is_empty() {
            return Self {
                wanted: query.to_string(),
                unwanted,
            };
        }
        Self {
            wanted: collapse_whitespace(&wanted),
            unwanted,
        }
    }

    /// The names among `names` that the wanted words are, ignoring case. A
    /// name with other words around it is a description, not a tag.
    pub fn wanted_tag_names<'a>(&self, names: &'a [String]) -> Vec<&'a String> {
        names_equal_to(self.wanted.trim(), names)
    }

    /// Sort the unwanted terms into personal tags and saved sound tags,
    /// matched by name ignoring case, and sounds. Tag names differing only in
    /// case are all matched.
    pub fn interpret_unwanted(
        &self,
        tag_names: &[String],
        sound_tag_names: &[String],
    ) -> Vec<Unwanted> {
        self.unwanted
            .iter()
            .flat_map(|term| interpret(term, tag_names, sound_tag_names))
            .collect()
    }
}

fn interpret(term: &str, tag_names: &[String], sound_tag_names: &[String]) -> Vec<Unwanted> {
    let named = |names| names_equal_to(term, names).into_iter().cloned();
    let tags: Vec<_> = named(tag_names)
        .map(Unwanted::Tag)
        .chain(named(sound_tag_names).map(Unwanted::SoundTag))
        .collect();
    if tags.is_empty() {
        return vec![Unwanted::Sound(term.to_string())];
    }
    tags
}

fn names_equal_to<'a>(term: &str, names: &'a [String]) -> Vec<&'a String> {
    names
        .iter()
        .filter(|name| name.to_lowercase() == term.to_lowercase())
        .collect()
}

/// The unwanted term `text` starts with, and the text after it.
fn split_unwanted_term(text: &str) -> Option<(&str, &str)> {
    let after_minus = text.strip_prefix('-')?;
    match after_minus.strip_prefix('"') {
        Some(quoted) => split_phrase(quoted),
        None => split_word(after_minus),
    }
}

fn split_phrase(quoted: &str) -> Option<(&str, &str)> {
    let (phrase, after) = quoted.split_once('"').unwrap_or((quoted, ""));
    let phrase = phrase.trim();
    (!phrase.is_empty()).then_some((phrase, after))
}

fn split_word(text: &str) -> Option<(&str, &str)> {
    let end = text.find(char::is_whitespace).unwrap_or(text.len());
    let (word, after) = text.split_at(end);
    let is_word = !word.is_empty() && !word.starts_with('-');
    is_word.then_some((word, after))
}

fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_parses(query: &str, wanted: &str, unwanted: &[&str]) {
        let parsed = ParsedQuery::parse(query);
        assert_eq!(parsed.wanted, wanted, "wanted text of {query:?}");
        assert_eq!(parsed.unwanted, unwanted, "unwanted terms of {query:?}");
    }

    #[test]
    fn a_minus_marks_a_word_or_phrase_as_unwanted() {
        assert_parses(
            "flowing and ethereal -vocals",
            "flowing and ethereal",
            &["vocals"],
        );
        assert_parses("warm piano -\"male voice\"", "warm piano", &["male voice"]);
        assert_parses("-vocals flowing", "flowing", &["vocals"]);
        assert_parses(
            "warm -vocals piano -lo-fi",
            "warm piano",
            &["vocals", "lo-fi"],
        );
        assert_parses("-vocals", "", &["vocals"]);
    }

    #[test]
    fn an_unclosed_quote_runs_to_the_end() {
        assert_parses("piano -\"male voice", "piano", &["male voice"]);
    }

    #[test]
    fn a_query_without_unwanted_terms_is_kept_as_written() {
        for query in [
            "lo-fi beats",
            "Artist - Title",
            "piano -",
            "piano -\"\"",
            "a  --b",
            " padded ",
        ] {
            assert_parses(query, query, &[]);
        }
    }

    #[test]
    fn an_unwanted_tag_name_is_a_tag_whatever_its_case() {
        let query = ParsedQuery::parse("ethereal -vocals -still");

        let unwanted = query.interpret_unwanted(&["STILL".to_string()], &[]);

        assert_eq!(
            unwanted,
            [
                Unwanted::Sound("vocals".into()),
                Unwanted::Tag("STILL".into())
            ]
        );
    }

    #[test]
    fn an_unwanted_sound_tag_name_is_a_sound_tag() {
        let query = ParsedQuery::parse("deep -\"Tribal Drums\" -piano");

        let unwanted = query.interpret_unwanted(&[], &["tribal drums".to_string()]);

        assert_eq!(
            unwanted,
            [
                Unwanted::SoundTag("tribal drums".into()),
                Unwanted::Sound("piano".into())
            ]
        );
    }
}
