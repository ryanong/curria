use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, SampleFormat, SizedSample, Stream, StreamConfig};

use curria::infra::config::Volume;

use super::fader::{Fader, SharedGain, gain_of};
use super::song::{Output, OutputInUse};

/// Plays through the chosen output, or the system default when it is
/// missing, and opens it again once it was lost. Not `Send` on every
/// platform, so it is made on the playback thread.
pub struct DeviceOutput {
    chosen: Option<String>,
    open: Option<OpenDevice>,
    queue: Arc<Mutex<VecDeque<f32>>>,
    running: Arc<AtomicBool>,
    lost: Arc<AtomicBool>,
    gain: Arc<SharedGain>,
}

struct OpenDevice {
    _stream: Stream,
    sample_rate: u32,
    in_use: OutputInUse,
}

impl DeviceOutput {
    pub fn new() -> Self {
        Self::choosing(None)
    }

    /// Play through the output named `chosen`, or the system default for `None`.
    pub fn choosing(chosen: Option<String>) -> Self {
        Self {
            chosen,
            open: None,
            queue: Arc::default(),
            running: Arc::default(),
            lost: Arc::default(),
            gain: Arc::default(),
        }
    }

    /// The names of the outputs there are now.
    pub fn names() -> Vec<String> {
        cpal::default_host()
            .output_devices()
            .map(|devices| devices.filter_map(|device| device_name(&device)).collect())
            .unwrap_or_default()
    }

    fn find_chosen(&self) -> Option<cpal::Device> {
        let chosen = self.chosen.as_deref()?;
        cpal::default_host()
            .output_devices()
            .ok()?
            .find(|device| device_name(device).as_deref() == Some(chosen))
    }

    /// Standing in for the chosen output, which is now there again.
    fn chosen_has_returned(&self) -> bool {
        self.open.as_ref().is_some_and(|open| open.in_use.stands_in) && self.find_chosen().is_some()
    }

    fn open_device(&self) -> Result<OpenDevice, String> {
        let (device, stands_in) = match self.find_chosen() {
            Some(device) => (device, false),
            None => (
                cpal::default_host()
                    .default_output_device()
                    .ok_or("There is no audio output")?,
                self.chosen.is_some(),
            ),
        };
        let in_use = OutputInUse {
            name: device_name(&device).unwrap_or_else(|| "System default".into()),
            stands_in,
        };
        let supported = device
            .default_output_config()
            .map_err(|error| error.to_string())?;
        let format = supported.sample_format();
        let config = supported.config();
        let stream = match format {
            SampleFormat::F32 => self.build::<f32>(&device, config),
            SampleFormat::I16 => self.build::<i16>(&device, config),
            SampleFormat::I32 => self.build::<i32>(&device, config),
            SampleFormat::U16 => self.build::<u16>(&device, config),
            other => Err(format!(
                "The audio output uses {other}, which is not supported"
            )),
        }?;
        stream.play().map_err(|error| error.to_string())?;
        Ok(OpenDevice {
            _stream: stream,
            sample_rate: config.sample_rate,
            in_use,
        })
    }

    fn build<T>(&self, device: &cpal::Device, config: StreamConfig) -> Result<Stream, String>
    where
        T: SizedSample + FromSample<f32>,
    {
        let (queue, running, lost) = (self.queue.clone(), self.running.clone(), self.lost.clone());
        let mut fader = Fader::new(self.gain.clone(), config.sample_rate);
        let channels = config.channels as usize;
        device
            .build_output_stream(
                config,
                move |data: &mut [T], _| fill(data, channels, &queue, &running, &mut fader),
                move |error| {
                    if matches!(
                        error.kind(),
                        ErrorKind::DeviceNotAvailable | ErrorKind::StreamInvalidated
                    ) {
                        lost.store(true, Ordering::SeqCst);
                    }
                },
                None,
            )
            .map_err(|error| error.to_string())
    }
}

fn device_name(device: &cpal::Device) -> Option<String> {
    device
        .description()
        .ok()
        .map(|description| description.name().to_string())
}

impl Default for DeviceOutput {
    fn default() -> Self {
        Self::new()
    }
}

/// Play queued stereo through however many channels the device has. While
/// paused the queue is left alone and the device hears silence.
fn fill<T: SizedSample + FromSample<f32>>(
    data: &mut [T],
    channels: usize,
    queue: &Mutex<VecDeque<f32>>,
    running: &AtomicBool,
    fader: &mut Fader,
) {
    let mut queue = queue.lock().expect("the queue lock is never poisoned");
    let playing = running.load(Ordering::SeqCst);
    for frame in data.chunks_mut(channels) {
        let gain = fader.next_gain();
        let (left, right) = match playing && queue.len() >= 2 {
            true => (
                queue.pop_front().unwrap_or(0.0),
                queue.pop_front().unwrap_or(0.0),
            ),
            false => (0.0, 0.0),
        };
        for (index, sample) in frame.iter_mut().enumerate() {
            let value = match (channels, index) {
                (1, _) => (left + right) / 2.0,
                (_, 0) => left,
                (_, 1) => right,
                _ => 0.0,
            };
            *sample = T::from_sample(value * gain);
        }
    }
}

