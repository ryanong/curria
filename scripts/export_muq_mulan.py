# /// script
# requires-python = ">=3.12,<3.13"
# dependencies = [
#     "easydict==1.15",
#     "einops==0.8.2",
#     "huggingface-hub==0.36.2",
#     "librosa==1.0.1",
#     "muq==0.1.0",
#     "nnaudio==0.3.4",
#     "numpy==2.2.6",
#     "onnx==1.23.2",
#     "onnxruntime==1.32.0",
#     "tokenizers==0.21.4",
#     "torch==2.15.0",
#     "torchaudio==2.11.1",
#     "transformers==4.47.1",
#     "x-clip==0.15.0",
# ]
# ///
"""Export MuQ-MuLan as the files curria listens and searches with.

    uv run scripts/export_muq_mulan.py audio --output DIR --windows DIR
    uv run scripts/export_muq_mulan.py text --output DIR
    uv run scripts/export_muq_mulan.py vectors --output FILE

The halves are exported apart, and can be at the same time. Each is compared
with the PyTorch model, and only moved into place when the two agree. `vectors`
saves what the PyTorch model gives for tests/fixtures/muq_mulan_vectors.json.

log_mel.onnx    24 kHz mono audio, [batch, 240000], to a normalized log-mel
                spectrogram, [batch, 128, 1000].
encoder.onnx    That spectrogram to `matching`, [batch, 512], comparable with
                text, and `tagging`, [batch, 1024]: hidden states 4-8 averaged
                over time and then over layers.
text.onnx       The token ids of one text, [1, tokens], to `matching`, [1, 512].
tokenizer.json  Splits a text into those ids.

The front end is a file of its own because the power spectrum of ordinary music
exceeds 65504, the largest 16-bit float, so it must not run on Apple's Neural
Engine. The rest of the audio half stays far below that.

The text half keeps only the word pieces that Latin-script text can use, which
leaves out most of its size. `--full-vocabulary` keeps them all.

`--windows` is a folder of raw little-endian 32-bit float files (*.windows.f32),
each holding one song's 10-second windows at 24 kHz, to compare the audio half on.

MuQ-MuLan's weights are CC-BY-NC 4.0: do not commit the output. It is shared
only through curria's Hugging Face model repo, non-commercially, with
attribution.
"""

import argparse
import json
import math
import tempfile
import unicodedata
from pathlib import Path
from unittest.mock import patch

import numpy as np
import onnxruntime
import torch
import torch.nn.functional as F
from huggingface_hub import hf_hub_download
from muq import MuQ, MuQMuLan
from muq.muq_mulan.modules.transformer import LayerNorm
from tokenizers import Tokenizer
from transformers import XLMRobertaConfig, XLMRobertaModel

MODEL = ("OpenMuQ/MuQ-MuLan-large", "2e01c796b71dca71b45251384c04cd7b237c9020")
# Only the settings and the tokenizer of these are read: MODEL holds the weights.
AUDIO_BASE = ("OpenMuQ/MuQ-large-msd-iter", "0562a57814f6f8bbd9fdea0a25921a2fce1a841a")
TEXT_BASE = ("FacebookAI/xlm-roberta-base", "e73636d4f797dec63c3081bb6ed5c7b0bb3f2089")

# Changing the layers changes every embedding: bump VERSION in
# src/embedding/mod.rs and the Hugging Face repo in src/embedding/model_files.rs.
FIRST_LAYER, LAST_LAYER = 4, 8
LOG_MEL_FILE, ENCODER_FILE = "log_mel.onnx", "encoder.onnx"
TEXT_FILE, TOKENIZER_FILE = "text.onnx", "tokenizer.json"

WINDOW_SAMPLES = 240_000  # 10 s at 24 kHz
FFT_SIZE = 2048
FFT_BINS = FFT_SIZE // 2 + 1
HOP_SAMPLES = 240
MEL_BANDS = 128
MEL_FRAMES = WINDOW_SAMPLES // HOP_SAMPLES

MIN_COSINE = 0.9999

