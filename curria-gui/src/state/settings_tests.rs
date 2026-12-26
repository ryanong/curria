//! What Settings asks the user to confirm, and what confirming starts.

use super::tests::state;
use super::{Confirming, Notice};
use crate::workers::{Event, JobKind, RequestId};

fn a_backup() -> curria::backups::Backup {
    curria::backups::Backup {
        path: "/backups/library-000000000000001.db".into(),
        made_at: std::time::UNIX_EPOCH,
        size_bytes: 1,
    }
}

#[test]
fn restoring_is_refused_while_a_job_runs() {
    let mut state = state();
    state.back_up_library();

    state.ask_to(Confirming::Restore(a_backup()));

    assert_eq!(state.settings().confirming(), None);
}

#[test]
fn deleting_the_library_waits_for_the_user_to_confirm() {
    let mut state = state();

    state.ask_to(Confirming::DeleteLibrary);

    assert_eq!(
        state.settings().confirming(),
        Some(&Confirming::DeleteLibrary)
    );
    assert!(state.running_job().is_none());
}

#[test]
fn confirming_starts_the_deletion() {
    let mut state = state();
    state.ask_to(Confirming::DeleteLibrary);

    state.confirm();

    assert_eq!(
        state.running_job().map(|job| &job.kind),
        Some(&JobKind::DeleteLibrary)
    );
}

#[test]
fn cancelling_changes_nothing() {
    let mut state = state();
    state.ask_to(Confirming::DeleteLibrary);

    state.cancel_confirming();

    assert_eq!(state.settings().confirming(), None);
    assert!(state.running_job().is_none());
}

#[test]
fn analyzing_again_estimates_about_a_tenth_of_a_second_a_song() {
    let mut state = state();

    state.ask_to(Confirming::AnalyzeAgain { songs: 600 });

    let estimate = state.settings().confirming().and_then(Confirming::estimate);
    assert_eq!(estimate, Some(std::time::Duration::from_secs(66)));
}

#[test]
fn listening_again_estimates_a_second_a_song() {
    let estimate = Confirming::ListenAgain { songs: 600 }.estimate();

    assert_eq!(estimate, Some(std::time::Duration::from_secs(600)));
}

#[test]
fn confirming_to_analyze_again_starts_the_update_once_recorded() {
    let mut state = state();
    state.ask_to(Confirming::AnalyzeAgain { songs: 600 });
    state.confirm();
    assert!(state.running_job().is_none());

    state.apply(Event::RedoRequested {
        request: RequestId(1),
    });

    assert_eq!(
        state.running_job().map(|job| &job.kind),
        Some(&JobKind::Update)
    );
}

#[test]
fn queued_bpms_are_said_to_wait_in_sources() {
    let mut state = state();

    state.apply(Event::BpmWritesQueued {
        request: RequestId(1),
        songs: 322,
    });

    let notices = state.take_notices();
    assert_eq!(
        notices,
        vec![Notice::Info(
            "322 BPMs wait in Sources for your approval.".into()
        )]
    );
}

#[test]
fn confirming_to_listen_again_starts_the_update_once_recorded() {
    let mut state = state();
    state.ask_to(Confirming::ListenAgain { songs: 600 });
    state.confirm();

    state.apply(Event::RedoRequested {
        request: RequestId(1),
    });

    assert_eq!(
        state.running_job().map(|job| &job.kind),
        Some(&JobKind::Update)
    );
}

#[test]
fn cancelling_listening_again_starts_nothing() {
    let mut state = state();
    state.ask_to(Confirming::ListenAgain { songs: 600 });

    state.cancel_confirming();

    assert_eq!(state.settings().confirming(), None);
    assert!(state.running_job().is_none());
}

#[test]
fn analyzing_again_is_refused_while_an_update_runs() {
    let mut state = state();
    state.update_library();

    state.ask_to(Confirming::AnalyzeAgain { songs: 600 });

    assert_eq!(state.settings().confirming(), None);
}

#[test]
fn deleting_models_is_refused_while_they_download() {
    let mut state = state();
    state.apply(Event::ModelFilesMissing {
        names: vec!["encoder.onnx"],
    });

    state.ask_to(Confirming::DeleteModels);

    assert_eq!(state.settings().confirming(), None);
}

#[test]
fn a_refused_readiness_value_says_why() {
    let mut state = state();
    let dir = std::env::temp_dir().join(format!("curria-settings-{}", std::process::id()));
    state.keep_settings_in(dir.join("config.toml"));

    let refusal = state.save_readiness(
        curria::infra::readiness_setting::ReadinessSetting::SeparabilityFloor,
        "1.5",
    );

    assert_eq!(refusal, Err("must be between 0 and 1".to_string()));
}
