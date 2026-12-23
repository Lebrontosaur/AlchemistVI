//! Short-lived working set for ordinary zlib requests. Changing the camera can
//! repeatedly request the same compressed blocks, even when the file data is
//! already in the OS cache. Probe this before the persistent store.
//!
//! The set holds decoded results of requests with zlib alone, in 16 shards with
//! second-chance eviction, within `LARP_INFLATE_CACHE_MB` (512 on a 24 GiB
//! host, 192 on 15 GiB, 768 from 48 GiB, none below 15 GiB; 2048 at most).
//! A block that is evicted gives its buffer to its worker's spares, so the
//! next output is written into memory that is already resident instead of a
//! fresh allocation faulted in page by page.
use super::store::FileId;
use super::{E_OUTOFMEMORY, HRESULT, MEMORY_SOURCE, Request, ZLIB};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, Weak};

const SHARDS: usize = 16;
const MIB: usize = 1 << 20;
const MAX_ENTRIES: usize = 4096;
/// Larger results are not kept: one would take a good part of a shard.
const MAX_RECORD_BYTES: usize = 4 * MIB;
/// Smaller results are cheaper to inflate than to look up.
const MIN_RECORD_BYTES: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Source {
    /// The file as the store tells it apart (its path, size and time), and
    /// the source range.
    File {
        path: [u8; 16],
        size: u64,
        time: u64,
        offset: u64,
        bytes: u32,
    },
    /// A memory source can be overwritten between reads: its content.
    Memory([u8; 32]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Key {
    source: Source,
    size: u32,
}

#[derive(Default)]
struct Shard {
    used: usize,
    order: VecDeque<Key>,
    data: HashMap<Key, (Arc<Vec<u8>>, bool)>,
}

impl Shard {
    fn get(&mut self, key: &Key) -> Option<Arc<Vec<u8>>> {
        let (value, used) = self.data.get_mut(key)?;
        *used = true;
        Some(value.clone())
    }

    // Second chance for frequently zoomed assets. A scan of unrelated world
    // data should evict cold entries first. One order entry per live key.
    fn insert(&mut self, key: Key, value: Arc<Vec<u8>>, budget: usize, retired: &mut Vec<Arc<Vec<u8>>>) {
        let cost = value.capacity();
        if cost > budget || self.data.contains_key(&key) {
            return;
        }
        while self.used + cost > budget || self.order.len() >= MAX_ENTRIES {
            let Some(old) = self.order.pop_front() else {
                return;
            };
            if let Some((_, referenced)) = self.data.get_mut(&old)
                && std::mem::take(referenced)
            {
                self.order.push_back(old);
                continue;
            }
            if let Some((old, _)) = self.data.remove(&old) {
                self.used -= old.capacity();
                // If reserving the retirement list failed, fall back to the
                // original eviction without growing the list under the lock.
                if retired.len() < retired.capacity() {
                    retired.push(old);
                }
            }
        }
        self.order.push_back(key);
        self.used += cost;
        self.data.insert(key, (value, false));
    }
}

/// The most a worker keeps in evicted buffers for its next outputs, beside
/// the working set: 16 of the usual 64 KiB. Larger buffers are freed.
const SPARE_BYTES: usize = MIB;
const SPARE_COUNT: usize = 64;

/// Buffers the cache evicted, for this worker's next outputs.
struct Spares {
    idle: Vec<Vec<u8>>,
    bytes: usize,
}

/// Times the decoded blocks were given back. Buffers that were in use
/// before the last one are freed, not kept.
static RELEASES: AtomicU64 = AtomicU64::new(0);

/// Every worker's buffers, so that a release also reaches those of a worker
/// that is parked. A worker that ended takes its own along.
static WORKER_SPARES: Mutex<Vec<Weak<Mutex<Spares>>>> = Mutex::new(Vec::new());

impl Spares {
    const fn new() -> Self {
        Self { idle: Vec::new(), bytes: 0 }
    }

    /// The smallest buffer that holds `size`, if it wastes no more than an
    /// eighth of it: the cache is charged for whole buffers. Empty, and its
    /// old bytes are never exposed.
    fn take(&mut self, size: usize) -> Option<Vec<u8>> {
        let (i, _) = self
            .idle
            .iter()
            .enumerate()
            .filter(|(_, data)| (size..=size + size / 8).contains(&data.capacity()))
            .min_by_key(|(_, data)| data.capacity())?;
        let data = self.idle.remove(i);
        self.bytes -= data.capacity();
        Some(data)
    }

    /// Keeps `data`, unless it is too large, in place of the oldest ones:
    /// sizes no longer asked for must not hold the room.
    fn put(&mut self, mut data: Vec<u8>) {
        let capacity = data.capacity();
        if !(1..=SPARE_BYTES).contains(&capacity) {
            return;
        }
        while self.bytes + capacity > SPARE_BYTES || self.idle.len() == SPARE_COUNT {
            self.bytes -= self.idle.remove(0).capacity();
        }
        data.clear();
        self.bytes += capacity;
        self.idle.push(data);
    }
}

thread_local! {
    static RETIRED: RefCell<Vec<Arc<Vec<u8>>>> = const { RefCell::new(Vec::new()) };
    static SPARES: Arc<Mutex<Spares>> = {
        let spares = Arc::new(Mutex::new(Spares::new()));
        let mut workers = WORKER_SPARES.lock().unwrap_or_else(|e| e.into_inner());
        workers.retain(|worker| worker.strong_count() != 0);
        workers.push(Arc::downgrade(&spares));
        spares
    };
}

fn lock_spares(spares: &Mutex<Spares>) -> MutexGuard<'_, Spares> {
    spares.lock().unwrap_or_else(|e| e.into_inner())
}

fn take_spare(size: usize, limit: usize) -> Option<Vec<u8>> {
    let data = SPARES.with(|spares| lock_spares(spares).take(size))?;
    // Never spend an output the cache would refuse for its slack.
    (data.capacity() <= limit).then_some(data)
}

/// Keeps `buffers` for this worker, unless memory was given back since
/// `releases` was read. The count is raised before any worker's buffers are
/// cleared, so these are either seen here to be late or cleared after.
fn keep_spares(releases: u64, buffers: impl Iterator<Item = Vec<u8>>) {
    SPARES.with(|spares| {
        let mut spares = lock_spares(spares);
        if RELEASES.load(Relaxed) == releases {
            buffers.for_each(|data| spares.put(data));
        }
    });
}

// Reserve before locking. At most one full shard can be retired per insert.
fn insert_and_collect(
    bucket: &Mutex<Shard>,
    key: Key,
    decoded: &Arc<Vec<u8>>,
    limit: usize,
    retired: &mut Vec<Arc<Vec<u8>>>,
) {
    debug_assert!(retired.is_empty());
    let _ = retired.try_reserve_exact(MAX_ENTRIES);
    bucket
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(key, decoded.clone(), limit, retired);
}

fn budget_mb(ram: Option<u64>) -> usize {
    match ram {
        Some(48..) => 768,
        Some(24..) => 512,
        Some(15..) => 192,
        _ => 0,
    }
}

/// One shard's bytes.
fn budget() -> usize {
    static BYTES: OnceLock<usize> = OnceLock::new();
    *BYTES.get_or_init(|| {
        let mb = std::env::var("LARP_INFLATE_CACHE_MB")
            .ok()
            .and_then(|s| s.trim().parse::<usize>().ok())
            .unwrap_or_else(|| budget_mb(super::total_ram_gib()))
            .min(2048);
        tracing::info!(mb, "dstorage: decoded zlib working set");
        mb * MIB / SHARDS
    })
}

static CACHE: OnceLock<[Mutex<Shard>; SHARDS]> = OnceLock::new();

/// Gives back the decoded blocks and every worker's spare buffers: a failed
/// allocation, so that its retry can succeed. In-flight copies own their
/// `Arc`s. Each shard is dropped outside its lock, before the next.
#[cold]
pub(super) fn release_decoded() {
    RELEASES.fetch_add(1, Relaxed);
    for worker in WORKER_SPARES.lock().unwrap_or_else(|e| e.into_inner()).iter() {
        if let Some(spares) = worker.upgrade() {
            let old = std::mem::replace(&mut *lock_spares(&spares), Spares::new());
            drop(old);
        }
    }
    if let Some(shards) = CACHE.get() {
        for shard in shards {
            let mut guard = shard.lock().unwrap_or_else(|e| e.into_inner());
            let old = std::mem::take(&mut *guard);
            drop(guard);
            drop(old);
        }
    }
}

fn shard(key: &Key) -> &'static Mutex<Shard> {
    let shards = CACHE.get_or_init(|| std::array::from_fn(|_| Mutex::default()));
    let seed = match key.source {
        Source::File { offset, time, .. } => offset ^ time.wrapping_mul(0x9e37_79b9_7f4a_7c15),
        Source::Memory(bytes) => u64::from_le_bytes(bytes[..8].try_into().unwrap_or_default()),
    };
    &shards[(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 60) as usize]
}

