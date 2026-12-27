//! The user's folders that save locations refer to (`%APPDATA%`, `~`, Steam roots...).

use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Windows,
    Linux,
}

#[derive(Debug, Clone)]
pub struct Env {
    pub os: Os,
    /// `~` on Linux, `%USERPROFILE%` on Windows
    pub home: PathBuf,
    /// `%APPDATA%` (Roaming)
    pub appdata: Option<PathBuf>,
    /// `%LOCALAPPDATA%`
    pub local_appdata: Option<PathBuf>,
    /// Steam installations (each has `userdata/` and `steamapps/`)
    pub steam_roots: Vec<PathBuf>,
    /// Steam libraries (`<library>/steamapps/common/<game>`), including the roots themselves
    pub steam_libraries: Vec<PathBuf>,
}

impl Env {
    /// Folders of the current user on this machine.
    pub fn detect() -> Self {
        let os = if cfg!(windows) { Os::Windows } else { Os::Linux };
        let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
        let home = match os {
            Os::Windows => var("USERPROFILE"),
            Os::Linux => var("HOME"),
        }
        .unwrap_or_else(|| PathBuf::from("."));
        let steam_roots = crate::steam::roots(os, &home);
        let steam_libraries = crate::steam::libraries(&steam_roots);
        Env { os, appdata: var("APPDATA"), local_appdata: var("LOCALAPPDATA"), home, steam_roots, steam_libraries }
    }
}
