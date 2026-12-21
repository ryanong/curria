# /// script
# requires-python = ">=3.12,<3.13"
# dependencies = [
#     "easydict==1.15",
#     "einops==0.8.2",
#     "librosa==1.0.1",
#     "muq==0.1.0",
#     "nnaudio==0.3.4",
#     "numpy==2.2.6",
#     "onnx==1.23.2",
#     "onnxruntime==1.32.0",
#     "torch==2.15.0",
#     "torchaudio==2.11.1",
#     "transformers==4.47.1",
#     "x-clip==0.15.0",
# ]
# ///
"""Export MuQ as the two ONNX files curria computes its tagging embeddings with.

    uv run scripts/export_muq.py [--output PATH]

log_mel.onnx turns 24 kHz mono audio, [batch, 240000], into a normalized log-mel
spectrogram, [batch, 128, 1000]. encoder.onnx turns that into [batch, 1024]:
hidden states 4-8 averaged over time and then over layers.

They are separate because the power spectrum of ordinary music exceeds 65504,
the largest 16-bit float, so it must not run on Apple's Neural Engine. The
encoder stays far below that and runs there.

Chained, the files are compared with the PyTorch model and only moved into place
when the two agree. They do not depend on any of the packages pinned above.

MuQ's weights are CC-BY-NC 4.0: do not commit the output. It is shared only
through curria's Hugging Face model repo, non-commercially, with attribution.
"""

import argparse
import math
import tempfile
from pathlib import Path

import numpy as np
import onnxruntime
import torch
import torch.nn.functional as F
from muq import MuQ

MODEL_REPO = "OpenMuQ/MuQ-large-msd-iter"
MODEL_REVISION = "0562a57814f6f8bbd9fdea0a25921a2fce1a841a"

# Changing the layers changes every embedding: bump MUQ_VERSION in
# src/embedding/mod.rs and the Hugging Face repo in src/embedding/model_files.rs.
FIRST_LAYER, LAST_LAYER = 4, 8
DEFAULT_OUTPUT = Path.home() / ".curria" / "models" / "muq-large-l4-8-v1"
LOG_MEL_FILE, ENCODER_FILE = "log_mel.onnx", "encoder.onnx"

WINDOW_SAMPLES = 240_000  # 10 s at 24 kHz
FFT_SIZE = 2048
FFT_BINS = FFT_SIZE // 2 + 1
HOP_SAMPLES = 240
MEL_BANDS = 128
MEL_FRAMES = WINDOW_SAMPLES // HOP_SAMPLES

MAX_DIFFERENCE = 1e-4


class LogMel(torch.nn.Module):
    """MuQ's front end, with an STFT that ONNX can express."""

    def __init__(self, muq):
        super().__init__()
        mel = muq.preprocessor_melspec_2048
        self.is_db = mel.is_db
        self.mean = muq.stat["melspec_2048_mean"]
        self.std = muq.stat["melspec_2048_std"]
        self.register_buffer("stft_kernel", windowed_dft_kernel(mel.mel_stft.spectrogram.window))
        self.register_buffer("mel_filters", mel.mel_stft.mel_scale.fb.clone())

    def forward(self, audio):
        padded = F.pad(audio[:, None], (FFT_SIZE // 2, FFT_SIZE // 2), mode="reflect")
        spectrum = F.conv1d(padded, self.stft_kernel, stride=HOP_SAMPLES)
        power = spectrum[:, :FFT_BINS] ** 2 + spectrum[:, FFT_BINS:] ** 2
        mel = torch.matmul(power.transpose(1, 2), self.mel_filters).transpose(1, 2)
        if self.is_db:
            mel = 10 * torch.log10(torch.clamp(mel, min=1e-10))
        return (mel[..., :-1] - self.mean) / self.std


class Encoder(torch.nn.Module):
    """MuQ after its front end, cut off after LAST_LAYER."""

    def __init__(self, muq):
        super().__init__()
        self.conv = muq.conv
        self.conformer = muq.conformer
        # Hidden state N is the input of layer N + 1, so LAST_LAYER + 1 layers
        # are enough to produce it.
        self.conformer.layers = torch.nn.ModuleList(list(muq.conformer.layers)[: LAST_LAYER + 1])

    def forward(self, log_mel):
        encoded = self.conformer(self.conv(log_mel), output_hidden_states=True)
        return average_layers(encoded["hidden_states"])


def windowed_dft_kernel(window):
    """The STFT as convolution weights: cosine rows, then negative sine rows."""
    samples = torch.arange(FFT_SIZE, dtype=torch.float64)
    bins = torch.arange(FFT_BINS, dtype=torch.float64)[:, None]
    angles = 2 * math.pi * bins * samples / FFT_SIZE
    window = window.double()
    return torch.cat([torch.cos(angles) * window, -torch.sin(angles) * window])[:, None].float()


def average_layers(hidden_states):
    layers = [hidden_states[i].mean(dim=1) for i in range(FIRST_LAYER, LAST_LAYER + 1)]
    return torch.stack(layers).mean(dim=0)


def load_muq():
    return MuQ.from_pretrained(MODEL_REPO, revision=MODEL_REVISION).float().eval().model


def test_audio(batch):
    generator = torch.Generator().manual_seed(batch)
    return torch.randn(batch, WINDOW_SAMPLES, generator=generator) * 0.1


def export(network, example, input_name, output_name, path):
    torch.onnx.export(
        network,
        (example,),
        str(path),
        input_names=[input_name],
        output_names=[output_name],
        dynamic_axes={input_name: {0: "batch"}, output_name: {0: "batch"}},
        opset_version=17,
        do_constant_folding=True,
        dynamo=False,
    )


def max_difference(directory, references):
    log_mel, encoder = (
        onnxruntime.InferenceSession(str(directory / name), providers=["CPUExecutionProvider"])
        for name in (LOG_MEL_FILE, ENCODER_FILE)
    )

    def embed(audio):
        return encoder.run(None, {"log_mel": log_mel.run(None, {"audio": audio})[0]})[0]

    return max(
        float(np.abs(embed(audio.numpy()) - expected.numpy()).max())
        for audio, expected in references
    )


@torch.no_grad()
def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--output", type=Path, default=DEFAULT_OUTPUT)
    output = parser.parse_args().output
    output.mkdir(parents=True, exist_ok=True)

    muq = load_muq()
    # Taken from the untouched model, before Encoder drops its top layers.
    references = []
    for batch in (1, 2, 5):
        audio = test_audio(batch)
        references.append((audio, average_layers(muq.get_predictions(audio)[1])))

    with tempfile.TemporaryDirectory(dir=output.parent) as directory:
        exported = Path(directory)
        export(LogMel(muq).eval(), test_audio(2), "audio", "log_mel", exported / LOG_MEL_FILE)
        export(
            Encoder(muq).eval(),
            torch.randn(2, MEL_BANDS, MEL_FRAMES),
            "log_mel",
            "embedding",
            exported / ENCODER_FILE,
        )

        difference = max_difference(exported, references)
        print(f"Maximum difference from the PyTorch model: {difference:.2e}")
        if difference >= MAX_DIFFERENCE:
            raise SystemExit(f"Not saved: the difference must be below {MAX_DIFFERENCE:.0e}.")
        for name in (LOG_MEL_FILE, ENCODER_FILE):
            (exported / name).replace(output / name)

    print(f"Saved {output}")


if __name__ == "__main__":
    main()
