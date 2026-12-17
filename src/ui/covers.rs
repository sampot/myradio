//! 電台封面(UI-007):favicon 背景下載 → 磁碟快取 → 解碼顯示;
//! 無 favicon/失敗 → 名稱 hash 色底字母頭像 fallback(UI-007.F3)。
//! 網路紀律:SY-010.N2(3) 已允許 favicon 下載(可離線快取)。
//!
//! 流程:视图呼叫 [`MyRadioApp::ensure_cover`](crate::app::MyRadioApp::ensure_cover)
//! → 磁碟命中直接解碼;未命中送 [`CoverWorker`] 背景下載(逾時
//! UI-007.N2)→ 结果经 channel 回 UI execution 執行緒解碼入
//! [`CoverStore`](行程內 texture LRU)。

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hasher};
use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};

use crossbeam_channel::{bounded, Receiver, Sender};

/// 磁碟快取總量上限(UI-007.N1)。
pub const DISK_CAP_BYTES: u64 = 50 * 1024 * 1024;
/// 行程內 texture 快取張數上限(UI-007.N1)。
pub const TEXTURE_CAP: usize = 200;
/// 單次下載逾時(UI-007.N2)。
pub const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(10);
/// 解碼目标邊長(px)。
pub const COVER_PX: u32 = 64;
/// 下載大小上限(防御異常來源)。
const MAX_DOWNLOAD_BYTES: u64 = 4 * 1024 * 1024;

/// 快取檔名:URL → hex hash(UI-007.F2)。同程序內穩定;Rust 升級若
/// change DefaultHasher → 快取 miss 重下,可接受。
pub fn cache_key(url: &str) -> String {
    let mut h = DefaultHasher::new();
    h.write(url.as_bytes());
    format!("{:016x}", h.finish())
}

/// 字母頭像(UI-007.F3):名稱 hash → 底色 + 名稱首字。全程無網路。
pub fn avatar_style(name: &str) -> (egui::Color32, char) {
    let mut h = DefaultHasher::new();
    h.write(name.as_bytes());
    let hue = (h.finish() % 360) as f32 / 360.0;
    let bg: egui::Color32 = egui::epaint::ecolor::Hsva::new(hue, 0.55, 0.72, 1.0).into();
    let ch = name.chars().next().unwrap_or('?');
    (bg, ch)
}

/// LRU 淘汰計画(UI-007.N1):回傳應淘汰檔名(依最近使用時間最舊先淘,
/// 至總大小 ≤ cap)。entries:(檔名, 大小 bytes, 最近使用 unix secs)。
pub fn evict_plan(entries: &[(String, u64, u64)], cap: u64) -> Vec<String> {
    let mut sorted: Vec<&(String, u64, u64)> = entries.iter().collect();
    sorted.sort_by_key(|(_, _, t)| *t);
    let mut total: u64 = entries.iter().map(|(_, s, _)| s).sum();
    let mut evict = Vec::new();
    for (name, size, _) in sorted {
        if total <= cap {
            break;
        }
        evict.push(name.clone());
        total = total.saturating_sub(*size);
    }
    evict
}

/// 有界 LRU map(UI-007.N1):get 會 touch(移至最新);put 超限淘最舊。
pub struct LruMap<K: std::hash::Hash + Eq + Clone, V> {
    cap: usize,
    order: Vec<K>,
    map: HashMap<K, V>,
}

impl<K: std::hash::Hash + Eq + Clone, V> LruMap<K, V> {
    pub fn new(cap: usize) -> Self {
        Self { cap, order: Vec::new(), map: HashMap::new() }
    }

    pub fn get(&mut self, k: &K) -> Option<&V> {
        if let Some(pos) = self.order.iter().position(|x| x == k) {
            let key = self.order.remove(pos);
            self.order.push(key.clone());
            return self.map.get(&key);
        }
        None
    }

    pub fn contains(&self, k: &K) -> bool {
        self.map.contains_key(k)
    }

