//! MPEG-TS audio-only 解多工(AU-008.F3):188-byte 封包同步(0x47)→
//! PAT(PID 0)→ PMT → 音訊 PID(stream_type 0x0F=AAC ADTS、0x03/0x04=MP3)
//! → PES 重組剝標頭 → 基本流(ES)位元組。影片/其他軌忽略。
//!
//! 不實作 PCR 時鐘(輸出時序由既有緩衝高/低水位吸收);跨區段接縫倚賴
//! ADTS/MP3 訊框自足性(外層直接串接 ES)。移植已驗證 spike 配方。

/// TS 區段解多工結果。
#[derive(Debug, Clone)]
pub struct TsAudio {
    /// 剝去 PES 標頭後的基本流位元組(ADTS 或 MP3 訊框流)。
    pub es: Vec<u8>,
    /// PMT 宣告的串流類型(0x0F=AAC ADTS、0x03/0x04=MP3)。
    pub stream_type: u8,
    pub pid: u16,
    /// 構成 ES 的 TS 封包數(供判讀)。
    pub packets: u64,
}

const TS_PACKET_SIZE: usize = 188;
const SYNC_BYTE: u8 = 0x47;

/// PMT stream_type:音訊相關(本版支援範圍)。
fn is_audio_stream_type(st: u8) -> bool {
    matches!(st, 0x0F | 0x03 | 0x04)
}

/// TS 封包負載起點(依 adaptation_field_control)。
fn payload_offset(pkt: &[u8]) -> Option<usize> {
    let afc = (pkt[3] >> 4) & 0x03;
    match afc {
        0x01 => Some(4), // 僅負載
        0x02 => None,    // 僅調整欄位,無負載
        0x03 => {
            // 調整欄位 + 負載:跳過 adjustment_field_length
            let alen = usize::from(pkt[4]);
            let start = 5 + alen;
            if start < pkt.len() {
                Some(start)
            } else {
                None
            }
        }
        _ => None, // 保留
    }
}

/// PAT(table_id 0x00):回傳第一個非網絡節目的 PMT PID。
/// 輸入為含 pointer_field 的負載。
fn parse_pat(payload: &[u8]) -> Option<u16> {
    if payload.is_empty() {
        return None;
    }
    let pointer = usize::from(payload[0]);
    let t = payload.get(1 + pointer..)?;
    if t.len() < 12 || t[0] != 0x00 {
        return None;
    }
    let section_length = (usize::from(t[1] & 0x0F) << 8) | usize::from(t[2]);
    if section_length < 13 || t.len() < 3 + section_length {
        return None;
    }
    // t[3..5]=TSID,t[5]=version,t[6]=section_number,t[7]=last;
    // 節目迴圈 t[8..section_length-1](尾端 4 byte 為 CRC),每筆 4 byte。
    let mut i = 8;
    let end = section_length - 1;
    while i + 4 <= end {
        let program_number = u16::from_be_bytes([t[i], t[i + 1]]);
        let pid = (u16::from(t[i + 2] & 0x1F) << 8) | u16::from(t[i + 3]);
        if program_number != 0 {
            return Some(pid);
        }
        i += 4;
    }
    None
}

/// PMT(table_id 0x02):回傳第一個音訊軌 (stream_type, elementary_PID)。
fn parse_pmt(payload: &[u8]) -> Option<(u8, u16)> {
    if payload.is_empty() {
        return None;
    }
    let pointer = usize::from(payload[0]);
    let t = payload.get(1 + pointer..)?;
    if t.len() < 12 || t[0] != 0x02 {
        return None;
    }
    let section_length = (usize::from(t[1] & 0x0F) << 8) | usize::from(t[2]);
    if section_length < 13 || t.len() < 3 + section_length {
        return None;
    }
    let info_len = ((usize::from(t[10] & 0x0F)) << 8) | usize::from(t[11]);
    if t.len() < 12 + info_len {
        return None;
    }
    // 串流迴圈:t[12+info_len..section_length-1];每筆 5 byte + ES_info。
    let mut i = 12 + info_len;
    let end = section_length - 1;
    while i + 5 <= end {
        let stream_type = t[i];
        let pid = (u16::from(t[i + 1] & 0x1F) << 8) | u16::from(t[i + 2]);
        let es_info = ((usize::from(t[i + 3] & 0x0F)) << 8) | usize::from(t[i + 4]);
        if is_audio_stream_type(stream_type) {
            return Some((stream_type, pid));
        }
        i += 5 + es_info;
    }
    None
}

