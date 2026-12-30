//! Labeled samples the readiness tests share.

use crate::catalog::Example;
use crate::catalog::song_key::SongKey;
use crate::modeling::evaluation::EvalSample;

pub const YES: Option<Example> = Some(Example::Positive);
pub const PARTLY: Option<Example> = Some(Example::Partly);
pub const NO: Option<Example> = Some(Example::Negative);

/// A sample of a song of its own, hearing `matching` and playing `roles`.
pub fn sample(matching: Vec<f32>, roles: &[Option<Example>]) -> EvalSample {
    EvalSample {
        song: SongKey::from(format!("{matching:?}")),
        matching,
        tagging: Vec::new(),
        computed: None,
        roles: roles.to_vec(),
        format: "mp3".into(),
        duration_secs: None,
    }
}

/// Forty songs of two labels that sound different.
pub fn separable_samples() -> Vec<EvalSample> {
    (0..40)
        .map(|i| {
            let jitter = i as f32 * 1e-3;
            if i % 2 == 0 {
                sample(vec![0.9 - jitter, 0.1 + jitter], &[YES, NO])
            } else {
                sample(vec![0.1 + jitter, 0.9 - jitter], &[NO, YES])
            }
        })
        .collect()
}
