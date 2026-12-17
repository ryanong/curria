use std::fmt;

pub trait Song: Send {
    fn duration_secs(&self) -> Option<f64>;

    fn seek(&mut self, secs: f64) -> anyhow::Result<()>;

    fn read(&mut self, out: &mut Vec<f32>) -> anyhow::Result<bool>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenError {
    Missing,
    Unreadable(String),
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing => f.write_str("The file cannot be found"),
            Self::Unreadable(reason) => write!(f, "The file cannot be played: {reason}"),
        }
    }
}

pub trait SongOpener: Send {
    fn open(&self, path: &str, output_rate: u32) -> Result<Box<dyn Song>, OpenError>;
}

/// Somewhere stereo samples go to be heard. Pushing never blocks.
pub trait Output: Send {
    /// Open the device if it is not open, or open it again after it was lost.
    fn ensure_ready(&mut self) -> Result<u32, String>;

    fn queued_frames(&self) -> usize;

    fn push(&mut self, stereo: &[f32]);

    fn clear(&mut self);

    fn set_running(&mut self, running: bool);

    fn is_lost(&self) -> bool;
}

#[derive(Debug, Clone, PartialEq)]
pub enum PlaybackEvent {
    Started {
        path: String,
        duration_secs: Option<f64>,
        from_secs: f64,
    },
    Position {
        secs: f64,
    },
    Paused,
    Resumed,
    Stopped,
    Finished,
    CouldNotPlay {
        path: String,
        reason: OpenError,
    },
    OutputLost {
        reason: String,
    },
}