    pub fn put(&mut self, k: K, v: V) {
        if let Some(pos) = self.order.iter().position(|x| *x == k) {
            self.order.remove(pos);
        }
        self.map.insert(k.clone(), v);
        self.order.push(k);
        while self.order.len() > self.cap {
            if let Some(oldest) = self.order.first().cloned() {
                self.order.remove(0);
                self.map.remove(&oldest);
            }
        }
    }
}

/// 解碼 + 縮图(UI-007.N2):失敗回 None → 视图走 fallback。
pub fn decode_cover(bytes: &[u8], size: u32) -> Option<egui::ColorImage> {
    let img = image::load_from_memory(bytes).ok()?;
    let img = img.thumbnail(size, size);
    let rgba = img.to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [rgba.width() as usize, rgba.height() as usize],
        rgba.as_raw(),
    ))
}

/// 圓角裁切(UI-007.F1):圓角外像素 alpha 設 0。半徑以像素計。
pub fn round_corners(img: &mut egui::ColorImage, radius: f32) {
    let [w, h] = img.resolution();
    let (w, h) = (w as f32, h as f32);
    let r = radius.min(w.min(h) / 2.0);
    for y in 0..h as usize {
        for x in 0..w as usize {
            // 到最近圓心的距離 > r → 角外。
            let cx = if x < r as usize { r - x as f32 } else if x as f32 >= w - r { x as f32 - (w - r - 1.0) } else { 0.0 };
            let cy = if y < r as usize { r - y as f32 } else if y as f32 >= h - r { y as f32 - (h - r - 1.0) } else { 0.0 };
            let outside = cx > 0.0 || cy > 0.0;
            if outside && (cx * cx + cy * cy) > r * r {
                img.pixels_mut()[y * w as usize + x] = egui::Color32::TRANSPARENT;
            }
        }
    }
}

/// 繪製封面(UI-007.F1):有 texture → 貼圖(已圓角);否則字母頭像
/// fallback(色底圓角 + 名稱首字)。
pub fn paint_cover(
    ui: &egui::Ui,
    rect: egui::Rect,
    handle: Option<&egui::TextureHandle>,
    name: &str,
) {
    match handle {
        Some(h) => {
            ui.painter().image(
                h.id(),
                rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }
        None => {
            let (bg, ch) = avatar_style(name);
            let painter = ui.painter();
            painter.rect_filled(rect, egui::CornerRadius::same(6), bg);
            let galley = egui::WidgetText::from(
                egui::RichText::new(ch.to_string()).color(egui::Color32::WHITE).size(rect.height() * 0.5),
            )
            .into_galley(ui, None, rect.width(), egui::FontSelection::default());
            painter.galley(
                rect.center() - egui::vec2(galley.size().x / 2.0, galley.size().y / 2.0),
                galley,
                egui::Color32::WHITE,
            );
        }
    }
}

/// 磁碟快取目录:`<config_dir>/myradio/cache/favicons/`。
pub fn cache_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("myradio").join("cache").join("favicons"))
}

/// 读磁碟快取(UI-007.F2);顺带 touch mtime(LRU 依據)。
pub fn load_cached(dir: &std::path::Path, key: &str) -> Option<Vec<u8>> {
    let path = dir.join(key);
    let bytes = std::fs::read(&path).ok()?;
    if let Ok(meta) = std::fs::metadata(&path) {
        if let Ok(mtime) = meta.modified() {
            let _ = std::fs::File::open(&path).and_then(|f| f.set_modified(mtime));
        }
    }
    Some(bytes)
}

/// 写磁碟快取 + 上限淘汰(UI-007.N1)。在背景執行緒呼叫。
pub fn store_cached(dir: &std::path::Path, key: &str, bytes: &[u8]) {
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let _ = std::fs::write(dir.join(key), bytes);
    evict_disk(dir, DISK_CAP_BYTES);
}