/// 剝一個 PES 封包的標頭,把負載 appended 到 ES。
/// PES 標頭:00 00 01 | stream_id | packet_length(2) | flags(1) |
/// flag(1) | header_data_length(1) | [header data] | payload。
fn strip_pes_header(pes: &[u8], es: &mut Vec<u8>) {
    if pes.len() >= 9 && pes[0] == 0 && pes[1] == 0 && pes[2] == 1 {
        let hdl = usize::from(pes[8]);
        let start = 9 + hdl;
        if pes.len() > start {
            es.extend_from_slice(&pes[start..]);
        }
    } else if pes.len() >= 4 && pes[0] == 0 && pes[1] == 0 && pes[2] == 1 {
        // 無完整標頭(理論上不該發生):保守起見保留 start code 之後內容。
        es.extend_from_slice(&pes[3..]);
    } else {
        // 非 PES 格式:原樣保留(防禦性;正常電台不會走到)。
        es.extend_from_slice(pes);
    }
}

/// 對完整 TS 區段做 audio-only 解多工,輸出基本流位元組。
pub fn demux_audio(ts: &[u8]) -> Result<TsAudio, String> {
    if ts.is_empty() {
        return Err("empty TS segment".into());
    }
    if !ts.len().is_multiple_of(TS_PACKET_SIZE) {
        return Err(format!("TS length {} not a multiple of {TS_PACKET_SIZE}", ts.len()));
    }

    // 第一遍:PAT → PMT PID。
    let mut pmt_pid: Option<u16> = None;
    for pkt in ts.chunks(TS_PACKET_SIZE) {
        if pkt[0] != SYNC_BYTE {
            return Err("TS sync byte 0x47 missing".into());
        }
        let pid = (u16::from(pkt[1] & 0x1F) << 8) | u16::from(pkt[2]);
        if pid == 0 && pkt[1] & 0x40 != 0 {
            if let Some(off) = payload_offset(pkt) {
                if let Some(p) = parse_pat(&pkt[off..]) {
                    pmt_pid = Some(p);
                    break;
                }
            }
        }
    }
    let pmt_pid = pmt_pid.ok_or("PAT: no program map PID found")?;

    // 第二遍:PMT → 音訊 PID。
    let mut audio: Option<(u8, u16)> = None;
    for pkt in ts.chunks(TS_PACKET_SIZE) {
        let pid = (u16::from(pkt[1] & 0x1F) << 8) | u16::from(pkt[2]);
        if pid == pmt_pid && pkt[1] & 0x40 != 0 {
            if let Some(off) = payload_offset(pkt) {
                if let Some(a) = parse_pmt(&pkt[off..]) {
                    audio = Some(a);
                    break;
                }
            }
        }
    }
    let (stream_type, audio_pid) = audio.ok_or("PMT: no audio track found")?;

    // 第三遍:音訊 PID 的 PES 重組(payload_unit_start 邊界切封包、剝標頭)。
    let mut es: Vec<u8> = Vec::new();
    let mut pes: Vec<u8> = Vec::new();
    let mut packets = 0u64;
    for pkt in ts.chunks(TS_PACKET_SIZE) {
        let pid = (u16::from(pkt[1] & 0x1F) << 8) | u16::from(pkt[2]);
        if pid != audio_pid {
            continue;
        }
        let Some(off) = payload_offset(pkt) else { continue };
        let payload = &pkt[off..];
        if pkt[1] & 0x40 != 0 {
            // 新 PES 起點:前一封包結算。
            if !pes.is_empty() {
                strip_pes_header(&pes, &mut es);
                pes.clear();
            }
        }
        if !payload.is_empty() {
            pes.extend_from_slice(payload);
            packets += 1;
        }
    }
    if !pes.is_empty() {
        strip_pes_header(&pes, &mut es);
    }

    if es.is_empty() {
        return Err(format!("audio PID {audio_pid}: no ES bytes extracted"));
    }
    Ok(TsAudio { es, stream_type, pid: audio_pid, packets })
}

