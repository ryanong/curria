use super::Answer;

/// What a key does in a list of songs to answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnswerKey {
    Answer(Answer),
    /// Leave the selected song unanswered and go on.
    Skip,
    /// Take back the selected song's answer.
    Clear,
    /// Take back the latest answer or clear.
    Undo,
}

impl AnswerKey {
    /// By the toolkit's name for the key.
    pub fn for_key(key: &str) -> Option<Self> {
        match key {
            "1" => Some(Self::Answer(Answer::Yes)),
            "2" => Some(Self::Answer(Answer::Partly)),
            "3" => Some(Self::Answer(Answer::No)),
            "s" => Some(Self::Skip),
            "backspace" => Some(Self::Clear),
            "z" => Some(Self::Undo),
            _ => None,
        }
    }

    /// The key as the user reads it.
    pub fn mark(self) -> &'static str {
        match self {
            Self::Answer(Answer::Yes) => "1",
            Self::Answer(Answer::Partly) => "2",
            Self::Answer(Answer::No) => "3",
            Self::Skip => "S",
            Self::Clear => "Backspace",
            Self::Undo => "Z",
        }
    }
}
