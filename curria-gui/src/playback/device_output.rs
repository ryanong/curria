use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, SampleFormat, SizedSample, Stream, StreamConfig};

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
        self.open
            .as_ref()
            .is_some_and(|open| open.in_use.stands_in)
            && self.find_chosen().is_some()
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
        let channels = config.channels as usize;
        device
            .build_output_stream(
                config,
                move |data: &mut [T], _| fill(data, channels, &queue, &running),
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
    device.description().ok().map(|description| description.name().to_string())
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
) {
    let mut queue = queue.lock().expect("the queue lock is never poisoned");
    let playing = running.load(Ordering::SeqCst);
    for frame in data.chunks_mut(channels) {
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
            *sample = T::from_sample(value);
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

    fn playing_through(&self) -> Option<OutputInUse> {
        self.open.as_ref().map(|open| open.in_use.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
