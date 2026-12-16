//! Radio Browser search (FR-07 / SPEC §5.7, T2.1–T2.3).
//!
//! Blocking HTTP client with mirror fallback, run from a worker thread —
//! never call [`search::client::search`] on the UI thread.

pub mod client;
pub mod model;

pub use client::SearchParams;
pub use model::SearchStation;