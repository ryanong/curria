use super::Answer;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeachAction {
    Answer(Answer),
    Skip,
    ClearAnswer,
    PreviousSong,
    NextSong,
}

impl TeachAction {
    /// What a key does on the teach screen, by the toolkit's name for the key.
    pub fn for_key(key: &str) -> Option<Self> {
        match key {
            "1" => Some(Self::Answer(Answer::Yes)),
            "2" => Some(Self::Answer(Answer::Partly)),
            "3" => Some(Self::Answer(Answer::No)),
            "s" => Some(Self::Skip),
            "z" => Some(Self::ClearAnswer),
            "up" => Some(Self::PreviousSong),
            "down" => Some(Self::NextSong),
            _ => None,
        }
    }
}