pub(super) enum Lookup {
    Hit(Arc<Vec<u8>>),
    Miss(Miss),
    /// Not a request this serves.
    Direct,
}

/// A request not in the set, which remembers its result once it has one.
pub(super) struct Miss {
    key: Key,
    limit: usize,
}

pub(super) fn lookup(request: &Request, file: Option<&FileId>) -> Lookup {
    lookup_with_limit(request, file, budget())
}

fn lookup_with_limit(request: &Request, file: Option<&FileId>, limit: usize) -> Lookup {
    if request.options != ZLIB && request.options != (ZLIB | MEMORY_SOURCE) {
        return Lookup::Direct;
    }
    let size = request.destination_size;
    if request.source_size == 0
        || request.source.is_null()
        || !(MIN_RECORD_BYTES..=MAX_RECORD_BYTES).contains(&(size as usize))
        || size as usize > limit
    {
        return Lookup::Direct;
    }
    let source = if request.options & MEMORY_SOURCE != 0 {
        // SAFETY: the title's source holds `source_size` bytes until completion.
        let bytes = unsafe { std::slice::from_raw_parts(request.source.cast::<u8>(), request.source_size as usize) };
        Source::Memory(*blake3::hash(bytes).as_bytes())
    } else {
        let Some(file) = file else {
            return Lookup::Direct;
        };
        let (size, time) = file.stamp();
        let mut path = [0u8; 16];
        path.copy_from_slice(&blake3::hash(file.path().as_bytes()).as_bytes()[..16]);
        Source::File {
            path,
            size,
            time,
            offset: request.offset,
            bytes: request.source_size,
        }
    };
    let key = Key { source, size };
    let hit = shard(&key).lock().unwrap_or_else(|e| e.into_inner()).get(&key);
    match hit {
        Some(data) => Lookup::Hit(data),
        None => Lookup::Miss(Miss { key, limit }),
    }
}

