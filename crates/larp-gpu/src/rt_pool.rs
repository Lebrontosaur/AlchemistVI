//! Ray-tracing CPU and VRAM savers, ported from LMB's `rt/opt.rs` and `rt.rs`
//! (each on by default, off with `=0`):
//!
//! - `LARP_OPT_RT_PREBUILD_MEMO`: caches `GetRaytracingAccelerationStructurePrebuildInfo`
//!   by the shape of the inputs (no GPU address enters the key, only whether one is set).
//! - `LARP_RT_TRANSIENT_POOL`: power-of-two spares of the call-long UAV buffers the layer
//!   makes for decoded inputs and instance arrays ([`take`]), capped at
//!   [`SPARES_MAX`] buffers and [`SPARES_MAX_BYTES`] bytes in all.
//!
//! A pooled buffer goes back to its spares only when its [`Guard`] drops, and the guard is
//! held by the command list that uses the buffer (`HostList::hold`), which drops it when
//! the list is reset: after the submission ran, or without running. A spare dropped for
//! want of room goes through `crate::host::retire`.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;

fn switch(cell: &'static OnceLock<bool>, name: &str) -> bool {
    *cell.get_or_init(|| larp_core::switch::asked(name).unwrap_or(true))
}

fn memo_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    switch(&ON, "LARP_OPT_RT_PREBUILD_MEMO")
}

fn pool_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    switch(&ON, "LARP_RT_TRANSIENT_POOL")
}

// ---- prebuild memo ----

// Prebuild info depends on shape and address presence. No GPU virtual
// addresses enter this cache, so a BLAS move preserves compatible entries.
fn key_into(
    k: &mut Vec<u64>,
    inputs: &D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS,
    geometries: &[D3D12_RAYTRACING_GEOMETRY_DESC],
) -> bool {
    k.clear();
    if inputs.DescsLayout != D3D12_ELEMENTS_LAYOUT_ARRAY {
        return false;
    }
    let present = |a: u64| u64::from(a != 0);
    let head = (u64::from(inputs.Type.0 as u32) << 32) | u64::from(inputs.Flags.0 as u32);
    if inputs.Type == D3D12_RAYTRACING_ACCELERATION_STRUCTURE_TYPE_TOP_LEVEL {
        // SAFETY: top-level inputs use `InstanceDescs`.
        let instances = unsafe { inputs.Anonymous.InstanceDescs };
        k.extend([head, (u64::from(inputs.NumDescs) << 1) | present(instances)]);
        return true;
    }
    if geometries.len() != inputs.NumDescs as usize {
        return false;
    }
    k.reserve(2 + 4 * geometries.len());
    k.push(head);
    k.push(u64::from(inputs.NumDescs) << 1);
    for g in geometries {
        if g.Type != D3D12_RAYTRACING_GEOMETRY_TYPE_TRIANGLES {
            k.clear();
            return false;
        }
        // SAFETY: checked `Type == TRIANGLES`.
        let t = unsafe { g.Anonymous.Triangles };
        k.push(
            (u64::from(g.Flags.0 as u32) << 32)
                | (present(t.Transform3x4) << 2)
                | (present(t.IndexBuffer) << 1)
                | present(t.VertexBuffer.StartAddress),
        );
        k.push((u64::from(t.IndexFormat.0 as u32) << 32) | u64::from(t.VertexFormat.0 as u32));
        k.push((u64::from(t.IndexCount) << 32) | u64::from(t.VertexCount));
        k.push(t.VertexBuffer.StrideInBytes);
    }
    true
}

#[derive(Default)]
struct Words(u64);

impl Hasher for Words {
    fn write(&mut self, bytes: &[u8]) {
        for c in bytes.chunks(8) {
            let mut w = [0u8; 8];
            w[..c.len()].copy_from_slice(c);
            self.write_u64(u64::from_le_bytes(w));
        }
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }

