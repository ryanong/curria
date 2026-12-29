use curria::catalog::TrackId;
use curria::{AddedSong, ModelError, TrainingError};

use super::songs;

/// A message for the window to show once, as a notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    Info(String),
    Error(String),
    /// A song was added, and can be taken back.
    Added {
        message: String,
        added: AddedSong,
    },
    /// A song was hidden, and can be shown again.
    Hidden {
        message: String,
        song: TrackId,
    },
}

/// What went wrong, in the app's words. Errors a user can act on get a
/// message naming the step that fixes them; anything else shows its chain.
pub fn describe(error: &anyhow::Error) -> String {
    if let Some(error) = error.downcast_ref::<ModelError>() {
        return describe_model_error(error);
    }
    if let Some(error) = error.downcast_ref::<TrainingError>() {
        return describe_training_error(error);
    }
    format!("{error:#}")
}

fn describe_model_error(error: &ModelError) -> String {
    match error {
        ModelError::NotFound => {
            "Curria has not learned from your tags yet. Update in Sources first.".into()
        }
        ModelError::IncompatibleAnalyzer { .. } => {
            "Curria now listens in a newer way than when it learned your tags. Update in Sources."
                .into()
        }
        ModelError::IncompatibleLayout { .. } => {
            "Curria now learns in a newer way. Update in Sources to learn your tags again.".into()
        }
        ModelError::Other(error) => format!("{error:#}"),
    }
}

fn describe_training_error(error: &TrainingError) -> String {
    match error {
        TrainingError::NoLabeledTracks => {
            "No songs are tagged yet. Tag some, or let a playlist teach a tag.".into()
        }
        TrainingError::MissingEmbeddings { count, example } => {
            format!(
                "Curria has not listened to {} you tagged, including {example}, so it cannot learn \
                 from your tags. Check that the file is there, then update in Sources.",
                songs(*count)
            )
        }
        TrainingError::MissingFeatures { count, example } => {
            format!(
                "Curria has not listened to {} you tagged, including {example}, so it cannot learn \
                 from your tags. Check that the file is there, then update in Sources.",
                songs(*count)
            )
        }
        TrainingError::Cancelled => "Learning was stopped.".into(),
        TrainingError::Other(error) => format!("{error:#}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn training_without_labels_names_the_fix() {
        let error = anyhow::Error::from(TrainingError::NoLabeledTracks);

        assert_eq!(
            describe(&error),
            "No songs are tagged yet. Tag some, or let a playlist teach a tag."
        );
    }
}
