use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use curria::infra::config::Volume;

/// Long enough that a change of volume does not click.
const FULL_FADE_SECS: f32 = 0.005;

/// What samples are multiplied by for this volume. Squared, because the ear
/// hears the upper half of a straight line as nearly all as loud.
pub(super) fn gain_of(volume: Volume) -> f32 {
    (f32::from(volume.percent()) / 100.0).powi(2)
}

/// The gain asked for, set on one thread and read on the device's.
pub(super) struct SharedGain(AtomicU32);

impl SharedGain {
    pub fn set(&self, gain: f32) {
        self.0.store(gain.to_bits(), Ordering::Relaxed);
    }

    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
}

impl Default for SharedGain {
    fn default() -> Self {
        Self(AtomicU32::new(gain_of(Volume::FULL).to_bits()))
    }
}

/// Follows the gain asked for, a little closer with each frame.
pub(super) struct Fader {
    asked_for: Arc<SharedGain>,
    gain: f32,
    step: f32,
}

impl Fader {
    pub fn new(asked_for: Arc<SharedGain>, sample_rate: u32) -> Self {
        Self {
            gain: asked_for.get(),
            asked_for,
            step: 1.0 / (FULL_FADE_SECS * sample_rate as f32),
        }
    }

    pub fn next_gain(&mut self) -> f32 {
        let target = self.asked_for.get();
        let away = target - self.gain;
        self.gain = if away.abs() <= self.step {
            target
        } else {
            self.gain + self.step.copysign(away)
        };
        self.gain
    }
}
