//! spike-gui: compile/link check for the M1/M2 dependency set
//! (eframe, tray-icon, global-hotkey, rusqlite) on this machine.
//! Not part of the audio pipeline; see ../spike for that.

fn main() {
    // rusqlite (bundled): in-memory DB smoke test — proves the bundled SQLite
    // C source compiled and links on this machine.
    let conn = rusqlite::Connection::open_in_memory().expect("sqlite open");
    conn.execute_batch("CREATE TABLE t(k TEXT PRIMARY KEY, v TEXT)").expect("create");
    conn.execute("INSERT INTO t(k, v) VALUES ('a', 'b')", []).expect("insert");
    let v: String = conn
        .query_row("SELECT v FROM t WHERE k = 'a'", [], |r| r.get(0))
        .expect("query");
    assert_eq!(v, "b");
    println!("[deps] rusqlite (bundled) runtime OK");

    // Compile-time API checks for the GUI crates: naming these types proves
    // the expected versions expose the APIs M1/M2 will use. The final binary
    // link step pulls in each crate's native libraries (CoreAudio, Cocoa, …).
    #[allow(dead_code, unused_variables)]
    fn _api_shapes(
        _viewport: egui::ViewportBuilder,
        _native: eframe::NativeOptions,
        _icon: tray_icon::Icon,
        _tray: tray_icon::TrayIconBuilder,
        _manager: global_hotkey::GlobalHotKeyManager,
        _hotkey: global_hotkey::hotkey::HotKey,
        _code: global_hotkey::hotkey::Code,
        _mods: global_hotkey::hotkey::Modifiers,
    ) {
    }

    println!("[deps] eframe / tray-icon / global-hotkey compile+link OK");
}