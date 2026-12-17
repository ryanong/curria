//! Measurement harness for the ONNX intra-op thread count pinned as
//! `MAX_ONNX_THREADS` in `src/embeddings.rs`. Re-run this before changing that
//! constant, or when moving to different hardware.
//!
//! All thread counts are measured in one process, interleaved round by round,
//! so background load on the machine perturbs every candidate equally rather
//! than whichever one happened to run while something else was busy.

use std::time::Instant;

const THREAD_COUNTS: [usize; 4] = [4, 6, 8, 10];
const CHUNK_COUNTS: [usize; 3] = [4, 8, 16];
const ROUNDS: usize = 7;

fn chunks(n: usize) -> Vec<Vec<f32>> {
    (0..n)
        .map(|k| {
            let freq = 220.0 * (k + 1) as f32;
            (0..480_000)
                .map(|i| {
                    let t = i as f32 / 48_000.0;
                    0.5 * (2.0 * std::f32::consts::PI * freq * t).sin()
                })
                .collect()
        })
        .collect()
}

fn main() -> anyhow::Result<()> {
    let device = curria::embedding::encoder::detect_device()?;

    // One session per candidate, all live at once. `CURRIA_ONNX_THREADS` is
    // read when the session is committed, so it is set immediately before each
    // construction and never touched again.
    let mut encoders = Vec::new();
    for threads in THREAD_COUNTS {
        unsafe { std::env::set_var("CURRIA_ONNX_THREADS", threads.to_string()) };
        encoders.push((
            threads,
            curria::embedding::encoder::ClapAudioEncoder::new(&device)?,
        ));
    }

    for n in CHUNK_COUNTS {
        let batch = chunks(n);
        let mut best = vec![f64::INFINITY; THREAD_COUNTS.len()];

        // One warm-up round, then ROUNDS timed rounds, cycling through the
        // candidates within each round.
        for round in 0..=ROUNDS {
            for (i, (_, encoder)) in encoders.iter_mut().enumerate() {
                let t = Instant::now();
                let out = encoder.encode_chunks_individually(&batch)?;
                assert_eq!(out.len(), n);
                let ms = t.elapsed().as_secs_f64() * 1000.0;
                if round > 0 {
                    best[i] = best[i].min(ms);
                }
            }
        }

        for (i, (threads, _)) in encoders.iter().enumerate() {
            println!(
                "SWEEP chunks={n} threads={threads} best={:.1} ms ({:.2} ms/chunk)",
                best[i],
                best[i] / n as f64,
            );
        }
    }
    Ok(())
}