impl Miss {
    /// Promotes a verified disk hit with the same key, limit and retirement
    /// as a fresh inflate. A failed copy is just a miss.
    pub(super) fn remember_stored(self, bytes: &[u8]) {
        let size = self.key.size as usize;
        if bytes.len() > size {
            return;
        }
        let mut data = take_spare(size, self.limit).unwrap_or_default();
        if data.try_reserve_exact(size).is_err() {
            return;
        }
        data.extend_from_slice(bytes);
        Self::remember(self.key, self.limit, data);
    }

    /// Inflates into a spare buffer (or a new one) with `decode`, which fills
    /// the `destination_size` bytes it is given and returns how many it wrote,
    /// and remembers the result. No lock is held while decoding. Only a
    /// success is kept, and only the bytes written.
    pub(super) fn serve(
        self,
        decode: impl FnOnce(&mut [u8]) -> Result<usize, HRESULT>,
    ) -> Result<Arc<Vec<u8>>, HRESULT> {
        let size = self.key.size as usize;
        let releases = RELEASES.load(Relaxed);
        let mut data = take_spare(size, self.limit).unwrap_or_default();
        if data.try_reserve_exact(size).is_err() {
            release_decoded();
            data = Vec::new();
            data.try_reserve_exact(size).map_err(|_| E_OUTOFMEMORY)?;
        }
        data.resize(size, 0);
        let written = match decode(&mut data) {
            Ok(n) => n.min(size),
            Err(hr) => {
                keep_spares(releases, std::iter::once(data));
                return Err(hr);
            }
        };
        data.truncate(written);
        Ok(Self::remember(self.key, self.limit, data))
    }

