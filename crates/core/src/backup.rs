//! Writing an edited save back to the game folder: the original goes to a backup first,
//! the new file is written next to the target and renamed over it, so a crash never leaves half a file.

use serde::Serialize;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Backups kept per save file; older ones are deleted.
pub const KEEP_BACKUPS: usize = 20;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    pub path: String,
    /// The save this is a copy of
    pub original: String,
    pub size: u64,
    /// Milliseconds since the Unix epoch
    pub created: u64,
}

/// Backs up `target` into `backup_dir` and replaces it with `data`. Returns the backup.
pub fn write_with_backup(target: &Path, data: &[u8], backup_dir: &Path) -> io::Result<Backup> {
    let backup = make_backup(target, backup_dir)?;
    atomic_write(target, data)?;
    prune(target, backup_dir)?;
    Ok(backup)
}

/// Backups of one save, newest first.
pub fn list_backups(target: &Path, backup_dir: &Path) -> io::Result<Vec<Backup>> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(backup_dir) else { return Ok(out) };
    let original = target.to_string_lossy();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("bak") {
            continue;
        }
        let Ok(source) = fs::read_to_string(sidecar(&path)) else { continue };
        if source != original {
            continue;
        }
        let meta = entry.metadata()?;
        let created = created_from_name(&path).unwrap_or(0);
        out.push(Backup { path: path.to_string_lossy().into_owned(), original: source, size: meta.len(), created });
    }
    out.sort_by(|a, b| b.created.cmp(&a.created));
    Ok(out)
}

/// Puts a backup back. The current file is backed up too, so a restore can be undone.
pub fn restore_backup(backup: &Path, backup_dir: &Path) -> io::Result<PathBuf> {
    let target = PathBuf::from(fs::read_to_string(sidecar(backup))?);
    let data = fs::read(backup)?;
    if target.exists() {
        make_backup(&target, backup_dir)?;
    }
    atomic_write(&target, &data)?;
    prune(&target, backup_dir)?;
    Ok(target)
}

fn make_backup(target: &Path, backup_dir: &Path) -> io::Result<Backup> {
    fs::create_dir_all(backup_dir)?;
    let name = target.file_name().and_then(|n| n.to_str()).unwrap_or("save");
    let now = now_millis();
    // Same millisecond twice (two quick saves): bump until the name is free
    let mut stamp = now;
    let path = loop {
        let candidate = backup_dir.join(format!("{name}.{}.bak", timestamp(stamp)));
        if !candidate.exists() {
            break candidate;
        }
        stamp += 1;
    };
    fs::copy(target, &path)?;
    fs::write(sidecar(&path), target.to_string_lossy().as_bytes())?;
    Ok(Backup { path: path.to_string_lossy().into_owned(), original: target.to_string_lossy().into_owned(), size: fs::metadata(&path)?.len(), created: stamp })
}

fn atomic_write(target: &Path, data: &[u8]) -> io::Result<()> {
    let tmp = target.with_file_name(format!("{}.savemancer-tmp", target.file_name().and_then(|n| n.to_str()).unwrap_or("save")));
    {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(data)?;
        file.sync_all()?;
    }
    fs::rename(&tmp, target).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })
}

fn prune(target: &Path, backup_dir: &Path) -> io::Result<()> {
    for old in list_backups(target, backup_dir)?.into_iter().skip(KEEP_BACKUPS) {
        let _ = fs::remove_file(&old.path);
        let _ = fs::remove_file(sidecar(Path::new(&old.path)));
    }
    Ok(())
}

/// `<backup>.bak` → `<backup>.bak.source`: the full path of the original save
fn sidecar(backup: &Path) -> PathBuf {
    let mut s = backup.as_os_str().to_owned();
    s.push(".source");
    PathBuf::from(s)
}

fn now_millis() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// `20261227-153000-123` (UTC) — sorts like time and is a valid file name everywhere.
fn timestamp(millis: u64) -> String {
    let secs = millis / 1000;
    let (y, m, d) = civil_from_days((secs / 86_400) as i64);
    let t = secs % 86_400;
    format!("{y:04}{m:02}{d:02}-{:02}{:02}{:02}-{:03}", t / 3600, t / 60 % 60, t % 60, millis % 1000)
}

fn created_from_name(path: &Path) -> Option<u64> {
    let stem = path.file_stem()?.to_str()?; // "<name>.<stamp>"
    let stamp = stem.rsplit('.').next()?;
    let p: Vec<&str> = stamp.split('-').collect();
    let [date, time, ms] = p.as_slice() else { return None };
    let (y, m, d): (i64, u32, u32) = (date.get(0..4)?.parse().ok()?, date.get(4..6)?.parse().ok()?, date.get(6..8)?.parse().ok()?);
    let (hh, mm, ss): (u64, u64, u64) = (time.get(0..2)?.parse().ok()?, time.get(2..4)?.parse().ok()?, time.get(4..6)?.parse().ok()?);
    let days = days_from_civil(y, m, d);
    Some(((days as u64 * 86_400) + hh * 3600 + mm * 60 + ss) * 1000 + ms.parse::<u64>().ok()?)
}

// Howard Hinnant's date algorithms
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = i64::from(if m > 2 { m - 3 } else { m + 9 });
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_round_trip() {
        let ms = 1798372800_123; // 2026-12-27 12:00:00.123 UTC
        assert_eq!(timestamp(ms), "20261227-120000-123");
        assert_eq!(created_from_name(Path::new(&format!("Auto0.sav.{}.bak", timestamp(ms)))), Some(ms));
    }

    #[test]
    fn writes_with_backup_and_restores() {
        let dir = tempfile::tempdir().unwrap();
        let save = dir.path().join("game").join("Auto0.sav");
        fs::create_dir_all(save.parent().unwrap()).unwrap();
        fs::write(&save, b"original").unwrap();
        let backups = dir.path().join("backups").join("trails-in-the-sky-fc");

        let b = write_with_backup(&save, b"edited", &backups).unwrap();
        assert_eq!(fs::read(&save).unwrap(), b"edited");
        assert_eq!(fs::read(&b.path).unwrap(), b"original");
        assert!(!save.with_file_name("Auto0.sav.savemancer-tmp").exists());

        write_with_backup(&save, b"edited twice", &backups).unwrap();
        let list = list_backups(&save, &backups).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(fs::read(&list[0].path).unwrap(), b"edited"); // newest first

        // Restore the very first version; the current one is backed up as well
        let target = restore_backup(Path::new(&list[1].path), &backups).unwrap();
        assert_eq!(target, save);
        assert_eq!(fs::read(&save).unwrap(), b"original");
        assert_eq!(list_backups(&save, &backups).unwrap().len(), 3);
    }

    #[test]
    fn keeps_only_recent_backups() {
        let dir = tempfile::tempdir().unwrap();
        let save = dir.path().join("file0");
        fs::write(&save, b"0").unwrap();
        let backups = dir.path().join("b");
        for i in 0..KEEP_BACKUPS + 5 {
            write_with_backup(&save, i.to_string().as_bytes(), &backups).unwrap();
        }
        assert_eq!(list_backups(&save, &backups).unwrap().len(), KEEP_BACKUPS);
    }
}
