use curria::{ModelError, TrainingError};

/// A message for the window to show once, as a notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    Info(String),
    Error(String),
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
        ModelError::NotFound => "There is no trained model yet. Run Train first.".into(),
        ModelError::IncompatibleAnalyzer { .. } => {
            "The model was trained on embeddings from an older analyzer. Run Ingest, then Train."
                .into()
        }
        ModelError::IncompatibleLayout { .. } => {
            "The model is out of date: it was trained on different inputs. Run Train again.".into()
        }
        ModelError::Other(error) => format!("{error:#}"),
    }
}

fn describe_training_error(error: &TrainingError) -> String {
    match error {
        TrainingError::NoLabeledTracks => {
            "No labeled tracks are available. Label some tracks or mark a training playlist first."
                .into()
        }
        TrainingError::MissingEmbeddings { count, example } => {
            format!(
                "{count} labeled tracks lack current embeddings, including {example}. Run Ingest first."
            )
        }
        TrainingError::MissingFeatures { count, example } => {
            format!(
                "{count} labeled tracks lack current audio features, including {example}. Run Analyze first."
            )
        }
        TrainingError::Cancelled => "Training was cancelled.".into(),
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
            "No labeled tracks are available. Label some tracks or mark a training playlist first."
        );
    }
}
