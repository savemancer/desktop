//! Platform-independent core of the Savemancer desktop app: where saves live, how to find them,
//! how to write them back safely and how to check a downloaded module. No UI and no network here,
//! so everything is covered by plain `cargo test`.

pub mod backup;
pub mod cdn;
pub mod env;
pub mod integrity;
pub mod locations;
pub mod steam;

pub use cdn::{Cdn, Fetched};
pub use backup::{list_backups, restore_backup, write_with_backup, Backup};
pub use env::{Env, Os};
pub use integrity::verify_integrity;
pub use locations::{find_saves, location_globs, FoundSave};
