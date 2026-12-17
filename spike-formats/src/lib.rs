//! spike-formats — v0.3.0 格式擴張 spike(AU-008/AU-009)。
//!
//! 驗證目標(ADR-002 前期數據):
//! 1. `symphonia-adapter-fdk-aac`(HE-AAC/AAC+)與 `symphonia-adapter-libopus`
//!    (Opus)可在既有 symphonia 0.6.1 管線建置、連結、解碼。
//! 2. 自建 `CodecRegistry`(FDK 接管 AAC、adapter 提供 Opus)不影響
//!    MP3/AAC-LC 等既有路徑(回歸)。
//!
//! 不進主線;計畫見 `plans/v0.3.0.md` M1。

pub mod decode;
pub mod registry;
pub mod wav;
