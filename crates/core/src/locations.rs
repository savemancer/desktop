//! Turns the save locations that modules show to people into globs and finds the files.
//!
//! Modules describe locations as text (`module.json → saveLocations`), for example
//! `C:\Program Files (x86)\Steam\userdata\<Steam ID>\251150\remote\FC\` or
//! `~/.config/unity3d/Team Cherry/Hollow Knight/  (Linux, Steam Deck)`.
//! Known prefixes become real folders, every other `<...>` becomes `*`.

use crate::{Env, Os};
use glob::{MatchOptions, Pattern};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// Files bigger than this are not saves (and are not read by the editor either).
pub const MAX_SAVE_SIZE: u64 = 64 * 1024 * 1024;
const MAX_RESULTS: usize = 500;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FoundSave {
    pub path: String,
    pub name: String,
    pub size: u64,
    /// Milliseconds since the Unix epoch
    pub modified: u64,
}

/// Globs for one location text on this machine; empty if it is for another OS or cannot be resolved.
pub fn location_globs(location: &str, env: &Env) -> Vec<String> {
    let (path, note) = match location.find("  (") {
        Some(i) => (location[..i].trim(), location[i..].trim()),
        None => (location.trim(), ""),
    };
    if note.contains("macOS") || path.contains("<game folder>") || path.is_empty() {
        return vec![];
    }
    let windows_style = path.contains('\\') || path.starts_with('%') || path.get(1..2) == Some(":");
    let path_os = if windows_style { Os::Windows } else { Os::Linux };
    if path_os != env.os {
        return vec![];
    }
    let path = path.replace('\\', "/");

    // (folder on disk, rest of the template)
    let mut starts: Vec<(PathBuf, &str)> = Vec::new();
    let strip = |prefix: &str| strip_prefix_ci(&path, prefix);
    if let Some(rest) = strip("C:/Program Files (x86)/Steam/").or_else(|| strip("~/.local/share/Steam/")) {
        // steamapps/ (games, Proton prefixes) lives in every library; userdata/ only in the roots
        let dirs = if strip_prefix_ci(rest, "steamapps/").is_some() { &env.steam_libraries } else { &env.steam_roots };
        starts.extend(dirs.iter().map(|r| (r.clone(), rest)));
    } else if let Some(rest) = strip("<Steam game folder>/") {
        starts.extend(env.steam_libraries.iter().map(|l| (l.join("steamapps").join("common").join("*"), rest)));
    } else if let Some(rest) = strip("%APPDATA%/") {
        starts.extend(env.appdata.clone().map(|d| (d, rest)));
    } else if let Some(rest) = strip("%LOCALAPPDATA%/") {
        starts.extend(env.local_appdata.clone().map(|d| (d, rest)));
    } else if let Some(rest) = strip("%USERPROFILE%/").or_else(|| strip("~/")) {
        starts.push((env.home.clone(), rest));
    } else if path.starts_with('/') || path.get(1..2) == Some(":") {
        starts.push((PathBuf::new(), path.as_str()));
    } else {
        return vec![];
    }

    starts
        .into_iter()
        .map(|(dir, rest)| {
            // The `*` that stands for "any game folder" must stay a wildcard
            let base = dir.to_string_lossy().replace('\\', "/");
            let base = match base.strip_suffix("/*") {
                Some(b) => format!("{}/*", Pattern::escape(b)),
                None => Pattern::escape(&base),
            };
            let rest = template_to_glob(rest);
            if base.is_empty() { rest } else { format!("{}/{}", base.trim_end_matches('/'), rest) }
        })
        .collect()
}

/// `<Steam ID>/251150` → `*/251150`; everything else is literal.
fn template_to_glob(template: &str) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(start) = rest.find('<') {
        let Some(len) = rest[start..].find('>') else { break };
        out.push_str(&Pattern::escape(&rest[..start]));
        out.push('*');
        rest = &rest[start + len + 1..];
    }
    out.push_str(&Pattern::escape(rest));
    out
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let head = s.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix).then(|| &s[prefix.len()..])
}