TEXTS = [
    # Searches
    "flowing ethereal piano with no vocals",
    "tribal drum breakdown",
    "organic",
    "A organic track",
    "slow, sad cello & rain",
    "warm analog synths, 120 BPM",
    "male vocals singing in Spanish",
    "something to dance to at 3am!",
    "lo-fi hip-hop (instrumental)",
    "ambient / drone",
    "UPPERCASE TECHNO",
    "psytrance with didgeridoo",
    "music that sounds like the sea",
    "80's synth-pop",
    "",
    "   spaces   between   words   ",
    # Artists and titles
    "Ólafur Arnalds",
    "Sigur Rós – Hoppípolla",
    "Björk",
    "Nils Frahm",
    "Röyksopp",
    "Mylène Farmer",
    "Beyoncé",
    "Motörhead",
    "Dvořák",
    "Antonín Dvořák: Rusalka",
    "Rodrigo y Gabriela",
    "Ásgeir Trausti",
    "Israel Kamakawiwoʻole",
    "Kaʻau Crater Boys",
    "Żywiołak",
    "Taraf de Haïdouks",
    "Altın Gün",
    "Mỹ Linh",
    "Nguyễn Lê",
    "deadmau5",
    "AC/DC",
    "P!nk",
    "Ke$ha",
    "+/-",
    "∆",
    "Sunn O)))",
    # Accents, ligatures and typography
    "días de sueño",
    "où est la forêt",
    "Straße im Frühling",
    "smørrebrød på ø",
    "coração não é tão simples",
    "zażółć gęślą jaźń",
    "příliš žluťoučký kůň",
    "ığdır'da güneş",
    "ﬁre and ﬂow",
    "“quoted” — ‘text’…",
    "cafe\u0301 with a combining accent",
    "№ 5, 50 % off, €10, ½ time, 5ª sinfonia, 2º",
    "love ❤ and music 🎵",
    "ＦＵＬＬＷＩＤＴＨ",
]

SAVED_TEXTS = ["flowing ethereal piano with no vocals", "días de sueño", "Hoppípolla", "808 bass"]


class LogMel(torch.nn.Module):
    """The model's front end, with an STFT that ONNX can express."""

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


class AudioEncoder(torch.nn.Module):
    """The audio half after its front end."""

    def __init__(self, mulan):
        super().__init__()
        muq = mulan.audio.model.model
        self.conv = muq.conv
        self.conformer = muq.conformer
        self.proj = mulan.audio.proj
        self.to_latents = mulan.audio_to_latents

    def forward(self, log_mel):
        encoded = self.conformer(self.conv(log_mel), output_hidden_states=True)
        states = encoded["hidden_states"]
        matching = self.to_latents(self.proj(states[-1]).mean(dim=1))
        return F.normalize(matching, dim=-1), average_layers(states)


class TextEncoder(torch.nn.Module):
    """The text half, for one text at a time.

    The original averages over padding too, so in a batch the vector of a text
    would depend on the length of the others.
    """

    def __init__(self, mulan):
        super().__init__()
        self.roberta = mulan.text.model
        self.proj = mulan.text.proj
        self.transformer = with_standard_norms(mulan.text.transformer)
        self.to_latents = mulan.text_to_latents

    def forward(self, input_ids):
        hidden = self.roberta(input_ids=input_ids).last_hidden_state
        pooled = self.transformer(self.proj(hidden)).mean(dim=1)
        return F.normalize(self.to_latents(pooled), dim=-1)


def with_standard_norms(module):
    """Swap the model's own layer norm, whose size ONNX sees as unknown."""
    for name, child in module.named_children():
        if isinstance(child, LayerNorm):
            setattr(module, name, standard_norm(child))
        else:
            with_standard_norms(child)
    return module


def standard_norm(norm):
    standard = torch.nn.LayerNorm(len(norm.gamma), bias=False)
    standard.weight = norm.learned_gamma
    return standard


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


def load_json(source, name):
    repo, revision = source
    return json.loads(Path(hf_hub_download(repo, name, revision=revision)).read_text())


def load_mulan():
    """The original model from the pinned files.

    It would otherwise download the weights of both its base models, at whatever
    revision is newest, only to overwrite them. Loading is strict, so none of the
    random weights they start from here can be left.
    """
    text_config = XLMRobertaConfig(**load_json(TEXT_BASE, "config.json"))
    text_config._attn_implementation = "eager"
    audio_base = MuQ(load_json(AUDIO_BASE, "config.json"))
    text_base = XLMRobertaModel(text_config)
    with (
        patch.object(MuQ, "from_pretrained", return_value=audio_base),
        patch.object(XLMRobertaModel, "from_pretrained", return_value=text_base),
    ):
        model = MuQMuLan(load_json(MODEL, "config.json"))
    path = hf_hub_download(MODEL[0], "pytorch_model.bin", revision=MODEL[1])
    weights = torch.load(path, map_location="cpu", weights_only=True, mmap=True)
    model.load_state_dict(weights, strict=True)
    return model.float().eval().mulan


def used_by_latin_text(piece):
    return all(is_latin_or_common(character) for character in piece)


