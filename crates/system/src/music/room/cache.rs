//! What is kept in memory of covers and artists, with a ceiling in bytes.
use super::*;

/// Byte quota and entry cap for cached playlist/album covers in memory.
pub const COVERS_MAX_BYTES: usize = 24 * 1024 * 1024;
pub(super) const COVERS_MAX_ENTRIES: usize = 128;
/// Byte quota and entry cap for cached artist catalogue pages in memory.
pub const ARTISTS_MAX_BYTES: usize = 8 * 1024 * 1024;
pub(super) const ARTISTS_MAX_ENTRIES: usize = 64;

/// Bounded LRU cache enforcing both a byte quota and an entry count cap.
#[derive(Clone, Debug)]
pub struct ByteLru<V> {
    pub(super) entries: HashMap<String, (u64, usize, V)>,
    pub(super) order: VecDeque<(String, u64)>,
    pub(super) seq: u64,
    pub(super) bytes: usize,
    pub(super) max_bytes: usize,
    pub(super) max_entries: usize,
}
impl<V> ByteLru<V> {
    pub fn new(max_bytes: usize, max_entries: usize) -> Self {
        Self { entries: HashMap::new(), order: VecDeque::new(), seq: 0, bytes: 0, max_bytes, max_entries }
    }
    pub fn get(&self, key: &str) -> Option<&V> { self.entries.get(key).map(|(_, _, v)| v) }
    pub fn touch(&mut self, key: &str) -> Option<&V> {
        let seq = {
            let slot = self.entries.get_mut(key)?;
            self.seq = self.seq.wrapping_add(1);
            slot.0 = self.seq;
            self.seq
        };
        self.order.push_back((key.to_owned(), seq));
        self.compact_order();
        self.entries.get(key).map(|(_, _, v)| v)
    }
    pub fn insert(&mut self, key: String, value: V, entry_bytes: usize) {
        if let Some((_, old_bytes, _)) = self.entries.remove(&key) {
            self.bytes = self.bytes.saturating_sub(old_bytes);
        }
        if self.max_entries == 0 || entry_bytes > self.max_bytes {
            return;
        }
        self.seq = self.seq.wrapping_add(1);
        let seq = self.seq;
        self.bytes = self.bytes.saturating_add(entry_bytes);
        self.entries.insert(key.clone(), (seq, entry_bytes, value));
        self.order.push_back((key, seq));
        self.evict();
        self.compact_order();
    }
    pub fn keys(&self) -> impl Iterator<Item = &String> { self.entries.keys() }
    pub fn len(&self) -> usize { self.entries.len() }
    pub fn is_empty(&self) -> bool { self.entries.is_empty() }
    pub fn bytes(&self) -> usize { self.bytes }
    pub fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
        self.bytes = 0;
    }
    fn evict(&mut self) {
        while self.bytes > self.max_bytes || self.entries.len() > self.max_entries {
            let Some((key, seq)) = self.order.pop_front() else { break };
            if self.entries.get(&key).is_some_and(|(cur, _, _)| *cur == seq) {
                if let Some((_, b, _)) = self.entries.remove(&key) {
                    self.bytes = self.bytes.saturating_sub(b);
                }
            }
        }
    }
    fn compact_order(&mut self) {
        if self.order.len() <= self.entries.len().saturating_mul(4).saturating_add(32) { return; }
        let entries = &self.entries;
        self.order.retain(|(k, seq)| entries.get(k).is_some_and(|(cur, _, _)| *cur == *seq));
    }
}

/// LRU-bounded cover image cache used by `View::covers`.
#[derive(Clone, Debug)]
pub struct CoverCache(ByteLru<Arc<Vec<u8>>>);
impl Default for CoverCache {
    fn default() -> Self { Self(ByteLru::new(COVERS_MAX_BYTES, COVERS_MAX_ENTRIES)) }
}
impl CoverCache {
    pub fn with_quota(max_bytes: usize, max_entries: usize) -> Self { Self(ByteLru::new(max_bytes, max_entries)) }
    pub fn get(&self, key: &str) -> Option<&Arc<Vec<u8>>> { self.0.get(key) }
    pub fn touch(&mut self, key: &str) -> Option<&Arc<Vec<u8>>> { self.0.touch(key) }
    pub fn insert(&mut self, key: String, image: Arc<Vec<u8>>) {
        let size = key.len() + image.len();
        self.0.insert(key, image, size);
    }
    pub fn keys(&self) -> impl Iterator<Item = &String> { self.0.keys() }
    pub fn len(&self) -> usize { self.0.len() }
    pub fn is_empty(&self) -> bool { self.0.is_empty() }
    pub fn bytes(&self) -> usize { self.0.bytes() }
    pub fn clear(&mut self) { self.0.clear() }
}

pub(super) fn opt_str_bytes(s: &Option<String>) -> usize { s.as_ref().map_or(0, String::len) }
pub(super) fn pick_bytes(p: &Pick) -> usize {
    std::mem::size_of::<Pick>()
        + p.artist.len() + p.title.len() + p.reason.len() + p.year.len() + p.released.len()
        + opt_str_bytes(&p.art) + opt_str_bytes(&p.link) + opt_str_bytes(&p.uri) + opt_str_bytes(&p.video)
}
pub(super) fn record_bytes(r: &Record) -> usize {
    std::mem::size_of::<Record>()
        + r.name.len() + r.artist.len() + r.released.len() + r.year.len()
        + opt_str_bytes(&r.art) + opt_str_bytes(&r.link) + opt_str_bytes(&r.uri)
}
pub(super) fn mix_bytes(m: &Mix) -> usize {
    std::mem::size_of::<Mix>() + m.app.len() + m.name.len() + m.detail.len() + opt_str_bytes(&m.art)
}
pub(super) fn artist_entry_bytes(key: &str, artist: &Option<Arc<Artist>>) -> usize {
    let base = key.len() + std::mem::size_of::<Option<Arc<Artist>>>();
    let Some(a) = artist else { return base };
    base + std::mem::size_of::<Artist>()
        + a.name.len() + opt_str_bytes(&a.photo) + opt_str_bytes(&a.uri)
        + a.songs.iter().map(pick_bytes).sum::<usize>()
        + a.records.iter().map(record_bytes).sum::<usize>()
        + a.alike.iter().map(|n| std::mem::size_of::<Near>() + n.name.len() + opt_str_bytes(&n.photo)).sum::<usize>()
        + a.lists.iter().map(mix_bytes).sum::<usize>()
}
