//! Steam installations and libraries.

use crate::Os;
use std::path::{Path, PathBuf};

/// Steam roots that exist on disk, without duplicates (symlinks like `~/.steam/steam` are resolved).
pub fn roots(os: Os, home: &Path) -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    match os {
        Os::Linux => {
            for rel in [".local/share/Steam", ".steam/steam", ".steam/root", ".var/app/com.valvesoftware.Steam/.local/share/Steam"] {
                candidates.push(home.join(rel));
            }
        }
        Os::Windows => {
            candidates.extend(registry_steam_path());
            for base in ["ProgramFiles(x86)", "ProgramFiles"] {
                if let Some(dir) = std::env::var_os(base) {
                    candidates.push(PathBuf::from(dir).join("Steam"));
                }
            }
            candidates.push(PathBuf::from(r"C:\Program Files (x86)\Steam"));
        }
    }
    dedupe(candidates.into_iter().filter(|p| p.join("steamapps").is_dir() || p.join("userdata").is_dir()))
}

/// All libraries: the roots plus folders listed in `steamapps/libraryfolders.vdf`.
pub fn libraries(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut all = roots.to_vec();
    for root in roots {
        if let Ok(text) = std::fs::read_to_string(root.join("steamapps").join("libraryfolders.vdf")) {
            all.extend(parse_library_paths(&text).into_iter().map(PathBuf::from));
        }
    }
    dedupe(all.into_iter().filter(|p| p.join("steamapps").is_dir()))
}

/// `"path"		"D:\\SteamLibrary"` lines of libraryfolders.vdf (KeyValues text format).
pub fn parse_library_paths(vdf: &str) -> Vec<String> {
    vdf.lines()
        .filter_map(|line| {
            let mut parts = line.split('"').filter(|s| !s.trim().is_empty());
            match (parts.next(), parts.next()) {
                (Some("path"), Some(value)) => Some(value.replace("\\\\", "\\")),
                _ => None,
            }
        })
        .collect()
}

fn dedupe(paths: impl Iterator<Item = PathBuf>) -> Vec<PathBuf> {
    let mut seen = Vec::new();
    let mut out = Vec::new();
    for p in paths {
        let key = std::fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
        if !seen.contains(&key) {
            seen.push(key);
            out.push(p);
        }
    }
    out
}

#[cfg(windows)]
fn registry_steam_path() -> Option<PathBuf> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam").ok()?;
    let path: String = key.get_value("SteamPath").ok()?;
    Some(PathBuf::from(path.replace('/', "\\")))
}

#[cfg(not(windows))]
fn registry_steam_path() -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_library_folders() {
        let vdf = r#""libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"label"		""
		"apps" { "251150"		"123" }
	}
	"1"
	{
		"path"		"/mnt/games/SteamLibrary"
	}
}"#;
        assert_eq!(parse_library_paths(vdf), vec![r"C:\Program Files (x86)\Steam", "/mnt/games/SteamLibrary"]);
    }

    #[test]
    fn finds_steam_roots_in_a_fake_home() {
        let home = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(home.path().join(".local/share/Steam/userdata")).unwrap();
        let found = roots(Os::Linux, home.path());
        assert_eq!(found, vec![home.path().join(".local/share/Steam")]);
    }
}
