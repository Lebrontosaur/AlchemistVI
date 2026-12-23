//! Plain zlib results in a store of segments, beside the BCPack files.
//!
//! A request with zlib alone (no BCPack) from a file, with a destination of
//! at least [`MIN_DESTINATION`] bytes, is kept as `zlib-<generation>.dat` and
//! `.idx` pairs in the store's folder: the same records as the BCPack store
//! (see the parent's docs), but each pair holds at most [`SEGMENT_BYTES`]
//! (256 MiB) of data and is only appended to while it is the newest.
//! Together they stay within `LARP_DSTORAGE_ZLIB_CAP_MB` (4096 by default):
//! when the writer needs a new segment and the whole would pass the cap, it
//! deletes the least recently used closed segment (a hit marks its segment
//! used; at startup the order is that of the generations). A segment is the
//! unit of eviction, so a read never waits on a rewrite. Off unless
//! `LARP_DSTORAGE_STORE_ZLIB=1`: once the store is full, its rewriting during play is
//! known to stop the game for seconds. BCPack results are unaffected either way.
//!
//! Plain zlib is not decoded by anything the BCPack identity covers, so its
//! segments carry an identity of their own (the format only).

use std::collections::BTreeSet;

use super::*;

/// Data in one segment, header and records.
pub(super) const SEGMENT_BYTES: u64 = 256 << 20;
const DEFAULT_CAP_MB: u64 = 4096;
/// Smaller results are cheaper to inflate than to look up and read back
/// (they are larger than the source the read saves).
pub(super) const MIN_DESTINATION: u32 = 16 * 1024;
/// Segments one thread keeps open for hits.
const HANDLES: usize = 8;
const FILE_SHARE_DELETE: u32 = 4;

/// Set when the segments could not be read: nothing is looked up or stored.
static BROKEN: AtomicBool = AtomicBool::new(false);
/// Plain-zlib segments evicted, and bytes in the segments now.
static EVICTED: AtomicU64 = AtomicU64::new(0);
static SEGMENT_TOTAL: AtomicU64 = AtomicU64::new(0);
/// Recency: raised for each hit and each new segment.
static TICK: AtomicU64 = AtomicU64::new(1);

fn tick() -> u64 {
    TICK.fetch_add(1, Relaxed)
}

/// Stops looking up and storing plain zlib (its segments could not be read).
pub(super) fn disable() {
    BROKEN.store(true, Relaxed);
}

/// `LARP_DSTORAGE_STORE_ZLIB` (default off), read once.
pub(super) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| larp_core::switch::asked("LARP_DSTORAGE_STORE_ZLIB").unwrap_or(false)) && !BROKEN.load(Relaxed)
}