def is_latin_or_common(character):
    category = unicodedata.category(character)
    name = unicodedata.name(character, "")
    if category.startswith("L"):
        # Modifier letters include the ʻokina of Hawaiian names.
        return "LATIN" in name or name.startswith("MODIFIER LETTER")
    if category.startswith("M"):
        return name.startswith("COMBINING")
    if category == "Nd":
        return character.isascii()
    return True


def trim_tokenizer(tokenizer):
    """The tokenizer without other scripts, and the old id of each new one."""
    vocabulary = tokenizer["model"]["vocab"]
    special = {token["id"] for token in tokenizer["added_tokens"]}
    kept = [
        id
        for id, (piece, _) in enumerate(vocabulary)
        if id in special or used_by_latin_text(piece)
    ]
    new_ids = {old: new for new, old in enumerate(kept)}

    trimmed = json.loads(json.dumps(tokenizer))
    trimmed["model"]["vocab"] = [vocabulary[id] for id in kept]
    trimmed["model"]["unk_id"] = new_ids[tokenizer["model"]["unk_id"]]
    for token in trimmed["added_tokens"]:
        token["id"] = new_ids[token["id"]]
    for token in trimmed["post_processor"]["special_tokens"].values():
        token["ids"] = [new_ids[id] for id in token["ids"]]
    return trimmed, kept


def keep_embeddings(roberta, kept):
    weights = roberta.embeddings.word_embeddings.weight[kept].clone()
    padding = roberta.embeddings.word_embeddings.padding_idx
    roberta.embeddings.word_embeddings = torch.nn.Embedding.from_pretrained(
        weights, padding_idx=padding
    )


def export(network, example, input_name, output_names, dynamic_axes, path):
    torch.onnx.export(
        network,
        (example,),
        str(path),
        input_names=[input_name],
        output_names=output_names,
        dynamic_axes=dynamic_axes,
        opset_version=17,
        do_constant_folding=True,
        dynamo=False,
    )


def read_windows(directory):
    files = sorted(directory.glob("*.windows.f32"))
    if not files:
        raise SystemExit(f"No *.windows.f32 files in {directory}")
    songs = [np.fromfile(file, dtype="<f4").reshape(-1, WINDOW_SAMPLES) for file in files]
    # A different part of each song in turn, so intros and endings are among them.
    return torch.from_numpy(np.stack([song[i % len(song)] for i, song in enumerate(songs)]))


def original_audio_vectors(mulan, windows):
    """From the untouched model, by its own methods."""
    vectors = []
    for window in windows.split(1):
        states = mulan.audio.model(window, output_hidden_states=True).hidden_states
        vectors.append((mulan.get_audio_latents(window), average_layers(states)))
    return [torch.cat(vector).numpy() for vector in zip(*vectors)]


def original_text_vectors(mulan, tokenizer, texts):
    vectors = []
    for text in texts:
        ids = torch.tensor([tokenizer.encode(text).ids])
        inputs = {"input_ids": ids, "attention_mask": torch.ones_like(ids)}
        with patch.object(mulan.text, "_tokenizer", lambda *_, **__: BatchEncodingStub(inputs)):
            vectors.append(mulan.get_text_latents(raw_texts=[text]))
    return torch.cat(vectors).numpy()


class BatchEncodingStub(dict):
    """What the original expects of its tokenizer's answer."""

    def to(self, _device):
        return self


def session(path):
    return onnxruntime.InferenceSession(str(path), providers=["CPUExecutionProvider"])


def exported_audio_vectors(directory, windows):
    log_mel, encoder = session(directory / LOG_MEL_FILE), session(directory / ENCODER_FILE)
    vectors = [
        encoder.run(
            ["matching", "tagging"],
            {"log_mel": log_mel.run(None, {"audio": window})[0]},
        )
        for window in np.split(windows.numpy(), len(windows))
    ]
    return [np.concatenate(vector) for vector in zip(*vectors)]


def exported_text_vectors(directory):
    encoder = session(directory / TEXT_FILE)
    tokenizer = Tokenizer.from_file(str(directory / TOKENIZER_FILE))
    return np.concatenate(
        [
            encoder.run(None, {"input_ids": np.array([tokenizer.encode(text).ids])})[0]
            for text in TEXTS
        ]
    )


def lowest_cosine(expected, actual):
    lengths = np.linalg.norm(expected, axis=1) * np.linalg.norm(actual, axis=1)
    return float(((expected * actual).sum(axis=1) / lengths).min())


def differently_split(full, trimmed):
    return [text for text in TEXTS if full.encode(text).tokens != trimmed.encode(text).tokens]


