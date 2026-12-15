pub mod amazon;
pub mod battlenet;
pub(crate) mod common;
pub mod ea;
pub mod epic;
pub mod epic_v2;
pub mod gog;
pub mod itch;
pub mod riot;
pub mod rockstar;
pub mod steam;
pub mod ubisoft;
pub mod xbox;

use crate::models::GameEntry;

/// Trait that all platform scanners must implement
pub trait PlatformScanner {
    /// Scan for installed games from this platform
    fn scan(&self) -> Vec<GameEntry>;
}
