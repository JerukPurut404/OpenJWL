//! Classify a blob from its leading bytes. Never trusts names or extensions.

pub const SQLITE_MAGIC: &[u8] = b"SQLite format 3\0";
pub const ZIP_LOCAL_MAGIC: &[u8] = b"PK\x03\x04";
const PNG_MAGIC: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlobKind {
    Empty,
    Sqlite,
    Zip,
    Json,
    Jpeg,
    Png,
    Gif,
    Webp,
    Mp4,
    Mp3,
    Ogg,
    /// No known magic. May be SQLCipher ciphertext, an unseen format, or
    /// corruption. Reported, never decrypted.
    Unknown,
}

impl BlobKind {
    pub fn is_media(self) -> bool {
        matches!(
            self,
            Self::Jpeg | Self::Png | Self::Gif | Self::Webp | Self::Mp4 | Self::Mp3 | Self::Ogg
        )
    }
}

pub fn classify_head(head: &[u8]) -> BlobKind {
    if head.is_empty() {
        BlobKind::Empty
    } else if head.starts_with(SQLITE_MAGIC) {
        BlobKind::Sqlite
    } else if head.starts_with(ZIP_LOCAL_MAGIC) {
        BlobKind::Zip
    } else if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
        BlobKind::Jpeg
    } else if head.starts_with(PNG_MAGIC) {
        BlobKind::Png
    } else if head.starts_with(b"GIF87a") || head.starts_with(b"GIF89a") {
        BlobKind::Gif
    } else if head.starts_with(b"RIFF") && head.get(8..12).is_some_and(|w| w == b"WEBP") {
        BlobKind::Webp
    } else if head.get(4..8).is_some_and(|w| w == b"ftyp") {
        BlobKind::Mp4
    } else if head.starts_with(b"OggS") {
        BlobKind::Ogg
    } else if head.starts_with(b"ID3") || matches!(head, [0xFF, b1, ..] if (b1 & 0xE0) == 0xE0) {
        BlobKind::Mp3
    } else if matches!(first_non_ws(head), Some(b'{' | b'[')) {
        BlobKind::Json
    } else {
        BlobKind::Unknown
    }
}

/// Human-readable label for the inspector. Guesses are labelled as guesses.
pub fn describe_head(head: &[u8]) -> &'static str {
    match classify_head(head) {
        BlobKind::Empty => "empty",
        BlobKind::Sqlite => "sqlite database",
        BlobKind::Zip => "zip archive",
        BlobKind::Json => "json text",
        BlobKind::Jpeg => "jpeg image",
        BlobKind::Png => "png image",
        BlobKind::Gif => "gif image",
        BlobKind::Webp => "webp image",
        BlobKind::Mp4 => "mp4 / isobmff container",
        BlobKind::Mp3 => "mpeg audio",
        BlobKind::Ogg => "ogg container",
        BlobKind::Unknown => unknown_label(head),
    }
}

fn unknown_label(head: &[u8]) -> &'static str {
    if head.starts_with(&[0x1F, 0x8B]) {
        "gzip stream"
    } else if head.starts_with(&[0x28, 0xB5, 0x2F, 0xFD]) {
        "zstd frame"
    } else if looks_like_zlib(head) {
        "zlib-compatible header (possible deflate stream, unverified)"
    } else if first_non_ws(head) == Some(b'<') {
        "markup text (starts with '<')"
    } else {
        "opaque bytes (no known magic)"
    }
}

/// RFC 1950 header check: CM=8 and (CMF*256 + FLG) divisible by 31.
pub fn looks_like_zlib(head: &[u8]) -> bool {
    match head {
        [cmf, flg, ..] => {
            let (c, f) = (*cmf, *flg);
            (c & 0x0F) == 0x08 && ((u16::from(c) << 8) | u16::from(f)) % 31 == 0
        }
        _ => false,
    }
}

fn first_non_ws(head: &[u8]) -> Option<u8> {
    head.iter().copied().find(|b| !b.is_ascii_whitespace())
}

/// Reads the page size from a SQLite header (bytes 16..18, big-endian).
/// Valid sizes are powers of two in 512..=65536; the on-disk value 1 means 65536.
pub fn sqlite_page_size(head: &[u8]) -> Option<u32> {
    let raw = u16::from_be_bytes([*head.get(16)?, *head.get(17)?]);
    let size = if raw == 1 { 65_536 } else { u32::from(raw) };
    ((512..=65_536).contains(&size) && size.is_power_of_two()).then_some(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_known_magics() {
        assert_eq!(classify_head(b"SQLite format 3\0rest"), BlobKind::Sqlite);
        assert_eq!(classify_head(b"PK\x03\x04...."), BlobKind::Zip);
        assert_eq!(classify_head(b"  \n{\"a\":1}"), BlobKind::Json);
        assert_eq!(classify_head(&[]), BlobKind::Empty);
        assert_eq!(classify_head(&[0x9a, 0x01, 0xff]), BlobKind::Unknown);
    }

    #[test]
    fn classifies_media_magics() {
        assert_eq!(
            classify_head(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 0]),
            BlobKind::Jpeg
        );
        assert_eq!(classify_head(PNG_MAGIC), BlobKind::Png);
        assert_eq!(classify_head(b"GIF89a...."), BlobKind::Gif);
        assert_eq!(
            classify_head(b"RIFF\x00\x00\x00\x00WEBPVP8 "),
            BlobKind::Webp
        );
        assert_eq!(
            classify_head(&[0, 0, 0, 0x18, b'f', b't', b'y', b'p']),
            BlobKind::Mp4
        );
        assert_eq!(classify_head(b"ID3\x04"), BlobKind::Mp3);
        assert!(BlobKind::Jpeg.is_media());
        assert!(!BlobKind::Sqlite.is_media());
    }

    #[test]
    fn describes_blob_heads() {
        assert_eq!(
            describe_head(&[0x78, 0x9C, 0x00]),
            "zlib-compatible header (possible deflate stream, unverified)"
        );
        assert_eq!(
            describe_head(b"<p>Hello</p>"),
            "markup text (starts with '<')"
        );
        assert_eq!(describe_head(&[0xFF, 0xD8, 0xFF, 0xE0]), "jpeg image");
        assert_eq!(
            describe_head(&[0x12, 0x34]),
            "opaque bytes (no known magic)"
        );
    }

    #[test]
    fn page_size_is_validated() {
        let mut h = SQLITE_MAGIC.to_vec();
        h.extend_from_slice(&[0x10, 0x00]); // 4096
        assert_eq!(sqlite_page_size(&h), Some(4096));
        h[16] = 0x03;
        h[17] = 0x00; // 768 is not a power of two
        assert_eq!(sqlite_page_size(&h), None);
        assert_eq!(sqlite_page_size(&h[..17]), None);
    }
}
