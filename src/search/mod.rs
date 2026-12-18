//! Radio Browser integration (FR-07 / SPEC §5.7).
//!
//! v0.2.0: searches run against the **local mirror database**
//! ([`localdb`], filled by [`sync`]) — the network is only used for syncing
//! and, while the mirror is not ready yet, as a search fallback
//! ([`client`]). Both blocking paths run from worker threads — never call
//! them on the UI thread (local queries are fast enough to inline, but the
//! code path stays uniform).

pub mod client;
pub mod codec_support;
pub mod localdb;
pub mod model;
pub mod seed;
pub mod sync;

pub use client::SearchParams;
pub use model::SearchStation;