/// `LARP_DSTORAGE_ZLIB_CAP_MB` in bytes: a count of MiB, 4096 when unset or
/// not a number.
pub(super) fn parse_cap_bytes(raw: Option<&str>) -> u64 {
    raw.and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(DEFAULT_CAP_MB)
        .saturating_mul(1 << 20)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct ZLoc {
    generation: u64,
    loc: Loc,
}

#[derive(Default)]
pub(super) struct Index {
    map: HashMap<Key, ZLoc, BuildHasherDefault<KeyHasher>>,
    /// Recency of each segment ([`tick`]); hits raise it with a shared lock.
    used: HashMap<u64, AtomicU64>,
}

fn segment_paths(dir: &Path, generation: u64) -> (PathBuf, PathBuf) {
    (
        dir.join(format!("zlib-{generation:08}.dat")),
        dir.join(format!("zlib-{generation:08}.idx")),
    )
}

fn header() -> [u8; HEADER as usize] {
    let mut hash = blake3::Hasher::new();
    hash.update(&FORMAT.to_le_bytes());
    hash.update(b"plain zlib");
    let mut header = [0u8; HEADER as usize];
    header[..16].copy_from_slice(MAGIC);
    header[16..].copy_from_slice(hash.finalize().as_bytes());
    header
}

struct Seg {
    generation: u64,
    data_end: u64,
}

struct Open {
    data: std::fs::File,
    index: std::fs::File,
    index_end: u64,
}

/// The writer's side: the segments there are, and the newest one open.
pub(super) struct Writer {
    dir: PathBuf,
    cap: u64,
    segment_bytes: u64,
    /// By generation, oldest first; the open one is last.
    segments: Vec<Seg>,
    open: Option<Open>,
    next_generation: u64,
    room: Room,
}

impl Writer {
    fn total(&self) -> u64 {
        self.segments.iter().map(|s| s.data_end).sum()
    }

    /// The least recently used segment but the open one.
    fn victim(&self, store: &Store) -> Option<u64> {
        let keep = if self.open.is_some() { 1 } else { 0 };
        let closed = &self.segments[..self.segments.len() - keep];
        let index = store.zindex.read().unwrap_or_else(|e| e.into_inner());
        closed
            .iter()
            .min_by_key(|s| index.used.get(&s.generation).map_or(0, |u| u.load(Relaxed)))
            .map(|s| s.generation)
    }

    fn evict(&mut self, store: &Store, generation: u64) {
        self.segments.retain(|s| s.generation != generation);
        {
            let mut index = store.zindex.write().unwrap_or_else(|e| e.into_inner());
            index.map.retain(|_, z| z.generation != generation);
            index.used.remove(&generation);
        }
        let (data, idx) = segment_paths(&self.dir, generation);
        for path in [data, idx] {
            if let Err(error) = std::fs::remove_file(&path)
                && error.kind() != std::io::ErrorKind::NotFound
            {
                tracing::warn!(path = %path.display(), %error, "dstorage store: cannot delete an evicted zlib segment");
            }
        }
        EVICTED.fetch_add(1, Relaxed);
        SEGMENT_TOTAL.store(self.total(), Relaxed);
    }

    /// Evicts closed segments, least recently used first, until `extra` more
    /// bytes fit under the cap (or only the open segment is left).
    fn make_room(&mut self, store: &Store, extra: u64) {
        while self.total().saturating_add(extra) > self.cap {
            let Some(victim) = self.victim(store) else { break };
            self.evict(store, victim);
        }
    }

    fn rotate(&mut self, store: &Store) -> std::io::Result<()> {
        self.open = None;
        self.make_room(store, self.segment_bytes);
        let generation = self.next_generation;
        let (data_path, index_path) = segment_paths(&self.dir, generation);
        let open = |path: &Path| {
            OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(true)
                .share_mode(FILE_SHARE_READ)
                .open(path)
        };
        let (data, index) = (open(&data_path)?, open(&index_path)?);
        let head = header();
        write_all_at(&data, &head, 0)?;
        write_all_at(&index, &head, 0)?;
        self.next_generation += 1;
        store
            .zindex
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .used
            .insert(generation, AtomicU64::new(tick()));
        self.segments.push(Seg { generation, data_end: HEADER });
        self.open = Some(Open { data, index, index_end: HEADER });
        SEGMENT_TOTAL.store(self.total(), Relaxed);
        Ok(())
    }

    /// Appends one entry, rotating (and evicting) first when the open segment
    /// is full, and publishes it. `None`: the drive has no room for it.
    pub(super) fn append(
        &mut self,
        store: &Store,
        entry: &Entry,
        write_buf: &mut Vec<u8>,
    ) -> std::io::Result<Option<WriteOutcome>> {
        let key = entry.key;
        if store.zindex.read().unwrap_or_else(|e| e.into_inner()).map.contains_key(&key) {
            return Ok(Some(WriteOutcome::Duplicate));
        }
        let bytes = &entry.bytes.0;
        let (Ok(path_len), Ok(len)) = (u32::try_from(entry.path.len()), u32::try_from(bytes.len())) else {
            return Ok(Some(WriteOutcome::Oversized));
        };
        let mut loc = Loc {
            offset: 0,
            path_len,
            len,
            crc: zlib_rs::crc32::crc32(0, bytes),
        };
        let record_len = loc.record_len();
        if record_len > self.segment_bytes - HEADER {
            return Ok(Some(WriteOutcome::Oversized));
        }
        let dir = self.dir.clone();
        let total = self.total();
        if !self.room.allows(total, record_len, || crate::modules::storage::disk_free(&dir)) {
            return Ok(None);
        }
        let full = self.segments.last().is_none_or(|s| s.data_end + record_len > self.segment_bytes);
        if self.open.is_none() || full {
            self.rotate(store)?;
        }
        let (Some(open), Some(segment)) = (self.open.as_mut(), self.segments.last_mut()) else {
            return Err(std::io::ErrorKind::NotFound.into());
        };
        loc.offset = segment.data_end;
        let head_len = RECORD_HEAD + entry.path.len();
        let merge = bytes.len() <= WRITE_MERGE_MAX;
        write_buf.clear();
        write_buf.reserve(if merge { head_len + bytes.len() } else { head_len });
        write_buf.extend_from_slice(&RECORD_MAGIC.to_le_bytes());
        write_buf.extend_from_slice(&loc.path_len.to_le_bytes());
        write_buf.extend_from_slice(&key.0);
        write_buf.extend_from_slice(entry.path.as_bytes());
        if merge {
            write_buf.extend_from_slice(bytes);
        }
        let mut record = [0u8; INDEX_RECORD];
        record[..KEY].copy_from_slice(&key.0);
        record[KEY..KEY + 8].copy_from_slice(&loc.offset.to_le_bytes());
        record[KEY + 8..KEY + 12].copy_from_slice(&loc.path_len.to_le_bytes());
        record[KEY + 12..KEY + 16].copy_from_slice(&loc.len.to_le_bytes());
        record[KEY + 16..KEY + 20].copy_from_slice(&loc.crc.to_le_bytes());
        let own = zlib_rs::crc32::crc32(0, &record[..INDEX_RECORD - 4]);
        record[INDEX_RECORD - 4..].copy_from_slice(&own.to_le_bytes());
        write_all_at(&open.data, write_buf, loc.offset)?;
        if !merge {
            write_all_at(&open.data, bytes, loc.offset + head_len as u64)?;
        }
        // The index record follows its data, so a torn write loses the entry
        // and never names bytes that are not there.
        write_all_at(&open.index, &record, open.index_end)?;
        if write_buf.capacity() > SCRATCH_RETAIN_CAP {
            *write_buf = Vec::new();
        }
        segment.data_end += record_len;
        open.index_end += INDEX_RECORD as u64;
        let generation = segment.generation;
        store
            .zindex
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .map
            .insert(key, ZLoc { generation, loc });
        STORED.fetch_add(1, Relaxed);
        STORED_BYTES.fetch_add(u64::from(len), Relaxed);
        SEGMENT_TOTAL.store(self.total(), Relaxed);
        Ok(Some(WriteOutcome::Stored))
    }
}

/// Reads the segments in `dir` into `store.zindex`, evicts down to the cap,
/// and returns the writer (appending to the newest segment while it has room).
pub(super) fn load(store: &Store, dir: &Path) -> std::io::Result<Writer> {
    load_with(store, dir, parse_cap_bytes(std::env::var("LARP_DSTORAGE_ZLIB_CAP_MB").ok().as_deref()), SEGMENT_BYTES)
}

fn load_with(store: &Store, dir: &Path, cap: u64, segment_bytes: u64) -> std::io::Result<Writer> {
    let mut generations = BTreeSet::new();
    for entry in std::fs::read_dir(dir)? {
        let name = entry?.file_name();
        let Some(name) = name.to_str() else { continue };
        if let Some(rest) = name.strip_prefix("zlib-")
            && let Some(number) = rest.strip_suffix(".dat").or_else(|| rest.strip_suffix(".idx"))
            && let Ok(generation) = number.parse::<u64>()
        {
            generations.insert(generation);
        }
    }
    let head = header();
    let mut index = Index::default();
    let mut segments = Vec::new();
    let mut open = None;
    let mut bad = 0u64;
    let last = generations.last().copied();
    for &generation in &generations {
        let (data_path, index_path) = segment_paths(dir, generation);
        let opener = |path: &Path| {
            OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .share_mode(FILE_SHARE_READ)
                .open(path)
        };
        let (data, idx) = match (opener(&data_path), opener(&index_path)) {
            (Ok(data), Ok(idx)) => (data, idx),
            // Held by another process: leave it alone, and out of the totals.
            _ => continue,
        };
        let ours = |file: &std::fs::File| {
            let mut found = [0u8; HEADER as usize];
            read_all_at(file, &mut found, 0).is_ok() && found == head
        };
        if !(ours(&data) && ours(&idx)) {
            drop((data, idx));
            let _ = std::fs::remove_file(&data_path);
            let _ = std::fs::remove_file(&index_path);
            continue;
        }
        let data_len = data.metadata()?.len();
        let index_len = idx.metadata()?.len();
        let whole = (index_len - HEADER) as usize / INDEX_RECORD;
        let mut data_end = HEADER;
        let mut chunk = vec![0u8; INDEX_CHUNK_RECORDS.min(whole.max(1)) * INDEX_RECORD];
        let (mut remaining, mut at) = (whole, HEADER);
        while remaining > 0 {
            let take = remaining.min(INDEX_CHUNK_RECORDS);
            let bytes = take * INDEX_RECORD;
            read_all_at(&idx, &mut chunk[..bytes], at)?;
            for record in chunk[..bytes].chunks_exact(INDEX_RECORD) {
                let word = |off: usize| u32::from_le_bytes(record[off..off + 4].try_into().unwrap_or_default());
                let loc = Loc {
                    offset: u64::from_le_bytes(record[KEY..KEY + 8].try_into().unwrap_or_default()),
                    path_len: word(KEY + 8),
                    len: word(KEY + 12),
                    crc: word(KEY + 16),
                };
                if zlib_rs::crc32::crc32(0, &record[..INDEX_RECORD - 4]) != word(INDEX_RECORD - 4)
                    || loc.offset < HEADER
                    || loc.offset.saturating_add(loc.record_len()) > data_len
                {
                    bad += 1;
                    continue;
                }
                let key = Key(record[..KEY].try_into().unwrap_or([0; KEY]));
                // A later segment's record of a key wins (stored again after a bad read).
                index.map.insert(key, ZLoc { generation, loc });
                data_end = data_end.max(loc.offset + loc.record_len());
            }
            remaining -= take;
            at += bytes as u64;
        }
        let index_end = HEADER + (whole * INDEX_RECORD) as u64;
        if index_len > index_end {
            idx.set_len(index_end)?;
        }
        if data_len > data_end {
            data.set_len(data_end)?;
        }
        index.used.insert(generation, AtomicU64::new(tick()));
        segments.push(Seg { generation, data_end });
        if Some(generation) == last {
            open = Some(Open { data, index: idx, index_end });
        }
    }
    let next_generation = generations.last().map_or(1, |g| g + 1);
    let entries = index.map.len();
    *store.zindex.write().unwrap_or_else(|e| e.into_inner()) = index;
    let mut writer = Writer {
        dir: dir.to_path_buf(),
        cap,
        segment_bytes,
        segments,
        open,
        next_generation,
        room: Room::new(),
    };
    // The newest segment is never evicted by startup, even over the cap.
    writer.make_room(store, 0);
    SEGMENT_TOTAL.store(writer.total(), Relaxed);
    tracing::info!(
        dir = %dir.display(),
        segments = writer.segments.len(),
        entries,
        mb = writer.total() >> 20,
        cap_mb = cap >> 20,
        bad_records = bad,
        "dstorage store: zlib segments read"
    );
    Ok(writer)
}

thread_local! {
    /// This thread's handles on segments, by generation, oldest first.
    static HANDLES_OPEN: RefCell<Vec<(u64, std::fs::File)>> = const { RefCell::new(Vec::new()) };
}

impl Wanted<'_> {
    /// The stored plain-zlib result, checked, if there is one.
    pub(super) fn get_zlib(&self, store: &Store, dir: &Path) -> Option<Stored> {
        let z = {
            let index = store.zindex.read().unwrap_or_else(|e| e.into_inner());
            let z = index.map.get(&self.key).copied();
            if let Some(z) = z
                && let Some(used) = index.used.get(&z.generation)
            {
                used.store(tick(), Relaxed);
            }
            z
        };
        let Some(z) = z else {
            MISSES.fetch_add(1, Relaxed);
            return None;
        };
        match self.read_zlib(dir, z) {
            Ok(stored) => {
                HITS.fetch_add(1, Relaxed);
                HIT_BYTES.fetch_add(u64::from(z.loc.len), Relaxed);
                Some(stored)
            }
            Err(Unread::NoReader) => {
                UNREADY.fetch_add(1, Relaxed);
                None
            }
            Err(Unread::Bad) => {
                BAD.fetch_add(1, Relaxed);
                let mut index = store.zindex.write().unwrap_or_else(|e| e.into_inner());
                if index.map.get(&self.key) == Some(&z) {
                    index.map.remove(&self.key);
                }
                None
            }
        }
    }

    fn read_zlib(&self, dir: &Path, z: ZLoc) -> Result<Stored, Unread> {
        let loc = z.loc;
        let need = loc.record_len() as usize;
        let mut record = READER.with(|cell| std::mem::take(&mut cell.borrow_mut().scratch));
        if record.len() < need {
            record.resize(need, 0);
        }
        let read = HANDLES_OPEN.with(|cell| {
            let mut handles = cell.borrow_mut();
            let at = match handles.iter().position(|(g, _)| *g == z.generation) {
                Some(at) => at,
                None => {
                    let (path, _) = segment_paths(dir, z.generation);
                    let file = OpenOptions::new()
                        .read(true)
                        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
                        .open(path)
                        .ok()?;
                    if handles.len() == HANDLES {
                        handles.remove(0);
                    }
                    handles.push((z.generation, file));
                    handles.len() - 1
                }
            };
            Some(read_all_at(&handles[at].1, &mut record[..need], loc.offset).is_ok())
        });
        let Some(read) = read else {
            READER.with(|cell| cell.borrow_mut().return_scratch(record));
            return Err(Unread::NoReader);
        };
        let start = RECORD_HEAD + loc.path_len as usize;
        let slice = &record[..need];
        let ok = read
            && slice[..4] == RECORD_MAGIC.to_le_bytes()
            && slice[4..8] == loc.path_len.to_le_bytes()
            && slice[8..RECORD_HEAD] == self.key.0
            && slice[RECORD_HEAD..start] == *self.file.path.as_bytes()
            && zlib_rs::crc32::crc32(0, &slice[start..]) == loc.crc;
        if ok {
            Ok(Stored { record, start, end: need })
        } else {
            READER.with(|cell| cell.borrow_mut().return_scratch(record));
            Err(Unread::Bad)
        }
    }
}

