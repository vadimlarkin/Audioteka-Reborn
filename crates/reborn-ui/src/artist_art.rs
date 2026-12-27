//! Portrait identity for an artist row (the ordinary cover is still its fallback).

/// Use the exact name from the catalog filter. Search and Artists already split
/// joined artist tags before building these keys.
pub(crate) fn row_name(key: &str) -> Option<&str> {
    key.strip_prefix("artist:")
        .or_else(|| key.strip_prefix("albumartist:"))
        .filter(|name| !name.is_empty())
}

/// Album cover keys are odd, and station logo keys have the high bit set.
/// Reserve the even, high-bit-clear space for artist portraits.
pub fn is_artist_art_key(key: u64) -> bool {
    key & ((1 << 63) | 1) == 0
}

pub(crate) fn artist_key(name: &str, generation: u64) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in generation.to_le_bytes().iter().chain(name.as_bytes()) {
        hash = (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash & !((1 << 63) | 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_and_generation_keep_portrait_identity() {
        assert_eq!(row_name("artist:Би-2"), Some("Би-2"));
        assert_eq!(row_name("albumartist:Би-2"), Some("Би-2"));
        assert_eq!(row_name("artist:"), None);
        assert_eq!(row_name("album:Би-2"), None);
        assert_eq!(row_name("artist:  Alice"), Some("  Alice"));
        let key = artist_key("Би-2", 0);
        assert!(is_artist_art_key(key));
        assert_ne!(key, artist_key("Би-2", 1));
        assert_ne!(key, artist_key("би-2", 0));
        assert_ne!(artist_key("Alice", 0), artist_key("Bob", 0));
        assert!(!is_artist_art_key(key | 1));
        assert!(!is_artist_art_key(key | (1 << 63)));
    }
}
