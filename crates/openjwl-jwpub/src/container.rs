//! Bounded, validated access to ZIP entries. Declared sizes are pre-checked
//! before any allocation or write, and the real byte count is re-checked while
//! copying, so a lying header cannot bypass the cap.
use std::io::{self, Read, Seek, Write};

use zip::ZipArchive;

use crate::error::{Error, Result};
use crate::limits::Limits;

/// Total bytes we are willing to materialise during one run.
#[derive(Debug)]
pub struct Budget {
    total: u64,
    remaining: u64,
}

impl Budget {
    pub fn new(total: u64) -> Self {
        Self {
            total,
            remaining: total,
        }
    }

    pub fn charge(&mut self, bytes: u64) -> Result<()> {
        if bytes > self.remaining {
            return Err(Error::LimitExceeded {
                what: "total extraction budget",
                limit: self.total,
                actual: (self.total - self.remaining).saturating_add(bytes),
            });
        }
        self.remaining -= bytes;
        Ok(())
    }
}

/// Rejects zip-slip style names and anything that could escape a sandbox.
pub fn validate_entry_name(raw: &str, max_len: usize) -> Result<&str> {
    let bad = raw.is_empty()
        || raw.len() > max_len
        || raw.contains('\0')
        || raw.contains('\\')
        || raw.starts_with('/')
        || raw.as_bytes().get(1) == Some(&b':')
        || raw.split('/').any(|c| c == "..");
    if bad {
        Err(Error::UnsafeEntryName(raw.chars().take(128).collect()))
    } else {
        Ok(raw)
    }
}

/// Heuristic zip-bomb guard. Only meaningful for entries of at least 1 MiB.
pub fn check_ratio(uncompressed: u64, compressed: u64, max_ratio: u64) -> Result<()> {
    const MIN_CHECKED: u64 = 1 << 20;
    if uncompressed < MIN_CHECKED {
        return Ok(());
    }
    let ratio = uncompressed / compressed.max(1);
    if ratio > max_ratio {
        return Err(Error::LimitExceeded {
            what: "compression ratio",
            limit: max_ratio,
            actual: ratio,
        });
    }
    Ok(())
}

/// Fills `buf` as far as the reader allows. Short reads only at EOF.
pub fn read_up_to<R: Read>(r: &mut R, buf: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        match r.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(filled)
}

/// Streams one entry into `out`, enforcing `cap`, the ratio guard, and the
/// shared budget. Returns the number of bytes written.
pub fn copy_entry_capped<R, W>(
    archive: &mut ZipArchive<R>,
    index: usize,
    cap: u64,
    limits: &Limits,
    budget: &mut Budget,
    out: &mut W,
) -> Result<u64>
where
    R: Read + Seek,
    W: Write,
{
    let mut entry = archive.by_index(index)?;
    let declared = entry.size();
    check_ratio(
        declared,
        entry.compressed_size(),
        limits.max_compression_ratio,
    )?;
    if declared > cap {
        return Err(Error::LimitExceeded {
            what: "entry size",
            limit: cap,
            actual: declared,
        });
    }
    budget.charge(declared)?;

    // Trust the bytes, not the header: read at most declared+1 and detect overrun.
    let copied = io::copy(&mut (&mut entry).take(declared.saturating_add(1)), out)?;
    if copied > declared {
        return Err(Error::LimitExceeded {
            what: "entry size (actual exceeds declared)",
            limit: declared,
            actual: copied,
        });
    }
    Ok(copied)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unsafe_names() {
        for ok in ["manifest.json", "img/a.jpg", "dir/sub/x.db"] {
            assert!(validate_entry_name(ok, 256).is_ok(), "{ok}");
        }
        for bad in [
            "",
            "../x",
            "a/../../b",
            "/etc/passwd",
            "C:x",
            "a\\b",
            "a\0b",
        ] {
            assert!(validate_entry_name(bad, 256).is_err(), "{bad:?}");
        }
        assert!(validate_entry_name(&"x".repeat(257), 256).is_err());
    }

    #[test]
    fn budget_is_enforced() {
        let mut b = Budget::new(10);
        assert!(b.charge(6).is_ok());
        assert!(b.charge(5).is_err());
        assert!(b.charge(4).is_ok());
    }

    #[test]
    fn ratio_guard_behaviour() {
        assert!(check_ratio(1000, 1, 250).is_ok()); // below 1 MiB: unchecked
        assert!(check_ratio(10 << 20, 10 << 10, 250).is_err()); // 1024:1
        assert!(check_ratio(10 << 20, 1 << 20, 250).is_ok()); // 10:1
    }
}
