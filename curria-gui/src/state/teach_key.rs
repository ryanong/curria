use super::Answer;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeachAction {
    Answer(Answer),
    Skip,
    ClearAnswer,
    PreviousSong,
    NextSong,
    PlayOrPause,
    JumpBack,
    JumpForward,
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
            "space" => Some(Self::PlayOrPause),
            "up" => Some(Self::PreviousSong),
            "down" => Some(Self::NextSong),
            "left" => Some(Self::JumpBack),
            "right" => Some(Self::JumpForward),
            _ => None,
        }
    }

    /// Whether holding the key down repeats it. Only jumps do: a key held a
    /// moment too long must not answer the next song as well.
    pub fn repeats(self) -> bool {
        matches!(self, Self::JumpBack | Self::JumpForward)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_jumps_repeat_while_the_key_is_held() {
        assert!(TeachAction::JumpForward.repeats());
        assert!(!TeachAction::Answer(Answer::Yes).repeats());
    }
}