    fn write_usize(&mut self, n: usize) {
        self.write_u64(n as u64);
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

struct Slot {
    key: Arc<[u64]>,
    answer: [u64; 3],
    asked: bool,
}

/// A CLOCK cache: a full memo evicts the shape not asked for since the hand last passed.
struct Memo {
    index: HashMap<Arc<[u64]>, usize, BuildHasherDefault<Words>>,
    slots: Vec<Slot>,
    hand: usize,
    most: usize,
}

const MEMO_MOST: usize = 1 << 17;

impl Memo {
    fn new(most: usize) -> Memo {
        Memo { index: HashMap::default(), slots: Vec::new(), hand: 0, most: most.max(1) }
    }

    fn get(&mut self, key: &[u64]) -> Option<[u64; 3]> {
        let &i = self.index.get(key)?;
        let slot = &mut self.slots[i];
        slot.asked = true;
        Some(slot.answer)
    }

    /// Whether a shape was evicted to make room.
    fn put(&mut self, key: &[u64], answer: [u64; 3]) -> bool {
        if let Some(&i) = self.index.get(key) {
            self.slots[i].answer = answer;
            return false;
        }
        let key: Arc<[u64]> = Arc::from(key);
        if self.slots.len() < self.most {
            self.index.insert(key.clone(), self.slots.len());
            self.slots.push(Slot { key, answer, asked: false });
            return false;
        }
        while self.slots[self.hand].asked {
            self.slots[self.hand].asked = false;
            self.hand = (self.hand + 1) % self.slots.len();
        }
        let i = self.hand;
        self.hand = (i + 1) % self.slots.len();
        let old = std::mem::replace(&mut self.slots[i], Slot { key: key.clone(), answer, asked: false });
        self.index.remove(&old.key);
        self.index.insert(key, i);
        true
    }
}

static MEMO: Mutex<Option<Memo>> = Mutex::new(None);
/// Answered from the memo, asked of the device, evicted.
static MEMO_COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

thread_local! {
    static KEY: std::cell::RefCell<Vec<u64>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// `(answered from the memo, asked of the device, evicted)` so far.
#[allow(dead_code)]
pub(crate) fn memo_counts() -> [u64; 3] {
    MEMO_COUNTS.each_ref().map(|c| c.load(Ordering::Relaxed))
}

/// The prebuild info of `inputs` (whose geometry descriptions are `geometries`): the memo's
/// if it has the shape, else `ask`'s (the device's), kept for next time. No lock is held
/// over `ask`.
pub(crate) fn prebuild_info(
    inputs: &D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS,
    geometries: &[D3D12_RAYTRACING_GEOMETRY_DESC],
    ask: impl FnOnce() -> D3D12_RAYTRACING_ACCELERATION_STRUCTURE_PREBUILD_INFO,
) -> D3D12_RAYTRACING_ACCELERATION_STRUCTURE_PREBUILD_INFO {
    if !memo_on() {
        return ask();
    }
    let keyed = KEY.with(|k| key_into(&mut k.borrow_mut(), inputs, geometries));
    if !keyed {
        return ask();
    }
    let known = KEY.with(|k| {
        MEMO.lock().unwrap_or_else(|e| e.into_inner()).as_mut().and_then(|m| m.get(&k.borrow()))
    });
    if let Some(w) = known {
        MEMO_COUNTS[0].fetch_add(1, Ordering::Relaxed);
        return D3D12_RAYTRACING_ACCELERATION_STRUCTURE_PREBUILD_INFO {
            ResultDataMaxSizeInBytes: w[0],
            ScratchDataSizeInBytes: w[1],
            UpdateScratchDataSizeInBytes: w[2],
        };
    }
    let info = ask();
    let misses = MEMO_COUNTS[1].fetch_add(1, Ordering::Relaxed) + 1;
    let words = [info.ResultDataMaxSizeInBytes, info.ScratchDataSizeInBytes, info.UpdateScratchDataSizeInBytes];
    let evicted = KEY.with(|k| {
        MEMO.lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_or_insert_with(|| Memo::new(MEMO_MOST))
            .put(&k.borrow(), words)
    });
    if evicted && MEMO_COUNTS[2].fetch_add(1, Ordering::Relaxed) == 0 {
        tracing::info!(
            shapes = MEMO_MOST,
            answered = MEMO_COUNTS[0].load(Ordering::Relaxed),
            asked = misses,
            "RT prebuild memo full; evicting shapes not asked for since the CLOCK hand last passed"
        );
    }
    info
}

// ---- transient pool ----

/// Spares kept, and their bytes (VRAM is tight: the pool stays small).
pub(crate) const SPARES_MAX: usize = 32;
pub(crate) const SPARES_MAX_BYTES: u64 = 64 << 20;
/// Buffers up to this size are rounded to a power of two and pooled; larger ones are exact
/// and freed with their list.
const POOLABLE_MAX: u64 = 8 << 20;

struct Spare {
    resource: ID3D12Resource,
    gpu: u64,
    cap: u64,
    state: D3D12_RESOURCE_STATES,
}
// SAFETY: D3D12 resources are free-threaded, and a spare is idle (its list was reset).
unsafe impl Send for Spare {}

static SPARES: Mutex<(Vec<Spare>, u64)> = Mutex::new((Vec::new(), 0));
/// Buffers reused from the spares, made, and given back.
static POOL_COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// `(reused, made, given back)` so far.
#[allow(dead_code)]
pub(crate) fn pool_counts() -> [u64; 3] {
    POOL_COUNTS.each_ref().map(|c| c.load(Ordering::Relaxed))
}

/// A pooled buffer as the recorder uses it.
pub(crate) struct Taken {
    pub(crate) resource: ID3D12Resource,
    /// The state the buffer is in as of the commands recorded so far (kept for the pool by
    /// [`Taken::set_state`]); a new buffer is in unordered access.
    pub(crate) state: Arc<AtomicI32>,
}

impl Taken {
    pub(crate) fn state(&self) -> D3D12_RESOURCE_STATES {
        D3D12_RESOURCE_STATES(self.state.load(Ordering::Relaxed))
    }

    pub(crate) fn set_state(&self, s: D3D12_RESOURCE_STATES) {
        self.state.store(s.0, Ordering::Relaxed);
    }
}

/// Gives the buffer back to the spares when dropped. Hold it on the list that records the
/// buffer's use (`HostList::hold`); never drop it while a submission may still use the buffer.
pub(crate) struct Guard {
    resource: Option<ID3D12Resource>,
    gpu: u64,
    cap: u64,
    state: Arc<AtomicI32>,
    poolable: bool,
}
// SAFETY: D3D12 resources are free-threaded; `Drop` runs on list reset, after the GPU is done
// with the buffer (or it never ran).
unsafe impl Send for Guard {}

impl Drop for Guard {
    fn drop(&mut self) {
        let Some(resource) = self.resource.take() else { return };
        if !self.poolable {
            return;
        }
        let state = D3D12_RESOURCE_STATES(self.state.load(Ordering::Relaxed));
        let excess = {
            let mut g = SPARES.lock().unwrap_or_else(|e| e.into_inner());
            if g.0.len() < SPARES_MAX && g.1.saturating_add(self.cap) <= SPARES_MAX_BYTES {
                g.1 += self.cap;
                g.0.push(Spare { resource, gpu: self.gpu, cap: self.cap, state });
                POOL_COUNTS[2].fetch_add(1, Ordering::Relaxed);
                None
            } else {
                Some(resource)
            }
        };
        if let Some(r) = excess {
            // A buffer the card may still have in a submission is retired, not dropped.
            crate::host::retire(r);
        }
    }
}

/// A buffer of at least `size` bytes in unordered access (or, when reused, in the state it was
/// left in: see [`Taken::state`]), from the spares or made by `make` (given the size to
/// make). With the pool off, an exact buffer that is never pooled.
pub(crate) fn take(
    size: u64,
    make: impl FnOnce(u64) -> Option<ID3D12Resource>,
) -> Option<(Taken, Guard)> {
    let need = size.max(256).next_multiple_of(256);
    let fresh = |resource: ID3D12Resource, cap: u64, poolable: bool| {
        // SAFETY: a live buffer.
        let gpu = unsafe { resource.GetGPUVirtualAddress() };
        let state = Arc::new(AtomicI32::new(D3D12_RESOURCE_STATE_UNORDERED_ACCESS.0));
        (
            Taken { resource: resource.clone(), state: state.clone() },
            Guard { resource: Some(resource), gpu, cap, state, poolable },
        )
    };
    if !pool_on() {
        return make(need).map(|r| fresh(r, need, false));
    }
    let max_cap = need.saturating_mul(4).max(256 << 10);
    let reused = {
        let mut g = SPARES.lock().unwrap_or_else(|e| e.into_inner());
        let idx = g
            .0
            .iter()
            .enumerate()
            .filter(|(_, s)| s.cap >= need && s.cap <= max_cap)
            .min_by_key(|(_, s)| s.cap)
            .map(|(i, _)| i);
        idx.map(|i| {
            let s = g.0.swap_remove(i);
            g.1 = g.1.saturating_sub(s.cap);
            s
        })
    };
    if let Some(s) = reused {
        POOL_COUNTS[0].fetch_add(1, Ordering::Relaxed);
        let state = Arc::new(AtomicI32::new(s.state.0));
        return Some((
            Taken { resource: s.resource.clone(), state: state.clone() },
            Guard { resource: Some(s.resource), gpu: s.gpu, cap: s.cap, state, poolable: true },
        ));
    }
    let poolable = need <= POOLABLE_MAX;
    let cap = if poolable { need.next_power_of_two().max(64 << 10) } else { need };
    let r = make(cap)?;
    POOL_COUNTS[1].fetch_add(1, Ordering::Relaxed);
    Some(fresh(r, cap, poolable))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn triangles(vb: u64, ib: u64, tf: u64, vertices: u32, indices: u32) -> D3D12_RAYTRACING_GEOMETRY_DESC {
        D3D12_RAYTRACING_GEOMETRY_DESC {
            Type: D3D12_RAYTRACING_GEOMETRY_TYPE_TRIANGLES,
            Flags: D3D12_RAYTRACING_GEOMETRY_FLAG_OPAQUE,
            Anonymous: D3D12_RAYTRACING_GEOMETRY_DESC_0 {
                Triangles: D3D12_RAYTRACING_GEOMETRY_TRIANGLES_DESC {
                    Transform3x4: tf,
                    IndexFormat: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R16_UINT,
                    VertexFormat: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R32G32B32_FLOAT,
                    IndexCount: indices,
                    VertexCount: vertices,
                    IndexBuffer: ib,
                    VertexBuffer: D3D12_GPU_VIRTUAL_ADDRESS_AND_STRIDE { StartAddress: vb, StrideInBytes: 12 },
                },
            },
        }
    }

    fn bottom(g: &[D3D12_RAYTRACING_GEOMETRY_DESC], flags: i32) -> D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS {
        D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS {
            Type: D3D12_RAYTRACING_ACCELERATION_STRUCTURE_TYPE_BOTTOM_LEVEL,
            Flags: D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAGS(flags),
            NumDescs: g.len() as u32,
            DescsLayout: D3D12_ELEMENTS_LAYOUT_ARRAY,
            Anonymous: D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS_0 { pGeometryDescs: g.as_ptr() },
        }
    }

    #[test]
    fn prebuild_memo_key_ignores_nonzero_addresses_and_respects_shape() {
        let mut ka = Vec::new();
        let mut kb = Vec::new();
        let mut kc = Vec::new();
        let a = [triangles(0x1000, 0x2000, 0, 30, 90)];
        let b = [triangles(0x9000_0000, 0x7000, 0, 30, 90)];
        let c = [triangles(0x1000, 0, 0, 30, 90)];
        assert!(key_into(&mut ka, &bottom(&a, 2), &a));
        assert!(key_into(&mut kb, &bottom(&b, 2), &b));
        assert!(key_into(&mut kc, &bottom(&c, 2), &c));
        assert_eq!(ka, kb);
        assert_ne!(ka, kc);
    }

    #[test]
    fn prebuild_memo_evicts_unasked_shapes_first_and_keeps_its_index_whole() {
        let mut m = Memo::new(3);
        assert!(!m.put(&[1], [10, 11, 12]));
        assert!(!m.put(&[2], [20, 21, 22]));
        assert!(!m.put(&[3], [30, 31, 32]));
        assert!(!m.put(&[2], [25, 26, 27]));
        assert_eq!(m.get(&[2]), Some([25, 26, 27]));
        assert_eq!(m.get(&[1]), Some([10, 11, 12]));
        assert!(m.put(&[4], [40, 41, 42]));
        assert_eq!(m.get(&[3]), None);
        assert_eq!(m.get(&[1]), Some([10, 11, 12]));
        assert_eq!(m.get(&[2]), Some([25, 26, 27]));
        assert_eq!(m.get(&[4]), Some([40, 41, 42]));
        for n in 5..200u64 {
            m.put(&[n, n], [n; 3]);
            assert_eq!(m.get(&[n, n]), Some([n; 3]));
            assert_eq!(m.slots.len(), 3);
            assert_eq!(m.index.len(), 3);
            for (i, slot) in m.slots.iter().enumerate() {
                assert_eq!(m.index.get(&slot.key[..]), Some(&i));
            }
        }
        assert_eq!(MEMO_MOST, 131_072);
    }

    #[test]
    fn prebuild_info_asks_the_device_once_per_shape() {
        let g = [triangles(0x1000, 0x2000, 0, 7, 21)];
        let mut asks = 0;
        let mut ask = || {
            asks += 1;
            D3D12_RAYTRACING_ACCELERATION_STRUCTURE_PREBUILD_INFO {
                ResultDataMaxSizeInBytes: 4096,
                ScratchDataSizeInBytes: 512,
                UpdateScratchDataSizeInBytes: 256,
            }
        };
        let first = prebuild_info(&bottom(&g, 0x1234), &g, &mut ask);
        let moved = [triangles(0x8000, 0x9000, 0, 7, 21)];
        let second = prebuild_info(&bottom(&moved, 0x1234), &moved, &mut ask);
        assert_eq!(first.ResultDataMaxSizeInBytes, second.ResultDataMaxSizeInBytes);
        assert_eq!(first.ScratchDataSizeInBytes, 512);
        assert_eq!(second.UpdateScratchDataSizeInBytes, 256);
        assert_eq!(asks, 1);
    }

    #[test]
    fn spare_caps_are_what_the_vram_budget_allows() {
        assert_eq!(SPARES_MAX, 32);
        assert_eq!(SPARES_MAX_BYTES, 64 << 20);
        assert!(POOLABLE_MAX.is_power_of_two());
    }
}
