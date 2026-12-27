//! Subresource-integrity check for module bundles downloaded from the CDN (`registry.json → integrity`).

use base64::{engine::general_purpose::STANDARD, Engine};
use sha2::{Digest, Sha384};

/// `integrity` is `sha384-<base64>`, as in registry.json and HTML `integrity` attributes.
pub fn verify_integrity(data: &[u8], integrity: &str) -> bool {
    let Some(expected) = integrity.strip_prefix("sha384-") else { return false };
    STANDARD.encode(Sha384::digest(data)) == expected
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_sha384() {
        // printf 'hello' | openssl dgst -sha384 -binary | base64
        let good = "sha384-WeF0h3dEjGnea4ANejO7+5/xtGPkQ1TDVTvNucZm+pASWjx5+QOXvfX2oT3oKGhP";
        assert!(verify_integrity(b"hello", good));
        assert!(!verify_integrity(b"hello!", good));
        assert!(!verify_integrity(b"hello", "sha256-abc"));
    }
}