    fn remember(key: Key, limit: usize, data: Vec<u8>) -> Arc<Vec<u8>> {
        let decoded = Arc::new(data);
        RETIRED.with_borrow_mut(|retired| {
            let releases = RELEASES.load(Relaxed);
            insert_and_collect(shard(&key), key, &decoded, limit, retired);
            // A buffer still being copied or written to disk is freed by its
            // last owner instead.
            keep_spares(releases, retired.drain(..).filter_map(Arc::into_inner));
            retired.clear();
        });
        decoded
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cache is process-wide, and a release empties all of it.
    static SERIAL: Mutex<()> = Mutex::new(());

    fn serial() -> MutexGuard<'static, ()> {
        SERIAL.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn memory_request(source: &[u8], size: u32) -> Request {
        Request {
            options: ZLIB | MEMORY_SOURCE,
            destination: std::ptr::null_mut(),
            _page_offset: 0,
            destination_size: size,
            source: source.as_ptr().cast(),
            offset: 0,
            source_size: source.len() as u32,
            intermediate_size: 0,
            tag: 0,
            name: std::ptr::null(),
        }
    }

    fn key(n: u8) -> Key {
        Key { source: Source::Memory([n; 32]), size: 4096 }
    }

    fn decoded(len: usize) -> Arc<Vec<u8>> {
        Arc::new(vec![7; len])
    }

    #[test]
    fn budget_follows_installed_memory() {
        assert_eq!(budget_mb(None), 0);
        assert_eq!(budget_mb(Some(14)), 0);
        assert_eq!(budget_mb(Some(15)), 192);
        assert_eq!(budget_mb(Some(31)), 512);
        assert_eq!(budget_mb(Some(48)), 768);
    }

    #[test]
    fn second_chance_keeps_a_referenced_entry_over_a_cold_one() {
        let mut shard = Shard::default();
        let mut retired = Vec::with_capacity(MAX_ENTRIES);
        shard.insert(key(1), decoded(4096), 8192, &mut retired);
        shard.insert(key(2), decoded(4096), 8192, &mut retired);
        assert!(shard.get(&key(1)).is_some());
        shard.insert(key(3), decoded(4096), 8192, &mut retired);
        assert!(shard.get(&key(2)).is_none());
        assert!(shard.get(&key(1)).is_some() && shard.get(&key(3)).is_some());
        assert_eq!(retired.len(), 1);
        assert_eq!(shard.used, 8192);
        assert_eq!(shard.order.len(), shard.data.len());
    }

    #[test]
    fn an_entry_larger_than_the_budget_or_already_present_is_refused() {
        let mut shard = Shard::default();
        let mut retired = Vec::with_capacity(MAX_ENTRIES);
        shard.insert(key(1), decoded(9000), 8192, &mut retired);
        assert!(shard.data.is_empty());
        shard.insert(key(1), decoded(4096), 8192, &mut retired);
        shard.insert(key(1), decoded(4096), 8192, &mut retired);
        assert_eq!((shard.data.len(), shard.used), (1, 4096));
    }

    #[test]
    fn spares_serve_a_close_size_empty_and_hold_a_bounded_amount() {
        let mut spares = Spares::new();
        spares.put(Vec::with_capacity(64 << 10));
        assert!(spares.take(100 << 10).is_none());
        // More than an eighth of waste: not used.
        assert!(spares.take(40 << 10).is_none());
        let mut taken = spares.take(60 << 10).expect("a close size");
        assert!(taken.is_empty() && taken.capacity() >= 64 << 10);
        taken.push(1);
        assert_eq!(spares.bytes, 0);
        // Too large for a spare.
        spares.put(Vec::with_capacity(SPARE_BYTES + 1));
        assert_eq!(spares.bytes, 0);
        for _ in 0..40 {
            spares.put(Vec::with_capacity(64 << 10));
        }
        assert!(spares.bytes <= SPARE_BYTES && spares.idle.len() == SPARE_BYTES / (64 << 10));
    }

    #[test]
    fn lookup_serves_only_plain_zlib_in_range_and_hits_after_serve() {
        let _serial = serial();
        let source = [1u8, 2, 3, 4];
        let limit = 64 * MIB;
        let mut request = memory_request(&source, 8192);
        request.options = ZLIB | super::super::BCPACK;
        assert!(matches!(lookup_with_limit(&request, None, limit), Lookup::Direct));
        for size in [100, MAX_RECORD_BYTES as u32 + 1] {
            let request = memory_request(&source, size);
            assert!(matches!(lookup_with_limit(&request, None, limit), Lookup::Direct));
        }
        let request = memory_request(&source, 8192);
        assert!(matches!(lookup_with_limit(&request, None, 4096), Lookup::Direct));
        let Lookup::Miss(miss) = lookup_with_limit(&request, None, limit) else { panic!("a miss") };
        let out = miss
            .serve(|out| {
                assert_eq!(out.len(), 8192);
                out[..5].copy_from_slice(&[9; 5]);
                Ok(5)
            })
            .unwrap();
        assert_eq!(&out[..], &[9; 5]);
        let Lookup::Hit(again) = lookup_with_limit(&request, None, limit) else { panic!("a hit") };
        assert!(Arc::ptr_eq(&out, &again));
        // Other source bytes are another key.
        let other = memory_request(&[5, 6, 7], 8192);
        assert!(matches!(lookup_with_limit(&other, None, limit), Lookup::Miss(_)));
    }

    #[test]
    fn a_failed_decode_caches_nothing_and_a_disk_hit_is_promoted() {
        let _serial = serial();
        let source = [11u8, 12, 13];
        let limit = 64 * MIB;
        let request = memory_request(&source, 16384);
        let Lookup::Miss(miss) = lookup_with_limit(&request, None, limit) else { panic!("a miss") };
        assert_eq!(miss.serve(|_| Err(0x8007_000D_u32 as i32)).unwrap_err(), 0x8007_000D_u32 as i32);
        let Lookup::Miss(miss) = lookup_with_limit(&request, None, limit) else { panic!("still a miss") };
        miss.remember_stored(&[3; 100]);
        let Lookup::Hit(hit) = lookup_with_limit(&request, None, limit) else { panic!("promoted") };
        assert_eq!(&hit[..], &[3; 100][..]);
    }

    #[test]
    fn releasing_gives_back_the_set_and_spares_made_before_it() {
        let _serial = serial();
        let source = [21u8, 22, 23, 24];
        let limit = 64 * MIB;
        let request = memory_request(&source, 4096);
        let Lookup::Miss(miss) = lookup_with_limit(&request, None, limit) else { panic!("a miss") };
        miss.serve(|out| {
            out[0] = 1;
            Ok(1)
        })
        .unwrap();
        assert!(matches!(lookup_with_limit(&request, None, limit), Lookup::Hit(_)));
        let before = RELEASES.load(Relaxed);
        release_decoded();
        assert!(RELEASES.load(Relaxed) > before);
        assert!(matches!(lookup_with_limit(&request, None, limit), Lookup::Miss(_)));
        // Buffers retired before a release are freed, not kept.
        keep_spares(before, std::iter::once(Vec::with_capacity(4096)));
        assert!(take_spare(4096, limit).is_none());
    }
}
