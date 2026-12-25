use std::thread;
use std::time::{Duration, Instant};

use curria::{DownloadProgress, ModelFile};

use super::events::Event;

/// The most often a file reports its bytes, so a fast download cannot flood
/// the UI with events.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

/// Downloads the missing model files, one after another, on its own thread so
/// the library stays usable meanwhile.
pub struct ModelDownloadWorker {
    signals: flume::Sender<()>,
}

impl ModelDownloadWorker {
    pub fn spawn(events: flume::Sender<Event>) -> Self {
        let (sender, inbox) = flume::unbounded::<()>();
        thread::Builder::new()
            .name("curria-model-download".into())
            .spawn(move || {
                while inbox.recv().is_ok() {
                    inbox.drain();
                    if download_missing(&events).is_err() {
                        return;
                    }
                }
            })
            .expect("failed to spawn the model download worker");
        Self { signals: sender }
    }

    /// Look for missing files and download them: at start, and to try again.
    pub fn get_models(&self) {
        self.signals
            .send(())
            .expect("the model download worker has stopped");
    }
}

/// Report each file as it goes. Fails once nothing listens any more.
fn download_missing(events: &flume::Sender<Event>) -> Result<(), ()> {
    let missing = match curria::missing_model_files() {
        Ok(missing) => missing,
        Err(error) => {
            return events
                .send(Event::ModelsUnreachable { error })
                .map_err(drop);
        }
    };
    let names = missing.iter().map(|file| file.name()).collect();
    events
        .send(Event::ModelFilesMissing { names })
        .map_err(drop)?;
    for file in missing {
        let outcome = match download(file, events) {
            Ok(_) => Event::ModelFileDownloaded { name: file.name() },
            Err(error) => Event::ModelDownloadFailed {
                name: file.name(),
                error,
            },
        };
        let failed = matches!(outcome, Event::ModelDownloadFailed { .. });
        events.send(outcome).map_err(drop)?;
        if failed {
            break;
        }
    }
    Ok(())
}

fn download(file: &ModelFile, events: &flume::Sender<Event>) -> anyhow::Result<()> {
    let mut last_sent = Instant::now() - PROGRESS_INTERVAL;
    file.locate_reporting(|progress: DownloadProgress| {
        if last_sent.elapsed() >= PROGRESS_INTERVAL {
            last_sent = Instant::now();
            // A closed channel means the UI has gone; the download finishes unheard.
            let _ = events.send(Event::ModelFileProgress {
                name: file.name(),
                progress,
            });
        }
    })?;
    Ok(())
}