impl Output for DeviceOutput {
    fn ensure_ready(&mut self) -> Result<u32, String> {
        if self.lost.load(Ordering::SeqCst) {
            self.open = None;
            self.lost.store(false, Ordering::SeqCst);
        }
        if self.queued_frames() == 0 && self.chosen_has_returned() {
            self.open = None;
        }
        if self.open.is_none() {
            self.open = Some(self.open_device()?);
        }
        Ok(self.open.as_ref().map_or(0, |device| device.sample_rate))
    }

    fn queued_frames(&self) -> usize {
        self.queue
            .lock()
            .expect("the queue lock is never poisoned")
            .len()
            / 2
    }

    fn push(&mut self, stereo: &[f32]) {
        self.queue
            .lock()
            .expect("the queue lock is never poisoned")
            .extend(stereo);
    }

    fn clear(&mut self) {
        self.queue
            .lock()
            .expect("the queue lock is never poisoned")
            .clear();
    }

    fn set_running(&mut self, running: bool) {
        self.running.store(running, Ordering::SeqCst);
    }

    fn is_lost(&self) -> bool {
        self.lost.load(Ordering::SeqCst)
    }

    fn choose(&mut self, name: Option<String>) {
        self.chosen = name;
        self.open = None;
    }

    fn set_volume(&mut self, volume: Volume) {
        self.gain.set(gain_of(volume));
    }

    fn playing_through(&self) -> Option<OutputInUse> {
        self.open.as_ref().map(|open| open.in_use.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 1_000;

    /// Play loud stereo through a pretend device, and hear its left side.
    fn hear(output: &mut DeviceOutput, fader: &mut Fader, frames: usize) -> Vec<f32> {
        output.set_running(true);
        output.push(&vec![1.0; frames * 2]);
        let mut heard = vec![0.0; frames * 2];
        fill(&mut heard, 2, &output.queue, &output.running, fader);
        heard.into_iter().step_by(2).collect()
    }

    fn output_at(percent: i64) -> (DeviceOutput, Fader) {
        let mut output = DeviceOutput::new();
        output.set_volume(Volume::from(percent));
        let fader = Fader::new(output.gain.clone(), RATE);
        (output, fader)
    }

    #[test]
    fn full_volume_plays_the_song_as_it_is() {
        let (mut output, mut fader) = output_at(100);

        assert_eq!(hear(&mut output, &mut fader, 3), [1.0; 3]);
    }

    #[test]
    fn half_volume_follows_the_ear() {
        let (mut output, mut fader) = output_at(50);

        assert_eq!(hear(&mut output, &mut fader, 3), [0.25; 3]);
    }

    #[test]
    fn no_volume_is_silent() {
        let (mut output, mut fader) = output_at(0);

        assert_eq!(hear(&mut output, &mut fader, 3), [0.0; 3]);
    }

    #[test]
    fn a_new_volume_is_reached_over_a_few_milliseconds() {
        let (mut output, mut fader) = output_at(100);

        output.set_volume(Volume::from(0));
        let heard = hear(&mut output, &mut fader, 6);

        assert!(heard[0] > 0.7 && heard[0] < 1.0);
        assert!(heard.is_sorted_by(|before, after| before >= after));
        assert_eq!(heard[5], 0.0);
    }

    #[test]
    fn a_change_of_volume_keeps_the_place_in_the_song() {
        let (mut output, mut fader) = output_at(100);
        output.push(&[1.0; 20]);

        output.set_volume(Volume::from(50));

        assert_eq!(output.queued_frames(), 10);
        hear(&mut output, &mut fader, 4);
        assert_eq!(output.queued_frames(), 10);
    }

    #[test]
    fn the_next_song_plays_at_the_same_volume() {
        let (mut output, mut fader) = output_at(50);
        hear(&mut output, &mut fader, 3);

        output.clear();

        assert_eq!(hear(&mut output, &mut fader, 3), [0.25; 3]);
    }

    #[test]
    #[ignore = "needs a real sound output"]
    fn a_missing_chosen_output_stands_in_with_the_system_default() {
        let mut output = DeviceOutput::choosing(Some("No such output".into()));

        output.ensure_ready().unwrap();

        let in_use = output.playing_through().unwrap();
        assert!(in_use.stands_in);
        assert!(DeviceOutput::names().contains(&in_use.name));
    }
}