/// 扫描目录并淘汰(UI-007.N1)。
pub fn evict_disk(dir: &std::path::Path, cap: u64) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<(String, u64, u64)> = Vec::new();
    for ent in rd.flatten() {
        let Ok(meta) = ent.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        entries.push((
            ent.file_name().to_string_lossy().into_owned(),
            meta.len(),
            mtime,
        ));
    }
    for name in evict_plan(&entries, cap) {
        let _ = std::fs::remove_file(dir.join(name));
    }
}

/// 背景下載請求。
pub struct CoverRequest {
    pub id: i64,
    pub url: String,
}

/// 下載結果(None = 失敗/逾時 → 视图走 fallback)。
pub struct CoverOutcome {
    pub id: i64,
    pub bytes: Option<Vec<u8>>,
}

/// 常駐背景下載 worker(UI-007.F2/F4):.download 帶逾時,大小上限,
/// 成功即写磁碟快取。
pub struct CoverWorker {
    tx: Sender<CoverRequest>,
    rx: Receiver<CoverOutcome>,
}

impl CoverWorker {
    pub fn spawn() -> Self {
        let (tx, rx) = bounded::<CoverRequest>(256);
        let (out_tx, out_rx) = bounded::<CoverOutcome>(256);
        std::thread::spawn(move || {
            let client = reqwest::blocking::Client::builder()
                .timeout(DOWNLOAD_TIMEOUT)
                .user_agent(concat!("MyRadio/", env!("CARGO_PKG_VERSION"), " (pure-rust desktop radio player)"))
                .build();
            let dir = cache_dir();
            let Ok(client) = client else { return };
            for req in rx.iter() {
                let bytes = download(&client, &req.url);
                if let (Some(dir), Some(data)) = (dir.as_ref(), bytes.as_ref()) {
                    store_cached(dir, &cache_key(&req.url), data);
                }
                let _ = out_tx.send(CoverOutcome { id: req.id, bytes });
            }
        });
        Self { tx, rx: out_rx }
    }

    pub fn request(&self, req: CoverRequest) {
        let _ = self.tx.try_send(req);
    }

    /// 每幀 poll(UI execution 執行緒)。
    pub fn poll(&self) -> impl Iterator<Item = CoverOutcome> + '_ {
        self.rx.try_iter()
    }
}

fn download(client: &reqwest::blocking::Client, url: &str) -> Option<Vec<u8>> {
    use std::io::Read;
    let resp = client.get(url).send().ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let mut bytes = Vec::new();
    resp.take(MAX_DOWNLOAD_BYTES)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.is_empty() {
        return None;
    }
    Some(bytes)
}

/// 行程內 texture 快取(UI-007.N1):LRU ≤ TEXTURE_CAP。
pub struct CoverStore {
    textures: LruMap<i64, egui::TextureHandle>,
    /// 已送下載、等结果的 id(防重复請求)。
    inflight: HashSet<i64>,
    /// 已知無封面(無 URL 或下载失敗)的 id(不再重试)。
    none: HashSet<i64>,
}

impl Default for CoverStore {
    fn default() -> Self {
        Self {
            textures: LruMap::new(TEXTURE_CAP),
            inflight: HashSet::new(),
            none: HashSet::new(),
        }
    }
}

impl CoverStore {
    pub fn get(&mut self, id: i64) -> Option<egui::TextureHandle> {
        self.textures.get(&id).cloned()
    }

    pub fn insert(&mut self, id: i64, handle: egui::TextureHandle) {
        self.textures.put(id, handle);
        self.inflight.remove(&id);
        self.none.remove(&id);
    }

    pub fn mark_inflight(&mut self, id: i64) {
        self.inflight.insert(id);
    }

    pub fn mark_none(&mut self, id: i64) {
        self.none.insert(id);
        self.inflight.remove(&id);
    }

    pub fn needs_fetch(&self, id: i64) -> bool {
        !self.textures_order_contains(id) && !self.inflight.contains(&id) && !self.none.contains(&id)
    }

    fn textures_order_contains(&self, id: i64) -> bool {
        // LruMap 的 map 為私有;以 contains 查詢。
        self.textures.contains(&id)
    }

