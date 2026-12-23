//! Manifest reader for the layout observed in real samples
//! (Awake! 2026, schemaVersion 9). Fields are read by explicit JSON path.
//! Alias search over untyped JSON picked the wrong keys on real data, so it
//! is intentionally absent. Anything not listed here stays in the raw JSON.
use serde_json::Value;

use crate::error::{Error, Result};

const MAX_TEXT_CHARS: usize = 256;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ManifestSummary {
    // Top level.
    /// `/name`: the publication archive's own file name.
    pub file_name: Option<String>,
    /// `/contentFormat`: meaning unknown. Observed value "z-a".
    pub content_format: Option<String>,
    /// `/version`: manifest format version.
    pub format_version: Option<i64>,
    /// `/expandedSize`: declared total uncompressed size.
    pub expanded_size: Option<u64>,
    /// `/mepsBuildNumber`.
    pub meps_build: Option<i64>,

    // Under `/publication`.
    pub title: Option<String>,
    pub reference_title: Option<String>,
    pub symbol: Option<String>,
    pub undated_symbol: Option<String>,
    /// `/publication/language`: MEPS language index.
    pub language: Option<i64>,
    pub year: Option<i64>,
    pub issue_number: Option<i64>,
    pub publication_type: Option<String>,
    /// `/publication/type`: numeric code. Meaning not yet mapped.
    pub type_code: Option<i64>,
    /// `/publication/schemaVersion`: should equal the database user_version.
    pub schema_version: Option<i64>,
    /// `/publication/fileName`: the database inside the nested archive.
    pub database_file: Option<String>,
}

/// Parses the manifest. Returns the raw JSON alongside the typed summary.
pub fn parse_manifest(bytes: &[u8]) -> Result<(Value, ManifestSummary)> {
    let body = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let value: Value = serde_json::from_slice(body)?;
    if !value.get("publication").is_some_and(Value::is_object) {
        return Err(Error::InvalidManifest("missing `publication` object"));
    }
    let summary = ManifestSummary {
        file_name: text(&value, "/name"),
        content_format: text(&value, "/contentFormat"),
        format_version: int(&value, "/version"),
        expanded_size: int(&value, "/expandedSize").and_then(|n| u64::try_from(n).ok()),
        meps_build: int(&value, "/mepsBuildNumber"),
        title: text(&value, "/publication/title"),
        reference_title: text(&value, "/publication/referenceTitle"),
        symbol: text(&value, "/publication/symbol"),
        undated_symbol: text(&value, "/publication/undatedSymbol"),
        language: int(&value, "/publication/language"),
        year: int(&value, "/publication/year"),
        issue_number: int(&value, "/publication/issueNumber"),
        publication_type: text(&value, "/publication/publicationType"),
        type_code: int(&value, "/publication/type"),
        schema_version: int(&value, "/publication/schemaVersion"),
        database_file: text(&value, "/publication/fileName"),
    };
    Ok((value, summary))
}

fn text(v: &Value, ptr: &str) -> Option<String> {
    v.pointer(ptr)?
        .as_str()
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(MAX_TEXT_CHARS).collect())
}

/// Accepts JSON numbers and numeric strings. Rejects everything else.
fn int(v: &Value, ptr: &str) -> Option<i64> {
    match v.pointer(ptr)? {
        Value::Number(n) => n.as_i64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Trimmed from a real `g_E_202611.jwpub` manifest. Metadata only.
    const REAL_AWAKE_2026: &str = r#"{
      "contentFormat": "z-a",
      "expandedSize": 3520214,
      "mepsBuildNumber": 14439,
      "name": "g_E_202611.jwpub",
      "publication": {
        "displayTitle": "Awake!—2026",
        "englishSymbol": "g26",
        "fileName": "g_E_202611.db",
        "issueNumber": 1,
        "language": 0,
        "publicationType": "Awake!",
        "referenceTitle": "Awake!—2026",
        "schemaVersion": 9,
        "symbol": "g26",
        "title": "Awake!—2026",
        "type": 3,
        "undatedSymbol": "g",
        "year": 2026
      },
      "timestamp": "2026-11-17T19:17:34Z",
      "version": 1
    }"#;

    #[test]
    fn reads_real_sample_fields_by_path() {
        let (_, s) = parse_manifest(REAL_AWAKE_2026.as_bytes()).expect("parse");
        assert_eq!(s.file_name.as_deref(), Some("g_E_202611.jwpub"));
        assert_eq!(s.content_format.as_deref(), Some("z-a"));
        assert_eq!(s.format_version, Some(1));
        assert_eq!(s.expanded_size, Some(3_520_214));
        assert_eq!(s.title.as_deref(), Some("Awake!—2026"));
        assert_eq!(s.symbol.as_deref(), Some("g26"));
        assert_eq!(s.undated_symbol.as_deref(), Some("g"));
        assert_eq!(s.language, Some(0));
        assert_eq!(s.year, Some(2026));
        assert_eq!(s.issue_number, Some(1));
        assert_eq!(s.publication_type.as_deref(), Some("Awake!"));
        assert_eq!(s.type_code, Some(3));
        assert_eq!(s.schema_version, Some(9));
        assert_eq!(s.database_file.as_deref(), Some("g_E_202611.db"));
    }

    #[test]
    fn title_is_not_the_archive_name() {
        // Regression: the alias search returned the top-level `name` here.
        let (_, s) = parse_manifest(REAL_AWAKE_2026.as_bytes()).expect("parse");
        assert_ne!(s.title, s.file_name);
    }

    #[test]
    fn accepts_numeric_strings() {
        let (_, s) = parse_manifest(br#"{"publication":{"year":"2026"}}"#).expect("parse");
        assert_eq!(s.year, Some(2026));
    }

    #[test]
    fn rejects_missing_publication_and_non_objects() {
        assert!(parse_manifest(br#"{"name":"x"}"#).is_err());
        assert!(parse_manifest(b"[1,2,3]").is_err());
        assert!(parse_manifest(b"not json").is_err());
    }
}
