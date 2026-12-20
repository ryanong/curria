//! A song's genre field after its tags change. Write-back owns only the
//! tokens that name a tag: those are added or removed to match the song,
//! and every other token keeps its place.

use std::collections::HashSet;

use crate::catalog::genre_tokens;

/// The genre `current` becomes for a song that has `song_tags`, where
/// `every_tag` names all the tags write-back owns.
pub fn rewrite_genre(current: &str, every_tag: &[String], song_tags: &[String]) -> String {
    let owned: HashSet<String> = every_tag.iter().map(|tag| genre_tokens::key(tag)).collect();
    let has: HashSet<String> = song_tags.iter().map(|tag| genre_tokens::key(tag)).collect();
    let mut kept: Vec<String> = genre_tokens::split(current)
        .into_iter()
        .filter(|token| {
            let key = genre_tokens::key(token);
            !owned.contains(&key) || has.contains(&key)
        })
        .collect();
    for tag in song_tags {
        if !kept.iter().any(|token| genre_tokens::same(token, tag)) {
            kept.push(tag.clone());
        }
    }
    genre_tokens::join(&kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn a_tag_added_goes_after_the_other_tokens() {
        let every = tags(&["FLOWING"]);

        let genre = rewrite_genre("Deep House, Tribal", &every, &tags(&["FLOWING"]));

        assert_eq!(genre, "Deep House; Tribal; FLOWING");
    }

    #[test]
    fn a_tag_removed_leaves_in_any_capitals() {
        let every = tags(&["FLOWING"]);

        let genre = rewrite_genre("Deep House; flowing", &every, &[]);

        assert_eq!(genre, "Deep House");
    }

    #[test]
    fn a_tag_already_there_keeps_its_spelling_and_place() {
        let every = tags(&["FLOWING", "STACCATO"]);

        let genre = rewrite_genre("flowing; House", &every, &tags(&["FLOWING"]));

        assert_eq!(genre, "flowing; House");
    }

    #[test]
    fn tokens_that_are_not_tags_are_never_removed() {
        let every = tags(&["FLOWING"]);

        let genre = rewrite_genre("Electronic", &every, &[]);

        assert_eq!(genre, "Electronic");
    }
}