    pub fn finish_failed(&mut self, id: i64) {
        self.mark_none(id);
    }
}

// spec: UI-007.F2(快取檔名由 URL hash 導出,穩定且可區分)
// spec: UI-007.F3(字母頭像:名稱 hash → 底色;首字)
// spec: UI-007.N1(磁碟 LRU 淘汰;行程內 texture LRU 上限)
// spec: UI-007.N2(解碼失敗 → None,走 fallback)
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_007_f2_cache_key_stable() {
        let a = cache_key("https://example.com/favicon.png");
        let b = cache_key("https://example.com/favicon.png");
        let c = cache_key("https://example.com/other.png");
        assert_eq!(a, b, "同 URL 同 key");
        assert_ne!(a, c, "不同 URL 不同 key");
        assert!(!a.is_empty());
        assert!(a.chars().all(|ch| ch.is_ascii_hexdigit()), "key 為檔名安全hex");
    }

    #[test]
    fn ui_007_f3_avatar_style_deterministic() {
        let (bg1, ch1) = avatar_style("ICRT");
        let (bg2, ch2) = avatar_style("ICRT");
        assert_eq!((bg1, ch1), (bg2, ch2), "同名稱結果定");
        assert_eq!(ch1, 'I', "首字為名稱首字元");
        assert_ne!(bg1, egui::Color32::TRANSPARENT);
        let (_, ch3) = avatar_style("中廣音樂網");
        assert_eq!(ch3, '中');
        let (bg_other, _) = avatar_style("HITO");
        assert_ne!(bg1, bg_other, "不同名稱底色應(幾乎)相異");
    }

    #[test]
    fn ui_007_n1_evict_plan_lru() {
        // (檔名, 大小, 最近使用 unix secs)
        let entries = vec![
            (String::from("a"), 30u64, 100u64),
            (String::from("b"), 30, 300),
            (String::from("c"), 30, 200),
        ];
        // 上限 70:只能留两個 → 淘汰最舊的 a(mtime 100)。
        let evict = evict_plan(&entries, 70);
        assert_eq!(evict, vec!["a".to_string()]);
        // 上限內不淘汰。
        assert!(evict_plan(&entries, 90).is_empty());
        // 上限 0:全淘汰。
        assert_eq!(evict_plan(&entries, 0).len(), 3);
    }

    #[test]
    fn ui_007_n1_texture_lru_cap() {
        let mut lru = LruMap::<i64, u32>::new(3);
        lru.put(1, 10);
        lru.put(2, 20);
        lru.put(3, 30);
        assert_eq!(lru.get(&1), Some(&10)); // touch 1 → 2 變最舊
        lru.put(4, 40); // 超限 → 淘汰 2
        assert_eq!(lru.get(&1), Some(&10));
        assert_eq!(lru.get(&2), None);
        assert_eq!(lru.get(&3), Some(&30));
        assert_eq!(lru.get(&4), Some(&40));
    }

    #[test]
    fn ui_007_n2_decode_png_ok_garbage_none() {
        // 產生 8×8 紅色 PNG。
        let img = image::RgbaImage::from_pixel(8, 8, image::Rgba([255, 0, 0, 255]));
        let mut png: Vec<u8> = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let mut decoded = decode_cover(&png, 32).expect("合法 PNG 應可解碼");
        assert_eq!(decoded.resolution(), [32, 32], "应缩放到目标尺寸");
        // spec: UI-007.F1(圓角裁切:四角透明、中心不透明)
        round_corners(&mut decoded, 6.0);
        let [w, _h] = decoded.resolution();
        let corner = decoded.pixels()[0];
        let center = decoded.pixels()[(w / 2) * w + w / 2];
        assert_eq!(corner, egui::Color32::TRANSPARENT, "左上角應透明");
        assert_ne!(center.to_srgba_unmultiplied()[3], 0, "中心應保持不透明");
        assert!(decode_cover(b"not an image", 32).is_none(), "壞資料 → None");
    }
}