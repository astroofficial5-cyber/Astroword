//! Book-production helpers for Astroword: Arabic text handling, Quran citation,
//! surah names and index building.
//!
//! Every module here is deliberately free of external dependencies so the crate
//! stays cheap to build and easy to test on its own.

pub mod arabic;
pub mod index;
pub mod quran;
pub mod quran_cite;
pub mod surah_names;