// spec: AU-008.F3(TS 解多工:AAC/MP3 音軌、影片軌忽略、錯誤輸入)
#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
    }

    // spec: AU-008.F3(TS 解多工:AAC ADTS 音軌 → ES 可解碼)
    #[test]
    fn ts_demux_aac_segment() {
        let bytes = std::fs::read(fixture("tone_aac.ts")).expect("fixture");
        let audio = demux_audio(&bytes).expect("demux");
        assert_eq!(audio.stream_type, 0x0F, "AAC ADTS stream_type");
        assert!(!audio.es.is_empty());
        // ES 應為 ADTS 訊框流:12-bit sync(0xFF + 次 byte 高 4 bit)。
        assert_eq!(audio.es[0], 0xFF, "ADTS sync byte");
        assert_eq!(audio.es[1] & 0xF0, 0xF0, "ADTS sync continuation");
        assert!(audio.packets > 0);
    }

    // spec: AU-008.F3(TS 解多工:MP3 音軌 → ES 可解碼)
    #[test]
    fn ts_demux_mp3_segment() {
        let bytes = std::fs::read(fixture("tone_mp3.ts")).expect("fixture");
        let audio = demux_audio(&bytes).expect("demux");
        assert!(matches!(audio.stream_type, 0x03 | 0x04), "MP3 stream_type: {:#04X}", audio.stream_type);
        assert!(!audio.es.is_empty());
    }

    // spec: AU-008.F3(解出的 ES 實際可解碼 — 接 symphonia 管線)
    #[test]
    fn ts_demux_es_decodes_via_registry() {
        use crate::audio::codec_registry::codec_registry;
        use symphonia::core::codecs::audio::AudioDecoderOptions;
        use symphonia::core::formats::{FormatOptions, TrackType};
        use symphonia::core::formats::probe::Hint;
        use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions, ReadOnlySource};
        use symphonia::core::meta::MetadataOptions;

        let bytes = std::fs::read(fixture("tone_aac.ts")).expect("fixture");
        let audio = demux_audio(&bytes).expect("demux");

        let mss = MediaSourceStream::new(
            Box::new(ReadOnlySource::new(std::io::Cursor::new(audio.es.clone()))),
            MediaSourceStreamOptions::default(),
        );
        let mut fmt = symphonia::default::get_probe()
            .probe(&Hint::new(), mss, FormatOptions::default(), MetadataOptions::default())
            .expect("ES 探測");
        let track = fmt.default_track(TrackType::Audio).expect("音軌");
        let acp = match track.codec_params.clone() {
            Some(symphonia::core::codecs::CodecParameters::Audio(a)) => a,
            other => panic!("非音訊參數:{other:?}"),
        };
        let mut dec = codec_registry()
            .make_audio_decoder(&acp, &AudioDecoderOptions::default())
            .expect("解碼器");
        let mut samples: u64 = 0;
        while let Ok(Some(p)) = fmt.next_packet() {
            if let Ok(buf) = dec.decode(&p) {
                samples += buf.samples_interleaved() as u64;
            }
        }
        assert!(samples > 0, "TS→ES→解碼應產出取樣");
    }

    // spec: AU-008.F3(錯誤處理:非 TS、長度不對齊、空區段)
    #[test]
    fn ts_demux_rejects_garbage() {
        let err = demux_audio(&[]).unwrap_err();
        assert!(err.contains("empty"), "{err}");
        let err = demux_audio(&[0u8; 100]).unwrap_err();
        assert!(err.contains("multiple"), "{err}");
        let err = demux_audio(&[0x00; 188]).unwrap_err();
        assert!(err.contains("sync"), "{err}");
    }

    // spec: AU-008.F3(跨區段接縫:兩段 ES 直接串接後仍完整可解 —
    // ADTS 訊框自足性,無接縫標記需求)
    #[test]
    fn ts_seam_across_segments_concatenates() {
        let mut es = Vec::new();
        for name in ["tone_aac.ts", "tone_aac_lc.aac"] {
            // tone_aac.ts 是 TS 封裝;直接串接 TS 剝出的 ES 與第二份
            // 獨立 ADTS 檔(同編解碼器)模擬跨段接縫。
            let bytes = std::fs::read(fixture(name)).expect("fixture");
            let part = if name.ends_with(".ts") { demux_audio(&bytes).expect("demux").es } else { bytes };
            es.extend_from_slice(&part);
        }
        // 串接流完整可解:取樣數應明顯多於單段。
        use crate::audio::codec_registry::codec_registry;
        use symphonia::core::codecs::audio::AudioDecoderOptions;
        use symphonia::core::codecs::CodecParameters;
        use symphonia::core::formats::{FormatOptions, TrackType};
        use symphonia::core::formats::probe::Hint;
        use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions, ReadOnlySource};
        use symphonia::core::meta::MetadataOptions;

        fn decode_all(payload: &[u8]) -> u64 {
            let mss = MediaSourceStream::new(
                Box::new(ReadOnlySource::new(std::io::Cursor::new(payload.to_vec()))),
                MediaSourceStreamOptions::default(),
            );
            let mut fmt = symphonia::default::get_probe()
                .probe(&Hint::new(), mss, FormatOptions::default(), MetadataOptions::default())
                .expect("探測");
            let track = fmt.default_track(TrackType::Audio).expect("音軌");
            let acp = match track.codec_params.clone() {
                Some(CodecParameters::Audio(a)) => a,
                other => panic!("非音訊參數:{other:?}"),
            };
            let mut dec = codec_registry().make_audio_decoder(&acp, &AudioDecoderOptions::default()).expect("解碼器");
            let mut samples: u64 = 0;
            while let Ok(Some(p)) = fmt.next_packet() {
                if let Ok(buf) = dec.decode(&p) {
                    samples += buf.samples_interleaved() as u64;
                }
            }
            samples
        }

        let single = {
            let bytes = std::fs::read(fixture("tone_aac.ts")).expect("fixture");
            decode_all(&demux_audio(&bytes).expect("demux").es)
        };
        let joined = decode_all(&es);
        assert!(joined > single, "接縫串接後取樣應更多:single={single} joined={joined}");
    }
}