//! Shared plumbing used by PandaMart.
//!
//! * [`config`]: where the user's files live (never inside the repository).
//! * [`given`]: settings from a mod's host or files.
//! * [`policy`]: the runtime half of rule #1, refusing to write
//!   game-derived data into the source tree.

pub mod config;
pub mod given;
pub mod policy;

pub use config::Config;
pub use policy::{PolicyError, ensure_outside_repo};

/// Temporary test directory. Never remove a pre-existing folder.
#[cfg(test)]
struct Scratch(std::path::PathBuf);

#[cfg(test)]
impl Scratch {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("larp-core-{name}-{}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

#[cfg(test)]
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
