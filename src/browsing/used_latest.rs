//! The user's tags and sets in the order they were last used, for adding a
//! song to one without looking for it.

use anyhow::Result;

use crate::catalog::LabelRepository;
use crate::infra::db::Db;
use crate::sets::{SetId, SetRepository};
use crate::sound_tags::repository::SoundTagRepository;

/// Every personal tag, saved sound tag and set, each latest first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UsedLatest {
    pub personal_tags: Vec<String>,
    pub sound_tags: Vec<String>,
    pub sets: Vec<SetId>,
}

impl UsedLatest {
    pub fn read(db: &Db) -> Result<Self> {
        Ok(Self {
            personal_tags: LabelRepository::new(db.conn()).labels_rated_latest_first()?,
            sound_tags: SoundTagRepository::new(db.conn()).switched_latest_first()?,
            sets: SetRepository::new(db.conn()).changed_latest_first()?,
        })
    }
}
