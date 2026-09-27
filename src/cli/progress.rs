//! Renders a use case's progress on the terminal.

use anyhow::Result;
use indicatif::{ProgressBar, ProgressStyle};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::infra::progress::Progress;

/// Progress as an `indicatif` bar weighted by audio seconds, with notes,
/// warnings and errors printed above it on stderr. Without a bar, messages
/// are printed as they arrive.
pub struct TerminalProgress {
    bar: Option<ProgressBar>,
    tracks: usize,
    done: AtomicUsize,
}

impl TerminalProgress {
    /// A bar over `tracks` tracks. Cost scales with a track's duration, so
    /// progress and ETA are weighted by audio seconds rather than track count.
    pub fn audio_bar(tracks: usize) -> Result<Self> {
        let bar = ProgressBar::new(0);
        bar.set_style(
            ProgressStyle::default_bar()
                .template("{msg}\n{wide_bar} {percent}% of audio [{eta_precise} remaining]")?
                .progress_chars("=> "),
        );
        Ok(Self {
            bar: Some(bar),
            tracks,
            done: AtomicUsize::new(0),
        })
    }

    /// Messages only, no bar.
    pub fn messages() -> Self {
        Self {
            bar: None,
            tracks: 0,
            done: AtomicUsize::new(0),
        }
    }

    pub fn finish(&self, message: &'static str) {
        if let Some(bar) = &self.bar {
            bar.finish_with_message(message);
        }
    }

    /// Print a line to stderr without tearing the bar.
    fn print(&self, line: &str) {
        match &self.bar {
            Some(bar) => bar.suspend(|| eprintln!("{line}")),
            None => eprintln!("{line}"),
        }
    }
}

impl Progress for TerminalProgress {
    fn start(&self, total_weight: u64) {
        if let Some(bar) = &self.bar {
            bar.set_length(total_weight);
        }
    }

    fn advance(&self, weight: u64) {
        if let Some(bar) = &self.bar {
            let done = self.done.fetch_add(1, Ordering::SeqCst) + 1;
            bar.set_message(format!("{done}/{} tracks", self.tracks));
            bar.inc(weight);
        }
    }

    fn note(&self, message: &str) {
        self.print(message);
    }

    fn warn(&self, message: &str) {
        self.print(&format!("Warning: {message}"));
    }

    fn error(&self, message: &str) {
        self.print(&format!("Error: {message}"));
    }
}
