//! 可播格式白名單(SR-002.F9):Radio Browser `codec` 欄位 → 程式是否可播。
//!
//! 對齊 SY-007 / docs/FORMAT-MATRIX.md:MP3、AAC(含 AAC+/HE-AAC,FDK 接管
//! 全部 profile)、OGG(Vorbis)、Opus、FLAC、WAV。`hls=1` 一律可播 —— HLS 是
//! 程式支援的容器(AU-008),其 codec 欄位不可靠(UNKNOWN 含 BBC Radio 4 等
//! 已實測可播電台)。其餘(FLV、非 HLS 之 UNKNOWN/AC-3、codec 遺失)無法確認
//! 可播 → 不同步進鏡像資料庫。新增解碼支援時只改這一支。

use super::model::SearchStation;

/// `codec`(RB 欄位原值)+ `hls` 旗標 → 程式可播?
pub fn is_format_supported(codec: Option<&str>, hls: bool) -> bool {
    if hls {
        // AU-008:HLS 是程式支援的容器;其 codec 欄位不可靠(實測全目錄
        // 約 9 成 UNKNOWN,含 BBC Radio 4 等已驗證可播電台)→ 一律收。
        return true;
    }
    matches!(
        codec.map(str::trim).map(str::to_ascii_uppercase).as_deref(),
        Some("MP3") | Some("AAC") | Some("AAC+") | Some("OGG") | Some("OPUS") | Some("FLAC") | Some("WAV")
    )
}

impl SearchStation {
    /// 本鏡像是否收錄此車站(SR-002.F9):`hls=1` 一律收;否則 codec 須在
    /// 白名單內(不區分大小寫;遺失/空值不收)。
    pub fn is_format_supported(&self) -> bool {
        is_format_supported(self.codec.as_deref(), self.is_hls())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codec_support_whitelist_is_case_insensitive() {
        // spec: SR-002.F9
        for c in [
            "MP3", "mp3", "Mp3", "AAC", "aac", "AAC+", "aac+", "OGG", "ogg", "OPUS", "opus",
            "FLAC", "flac", "WAV", "wav", " mp3 ",
        ] {
            assert!(is_format_supported(Some(c), false), "非 HLS {c:?} 應在支援清單內");
        }
    }

    #[test]
    fn codec_support_rejects_unsupported_and_unknown() {
        // spec: SR-002.F9 — FLV 無 demuxer;UNKNOWN/AC-3 等無法確認可播;
        // codec 遺失/空值之非 HLS 車站同樣排除。
        for c in ["UNKNOWN", "FLV", "AC-3", "MP4", "AAC,H.264", "", "   ", "unknown"] {
            assert!(!is_format_supported(Some(c), false), "非 HLS {c:?} 不應入鏡像");
        }
        assert!(!is_format_supported(None, false), "codec 遺失(非 HLS)不應入鏡像");
    }

    #[test]
    fn codec_support_hls_always_kept() {
        // spec: SR-002.F9 — hls=1 一律保留(AU-008 容器支援;codec 欄位
        // 不可靠 — UNKNOWN 含 BBC Radio 4 等已實測可播電台)。
        for c in [None, Some("UNKNOWN"), Some("MP3"), Some("FLV"), Some("AAC,H.264"), Some("garbage")] {
            assert!(is_format_supported(c, true), "HLS {c:?} 應保留");
        }
    }
}