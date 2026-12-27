//! The manifest's exact-name portrait path, computed off the UI thread.
use std::path::{Path, PathBuf};

pub(super) use reborn_platform::storage::artist_name_digest as digest_name;

pub(super) fn portrait_path(music: &Path, digest: &str) -> PathBuf {
    music
        .join("Audioteka/iPod/Artists")
        .join(digest)
        .join("cover.jpg")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_matches_manifest_sha256() {
        let digest = digest_name("Би-2").unwrap();
        assert_eq!(
            digest,
            "6dd55688d52d1cd616783566b0482624e374a716a5153e87b9e0325edaa7f661"
        );
        assert_eq!(
            digest_name("Alice").as_deref(),
            Some("3bc51062973c458d5a6f2d8d64a023246354ad7e064b1e4e009ec8a0699a3043")
        );
        assert_ne!(digest_name("Alice"), digest_name("Alice\n"));
        assert_ne!(digest_name("Alice"), digest_name("alice"));
        assert_ne!(digest_name("é"), digest_name("e\u{301}"));
        assert_eq!(digest_name(""), None);
        assert_eq!(
            portrait_path(Path::new("/media/sd"), &digest),
            Path::new(concat!(
                "/media/sd/Audioteka/iPod/Artists/",
                "6dd55688d52d1cd616783566b0482624e374a716a5153e87b9e0325edaa7f661",
                "/cover.jpg"
            ))
        );
    }
}