/// Saves of one game: files under its locations that match its file patterns (`module.json → files`).
pub fn find_saves(locations: &[String], patterns: &[String], env: &Env) -> Vec<FoundSave> {
    let options = MatchOptions { case_sensitive: env.os == Os::Linux, require_literal_separator: true, require_literal_leading_dot: false };
    let patterns: Vec<Pattern> = patterns.iter().filter_map(|p| Pattern::new(&template_to_glob_keep_stars(p)).ok()).collect();
    let matches_pattern = |name: &str| patterns.is_empty() || patterns.iter().any(|p| p.matches_with(name, options));

    let mut found: Vec<FoundSave> = Vec::new();
    let mut seen: Vec<PathBuf> = Vec::new();
    let mut add = |path: &Path, explicit: bool| {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else { return };
        if !explicit && !matches_pattern(name) {
            return;
        }
        let Ok(meta) = std::fs::metadata(path) else { return };
        if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_SAVE_SIZE {
            return;
        }
        let key = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        if seen.contains(&key) || found.len() >= MAX_RESULTS {
            return;
        }
        seen.push(key);
        let modified = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64);
        found.push(FoundSave { path: display_path(path), name: name.to_owned(), size: meta.len(), modified });
    };

    for location in locations {
        for pattern in location_globs(location, env) {
            let Ok(paths) = glob::glob_with(&pattern, options) else { continue };
            for entry in paths.flatten().take(MAX_RESULTS) {
                if entry.is_dir() {
                    let Ok(dir) = std::fs::read_dir(&entry) else { continue };
                    for file in dir.flatten() {
                        add(&file.path(), false);
                    }
                } else {
                    add(&entry, true);
                }
            }
        }
    }
    found.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.path.cmp(&b.path)));
    found
}

/// Globs mix `/` and `\\` on Windows; the UI shows (and sends back) one consistent form.
fn display_path(path: &Path) -> String {
    let s = path.to_string_lossy();
    if cfg!(windows) { s.replace('/', "\\") } else { s.into_owned() }
}

