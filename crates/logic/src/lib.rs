//! What Sonora decides about listening, with no UI toolkit underneath.
//!
//! The desktop app wraps these types in GPUI entities, and the Android app calls them through
//! its native library, so both follow the same rules. Nothing here draws, spawns or notifies.

pub mod ai;
pub mod discography;
pub mod headphones;
pub mod home;
pub mod live;
pub mod lyrics;
pub mod matching;
pub mod queue;
pub mod smart;
pub mod station;
pub mod taste;
pub mod transfer;
