//! 循環片段偵測器(v0.1.1 串流強固性)。
//!
//! 直播串流不應該重複位元組相同的訊框;若餵入的編碼框大部分是
//! 重複的,代表來源是快取的宣傳/預覽循環片段(實例:Radio Browser
//! 的失效條目對 ICRT 提供 11.2 秒的循環 teaser — 播放端看起來一切
//! 正常:連線、解碼、輸出全綠,但內容是 loop)。
//!
//! 偵測為純邏輯:計數「已出現過的框雜湊」比例。不依賴時間(以訊框
//! 數為單位,不同格式的幀率差異由 [`MIN_FRAMES`] 的保守值吸收),
//! 因此可完整單元測試。
//!
//! 誤報風險:合法地重複播放同一首歌的自動 DJ 頻道,在重複 3 次以上
//! 時會被偵測到(閾值 60%)。回應是軟提示+自動尋找替代來源,不中斷
//! 播放,因此可接受。

use std::collections::HashSet;

/// 做出判斷前至少要餵入的訊框數。AAC-LC 每框 1024 取樣:24kHz≈23fps、
/// 44.1kHz≈38fps、48kHz≈47fps → 1024 框 ≈ 22–45 秒音訊。
const MIN_FRAMES: usize = 1024;

/// 重複框比例閾值:≥60% 位元組相同 → 疑似循環片段。
const DUP_RATIO: f64 = 0.6;

/// 「已見過」集合的上限(記憶體約 8192×8B + HashSet 開銷,可控)。
/// 達上限後不再插入新雜湊,但計數持續(循環片段的 dup 比例會持續上升)。
const SEEN_CAP: usize = 8192;

/// 串流循環片段偵測器。每個播放 session 一個實例;[`LoopDetector::feed`]
/// 在疑似循環時回傳 true **恰好一次**。
#[derive(Debug)]
pub struct LoopDetector {
    seen: HashSet<u64>,
    fed: usize,
    dup: usize,
    fired: bool,
}

impl Default for LoopDetector {
    fn default() -> Self {
        Self::new()
    }
}

impl LoopDetector {
    pub fn new() -> Self {
        Self { seen: HashSet::new(), fed: 0, dup: 0, fired: false }
    }

    /// 餵入一個編碼框的位元組(解碼前的原始 packet data)。
    /// 疑似循環片段時回傳 true(僅第一次;之後永遠 false)。
    pub fn feed(&mut self, bytes: &[u8]) -> bool {
        if self.fired {
            return false;
        }
        let h = fnv1a(bytes);
        self.fed += 1;
        if self.seen.contains(&h) {
            self.dup += 1;
        } else if self.seen.len() < SEEN_CAP {
            self.seen.insert(h);
        }
        if self.fed >= MIN_FRAMES && self.dup as f64 / self.fed as f64 >= DUP_RATIO {
            self.fired = true;
            tracing::warn!(fed = self.fed, dup = self.dup, "串流疑似循環片段(重複框比例過高)");
            return true;
        }
        false
    }

    /// 測試/除錯用:目前計數 (fed, dup)。
    #[cfg(test)]
    pub fn stats(&self) -> (usize, usize) {
        (self.fed, self.dup)
    }
}

/// FNV-1a 64-bit:快、無依賴、對「位元組完全相同」的框足夠。
/// 雜湊碰撞對 60% 閾值判斷的影響可忽略(碰撞只會虛增 unique)。
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2000 個全不同的框(模擬正常直播)— 永不觸發。
    #[test]
    fn unique_frames_never_trigger() {
        let mut d = LoopDetector::new();
        for i in 0..2000u32 {
            assert!(!d.feed(&i.to_le_bytes()), "frame {i}");
        }
        assert_eq!(d.stats(), (2000, 0));
    }

    /// 100 框的循環模式反覆 30 次(模擬 11 秒 teaser)— 必須在
    /// MIN_FRAMES 之後、遠早於 3000 框時觸發。
    #[test]
    fn repeating_pattern_triggers() {
        let pattern: Vec<Vec<u8>> = (0..100u32).map(|i| vec![i as u8; 16]).collect();
        let mut d = LoopDetector::new();
        let mut fired_at = None;
        for _ in 0..30 {
            for p in &pattern {
                if d.feed(p) {
                    fired_at = Some(d.stats().0);
                    break;
                }
            }
            if fired_at.is_some() {
                break;
            }
        }
        let at = fired_at.expect("循環模式應該觸發");
        assert!(at >= MIN_FRAMES, "太早觸發({at} < {MIN_FRAMES})");
        assert!(at <= 1100, "太晚觸發({at})");
    }

    /// 觸發後繼續餵不同的框也永遠回傳 false(每 session 只報一次)。
    #[test]
    fn fires_only_once() {
        let mut d = LoopDetector::new();
        // 100 框模式 × 12 圈 = 1200 框,必然越過 MIN_FRAMES 並觸發。
        let pattern: Vec<Vec<u8>> = (0..100u32).map(|i| vec![i as u8; 16]).collect();
        let mut fired = false;
        'outer: for _ in 0..12 {
            for p in &pattern {
                if d.feed(p) {
                    fired = true;
                    break 'outer;
                }
            }
        }
        assert!(fired);
        // 觸發後,無論再餵什麼(即使全不同)永遠回傳 false。
        for i in 0..5000u32 {
            assert!(!d.feed(&i.to_le_bytes()));
        }
    }

    /// 未達 MIN_FRAMES 前不判斷(短串流/中斷重連不誤報)。
    #[test]
    fn below_min_frames_not_judged() {
        let mut d = LoopDetector::new();
        let pattern: Vec<u8> = vec![7; 32];
        for _ in 0..(MIN_FRAMES - 1) {
            assert!(!d.feed(&pattern));
        }
    }

    /// 真實世界回歸:ICRT teaser 是 262 個唯一框、週期性重複。模擬
    /// 262 框週期 × 6 圈(1572 框):unique 262 → dup 比例 ~83%。
    #[test]
    fn icrt_teaser_shape_triggers() {
        let mut d = LoopDetector::new();
        let mut fired = false;
        for _ in 0..6 {
            for i in 0..262u32 {
                // 每框不同長度+內容,貼近真實 ADTS payload 的變異性。
                let frame: Vec<u8> = (0..(200 + i % 150)).map(|j| (j * 31 + i) as u8).collect();
                if d.feed(&frame) {
                    fired = true;
                    break;
                }
            }
            if fired {
                break;
            }
        }
        assert!(fired, "ICRT teaser 型模式必須觸發");
    }

    #[test]
    fn fnv1a_stable() {
        assert_eq!(fnv1a(b""), 0xcbf29ce484222325);
        assert_eq!(fnv1a(b"a"), fnv1a(b"a"));
        assert_ne!(fnv1a(b"a"), fnv1a(b"b"));
    }
}