/// File patterns may contain `*` (a wildcard) and `<Name>` (also a wildcard).
fn template_to_glob_keep_stars(pattern: &str) -> String {
    let mut out = String::new();
    let mut in_placeholder = false;
    for ch in pattern.chars() {
        match ch {
            '<' => {
                in_placeholder = true;
                out.push('*');
            }
            '>' if in_placeholder => in_placeholder = false,
            _ if in_placeholder => {}
            '*' | '?' => out.push(ch),
            _ => out.push_str(&Pattern::escape(&ch.to_string())),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn linux_env(home: &Path) -> Env {
        let steam = home.join(".local/share/Steam");
        Env { os: Os::Linux, home: home.to_path_buf(), appdata: None, local_appdata: None, steam_roots: vec![steam.clone()], steam_libraries: vec![steam] }
    }

    fn windows_env() -> Env {
        Env {
            os: Os::Windows,
            home: PathBuf::from("C:/Users/me"),
            appdata: Some(PathBuf::from("C:/Users/me/AppData/Roaming")),
            local_appdata: Some(PathBuf::from("C:/Users/me/AppData/Local")),
            steam_roots: vec![PathBuf::from("D:/Steam")],
            steam_libraries: vec![PathBuf::from("D:/Steam"), PathBuf::from("E:/Games[1]")],
        }
    }

    #[test]
    fn resolves_windows_locations() {
        let env = windows_env();
        assert_eq!(location_globs(r"C:\Program Files (x86)\Steam\userdata\<Steam ID>\251150\remote\FC\", &env), vec!["D:/Steam/userdata/*/251150/remote/FC/"]);
        assert_eq!(location_globs(r"%APPDATA%\StardewValley\Saves\<Name>_<number>\", &env), vec!["C:/Users/me/AppData/Roaming/StardewValley/Saves/*_*/"]);
        assert_eq!(location_globs(r"%LOCALAPPDATA%\UNDERTALE\file0", &env), vec!["C:/Users/me/AppData/Local/UNDERTALE/file0"]);
        assert_eq!(location_globs(r"%USERPROFILE%\AppData\LocalLow\Team Cherry\Hollow Knight\", &env), vec!["C:/Users/me/AppData/LocalLow/Team Cherry/Hollow Knight/"]);
        // Special characters in real folder names are escaped, the game folder stays a wildcard
        assert_eq!(
            location_globs(r"<Steam game folder>\SlayTheSpire\saves\", &env),
            vec!["D:/Steam/steamapps/common/*/SlayTheSpire/saves/", "E:/Games[[]1[]]/steamapps/common/*/SlayTheSpire/saves/"]
        );
        // Linux and macOS locations are skipped on Windows
        assert!(location_globs("~/.config/UNDERTALE/file0  (Linux, native version)", &env).is_empty());
        assert!(location_globs(r"<game folder>\save\file1.rmmzsave", &env).is_empty());
    }

    #[test]
    fn resolves_linux_locations() {
        let env = linux_env(Path::new("/home/me"));
        assert_eq!(
            location_globs("~/.local/share/Steam/userdata/<Steam ID>/251150/remote/SC/  (Linux, Steam Deck)", &env),
            vec!["/home/me/.local/share/Steam/userdata/*/251150/remote/SC/"]
        );
        assert_eq!(location_globs("~/.minecraft/saves/<World>/level.dat  (Linux)", &env), vec!["/home/me/.minecraft/saves/*/level.dat"]);
        assert!(location_globs("~/Library/Application Support/minecraft/saves/<World>/level.dat  (macOS)", &env).is_empty());
        assert!(location_globs(r"%APPDATA%\.minecraft\saves\<World>\level.dat", &env).is_empty());
        // Proton prefixes are searched in every library, not only in the Steam root
        let env = Env { steam_libraries: vec![PathBuf::from("/home/me/.local/share/Steam"), PathBuf::from("/mnt/lib")], ..env };
        assert_eq!(
            location_globs("~/.local/share/Steam/steamapps/compatdata/1903340/pfx/drive_c/users/steamuser/AppData/Local/Sandfall/Saved/SaveGames/<Steam ID>/  (Linux, Steam Deck)", &env),
            vec![
                "/home/me/.local/share/Steam/steamapps/compatdata/1903340/pfx/drive_c/users/steamuser/AppData/Local/Sandfall/Saved/SaveGames/*/",
                "/mnt/lib/steamapps/compatdata/1903340/pfx/drive_c/users/steamuser/AppData/Local/Sandfall/Saved/SaveGames/*/"
            ]
        );
    }

    #[test]
    fn finds_saves_by_location_and_pattern() {
        let home = tempfile::tempdir().unwrap();
        let dir = home.path().join(".local/share/Steam/userdata/352573468/251150/remote/FC");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("Auto0.sav"), [1, 2, 3]).unwrap();
        fs::write(dir.join("SVDAT001.SAV"), [1]).unwrap();
        fs::write(dir.join("notes.txt"), [1]).unwrap();
        fs::write(dir.join("empty.sav"), []).unwrap();
        let mc = home.path().join(".minecraft/saves/My World");
        fs::create_dir_all(&mc).unwrap();
        fs::write(mc.join("level.dat"), [9]).unwrap();

        let env = linux_env(home.path());
        let fc = find_saves(
            &["~/.local/share/Steam/userdata/<Steam ID>/251150/remote/FC/  (Linux, Steam Deck)".into()],
            &["*.sav".into(), "SVDAT*.SAV".into()],
            &env,
        );
        let mut names: Vec<_> = fc.iter().map(|s| s.name.as_str()).collect();
        names.sort();
        assert_eq!(names, ["Auto0.sav", "SVDAT001.SAV"]);
        assert_eq!(fc.iter().find(|s| s.name == "Auto0.sav").unwrap().size, 3);

        let worlds = find_saves(&["~/.minecraft/saves/<World>/level.dat  (Linux)".into()], &["level.dat".into()], &env);
        assert_eq!(worlds.len(), 1);
        assert!(Path::new(&worlds[0].path).ends_with("My World/level.dat"));
    }

    #[test]
    fn placeholder_file_patterns_match_any_name() {
        let home = tempfile::tempdir().unwrap();
        let dir = home.path().join(".config/StardewValley/Saves/Farm_123");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("Farm_123"), [1]).unwrap();
        fs::write(dir.join("SaveGameInfo"), [1]).unwrap();
        let found = find_saves(&["~/.config/StardewValley/Saves/<Name>_<number>/  (Linux, Steam Deck)".into()], &["<Name>_<number>".into()], &linux_env(home.path()));
        assert_eq!(found.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Farm_123"]);
    }
}
