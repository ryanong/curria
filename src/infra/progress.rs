//! How long-running operations report what they are doing, and learn that the
//! caller wants them to stop.
//!
//! The library never writes to the terminal. A use case reports through the
//! [`Progress`] it is handed; the CLI renders that as a progress bar and
//! stderr lines, a GUI as whatever it likes, and tests pass [`NoProgress`].

/// Receives progress from a long-running operation. Every method defaults to
/// doing nothing, so an implementation overrides only what it shows.
///
/// `Sync` because worker threads report through a shared reference.
pub trait Progress: Sync {
    /// Work is starting; `total_weight` units will be reported in all.
    fn start(&self, _total_weight: u64) {}

    /// `weight` more units of work are complete.
    fn advance(&self, _weight: u64) {}

    /// An informational message about what the operation is doing.
    fn note(&self, _message: &str) {}

    /// Something went wrong with one unit of work; the operation continues.
    fn warn(&self, _message: &str) {}

    /// One unit of work failed outright; the operation continues.
    fn error(&self, _message: &str) {}

    /// Whether the caller has asked the operation to stop. Checked between
    /// units of work, so a cancelled operation never leaves one half-written.
    fn is_cancelled(&self) -> bool {
        false
    }
}

/// Reports nowhere and never cancels.
pub struct NoProgress;

impl Progress for NoProgress {}
