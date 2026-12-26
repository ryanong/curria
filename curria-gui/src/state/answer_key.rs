use super::Answer;

/// What a key does to the selected song in a list of songs to answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnswerKey {
    Answer(Answer),
    Clear,
}

impl AnswerKey {
    /// By the toolkit's name for the key.
    pub fn for_key(key: &str) -> Option<Self> {
        match key {
            "1" => Some(Self::Answer(Answer::Yes)),
            "2" => Some(Self::Answer(Answer::Partly)),
            "3" => Some(Self::Answer(Answer::No)),
            "z" => Some(Self::Clear),
            _ => None,
        }
    }
}
