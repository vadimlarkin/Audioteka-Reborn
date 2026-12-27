//! A separate portrait pinned to the same managed storage as music.
use crate::artwork::THUMB_PREFIX;
use reborn_core::Track;
use reborn_media::{external_artwork, Cancel};
use reborn_platform::storage::{pin_track, platform_manages_media, sources, PinnedTrack};
use std::{
    io::Read,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

#[path = "artist_art_path.rs"]
mod artist_art_path;

pub struct Artist {
    name: String,
    music: PathBuf,
}

impl Artist {
    pub fn new(name: String, music: &Path) -> Self {
        Self {
            name,
            music: music.into(),
        }
    }

    pub(super) fn pin(&self) -> Option<Portrait> {
        let digest = artist_art_path::digest_name(&self.name)?;
        let (source_id, root) = if platform_manages_media() {
            let sd = sources(&self.music)
                .into_iter()
                .find(|s| s.online && s.root == Path::new("/media/sd"))?;
            (sd.id, sd.root)
        } else {
            ("internal".into(), self.music.clone())
        };
        let track = Track {
            source_id,
            path: artist_art_path::portrait_path(&root, &digest),
            ..Default::default()
        };
        // Reuse storage admission: all directories and the regular file must
        // belong to the current source, and symlinks are refused.
        let pin = pin_track(&track, &self.music).ok()?;
        let mut signature = [0; 3];
        std::fs::File::open(pin.path())
            .ok()?
            .read_exact(&mut signature)
            .ok()?;
        if signature != [0xff, 0xd8, 0xff] || !pin.is_current() {
            return None;
        }
        Some(Portrait { digest, pin })
    }
}

pub(super) struct Portrait {
    digest: String,
    pin: PinnedTrack,
}

impl Portrait {
    pub(super) fn is_current(&self) -> bool {
        self.pin.is_current()
    }

    pub(super) fn cache_path(&self, cache: &Path) -> Option<PathBuf> {
        let m = std::fs::metadata(self.pin.path()).ok()?;
        // Full name digest, same cache eviction budget as ordinary thumbnails.
        // Device/inode/size and nanosecond mtime/ctime also detect atomic replacement.
        let name = format!(
            "{THUMB_PREFIX}artist-{}-{:x}-{:x}-{:x}-{:x}-{:x}-{:x}-{:x}.t128",
            self.digest,
            m.dev(),
            m.ino(),
            m.len(),
            m.mtime(),
            m.mtime_nsec(),
            m.ctime(),
            m.ctime_nsec(),
        );
        self.is_current().then(|| cache.join(name))
    }

    pub(super) fn load(&self, side: usize, cancel: &Cancel) -> Option<Vec<u8>> {
        let _cpu_hint = reborn_platform::workload::CpuWorkloadLease::acquire_workload_hint(
            reborn_platform::workload::Class::ArtworkDecode,
        );
        if cancel.is_cancelled() {
            return None;
        }
        let pixels = external_artwork(self.pin.path(), side as u32).ok()?;
        (self.is_current() && pixels.len() == side * side * 4).then_some(pixels)
    }
}