def export_audio(mulan, windows, directory):
    matching, tagging = original_audio_vectors(mulan, windows)
    batch = {0: "batch"}
    export(
        LogMel(mulan.audio.model.model).eval(),
        windows[:2],
        "audio",
        ["log_mel"],
        {"audio": batch, "log_mel": batch},
        directory / LOG_MEL_FILE,
    )
    export(
        AudioEncoder(mulan).eval(),
        torch.randn(2, MEL_BANDS, MEL_FRAMES),
        "log_mel",
        ["matching", "tagging"],
        {"log_mel": batch, "matching": batch, "tagging": batch},
        directory / ENCODER_FILE,
    )
    exported_matching, exported_tagging = exported_audio_vectors(directory, windows)
    require_agreement("matching", matching, exported_matching)
    require_agreement("tagging", tagging, exported_tagging)


def export_text(mulan, full_vocabulary, directory):
    original = load_json(TEXT_BASE, "tokenizer.json")
    original_splitter = Tokenizer.from_str(json.dumps(original))
    expected = original_text_vectors(mulan, original_splitter, TEXTS)

    tokenizer = original
    if not full_vocabulary:
        tokenizer, kept = trim_tokenizer(original)
        keep_embeddings(mulan.text.model, kept)
        print(f"Word pieces kept: {len(kept)} of {len(original['model']['vocab'])}")
    (directory / TOKENIZER_FILE).write_text(json.dumps(tokenizer, ensure_ascii=False))
    export(
        TextEncoder(mulan).eval(),
        torch.tensor([[0, 5, 6, 7, 2]]),
        "input_ids",
        ["matching"],
        {"input_ids": {1: "tokens"}},
        directory / TEXT_FILE,
    )

    split = differently_split(
        original_splitter, Tokenizer.from_file(str(directory / TOKENIZER_FILE))
    )
    if split:
        raise SystemExit(f"Not saved: split differently by the kept word pieces: {split}")
    require_agreement("text", expected, exported_text_vectors(directory))


def save_vectors(mulan, path):
    """What the Rust encoders' tests must get for the same chord and texts."""
    splitter = Tokenizer.from_str(json.dumps(load_json(TEXT_BASE, "tokenizer.json")))
    matching, tagging = original_audio_vectors(mulan, chord())
    texts = original_text_vectors(mulan, splitter, SAVED_TEXTS)
    saved = {
        "matching": rounded(matching[0]),
        "tagging": rounded(tagging[0]),
        "texts": [
            {"text": text, "matching": rounded(vector)}
            for text, vector in zip(SAVED_TEXTS, texts)
        ],
    }
    path.write_text(json.dumps(saved, ensure_ascii=False) + "\n")


def chord():
    """Sawtooths, as they sound at every pitch. Between pure tones there is only
    silence, whose logarithm the original gets from its own rounding errors."""
    samples = np.arange(WINDOW_SAMPLES)
    saws = sum(2 * (hertz * samples % 24_000 / 24_000) - 1 for hertz in (220, 277, 330))
    return torch.from_numpy((0.2 * saws).astype(np.float32))[None]


def rounded(vector):
    return [round(float(value), 6) for value in vector]


def require_agreement(name, expected, actual):
    cosine = lowest_cosine(expected, actual)
    print(f"Lowest cosine to the PyTorch model, {name}, {len(expected)} checked: {cosine:.7f}")
    if cosine < MIN_COSINE:
        raise SystemExit(f"Not saved: it must be at least {MIN_COSINE}.")


def parse_arguments():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    halves = parser.add_subparsers(dest="half", required=True)
    audio, text = halves.add_parser("audio"), halves.add_parser("text")
    for half in (audio, text):
        half.add_argument("--output", type=Path, required=True)
    audio.add_argument("--windows", type=Path, required=True)
    text.add_argument("--full-vocabulary", action="store_true")
    halves.add_parser("vectors").add_argument("--output", type=Path, required=True)
    return parser.parse_args()


@torch.no_grad()
def main():
    args = parse_arguments()
    if args.half == "vectors":
        return save_vectors(load_mulan(), args.output)
    args.output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=args.output) as temporary:
        directory = Path(temporary)
        if args.half == "audio":
            export_audio(load_mulan(), read_windows(args.windows), directory)
        else:
            export_text(load_mulan(), args.full_vocabulary, directory)
        for file in directory.iterdir():
            file.replace(args.output / file.name)
    print(f"Saved the {args.half} half to {args.output}")


if __name__ == "__main__":
    main()
