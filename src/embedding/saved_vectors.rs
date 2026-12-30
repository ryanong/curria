//! What the original model gives in PyTorch, saved by
//! `scripts/export_muq_mulan.py` for the encoders' tests.

use serde::Deserialize;

#[derive(Deserialize)]
pub struct SavedVectors {
    pub matching: Vec<f32>,
    pub tagging: Vec<f32>,
    pub texts: Vec<SavedText>,
}

#[derive(Deserialize)]
pub struct SavedText {
    pub text: String,
    pub matching: Vec<f32>,
}

impl SavedVectors {
    pub fn load() -> Self {
        serde_json::from_str(include_str!("../../tests/fixtures/muq_mulan_vectors.json"))
            .expect("the saved vectors are valid")
    }
}
