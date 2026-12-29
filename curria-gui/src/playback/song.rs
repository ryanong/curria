use std::fmt;

use curria::infra::config::Volume;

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

    /// Play through the output named `name`, or the system default for
    /// `None`. Takes effect the next time the output is made ready.
    fn choose(&mut self, name: Option<String>);

    /// Heard at once, in what is already queued too.
    fn set_volume(&mut self, volume: Volume);

    /// The output open now, if one is.
    fn playing_through(&self) -> Option<OutputInUse>;
}

/// The output sound goes to, and whether it stands in for a missing choice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputInUse {
    pub name: String,
    pub stands_in: bool,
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
    PlayingThrough(OutputInUse),
    /// The outputs there are now, by name.
    Outputs(Vec<String>),
}
