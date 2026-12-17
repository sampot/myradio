//! 開機啟動(SY-011):per-user 原生機制,經 auto-launch crate
//! (macOS SMAppService/LaunchAgent、Windows HKCU Run、Linux XDG autostart)。
//!
//! `Backend` trait 是注入手:失敗路徑(F3)可單元測試;系統實作
//! `SystemBackend` 包 auto-launch。

/// 平台機制抽象(測試可注入失敗,SY-011.F3)。
pub trait Backend {
    fn enable(&mut self) -> Result<(), String>;
    fn disable(&mut self) -> Result<(), String>;
    fn is_enabled(&mut self) -> Result<bool, String>;
}

/// auto-launch 的系統實作。
pub struct SystemBackend {
    inner: auto_launch::AutoLaunch,
}

fn no_args() -> Vec<&'static str> {
    Vec::new()
}

impl SystemBackend {
    /// app_name 同時是 login item 名稱與(XDG/LaunchAgent 檔名基底)。
    pub fn new(app_name: &str) -> Result<Self, String> {
        // macOS 13+:SMAppService(F2);app_path 留空 — 註冊的是執行中的 app。
        #[cfg(target_os = "macos")]
        let inner = auto_launch::AutoLaunch::new(
            app_name,
            "",
            auto_launch::MacOSLaunchMode::SMAppService,
            &no_args(),
            &no_args(),
            "",
        );
        // Windows:HKCU Run(per-user、無 admin;SY-011.F2)。
        #[cfg(target_os = "windows")]
        let inner = {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            auto_launch::AutoLaunch::new(
                app_name,
                &exe.to_string_lossy(),
                auto_launch::WindowsEnableMode::CurrentUser,
                &no_args(),
            )
        };
        // Linux:XDG autostart(~/.config/autostart/*.desktop)。
        #[cfg(target_os = "linux")]
        let inner = {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            auto_launch::AutoLaunch::new(
                app_name,
                &exe.to_string_lossy(),
                auto_launch::LinuxLaunchMode::XdgAutostart,
                &no_args(),
            )
        };
        Ok(Self { inner })
    }
}

impl Backend for SystemBackend {
    fn enable(&mut self) -> Result<(), String> {
        self.inner.enable().map_err(|e| e.to_string())
    }
    fn disable(&mut self) -> Result<(), String> {
        self.inner.disable().map_err(|e| e.to_string())
    }
    fn is_enabled(&mut self) -> Result<bool, String> {
        self.inner.is_enabled().map_err(|e| e.to_string())
    }
}

/// 期望狀態 → 系統,回傳系統實際狀態;失敗回報 Err(呼叫端回落關閉)。
pub fn sync_desired(want: bool, backend: &mut dyn Backend) -> Result<bool, String> {
    if want {
        backend.enable()?;
    } else {
        backend.disable()?;
    }
    backend.is_enabled()
}

// spec: SY-011.F1/F3(同步語義與失敗路徑;MockBackend 注入)
#[cfg(test)]
mod tests {
    use super::*;

    /// 可設定結果的假後端。
    struct MockBackend {
        enabled: bool,
        fail: bool,
        /// enable/disable 是否被呼叫過(語義驗證)
        enable_called: bool,
        disable_called: bool,
    }

    impl MockBackend {
        fn new(enabled: bool, fail: bool) -> Self {
            Self { enabled, fail, enable_called: false, disable_called: false }
        }
    }

    impl Backend for MockBackend {
        fn enable(&mut self) -> Result<(), String> {
            self.enable_called = true;
            if self.fail { Err("mock: permission denied".into()) } else { self.enabled = true; Ok(()) }
        }
        fn disable(&mut self) -> Result<(), String> {
            self.disable_called = true;
            if self.fail { Err("mock: permission denied".into()) } else { self.enabled = false; Ok(()) }
        }
        fn is_enabled(&mut self) -> Result<bool, String> {
            Ok(self.enabled)
        }
    }

    // spec: SY-011.F1(開/關立即套用:enable/disable 對映 want)
    #[test]
    fn sync_desired_maps_want_to_backend_calls() {
        let mut on = MockBackend::new(false, false);
        assert!(sync_desired(true, &mut on).unwrap());
        assert!(on.enable_called && !on.disable_called);

        let mut off = MockBackend::new(true, false);
        assert!(!sync_desired(false, &mut off).unwrap());
        assert!(off.disable_called && !off.enable_called);
    }

    // spec: SY-011.F3(機制失敗 → Err,呼叫端回落;不 panic)
    #[test]
    fn sync_desired_reports_failure() {
        let mut broken = MockBackend::new(false, true);
        let r = sync_desired(true, &mut broken);
        assert!(r.is_err(), "失敗須回報 Err");
        assert!(r.unwrap_err().contains("permission denied"));

        let mut broken_off = MockBackend::new(true, true);
        assert!(sync_desired(false, &mut broken_off).is_err());
    }

    // spec: SY-011.F3(開關回落為關閉:失敗後實際狀態未變 → 呼叫端以回傳值對齊)
    #[test]
    fn sync_desired_failed_enable_leaves_state_untouched() {
        let mut broken = MockBackend::new(false, true);
        // Err 路徑不回傳狀態;呼叫端(app)約定回落 false。
        assert!(sync_desired(true, &mut broken).is_err());
        assert!(!broken.enabled, "失敗不得改狀態");
    }
}