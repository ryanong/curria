use std::thread;

use curria::Library;

use super::events::Event;

/// Above this many songs, the user is told files are being written.
const MANY_SONGS: usize = 50;

/// Writes the genre tag of songs whose tags changed, on a thread that owns
/// its own library so the app stays usable while files are written.
pub struct GenreWriteWorker {
    signals: flume::Sender<()>,
}

impl GenreWriteWorker {
    pub fn spawn(library: Library, events: flume::Sender<Event>) -> Self {
        let (sender, inbox) = flume::unbounded::<()>();
        thread::Builder::new()
            .name("curria-genre-writes".into())
            .spawn(move || {
                while inbox.recv().is_ok() {
                    inbox.drain();
                    if write_queued(&library, &events).is_err() {
                        return;
                    }
                }
            })
            .expect("failed to spawn the genre write worker");
        Self { signals: sender }
    }

    /// Write the songs queued since the last write.
    pub fn write_queued(&self) {
        self.signals
            .send(())
            .expect("the genre write worker has stopped");
    }
}

/// Report what writing did. Fails once nothing listens any more.
fn write_queued(library: &Library, events: &flume::Sender<Event>) -> Result<(), ()> {
    let rewrite = library.rewrite_genres();
    let queued = rewrite.queued().unwrap_or(0);
    if queued >= MANY_SONGS {
        events
            .send(Event::WritingGenres { songs: queued })
            .map_err(drop)?;
    }
    let outcome = match rewrite.run_queued() {
        Ok(report) => Event::GenresWritten { report },
        Err(error) => Event::GenreWritesFailed { error },
    };
    events.send(outcome).map_err(drop)
}
