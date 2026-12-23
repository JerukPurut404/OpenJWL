use std::fmt;

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    Zip(zip::result::ZipError),
    Json(serde_json::Error),
    /// A configured size, count, or ratio cap was exceeded.
    LimitExceeded {
        what: &'static str,
        limit: u64,
        actual: u64,
    },
    /// An archive entry name failed path validation.
    UnsafeEntryName(String),
    /// The manifest is structurally invalid.
    InvalidManifest(&'static str),
    /// A feature was not compiled in.
    Unsupported(&'static str),
    #[cfg(feature = "sqlite")]
    Sqlite(rusqlite::Error),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O error: {e}"),
            Self::Zip(e) => write!(f, "invalid ZIP container: {e}"),
            Self::Json(e) => write!(f, "invalid JSON: {e}"),
            Self::LimitExceeded {
                what,
                limit,
                actual,
            } => {
                write!(f, "{what} exceeds limit: {actual} > {limit}")
            }
            Self::UnsafeEntryName(n) => write!(f, "rejected unsafe archive entry name: {n:?}"),
            Self::InvalidManifest(why) => write!(f, "invalid manifest: {why}"),
            Self::Unsupported(what) => write!(f, "unsupported: {what}"),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(e) => write!(f, "SQLite error: {e}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            Self::Zip(e) => Some(e),
            Self::Json(e) => Some(e),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<zip::result::ZipError> for Error {
    fn from(e: zip::result::ZipError) -> Self {
        Self::Zip(e)
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Self::Json(e)
    }
}

#[cfg(feature = "sqlite")]
impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Self::Sqlite(e)
    }
}
