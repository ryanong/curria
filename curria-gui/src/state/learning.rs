use curria::Check;

/// Whether the model in use has caught up with the user's ratings.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Learning {
    /// No update has finished or is running.
    #[default]
    Waiting,
    Updating(Check),
    Updated,
    /// The previous model is still in use.
    Failed(String),
}

impl Learning {
    /// One line for the window, or nothing while there is nothing to say.
    pub fn describe(&self) -> Option<String> {
        match self {
            Self::Waiting => None,
            Self::Updating(Check::Quick) => Some("Learning from your ratings…".into()),
            Self::Updating(Check::Full) => Some("Running a full check…".into()),
            Self::Updated => Some("Up to date with your ratings".into()),
            Self::Failed(reason) => Some(format!("Could not learn from your ratings: {reason}")),
        }
    }
}
