//! The live Music library on a Mac as the home. Read through Apple's
//! iTunesLibrary framework; written through Music's scripting interface.

mod home;
mod jxa;
pub mod library_reader;
mod membership_backup;
pub mod snapshot;

pub use home::AppleMusicHome;
