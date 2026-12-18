//! UI view modules (SPEC §5.3): pure views that draw app state and call
//! action methods on [`MyRadioApp`].
//!
//! - [`station_list`]: tabs + station rows + right-click context menu
//! - [`player_bar`]: transport + volume (T1.17)
//! - [`station_editor`]: add/edit dialog (T1.18)

pub mod combo;
pub mod covers;
pub mod icons;
pub mod mini_player;
pub mod nav;
pub mod player_bar;
pub mod search_panel;
pub mod settings;
pub mod station_editor;
pub mod station_list;
pub mod theme;