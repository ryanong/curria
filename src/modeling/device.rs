//! Where the classifier runs.

use anyhow::Result;
use candle_core::Device;

/// The best available device for training and applying the classifier. The
/// listening model does not run on it: see
/// [`Accelerator`](crate::embedding::audio_encoder::Accelerator).
pub fn detect_device() -> Result<Device> {
    #[cfg(feature = "metal")]
    {
        if let Ok(device) = Device::new_metal(0) {
            return Ok(device);
        }
    }

    #[cfg(feature = "cuda")]
    {
        if let Ok(device) = Device::new_cuda(0) {
            return Ok(device);
        }
    }

    Ok(Device::Cpu)
}

pub fn describe_device(device: &Device) -> &'static str {
    if device.is_metal() {
        "Classifier: Metal."
    } else if device.is_cuda() {
        "Classifier: CUDA."
    } else {
        "Classifier: CPU."
    }
}
