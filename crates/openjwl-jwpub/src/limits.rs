/// Caps applied at every untrusted-input boundary. All values are
/// deliberately generous for real publications and strict for hostile input.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_entries: usize,
    pub max_entry_name_len: usize,
    pub max_manifest_bytes: u64,
    pub max_db_bytes: u64,
    pub max_total_extract_bytes: u64,
    /// Heuristic: uncompressed/compressed ratio above which an entry is rejected.
    /// Applied only to entries >= 1 MiB. The byte budgets are the real defense.
    pub max_compression_ratio: u64,
    pub max_nesting_depth: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_entries: 100_000,
            max_entry_name_len: 1024,
            max_manifest_bytes: 4 << 20,
            max_db_bytes: 2 << 30,
            max_total_extract_bytes: 4 << 30,
            max_compression_ratio: 250,
            max_nesting_depth: 2,
        }
    }
}
