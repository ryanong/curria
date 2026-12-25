//! Keeps the computer from idle-sleeping while a long job runs. The display may
//! still sleep: only the work has to carry on.

use std::process::{Child, Command};

/// Held for as long as the computer must stay awake; dropping it lets it sleep.
pub struct KeepAwake {
    caffeinate: Option<Child>,
}

impl KeepAwake {
    /// `caffeinate -w` also ends with this process, so a crash cannot leave
    /// the computer unable to sleep.
    pub fn start() -> Self {
        let caffeinate = Command::new("/usr/bin/caffeinate")
            .args(["-i", "-w", &std::process::id().to_string()])
            .spawn()
            .inspect_err(|error| eprintln!("curria: cannot keep the computer awake: {error}"))
            .ok();
        Self { caffeinate }
    }
}

impl Drop for KeepAwake {
    fn drop(&mut self) {
        if let Some(child) = &mut self.caffeinate {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
