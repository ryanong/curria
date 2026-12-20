//! Running JavaScript for Automation against Music through `osascript`.
//! Values reach a script only as arguments, never spliced into its text.

use std::process::Command;

use anyhow::{Result, anyhow};

/// What the user must do when macOS denies curria control of Music.
pub const PERMISSION_NEEDED: &str = "Allow Curria to control Music in System Settings";

/// The Apple Event error macOS returns when the user has not allowed it.
const NOT_AUTHORISED: &str = "-1743";

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ScriptError {
    #[error("{PERMISSION_NEEDED}")]
    NotAuthorised,
    #[error("Music refused: {0}")]
    Failed(String),
}

/// Run `script`'s `run(argv)` with `args`, returning what it printed.
pub fn run(script: &str, args: &[&str]) -> Result<String> {
    let output = Command::new("osascript")
        .args(command_args(script, args))
        .output()
        .map_err(|error| anyhow!("Could not run osascript: {error}"))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).trim().to_string());
    }
    Err(classify(&String::from_utf8_lossy(&output.stderr)).into())
}

fn command_args<'a>(script: &'a str, args: &[&'a str]) -> Vec<&'a str> {
    let mut command = vec!["-l", "JavaScript", "-e", script];
    command.extend_from_slice(args);
    command
}

fn classify(stderr: &str) -> ScriptError {
    match stderr.contains(NOT_AUTHORISED) {
        true => ScriptError::NotAuthorised,
        false => ScriptError::Failed(stderr.trim().to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_follow_the_script_as_arguments() {
        let args = command_args("function run(argv) {}", &["0123456789ABCDEF", "\"; quit"]);

        assert_eq!(
            args,
            [
                "-l",
                "JavaScript",
                "-e",
                "function run(argv) {}",
                "0123456789ABCDEF",
                "\"; quit"
            ]
        );
    }

    #[test]
    fn a_denied_permission_says_where_to_allow_it() {
        let error = classify(
            "execution error: Error: Not authorized to send Apple events to Music. (-1743)",
        );

        assert_eq!(
            error.to_string(),
            "Allow Curria to control Music in System Settings"
        );
    }

    #[test]
    fn any_other_failure_keeps_what_music_said() {
        let error = classify("execution error: Error: Can't get object. (-1728)\n");

        assert_eq!(
            error,
            ScriptError::Failed("execution error: Error: Can't get object. (-1728)".into())
        );
    }
}
