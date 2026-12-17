//! Station library: SQLite storage (SPEC §5.5).
//!
//! `db` owns the connection, schema migrations and corruption recovery;
//! `repo` exposes the typed CRUD/favorite/history API used by the UI.

pub mod db;
pub mod normalize;
pub mod portable;
pub mod repo;

#[allow(unused_imports)] // AddError/NewStation: used by the station editor (T1.19)
pub use repo::{AddError, NewStation, Station, StationRepo};