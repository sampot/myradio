//! UI view modules (SPEC §5.3: pure views that draw state and emit intents).
//!
//! M1 phase 4 splits app.rs drawing into: station_list, player_bar,
//! station_editor, tabs. Initially the drawing lives in `app.rs`.