//! The game catalog and module bundles from cdn.savemancer.com, with an offline cache.
//! A bundle is used only if its sha384 matches `integrity` from the catalog — same rule as on the site.

use crate::verify_integrity;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

pub const DEFAULT_CDN: &str = "https://cdn.savemancer.com";
const MAX_BUNDLE: u64 = 16 * 1024 * 1024;

pub struct Cdn {
    pub base: String,
    pub cache_dir: PathBuf,
}

/// Downloaded or cached data and where it came from.
pub struct Fetched {
    pub data: Vec<u8>,
    /// true when the network failed and the cached copy was used
    pub offline: bool,
}

impl Cdn {
    pub fn new(base: impl Into<String>, cache_dir: PathBuf) -> Self {
        Cdn { base: base.into().trim_end_matches('/').to_owned(), cache_dir }
    }

    /// registry.json: fresh from the CDN, or the last good copy when offline.
    pub fn registry(&self) -> Result<Fetched, String> {
        let cached = self.cache_dir.join("registry.json");
        match self.download("registry.json", 4 * 1024 * 1024) {
            Ok(data) if serde_like_json(&data) => {
                let _ = fs::create_dir_all(&self.cache_dir).and_then(|_| fs::write(&cached, &data));
                Ok(Fetched { data, offline: false })
            }
            result => match fs::read(&cached) {
                Ok(data) => Ok(Fetched { data, offline: true }),
                Err(_) => Err(match result {
                    Ok(_) => "registry.json is not valid".to_owned(),
                    Err(e) => format!("cannot load the game catalog: {e}"),
                }),
            },
        }
    }

    /// A module bundle by its path in the catalog (`modules/<id>/<version>-<hash>.js`).
    /// Names contain a content hash, so a cached file never goes stale.
    pub fn module(&self, file: &str, integrity: &str) -> Result<Fetched, String> {
        if !valid_bundle_path(file) {
            return Err(format!("unexpected module path: {file}"));
        }
        let cached = self.cache_dir.join(file);
        if let Ok(data) = fs::read(&cached) {
            if verify_integrity(&data, integrity) {
                return Ok(Fetched { data, offline: false });
            }
        }
        let data = self.download(file, MAX_BUNDLE).map_err(|e| format!("cannot download the module: {e}"))?;
        if !verify_integrity(&data, integrity) {
            return Err("module hash does not match the catalog".to_owned());
        }
        if let Some(dir) = cached.parent() {
            let _ = fs::create_dir_all(dir).and_then(|_| fs::write(&cached, &data));
        }
        Ok(Fetched { data, offline: false })
    }

    fn download(&self, path: &str, limit: u64) -> Result<Vec<u8>, String> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            .user_agent(concat!("savemancer-desktop/", env!("CARGO_PKG_VERSION")))
            .build()
            .into();
        let response = agent.get(format!("{}/{path}", self.base)).call().map_err(|e| e.to_string())?;
        response.into_body().with_config().limit(limit).read_to_vec().map_err(|e| e.to_string())
    }
}

/// `modules/<id>/<file>.js` and nothing that could escape the cache folder
pub fn valid_bundle_path(file: &str) -> bool {
    let parts: Vec<&str> = file.split('/').collect();
    let ok_char = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
    parts.len() == 3
        && parts[0] == "modules"
        && !parts[1].is_empty()
        && parts[1].chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && parts[2].ends_with(".js")
        && !parts[2].starts_with('.')
        && parts[2].chars().all(ok_char)
}

fn serde_like_json(data: &[u8]) -> bool {
    data.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_paths_outside_the_cache() {
        assert!(valid_bundle_path("modules/trails-in-the-sky-fc/0.2.1-e6f3654a05.js"));
        assert!(!valid_bundle_path("modules/../../etc/passwd.js"));
        assert!(!valid_bundle_path("modules/x/../y.js"));
        assert!(!valid_bundle_path("/modules/x/y.js"));
        assert!(!valid_bundle_path("modules/X/y.js"));
        assert!(!valid_bundle_path("modules/x/y.txt"));
    }

    #[test]
    fn falls_back_to_cache_when_offline() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("registry.json"), br#"{"modules":[]}"#).unwrap();
        let cdn = Cdn::new("http://127.0.0.1:9", dir.path().to_path_buf()); // nothing listens on port 9
        let r = cdn.registry().unwrap();
        assert!(r.offline);
        assert_eq!(r.data, br#"{"modules":[]}"#);
        assert!(Cdn::new("http://127.0.0.1:9", dir.path().join("empty")).registry().is_err());
    }

    #[test]
    fn uses_a_cached_bundle_only_if_the_hash_matches() {
        let dir = tempfile::tempdir().unwrap();
        let file = "modules/demo/0.1.0-abc.js";
        fs::create_dir_all(dir.path().join("modules/demo")).unwrap();
        fs::write(dir.path().join(file), b"hello").unwrap();
        let cdn = Cdn::new("http://127.0.0.1:9", dir.path().to_path_buf());
        let good = "sha384-WeF0h3dEjGnea4ANejO7+5/xtGPkQ1TDVTvNucZm+pASWjx5+QOXvfX2oT3oKGhP";
        assert_eq!(cdn.module(file, good).unwrap().data, b"hello");
        // Tampered cache + no network → error, never the tampered code
        assert!(cdn.module(file, "sha384-AAAA").is_err());
    }
}