/// The zlib store's line of the diagnostics report.
#[cfg(feature = "diagnostics")]
pub(super) fn report_line() -> (u64, u64) {
    (EVICTED.swap(0, Relaxed), SEGMENT_TOTAL.load(Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dir(PathBuf);

    impl Dir {
        fn new(label: &str) -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let dir = std::env::temp_dir().join(format!(
                "larp-dstorage-zlib-{label}-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Relaxed)
            ));
            std::fs::create_dir_all(&dir).expect("create temp dir");
            Self(dir)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            HANDLES_OPEN.with(|c| c.borrow_mut().clear());
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn file() -> FileId {
        FileId {
            path_hash: fnv(b"g:\\data\\pack.rpf"),
            path: "g:\\data\\pack.rpf".into(),
            size: 9_999,
            time: 77,
        }
    }

    fn request(offset: u64, len: u32) -> Request {
        Request {
            options: ZLIB,
            destination: std::ptr::null_mut(),
            _page_offset: 0,
            destination_size: len,
            source: std::ptr::null(),
            offset,
            source_size: len / 3,
            intermediate_size: 0,
            tag: 0,
            name: std::ptr::null(),
        }
    }

    fn entry(file: &FileId, offset: u64, payload: Vec<u8>) -> Entry {
        PENDING.fetch_add(payload.len() as u64, Relaxed);
        Entry {
            key: Key::of(file, &request(offset, payload.len() as u32)),
            path: file.path.clone(),
            bytes: Kept(payload),
        }
    }

    fn payload(seed: u8, len: usize) -> Vec<u8> {
        (0..len).map(|i| (i as u8).wrapping_mul(31).wrapping_add(seed)).collect()
    }

    fn put(w: &mut Writer, store: &Store, e: &Entry) {
        let mut buf = Vec::new();
        assert!(matches!(w.append(store, e, &mut buf), Ok(Some(WriteOutcome::Stored))));
    }

    fn hit(store: &Store, dir: &Path, file: &FileId, e: &Entry) -> Option<Vec<u8>> {
        let wanted = Wanted { key: e.key, file };
        wanted.get_zlib(store, dir).map(|s| s.bytes().to_vec())
    }

    #[test]
    fn plain_zlib_key_differs_from_bcpack_and_is_recognised() {
        let f = file();
        let plain = Key::of(&f, &request(0, 1 << 16));
        let mut bc = request(0, 1 << 16);
        bc.options = BCPACK | ZLIB;
        assert_ne!(plain.0, Key::of(&f, &bc).0);
        assert!(plain.is_plain_zlib());
        assert!(!Key::of(&f, &bc).is_plain_zlib());
    }

    #[test]
    fn cap_parsing_defaults_to_4096_mib() {
        assert_eq!(parse_cap_bytes(None), 4096 << 20);
        assert_eq!(parse_cap_bytes(Some(" 512 ")), 512 << 20);
        assert_eq!(parse_cap_bytes(Some("x")), 4096 << 20);
        assert_eq!(parse_cap_bytes(Some("18446744073709551615")), u64::MAX);
        assert_eq!(SEGMENT_BYTES, 256 << 20);
    }

    #[test]
    fn roundtrip_and_reload_trim_torn_tails() {
        let dir = Dir::new("roundtrip");
        let store = Store::new(&dir.0, 1 << 30);
        let mut w = load_with(&store, &dir.0, 1 << 30, SEGMENT_BYTES).unwrap();
        let f = file();
        let (a, b) = (payload(1, 20_000), payload(2, WRITE_MERGE_MAX + 5_000));
        let (ea, eb) = (entry(&f, 0x100, a.clone()), entry(&f, 0x200, b.clone()));
        put(&mut w, &store, &ea);
        put(&mut w, &store, &eb);
        let mut buf = Vec::new();
        assert!(matches!(w.append(&store, &ea, &mut buf), Ok(Some(WriteOutcome::Duplicate))));
        assert_eq!(hit(&store, &dir.0, &f, &ea).as_deref(), Some(&a[..]));
        assert_eq!(hit(&store, &dir.0, &f, &eb).as_deref(), Some(&b[..]));
        let open = w.open.as_ref().unwrap();
        write_all_at(&open.index, &[0xAB; 13], open.index_end).unwrap();
        write_all_at(&open.data, &[0xCD; 77], w.segments[0].data_end).unwrap();
        let (data_end, index_end) = (w.segments[0].data_end, open.index_end);
        drop(w);
        HANDLES_OPEN.with(|c| c.borrow_mut().clear());

        let reloaded = Store::new(&dir.0, 1 << 30);
        let w = load_with(&reloaded, &dir.0, 1 << 30, SEGMENT_BYTES).unwrap();
        assert_eq!(w.segments[0].data_end, data_end);
        assert_eq!(w.open.as_ref().unwrap().index_end, index_end);
        assert_eq!(hit(&reloaded, &dir.0, &f, &ea).as_deref(), Some(&a[..]));
        assert_eq!(hit(&reloaded, &dir.0, &f, &eb).as_deref(), Some(&b[..]));
    }

    #[test]
    fn a_corrupt_record_is_dropped_without_touching_others() {
        let dir = Dir::new("corrupt");
        let store = Store::new(&dir.0, 1 << 30);
        let mut w = load_with(&store, &dir.0, 1 << 30, SEGMENT_BYTES).unwrap();
        let f = file();
        let (ea, eb) = (entry(&f, 1, payload(3, 20_000)), entry(&f, 2, payload(4, 20_000)));
        put(&mut w, &store, &ea);
        put(&mut w, &store, &eb);
        let z = store.zindex.read().unwrap().map[&ea.key];
        let open = w.open.as_ref().unwrap();
        write_all_at(&open.data, &[0xFF], z.loc.offset + z.loc.record_len() - 1).unwrap();
        assert_eq!(hit(&store, &dir.0, &f, &ea), None);
        assert!(!store.zindex.read().unwrap().map.contains_key(&ea.key));
        assert!(hit(&store, &dir.0, &f, &eb).is_some());
    }

    #[test]
    fn lru_evicts_whole_segments_and_a_hit_protects_its_segment() {
        let dir = Dir::new("lru");
        let store = Store::new(&dir.0, 1 << 30);
        // One 20 KB record per 30 KB segment; three segments fit under the cap.
        let mut w = load_with(&store, &dir.0, 90_000, 30_000).unwrap();
        let f = file();
        let es: Vec<Entry> = (0..5).map(|i| entry(&f, i, payload(i as u8, 20_000))).collect();
        for e in &es[..3] {
            put(&mut w, &store, e);
        }
        assert_eq!(w.segments.len(), 3);
        // The oldest segment is used again: the second is now the least recent.
        assert!(hit(&store, &dir.0, &f, &es[0]).is_some());
        put(&mut w, &store, &es[3]);
        assert!(hit(&store, &dir.0, &f, &es[1]).is_none());
        assert!(hit(&store, &dir.0, &f, &es[0]).is_some());
        assert!(hit(&store, &dir.0, &f, &es[2]).is_some());
        let (data, idx) = segment_paths(&dir.0, 2);
        assert!(!data.exists() && !idx.exists());
        // 2 used last: with 0 touched again, 2 is evicted next.
        assert!(hit(&store, &dir.0, &f, &es[3]).is_some());
        assert!(hit(&store, &dir.0, &f, &es[0]).is_some());
        put(&mut w, &store, &es[4]);
        assert!(hit(&store, &dir.0, &f, &es[2]).is_none());
        assert!(hit(&store, &dir.0, &f, &es[4]).is_some());
        assert!(w.total() <= 90_000 + 30_000);
    }

    #[test]
    fn a_reader_with_a_segment_open_survives_its_eviction() {
        let dir = Dir::new("pinned");
        let store = Store::new(&dir.0, 1 << 30);
        let mut w = load_with(&store, &dir.0, 30_000, 30_000).unwrap();
        let f = file();
        let (ea, eb) = (entry(&f, 1, payload(7, 20_000)), entry(&f, 2, payload(8, 20_000)));
        put(&mut w, &store, &ea);
        assert!(hit(&store, &dir.0, &f, &ea).is_some());
        // This thread still holds a handle on the first segment.
        put(&mut w, &store, &eb);
        assert!(hit(&store, &dir.0, &f, &ea).is_none());
        assert!(hit(&store, &dir.0, &f, &eb).is_some());
    }

    #[test]
    fn startup_evicts_oldest_segments_above_a_lowered_cap_and_resumes_the_newest() {
        let dir = Dir::new("restart");
        let store = Store::new(&dir.0, 1 << 30);
        let mut w = load_with(&store, &dir.0, 1 << 30, 30_000).unwrap();
        let f = file();
        let es: Vec<Entry> = (0..3).map(|i| entry(&f, i, payload(i as u8, 20_000))).collect();
        for e in &es {
            put(&mut w, &store, e);
        }
        drop(w);
        HANDLES_OPEN.with(|c| c.borrow_mut().clear());
        let again = Store::new(&dir.0, 1 << 30);
        let w = load_with(&again, &dir.0, 45_000, 30_000).unwrap();
        assert_eq!(w.segments.iter().map(|s| s.generation).collect::<Vec<_>>(), [2, 3]);
        assert_eq!(w.next_generation, 4);
        assert!(hit(&again, &dir.0, &f, &es[0]).is_none());
        assert!(hit(&again, &dir.0, &f, &es[2]).is_some());
    }

    #[test]
    fn another_format_or_a_foreign_header_empties_a_segment() {
        let dir = Dir::new("foreign");
        let (data, idx) = segment_paths(&dir.0, 1);
        std::fs::write(&data, vec![0u8; 200]).unwrap();
        std::fs::write(&idx, vec![0u8; 200]).unwrap();
        let store = Store::new(&dir.0, 1 << 30);
        let w = load_with(&store, &dir.0, 1 << 30, SEGMENT_BYTES).unwrap();
        assert!(w.segments.is_empty() && !data.exists() && !idx.exists());
        assert_eq!(w.next_generation, 2);
    }

    #[test]
    fn an_entry_larger_than_a_segment_is_dropped_not_evicting() {
        let dir = Dir::new("huge");
        let store = Store::new(&dir.0, 1 << 30);
        let mut w = load_with(&store, &dir.0, 60_000, 30_000).unwrap();
        let f = file();
        let small = entry(&f, 1, payload(1, 20_000));
        put(&mut w, &store, &small);
        let huge = entry(&f, 2, payload(2, 40_000));
        let mut buf = Vec::new();
        assert!(matches!(w.append(&store, &huge, &mut buf), Ok(Some(WriteOutcome::Oversized))));
        assert!(hit(&store, &dir.0, &f, &small).is_some());
    }
}
