//! 自建 CodecRegistry:FDK AAC 接管所有 AAC profile(Preferred tier),
//! Opus 由 symphonia-adapter-libopus 提供(原生無實作),其餘沿用
//! symphonia 原生註冊。
//!
//! 依據(symphonia 0.6 registry 語義):同一 codec ID 在不同 tier 各自
//! 一張表,查詢順序 Preferred → Standard → Fallback;同 tier 後註冊者
//! 覆蓋。故 FDK 放 Preferred 即接管全部 AAC(LC/HE/HE-v2),原生 AAC
//! 留在 Standard 備而不見;Opus adapter 為 CODEC_ID_OPUS 唯一註冊者。

use std::sync::OnceLock;

use symphonia::core::codecs::registry::CodecRegistry;
use symphonia::core::common::Tier;

/// 全 app 共用的解碼註冊表(延遲初始化一次)。
pub fn codec_registry() -> &'static CodecRegistry {
    static REGISTRY: OnceLock<CodecRegistry> = OnceLock::new();
    REGISTRY.get_or_init(build_registry)
}

fn build_registry() -> CodecRegistry {
    let mut registry = CodecRegistry::new();

    // 原生 MP3/FLAC/Vorbis/WAV/PCM…(含原生 AAC,留 Standard 備援)。
    symphonia::default::register_enabled_codecs(&mut registry);

    // FDK 接管所有 AAC profile — HE-AAC/AAC+ 的唯一純 Rust 可鏈接途徑
    // (symphonia 原生 AAC 僅 LC;見 AU-009)。
    registry.register_audio_decoder_at_tier::<symphonia_adapter_fdk_aac::AacDecoder>(Tier::Preferred);

    // Opus:OGG demuxer 自帶 Opus mapping(mappings/opus.rs),解碼由此 adapter 承接。
    registry.register_audio_decoder::<symphonia_adapter_libopus::OpusDecoder>();

    registry
}
