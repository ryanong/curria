use std::path::Path;

use anyhow::Result;
use curria::signal::{StreamResampler, WindowedDecoder};

use super::song::{OpenError, Song, SongOpener};

pub struct FileSongs;

impl SongOpener for FileSongs {
    fn open(&self, path: &str, output_rate: u32) -> Result<Box<dyn Song>, OpenError> {
        if !Path::new(path).is_file() {
            return Err(OpenError::Missing);
        }
        let song = FileSong::open(Path::new(path), output_rate)
            .map_err(|error| OpenError::Unreadable(format!("{error:#}")))?;
        Ok(Box::new(song))
    }
}

struct FileSong {
    decoder: WindowedDecoder,
    source_rate: u32,
    output_rate: u32,
    skip_until: u64,
    resamplers: Option<[StreamResampler; 2]>,
    channels: [Vec<f32>; 2],
    resampled: [Vec<f32>; 2],
}

impl FileSong {
    fn open(path: &Path, output_rate: u32) -> Result<Self> {
        let decoder = WindowedDecoder::open(path)?;
        let source_rate = decoder.info().sample_rate;
        Ok(Self {
            decoder,
            source_rate,
            output_rate,
            skip_until: 0,
            resamplers: Some(new_resamplers(source_rate, output_rate)?),
            channels: Default::default(),
            resampled: Default::default(),
        })
    }

    fn split_block(&mut self, frames: usize) {
        let block = self.decoder.block();
        let width = (block.len() / frames).max(1);
        let skip = self.skip_frames(frames);
        for channel in &mut self.channels {
            channel.clear();
        }
        for frame in block.chunks_exact(width).skip(skip) {
            self.channels[0].push(frame[0]);
            self.channels[1].push(frame[width.min(2) - 1]);
        }
    }

    fn skip_frames(&self, frames: usize) -> usize {
        self.skip_until
            .saturating_sub(self.decoder.block_start())
            .min(frames as u64) as usize
    }

    fn resample_block(&mut self, out: &mut Vec<f32>) -> Result<()> {
        let resamplers = self
            .resamplers
            .as_mut()
            .expect("resamplers exist until the song ends");
        for (resampler, (channel, resampled)) in resamplers
            .iter_mut()
            .zip(self.channels.iter().zip(self.resampled.iter_mut()))
        {
            resampled.clear();
            resampler.push(channel, resampled)?;
        }
        interleave(&self.resampled, out);
        Ok(())
    }

    fn flush(&mut self, out: &mut Vec<f32>) -> Result<()> {
        let Some([left, right]) = self.resamplers.take() else {
            return Ok(());
        };
        for resampled in &mut self.resampled {
            resampled.clear();
        }
        left.finish(&mut self.resampled[0])?;
        right.finish(&mut self.resampled[1])?;
        interleave(&self.resampled, out);
        Ok(())
    }
}

impl Song for FileSong {
    fn duration_secs(&self) -> Option<f64> {
        self.decoder.info().duration_secs()
    }

    fn seek(&mut self, secs: f64) -> Result<()> {
        let frame = (secs.max(0.0) * self.source_rate as f64) as u64;
        self.decoder.seek_to(frame)?;
        self.skip_until = frame;
        self.resamplers = Some(new_resamplers(self.source_rate, self.output_rate)?);
        Ok(())
    }

    fn read(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        if self.resamplers.is_none() {
            return Ok(false);
        }
        match self.decoder.next_block()? {
            Some(frames) => {
                self.split_block(frames);
                self.resample_block(out)?;
                Ok(true)
            }
            None => {
                self.flush(out)?;
                Ok(false)
            }
        }
    }
}

fn new_resamplers(source_rate: u32, output_rate: u32) -> Result<[StreamResampler; 2]> {
    Ok([
        StreamResampler::new(source_rate, output_rate)?,
        StreamResampler::new(source_rate, output_rate)?,
    ])
}

fn interleave([left, right]: &[Vec<f32>; 2], out: &mut Vec<f32>) {
    for (left, right) in left.iter().zip(right) {
        out.push(*left);
        out.push(*right);
    }
}
