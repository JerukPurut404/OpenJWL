//! Defensive reader for `.jwpub` and `.jwlibrary` containers.
//! Independent open-source project; not affiliated with or endorsed by the
//! publisher of the official application.
#![forbid(unsafe_code)]
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

pub mod container;
pub mod error;
pub mod inspect;
pub mod limits;
pub mod manifest;
pub mod probe;
#[cfg(feature = "sqlite")]
pub mod reader;
#[cfg(feature = "sqlite")]
pub mod schema;
pub mod scratch;
pub mod search_model;
pub mod searchindex;
