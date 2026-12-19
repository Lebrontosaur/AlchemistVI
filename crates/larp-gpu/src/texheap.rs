//! Host textures for the textures the title places, cut from heaps that
//! stay.
//!
//! A committed texture is an allocation of the graphics kernel's on
//! Microsoft's runtime, and the title places textures by the thousand a
//! second while it streams: a capture of a drive had 171,774 of them in
//! 150 s at 0.31 ms each on the title's render thread, 72% of the time of
//! its long frames. A texture placed in a heap that
//! is there already asks the kernel for nothing.
//!
//! The heaps and their pieces are D3D12 Memory Allocator's (`d3d12ma/`,
//! built by `build.rs`), behind the functions here: heaps of [`BLOCK`]
//! bytes in two pools of the layer's, by what they may hold
//! (`d3d12ma/shim.cpp` has why the pools are the layer's and their heaps of
//! one size), and a piece taken back when the host destroys the texture
//! placed in it (the piece is the texture's private data).
//!
//! Whether a heap may be made for a texture is the budget's word
//! (`crate::cardmem::may_grow`): while the card's use with one more heap is
//! at or under the target, it may; from there a texture takes free space of
//! the heaps there are, which `crate::mips` holds free by dropping kept
//! textures: of its own pool's, then of any other that may hold it. A
//! texture that finds no room there has a heap made all the same, counted
//! (it is one the title shows): one of [`SMALL_HEAP`] where that holds it.
//! Past the card's limit it is put in the PC's memory instead
//! (`crate::cardmem::may_put_aside`). A texture larger than a heap has a
//! heap of its own, counted.
//!
//! No heap goes back to the driver when its last texture goes. A heap given
//! back that moment was followed, seconds later, by a read of the title's
//! inside the range given back and a device removal; the title on the
//! console cuts its textures from ranges it owns, where a late read of a
//! texture gone finds old data and never faults. Once a frame the empty
//! heaps of all the pools are held under one ceiling in bytes, which
//! `crate::cardmem` sets by the card's room (`crate::cardmem::spare_bytes`),
//! and those past it go back at once, the one empty the longest first
//! ([`keep_empty`]). Kept heaps are counted with the budget's line.
//!
//! A texture that takes 128 KiB or less at the default 64 KiB is placed
//! on 4 KiB instead where the host allows it and it then takes less
//! (`d3d12ma/shim.cpp` `on_4k`): the title streams tens of thousands of
//! textures smaller than 64 KiB, and at the default each takes that. They
//! have heaps of their own, so that their coming and going leaves the
//! larger textures' heaps whole spaces.
//! Counted with the budget's line (`crate::cardmem`).
//!
//! The layer lets a texture go only once the submissions that name
//! it have finished, so a piece is not taken again while the card may use
//! it. A piece holds what the texture before it held: the levels a
//! placement shows are uploaded before they are read
//! (`crate::texevents`).

use std::ffi::c_void;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use windows::Win32::Graphics::Direct3D12::{D3D12_RESOURCE_DESC, D3D12_RESOURCE_STATES, ID3D12Resource};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, IDXGIAdapter, IDXGIFactory4};
use windows::core::{HRESULT, Interface};

unsafe extern "C" {
    fn larp_d3d12ma_create(
        device: *mut c_void,
        adapter: *mut c_void,
        block: u64,
        non_target_priority: i32,
        heaps: *mut *mut c_void,
    ) -> HRESULT;
    fn larp_d3d12ma_texture(
        heaps: *mut c_void,
        device: *mut c_void,
        desc: *const D3D12_RESOURCE_DESC,
        state: i32,
        grow: i32,
        texture: *mut *mut c_void,
        bytes: *mut u64,
        how: *mut u32,
        saved: *mut u64,
    ) -> HRESULT;
    fn larp_d3d12ma_bytes(heaps: *mut c_void, all: *mut u64, taken: *mut u64);
    fn larp_d3d12ma_blocks(heaps: *mut c_void, count: *mut u64, bytes: *mut u64, spare: *mut u64);
    // LarpCity PR #5691: heap compaction.
    fn larp_d3d12ma_where(heaps: *mut c_void, texture: *mut c_void, heap: *mut u64, taken: *mut u64, size: *mut u64);
    fn larp_d3d12ma_sparse(heaps: *mut c_void, most: u64, sparse: *mut u64, cap: u64, count: *mut u64, free: *mut u64);
    fn larp_d3d12ma_relocate(
        heaps: *mut c_void,
        device: *mut c_void,
        old: *mut c_void,
        state: i32,
        texture: *mut *mut c_void,
        bytes: *mut u64,
    ) -> HRESULT;
    fn larp_d3d12ma_move(
        heaps: *mut c_void,
        device: *mut c_void,
        old: *mut c_void,
        state: i32,
        to: i32,
        texture: *mut *mut c_void,
        bytes: *mut u64,
    ) -> HRESULT;
    fn larp_d3d12ma_has_aside(heaps: *mut c_void) -> i32;
    fn larp_d3d12ma_aside_bytes(heaps: *mut c_void, all: *mut u64, taken: *mut u64);
    fn larp_d3d12ma_empty_bytes(heaps: *mut c_void) -> u64;
    fn larp_d3d12ma_oldest_empty_ms(heaps: *mut c_void) -> u64;
    fn larp_d3d12ma_keep_empty(heaps: *mut c_void, max_bytes: u64);
    fn larp_d3d12ma_set_keep_empty(heaps: *mut c_void, keep: i32);
    fn larp_d3d12ma_piece(
        heaps: *mut c_void,
        size: u64,
        alignment: u64,
        target: i32,
        small: i32,
        grow: i32,
        piece: *mut *mut c_void,
        heap: *mut *mut c_void,
        offset: *mut u64,
        how: *mut u32,
    ) -> HRESULT;
    fn larp_d3d12ma_attach(piece: *mut c_void, texture: *mut c_void) -> HRESULT;
    fn larp_d3d12ma_let_go(piece: *mut c_void);
}

/// The size of a heap of the pools' on a card of 10 GiB or more: textures of
/// up to this are cut from such heaps (the allocator's own default size for
/// its heaps).
pub(crate) const BLOCK: u64 = 64 << 20;
const BLOCK_SMALL_CARD: u64 = 4 << 20;
/// The size of a heap made for a texture that finds no room while no whole
/// heap may be made (`d3d12ma/shim.cpp` `SMALL_HEAP`; none is where
/// [`block_bytes`] is no larger).
const SMALL_HEAP: u64 = 16 << 20;
const BLOCK_LOW_VRAM: u64 = 32 << 20;

/// `LARP_TEX_BLOCK_MB` (#2073): pool heap size in MB (`8..=256`), or `auto`
/// (`32 MiB` when the card's budget is `<= 8 GiB`, else `64 MiB`).
fn block_for(asked: Option<&str>, budget: Option<u64>) -> u64 {
    match asked.map(str::trim) {
        Some(a) if a.eq_ignore_ascii_case("auto") => {
            if budget.is_some_and(|b| b != 0 && b <= 8 << 30) { BLOCK_LOW_VRAM } else { BLOCK }
        }
        Some(a) => match a.parse::<u64>() {
            Ok(mb) if (8..=256).contains(&mb) => mb << 20,
            _ => BLOCK,
        },
        None => BLOCK,
    }
}

#[cfg(test)]
mod block_tests {
    use super::{BLOCK, BLOCK_LOW_VRAM, block_for};

    #[test]
    fn the_heap_size_is_the_default_unless_asked() {
        assert_eq!(block_for(None, Some(6 << 30)), BLOCK);
        assert_eq!(block_for(Some("auto"), Some(8 << 30)), BLOCK_LOW_VRAM);
        assert_eq!(block_for(Some(" AUTO "), Some(6 << 30)), BLOCK_LOW_VRAM);
        assert_eq!(block_for(Some("auto"), Some((8 << 30) + 1)), BLOCK);
        assert_eq!(block_for(Some("auto"), Some(0)), BLOCK);
        assert_eq!(block_for(Some("auto"), None), BLOCK);
        assert_eq!(block_for(Some("16"), Some(16 << 30)), 16 << 20);
        assert_eq!(block_for(Some("8"), None), 8 << 20);
        assert_eq!(block_for(Some("256"), None), 256 << 20);
        for bad in ["4", "257", "0", "", "lots", "-32"] {
            assert_eq!(block_for(Some(bad), Some(6 << 30)), BLOCK, "{bad:?}");
        }
    }

    #[test]
    #[ignore = "requires native Windows D3D12 hardware adapter (verifies 64 KiB heap alignment on Intel Arc)"]
    fn d3d12ma_pools_avoid_4mb_msaa_heap_rounding_on_non_msaa_textures() {
        use super::{larp_d3d12ma_bytes, larp_d3d12ma_create, larp_d3d12ma_texture};
        use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
        use windows::Win32::Graphics::Direct3D12::{
            D3D12CreateDevice, D3D12_RESOURCE_DESC, D3D12_RESOURCE_DIMENSION_TEXTURE2D, D3D12_RESOURCE_FLAG_NONE,
            D3D12_RESOURCE_STATE_COPY_DEST, D3D12_TEXTURE_LAYOUT_UNKNOWN, ID3D12Device, ID3D12Resource,
        };
        use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT, DXGI_SAMPLE_DESC};
        use windows::Win32::Graphics::Dxgi::{
            CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, DXGI_MEMORY_SEGMENT_GROUP_LOCAL,
            DXGI_QUERY_VIDEO_MEMORY_INFO, IDXGIAdapter, IDXGIAdapter3, IDXGIFactory4,
        };
        use windows::core::Interface;

        let qvram = |adp: &IDXGIAdapter3| -> u64 {
            let mut info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
            unsafe { adp.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut info).unwrap() };
            info.CurrentUsage
        };

        unsafe {
            let mut dev: Option<ID3D12Device> = None;
            D3D12CreateDevice(None, D3D_FEATURE_LEVEL_12_0, &mut dev).unwrap();
            let dev = dev.unwrap();
            let fac: IDXGIFactory4 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
            let adp: IDXGIAdapter3 = fac.EnumAdapterByLuid(dev.GetAdapterLuid()).unwrap();
            let adp0: IDXGIAdapter = adp.cast().unwrap();

            let b0 = qvram(&adp);
            let mut heaps = std::ptr::null_mut();
            larp_d3d12ma_create(dev.as_raw(), adp0.as_raw(), 4 << 20, 0, &mut heaps).ok().unwrap();
            let mut ts: Vec<ID3D12Resource> = Vec::new();
            let mut own_bytes = 0u64;
            for &(w, h, mips, n) in &[(1024u64, 1024u32, 11u16, 100usize), (2048, 2048, 12, 30), (64, 64, 1, 1000)] {
                let td = D3D12_RESOURCE_DESC {
                    Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                    Alignment: 0,
                    Width: w,
                    Height: h,
                    DepthOrArraySize: 1,
                    MipLevels: mips,
                    Format: DXGI_FORMAT(98), // BC7_UNORM
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
                    Flags: D3D12_RESOURCE_FLAG_NONE,
                };
                for _ in 0..n {
                    let mut t = std::ptr::null_mut();
                    let (mut by, mut hw, mut sv) = (0u64, 0u32, 0u64);
                    larp_d3d12ma_texture(
                        heaps,
                        dev.as_raw(),
                        &td,
                        D3D12_RESOURCE_STATE_COPY_DEST.0,
                        1,
                        &mut t,
                        &mut by,
                        &mut hw,
                        &mut sv,
                    )
                    .ok()
                    .unwrap();
                    if hw & 3 == 2 {
                        own_bytes += by;
                    }
                    ts.push(ID3D12Resource::from_raw(t));
                }
            }
            let (mut all, mut taken) = (0u64, 0u64);
            larp_d3d12ma_bytes(heaps, &mut all, &mut taken);
            let tracked = all + own_bytes;
            let dx = qvram(&adp).saturating_sub(b0);
            let uncounted_mib = (dx as i64 - tracked as i64) as f64 / 1048576.0;
            eprintln!(
                "[TEXHEAP FIX] {} texs | d3d12ma_all={:.2} MiB + committed={:.2} MiB = {:.2} MiB | dxgi=+{:.2} MiB | UNCOUNTED={:+.2} MiB",
                ts.len(),
                all as f64 / 1048576.0,
                own_bytes as f64 / 1048576.0,
                tracked as f64 / 1048576.0,
                dx as f64 / 1048576.0,
                uncounted_mib
            );
            assert!(
                uncounted_mib.abs() <= 2.0,
                "expected <=2 MiB uncounted VRAM overhead, got {uncounted_mib:+.2} MiB"
            );
            drop(ts);
            let (mut all2, mut taken2) = (0u64, 0u64);
            larp_d3d12ma_bytes(heaps, &mut all2, &mut taken2);
            let dx2 = qvram(&adp).saturating_sub(b0);
            eprintln!(
                "[TEXHEAP FIX after drop] d3d12ma_all={:.2} MiB | dxgi=+{:.2} MiB (extra={:+.2} MiB)",
                all2 as f64 / 1048576.0,
                dx2 as f64 / 1048576.0,
                (dx2 as i64 - all2 as i64) as f64 / 1048576.0
            );
            assert!(
                ((dx2 as i64 - all2 as i64).abs() as f64) <= 2.0 * 1048576.0,
                "expected 2 MiB 4K spare block not rounded up to 4 MiB"
            );
        }
    }
}

static BLOCK_USED: OnceLock<u64> = OnceLock::new();

pub(crate) fn block_bytes() -> u64 {
    *BLOCK_USED.get().unwrap_or(&BLOCK)
}

/// The allocator and its pools (the shim's `Heaps`), kept for the run.
struct Allocator(*mut c_void);
// SAFETY: D3D12 Memory Allocator's allocator is made for use from any
// thread (its own locks).
unsafe impl Send for Allocator {}
// SAFETY: as above.
unsafe impl Sync for Allocator {}

static ALLOCATOR: OnceLock<Option<Allocator>> = OnceLock::new();

/// The most bytes of empty heaps a look found since the last line
/// ([`empty_bytes`], [`empty_since_line`]).
static EMPTY_MOST: AtomicU64 = AtomicU64::new(0);
/// The ceiling last said to [`keep_empty`].
static EMPTY_CEILING: AtomicU64 = AtomicU64::new(0);

fn allocator(host: &crate::host::Host) -> Option<&'static Allocator> {
    ALLOCATOR
        .get_or_init(|| {
            let block = *BLOCK_USED.get_or_init(|| match std::env::var("LARP_TEX_BLOCK_MB") {
                Ok(asked) => block_for(Some(&asked), crate::cardmem::figures().map(|f| f.budget)),
                Err(_) if crate::cardmem::small_card() => BLOCK_SMALL_CARD,
                Err(_) => BLOCK,
            });
            let non_target_priority = if crate::residency::enabled() {
                crate::residency::Priority::Low.raw().0
            } else {
                0
            };
            // SAFETY: plain queries and object creation; the allocator
            // holds the device and the adapter it is given.
            let made = unsafe {
                (|| -> windows::core::Result<Allocator> {
                    let adapter: IDXGIAdapter = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0))?
                        .EnumAdapterByLuid(host.device.GetAdapterLuid())?;
                    let mut allocator = std::ptr::null_mut();
                    larp_d3d12ma_create(
                        host.device.as_raw(),
                        adapter.as_raw(),
                        block,
                        non_target_priority,
                        &mut allocator,
                    )
                    .ok()?;
                    // Empty heaps are kept, and given back by the layer's ceiling, on an Intel
                    // adapter only; other hosts' pools give them back as the allocator does upstream.
                    larp_d3d12ma_set_keep_empty(allocator, i32::from(crate::host::is_intel_vendor()));
                    if larp_d3d12ma_has_aside(allocator) == 0 {
                        tracing::info!(
                            "placed textures: measured: this driver puts no texture in the PC's memory alone; none is put \
                             aside when the card is full (under Wine that takes a vkd3d-proton with our change)"
                        );
                    } else {
                        tracing::info!("placed textures: measured: textures put aside are in the PC's memory and not on the card");
                    }
                    Ok(Allocator(allocator))
                })()
            };
            match made {
                Ok(allocator) => {
                    tracing::info!(
                        "placed textures: host textures cut from D3D12 Memory Allocator's heaps of {} MB in the \
                         layer's pools, a heap made while the card's budget allows",
                        block >> 20
                    );
                    Some(allocator)
                }
                Err(e) => {
                    tracing::error!(error = %e, "placed textures: no allocator for their host textures: none is made");
                    None
                }
            }
        })
        .as_ref()
}

/// A host texture of `desc` (the host's layout) in `state`, placed in a
/// piece of a heap of the allocator's (module comment: whether one may be
/// made for it). `None`, said once, if the allocator or the host refuses
/// it.
#[track_caller]
pub(crate) fn texture(
    host: &crate::host::Host,
    desc: *const D3D12_RESOURCE_DESC,
    state: D3D12_RESOURCE_STATES,
) -> Option<ID3D12Resource> {
    let allocator = allocator(host)?;
    let mut texture = std::ptr::null_mut();
    let (mut bytes, mut how, mut saved) = (0u64, 0u32, 0u64);
    // SAFETY: `desc` is a whole description the caller holds.
    let sampled_only = unsafe { (*desc).Flags.0 == 0 };
    // 1: a heap may be made on the card; 2: what finds no room there is put
    // aside, in the PC's memory; 3: that, where no small heap holds it.
    let grow = if crate::cardmem::may_grow(block_bytes()) {
        1
    } else if sampled_only && crate::cardmem::may_put_aside(block_bytes()) {
        if crate::cardmem::may_put_aside(SMALL_HEAP) { 2 } else { 3 }
    } else {
        0
    };
    // SAFETY: the allocator and the device are live; `desc` is a whole
    // description the caller holds; the out pointers are ours.
    let made = unsafe {
        larp_d3d12ma_texture(
            allocator.0,
            host.device.as_raw(),
            desc,
            state.0,
            grow,
            &mut texture,
            &mut bytes,
            &mut how,
            &mut saved,
        )
    };
    if made.is_err() || texture.is_null() {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| {
            tracing::error!(
                error = %windows::core::Error::from(made),
                bytes,
                "placed textures: a host texture could not be placed in a heap: none is made (said once)"
            );
        });
        return None;
    }
    match how & 3 {
        1 => crate::cardmem::add(crate::cardmem::PAST_TARGET, 1),
        2 => crate::cardmem::add(crate::cardmem::OWN_HEAP, 1),
        _ => {}
    }
    count_room_found(how, bytes);
    crate::cardmem::add(crate::cardmem::PLACED, 1);
    if how & 4 != 0 {
        crate::cardmem::add(crate::cardmem::PLACED_SMALL, 1);
        crate::cardmem::add(crate::cardmem::PLACED_SMALL_SAVED, saved);
    }
    if how & 8 != 0 {
        crate::cardmem::add(crate::cardmem::PUT_ASIDE, 1);
        crate::cardmem::add(crate::cardmem::PUT_ASIDE_BYTES, bytes);
    }
    crate::made::at("texture placed in a heap", bytes);
    // SAFETY: a reference the call gave us.
    let res = unsafe { ID3D12Resource::from_raw(texture) };
    if how & 3 == 2 {
        let place = if how & 8 != 0 { crate::hostmem::Place::Pc } else { crate::hostmem::Place::Card };
        crate::hostmem::committed_sized(crate::hostmem::Pool::Streamed, place, &res, bytes);
        // SAFETY: `desc` is a valid D3D12_RESOURCE_DESC pointer provided by the caller.
        if unsafe { (*desc).Flags.0 & 3 == 0 } {
            crate::residency::set_resource(&host.device, &res, crate::residency::Priority::Low);
        }
    }
    Some(res)
}

/// Whether the title's texture objects that would be committed are placed
/// in the pools' heaps instead ([`title_piece`]): `LARP_TITLE_TEXTURES_IN_HEAPS`
/// (opt-in, [`larp_core::switch::on`]), and only under Wine, where
/// vkd3d-proton frees a committed texture's chunk with its last texture
/// (#1181). On native Windows the switch is ignored: committed, as before.
pub(crate) fn title_textures_in_heaps() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let asked = larp_core::switch::on("LARP_TITLE_TEXTURES_IN_HEAPS");
        let on = asked && crate::host::on_wine();
        if asked {
            tracing::info!(
                on,
                wine = crate::host::on_wine(),
                "title textures: texture objects (not targets) placed in the layer's heaps that stay, not \
                 committed (LARP_TITLE_TEXTURES_IN_HEAPS; under Wine only)"
            );
        }
        on
    })
}

/// A piece of a heap of the pools for a title's texture object, which the
/// caller places in it (`crate::resource` `host_texture`, with the
/// enhanced-barrier layout, clear value and castable formats the title's
/// texture has) and then gives the piece to ([`Piece::attach`]).
///
/// A committed texture's memory is its own, and vkd3d-proton cuts the small
/// ones from chunks of 16 MiB that it frees with their last texture: both go
/// back to the driver when the title releases the texture, and the title
/// reads some of them later (#1181: point-light shadow maps in a chunk, read
/// 51 s after it was freed; a 2048x2048 texture read 8 to 11 s after). A
/// piece of a heap here goes back to the allocator instead, and the heap
/// stays while any other texture has a piece of it (and D3D12 Memory
/// Allocator may keep one empty heap a pool for a while, by its own rule),
/// so such a read mostly finds memory. Nothing is held past what the allocator holds
/// already: a heap that empties goes back by the allocator's own rule.
pub(crate) struct Piece {
    piece: *mut c_void,
    heap: windows::Win32::Graphics::Direct3D12::ID3D12Heap,
    offset: u64,
}

impl Piece {
    pub(crate) fn heap(&self) -> &windows::Win32::Graphics::Direct3D12::ID3D12Heap {
        &self.heap
    }

    pub(crate) fn offset(&self) -> u64 {
        self.offset
    }

    /// `texture`, placed in the piece, holds it until the host destroys it.
    /// `false` where it cannot be made to: the caller lets the texture go.
    pub(crate) fn attach(mut self, texture: &ID3D12Resource) -> bool {
        let piece = std::mem::replace(&mut self.piece, std::ptr::null_mut());
        // SAFETY: a piece of ours and a live texture; the call takes our
        // reference on the piece.
        unsafe { larp_d3d12ma_attach(piece, texture.as_raw()) }.is_ok()
    }
}

impl Drop for Piece {
    fn drop(&mut self) {
        if !self.piece.is_null() {
            // SAFETY: a piece of ours no texture took.
            unsafe { larp_d3d12ma_let_go(self.piece) };
        }
    }
}

/// Counts a texture of `bytes` that took the free space of another pool
/// than its own, or a small heap made for it (`how` of the shim's).
fn count_room_found(how: u32, bytes: u64) {
    if how & 16 != 0 {
        crate::cardmem::add(crate::cardmem::ELSEWHERE, 1);
        crate::cardmem::add(crate::cardmem::ELSEWHERE_BYTES, bytes);
    }
    if how & 32 != 0 {
        crate::cardmem::add(crate::cardmem::SMALL_HEAPS, 1);
    }
}

/// A piece for a texture of `desc` (castable to `casts`), where it fits a
/// heap (larger ones stay committed). A small texture that is no target is
/// put on 4 KiB where the host allows that and it then takes less: `desc`
/// then names that alignment, as the placed texture's description must.
pub(crate) fn title_piece(
    host: &crate::host::Host,
    desc: &mut windows::Win32::Graphics::Direct3D12::D3D12_RESOURCE_DESC1,
    casts: &[u32],
) -> Option<Piece> {
    if !title_textures_in_heaps() {
        return None;
    }
    let allocator = allocator(host)?;
    let (size, alignment) = if casts.is_empty() {
        // SAFETY: a plain query on a live device.
        let info = unsafe { host.device.GetResourceAllocationInfo(0, &[plain_desc(desc)]) };
        (info.SizeInBytes, info.Alignment)
    } else {
        crate::poolheap::castable_info(host, &plain_desc(desc), casts)?
    };
    piece_for(
        allocator,
        &host.device,
        desc,
        size,
        alignment,
        casts.is_empty(),
        crate::cardmem::may_grow(block_bytes()),
    )
}

/// The plain description of `d` (no sampler feedback region), for the size queries.
fn plain_desc(d: &windows::Win32::Graphics::Direct3D12::D3D12_RESOURCE_DESC1) -> D3D12_RESOURCE_DESC {
    D3D12_RESOURCE_DESC {
        Dimension: d.Dimension,
        Alignment: d.Alignment,
        Width: d.Width,
        Height: d.Height,
        DepthOrArraySize: d.DepthOrArraySize,
        MipLevels: d.MipLevels,
        Format: d.Format,
        SampleDesc: d.SampleDesc,
        Layout: d.Layout,
        Flags: d.Flags,
    }
}

/// Whether a texture of `size` on `alignment` (as the device answered) can
/// be a piece of a heap of `block` bytes, the pools' heap size this run
/// ([`block_bytes`]); larger ones stay committed.
fn fits_a_heap(size: u64, alignment: u64, block: u64) -> bool {
    size != u64::MAX && alignment != 0 && size <= block
}

/// [`title_piece`] past the switch and the size query: a piece of
/// `allocator`'s heaps of `size` on `alignment` (what `device` answered for
/// `desc`, with its castable formats where it has any: `uncast` without), a
/// heap made for it if `grow`.
fn piece_for(
    allocator: &Allocator,
    device: &windows::Win32::Graphics::Direct3D12::ID3D12Device,
    desc: &mut windows::Win32::Graphics::Direct3D12::D3D12_RESOURCE_DESC1,
    mut size: u64,
    mut alignment: u64,
    uncast: bool,
    grow: bool,
) -> Option<Piece> {
    use windows::Win32::Graphics::Direct3D12::{
        D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL, D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
        D3D12_SMALL_RESOURCE_PLACEMENT_ALIGNMENT, D3D12_TEXTURE_LAYOUT_UNKNOWN, ID3D12Heap,
    };
    if !fits_a_heap(size, alignment, block_bytes()) {
        return None;
    }
    let target =
        (desc.Flags & (D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET | D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL)).0 != 0;
    // Render and depth targets stay committed: a placed target needs a
    // discard or clear before its first use and the residency priority the
    // committed path gives it; the late reads of #1181 are of textures the
    // title samples, not of its targets.
    if target {
        return None;
    }
    // As `d3d12ma/shim.cpp` `on_4k`.
    let mut small = false;
    if !target
        && uncast
        && size <= 128 << 10
        && desc.Alignment == 0
        && desc.SampleDesc.Count == 1
        && desc.Layout == D3D12_TEXTURE_LAYOUT_UNKNOWN
    {
        let mut on = plain_desc(desc);
        on.Alignment = u64::from(D3D12_SMALL_RESOURCE_PLACEMENT_ALIGNMENT);
        // SAFETY: as above.
        let info = unsafe { device.GetResourceAllocationInfo(0, &[on]) };
        if info.SizeInBytes != u64::MAX && info.Alignment == on.Alignment && info.SizeInBytes < size {
            (size, alignment, small) = (info.SizeInBytes, info.Alignment, true);
            desc.Alignment = on.Alignment;
        }
    }
    let (mut piece, mut heap, mut offset, mut how) = (std::ptr::null_mut(), std::ptr::null_mut(), 0u64, 0u32);
    // SAFETY: the allocator is live; the out pointers are ours.
    let taken = unsafe {
        larp_d3d12ma_piece(
            allocator.0,
            size,
            alignment,
            target.into(),
            small.into(),
            grow.into(),
            &mut piece,
            &mut heap,
            &mut offset,
            &mut how,
        )
    };
    if taken.is_err() || piece.is_null() {
        desc.Alignment = 0;
        return None;
    }
    // SAFETY: the piece's heap, live while the piece is; the clone is a
    // reference of our own.
    let Some(heap) = (unsafe { ID3D12Heap::from_raw_borrowed(&heap) }).cloned() else {
        // SAFETY: a piece of ours.
        unsafe { larp_d3d12ma_let_go(piece) };
        desc.Alignment = 0;
        return None;
    };
    match how & 3 {
        1 => crate::cardmem::add(crate::cardmem::PAST_TARGET, 1),
        2 => crate::cardmem::add(crate::cardmem::OWN_HEAP, 1),
        _ => {}
    }
    count_room_found(how, size);
    crate::cardmem::add(crate::cardmem::PLACED, 1);
    crate::made::at("title texture placed in a heap", size);
    Some(Piece { piece, heap, offset })
}

/// The bytes of the heaps on the card and, of them, those in pieces taken
/// (the allocator's own counts); `None` before the first texture. A piece
/// given back is free space of its heap, for the next texture: the heap
/// itself goes back to the system only when it is empty, so letting
/// textures go lowers the second figure and, as a rule, not the card's
/// memory in use.
pub(crate) fn bytes() -> Option<[u64; 2]> {
    let allocator = ALLOCATOR.get()?.as_ref()?;
    let (mut heaps, mut taken) = (0u64, 0u64);
    // SAFETY: the allocator is live for the run; the out pointers are ours.
    unsafe { larp_d3d12ma_bytes(allocator.0, &mut heaps, &mut taken) };
    Some([heaps, taken])
}

/// The heap `texture` was placed in, as a number (never 0); `None` for a
/// texture with a heap of its own, or one not placed here.
/// (LarpCity PR #5691: heap compaction.)
pub(crate) fn heap_of(texture: &ID3D12Resource) -> Option<u64> {
    let allocator = ALLOCATOR.get()?.as_ref()?;
    let (mut heap, mut taken, mut size) = (0u64, 0u64, 0u64);
    // SAFETY: the allocator is live for the run, the texture is the caller's
    // live reference; the out pointers are ours.
    unsafe { larp_d3d12ma_where(allocator.0, texture.as_raw(), &mut heap, &mut taken, &mut size) };
    (heap != 0).then_some(heap)
}

/// The heaps of the pools for textures that are no targets that hold at
/// most `most_milli` thousandths of their size, those that hold least first
/// (at most `cap`), and the free bytes of the other heaps of those pools.
/// (LarpCity PR #5691: heap compaction.)
pub(crate) fn sparse(most_milli: u64, cap: usize) -> Option<(Vec<u64>, u64)> {
    let allocator = ALLOCATOR.get()?.as_ref()?;
    let mut heaps = vec![0u64; cap];
    let (mut count, mut free) = (0u64, 0u64);
    // SAFETY: the allocator is live for the run; `heaps` has room for `cap`
    // numbers; the out pointers are ours.
    unsafe { larp_d3d12ma_sparse(allocator.0, most_milli, heaps.as_mut_ptr(), cap as u64, &mut count, &mut free) };
    heaps.truncate(count as usize);
    Some((heaps, free))
}

/// A texture like `old` (its description, in the copy-destination state),
/// placed in the free space of a heap that holds more than `old`'s heap: no
/// heap is made for it. `None` where there is no such room, or `old` was not
/// placed in a pool's heap. `old` is left as it is: the caller copies it into
/// the new texture and lets it go, and its heap empties with the last.
/// (LarpCity PR #5691: heap compaction.)
pub(crate) fn relocate(host: &crate::host::Host, old: &ID3D12Resource) -> Option<(ID3D12Resource, u64)> {
    use windows::Win32::Graphics::Direct3D12::D3D12_RESOURCE_STATE_COPY_DEST;
    let allocator = ALLOCATOR.get()?.as_ref()?;
    let mut texture = std::ptr::null_mut();
    let mut bytes = 0u64;
    // SAFETY: the allocator, the device and `old` are live; the out pointers
    // are ours.
    let made = unsafe {
        larp_d3d12ma_relocate(
            allocator.0,
            host.device.as_raw(),
            old.as_raw(),
            D3D12_RESOURCE_STATE_COPY_DEST.0,
            &mut texture,
            &mut bytes,
        )
    };
    if made.is_err() || texture.is_null() {
        return None;
    }
    crate::made::at("texture moved to a fuller heap", bytes);
    // SAFETY: a reference the call gave us.
    Some((unsafe { ID3D12Resource::from_raw(texture) }, bytes))
}

/// Whether `texture` was put aside: it lies in the PC's memory.
pub(crate) fn is_aside(texture: &ID3D12Resource) -> bool {
    let mut heap = windows::Win32::Graphics::Direct3D12::D3D12_HEAP_PROPERTIES::default();
    // SAFETY: a plain query on a live resource; the out pointer is ours.
    unsafe { texture.GetHeapProperties(Some(&mut heap), None) }.is_ok()
        && crate::hostmem::place_of(&heap) == crate::hostmem::Place::Pc
}

/// Where [`move_to`] puts a texture: on the card, where a heap may be made
/// for it; in the PC's memory; or on the card in free space of a heap there
/// is, which takes nothing more of it. (The shim's numbers.)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum To {
    Card = 0,
    Pc = 1,
    CardFree = 2,
}

/// A texture like `old` (its description, in the copy-destination state),
/// where `to` says. As [`relocate`], `old` is left as it is, for the caller to
/// copy and let go; one with a heap of its own is moved too. `None` where
/// the host makes none, or `old` is a target or written by shaders.
pub(crate) fn move_to(host: &crate::host::Host, old: &ID3D12Resource, to: To) -> Option<(ID3D12Resource, u64)> {
    use windows::Win32::Graphics::Direct3D12::D3D12_RESOURCE_STATE_COPY_DEST;
    let allocator = ALLOCATOR.get()?.as_ref()?;
    let mut texture = std::ptr::null_mut();
    let mut bytes = 0u64;
    // SAFETY: the allocator, the device and `old` are live; the out pointers
    // are ours.
    let made = unsafe {
        larp_d3d12ma_move(
            allocator.0,
            host.device.as_raw(),
            old.as_raw(),
            D3D12_RESOURCE_STATE_COPY_DEST.0,
            to as i32,
            &mut texture,
            &mut bytes,
        )
    };
    if made.is_err() || texture.is_null() {
        return None;
    }
    let aside = to == To::Pc;
    crate::made::at(if aside { "texture put aside" } else { "texture moved back to the card" }, bytes);
    // SAFETY: a reference the call gave us.
    let texture = unsafe { ID3D12Resource::from_raw(texture) };
    if bytes > block_bytes() {
        let place = if aside { crate::hostmem::Place::Pc } else { crate::hostmem::Place::Card };
        crate::hostmem::committed_sized(crate::hostmem::Pool::Streamed, place, &texture, bytes);
    }
    Some((texture, bytes))
}

/// The bytes of the heaps in the PC's memory and, of them, those in pieces
/// taken; zeros before the first texture. Textures with a heap of their own
/// there are counted by `crate::hostmem`.
pub(crate) fn aside_bytes() -> [u64; 2] {
    let Some(allocator) = ALLOCATOR.get().and_then(Option::as_ref) else { return [0; 2] };
    let (mut all, mut taken) = (0u64, 0u64);
    // SAFETY: the allocator is live for the run; the out pointers are ours.
    unsafe { larp_d3d12ma_aside_bytes(allocator.0, &mut all, &mut taken) };
    [all, taken]
}

/// Whether the pools' heaps hold enough free space for their textures to be
/// moved together ([`sparse`], `crate::mips` `compact`): `heaps` bytes of
/// heaps, `taken` of them in pieces. Past [`COMPACT_SLACK_BLOCKS`] heaps'
/// worth and a quarter of the heaps, the free space is stranded in heaps
/// that hold a few textures each. With the card past its target
/// (`card_over`), the quarter is not waited for: the streaming pressure
/// thins textures then.
/// (LarpCity PR #5691: heap compaction.)
pub(crate) fn compaction_wanted(heaps: u64, taken: u64, block: u64, card_over: bool) -> bool {
    let free = heaps.saturating_sub(taken);
    let min_free = block.saturating_mul(COMPACT_SLACK_BLOCKS).max(COMPACT_MIN_FREE_BYTES);
    let frac_ok = if block <= 8 << 20 { free * 10 >= heaps } else { free * 4 >= heaps };
    block != 0 && free >= min_free && (card_over || frac_ok)
}

/// [`compaction_wanted`]'s free space, in heaps (LarpCity PR #5691) and byte floor so
/// small 4 MiB blocks on 8 GiB cards do not spin-compact 98%-full heaps every frame.
const COMPACT_SLACK_BLOCKS: u64 = 3;
const COMPACT_MIN_FREE_BYTES: u64 = 64 << 20;

/// The pools' heaps, their count and bytes, the bytes of all the
/// allocator's heaps (the rest are heaps of one texture), and how many of
/// the pools' heaps are empty and kept; `None` before the first texture. A
/// pass over the heaps: for a line, not a frame.
pub(crate) fn blocks() -> Option<[u64; 4]> {
    let allocator = ALLOCATOR.get()?.as_ref()?;
    let (mut count, mut pooled, mut spare, mut all, mut taken) = (0u64, 0u64, 0u64, 0u64, 0u64);
    // SAFETY: the allocator is live for the run; the out pointers are ours.
    unsafe {
        larp_d3d12ma_blocks(allocator.0, &mut count, &mut pooled, &mut spare);
        larp_d3d12ma_bytes(allocator.0, &mut all, &mut taken);
    }
    let own = crate::hostmem::pool_bytes(crate::hostmem::Pool::Streamed, crate::hostmem::Place::Card);
    Some([count, pooled, all.saturating_add(own), spare])
}

/// The bytes of the pools' empty heaps together, 0 before the first
/// texture. A count the pools keep as heaps empty and fill, not a pass over
/// the heaps: said once a frame.
pub(crate) fn empty_bytes() -> u64 {
    let Some(allocator) = ALLOCATOR.get().and_then(Option::as_ref) else {
        return 0;
    };
    // SAFETY: the allocator is live for the run.
    let empty = unsafe { larp_d3d12ma_empty_bytes(allocator.0) };
    EMPTY_MOST.fetch_max(empty, Ordering::Relaxed);
    empty
}

/// Gives the pools' empty heaps back to the driver until they hold `most`
/// bytes or fewer together, the heap empty the longest first, whichever
/// pool holds it. The ceiling is `crate::cardmem::spare_bytes`'s, said once
/// a frame. The late reads that removed the device came 5.0 s and 5.4 s
/// after the texture went, so the heaps kept are the ones emptied last.
pub(crate) fn keep_empty(most: u64) {
    EMPTY_CEILING.store(most, Ordering::Relaxed);
    if !crate::host::is_intel_vendor() {
        return;
    }
    let Some(allocator) = ALLOCATOR.get().and_then(Option::as_ref) else {
        return;
    };
    // SAFETY: the allocator is live for the run.
    unsafe { larp_d3d12ma_keep_empty(allocator.0, most) };
}

/// For the budget's line: the most bytes of empty heaps a look found since
/// the last line, the ceiling said last, and how long the heap empty the
/// longest has been empty, in ms; `None` before the first texture. A pass
/// over the heaps: for a line, not a frame.
pub(crate) fn empty_since_line() -> Option<[u64; 3]> {
    let allocator = ALLOCATOR.get()?.as_ref()?;
    // SAFETY: the allocator is live for the run.
    let oldest = unsafe { larp_d3d12ma_oldest_empty_ms(allocator.0) };
    Some([
        EMPTY_MOST.swap(0, Ordering::Relaxed),
        EMPTY_CEILING.load(Ordering::Relaxed),
        oldest,
    ])
}

#[cfg(test)]
mod spare_tests {
    use std::time::Duration;

    use super::*;
    use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
    use windows::Win32::Graphics::Direct3D12::{
        D3D12_RESOURCE_DIMENSION_TEXTURE2D, D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
        D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_FLAGS, D3D12_RESOURCE_STATE_COMMON,
        D3D12_TEXTURE_LAYOUT_UNKNOWN, D3D12CreateDevice, ID3D12Device,
    };
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC};

    const TEST_BLOCK: u64 = 8 << 20;

    /// A 1024 by 1024 RGBA texture with `flags`: 4 MB placed, two to a heap
    /// of [`TEST_BLOCK`]. A target goes to the targets' pool, apart from the
    /// others.
    fn texture_of_four_megabytes(flags: D3D12_RESOURCE_FLAGS) -> D3D12_RESOURCE_DESC {
        D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Alignment: 0,
            Width: 1024,
            Height: 1024,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
            Flags: flags,
        }
    }

    /// A texture of `desc` placed in a heap of the allocator's, which may
    /// make one.
    ///
    /// # Safety
    /// `allocator` is the shim's live `Heaps` over `device`.
    unsafe fn place_texture(
        allocator: *mut c_void,
        device: &ID3D12Device,
        desc: &D3D12_RESOURCE_DESC,
    ) -> ID3D12Resource {
        let mut texture = std::ptr::null_mut();
        let (mut bytes, mut how, mut saved) = (0u64, 0u32, 0u64);
        // SAFETY: the caller's word; the out pointers are ours.
        unsafe {
            larp_d3d12ma_texture(
                allocator,
                device.as_raw(),
                desc,
                D3D12_RESOURCE_STATE_COMMON.0,
                1,
                &mut texture,
                &mut bytes,
                &mut how,
                &mut saved,
            )
            .ok()
            .unwrap();
            assert_eq!(bytes, 4 << 20);
            ID3D12Resource::from_raw(texture)
        }
    }

    /// The pools' heaps and, of them, the empty ones.
    fn heaps_and_empty(allocator: *mut c_void) -> [u64; 2] {
        let (mut count, mut bytes, mut spare) = (0u64, 0u64, 0u64);
        // SAFETY: the allocator is live; the out pointers are ours.
        unsafe { larp_d3d12ma_blocks(allocator, &mut count, &mut bytes, &mut spare) };
        [count, spare]
    }

    /// How long the heap empty the longest has been empty, in ms.
    fn oldest_empty_ms(allocator: *mut c_void) -> u64 {
        // SAFETY: the allocator is live.
        unsafe { larp_d3d12ma_oldest_empty_ms(allocator) }
    }

    /// Gives back empty heaps down to `most` bytes of them.
    fn keep_empty_in(allocator: *mut c_void, most: u64) {
        // SAFETY: the allocator is live.
        unsafe { larp_d3d12ma_keep_empty(allocator, most) };
    }

    /// A device on the default adapter and the allocator over it, with
    /// heaps of [`TEST_BLOCK`].
    fn device_and_allocator() -> (ID3D12Device, *mut c_void) {
        device_and_allocator_of(TEST_BLOCK)
    }

    /// As [`device_and_allocator`], with heaps of `block` bytes.
    fn device_and_allocator_of(block: u64) -> (ID3D12Device, *mut c_void) {
        // SAFETY: plain creation on the default adapter, and the allocator
        // over that device and its adapter; the out pointers are ours and
        // outlive the calls.
        unsafe {
            let mut device: Option<ID3D12Device> = None;
            D3D12CreateDevice(None, D3D_FEATURE_LEVEL_12_0, &mut device).unwrap();
            let device = device.unwrap();
            let adapter: IDXGIAdapter =
                CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0))
                    .unwrap()
                    .EnumAdapterByLuid(device.GetAdapterLuid())
                    .unwrap();
            let mut allocator = std::ptr::null_mut();
            larp_d3d12ma_create(
                device.as_raw(),
                adapter.as_raw(),
                block,
                0,
                &mut allocator,
            )
            .ok()
            .unwrap();
            // These tests are of the kept heaps and their ceiling (an Intel host's allocator).
            larp_d3d12ma_set_keep_empty(allocator, 1);
            (device, allocator)
        }
    }

    /// The allocator on a real device: no heap goes back as it empties, and
    /// a ceiling gives back the heaps empty the longest first, down to it.
    #[test]
    #[ignore = "requires a hardware D3D12 adapter"]
    fn the_heaps_empty_the_longest_go_first_down_to_the_ceiling() {
        let (device, allocator) = device_and_allocator();
        let desc = texture_of_four_megabytes(D3D12_RESOURCE_FLAG_NONE);
        let mut textures: Vec<ID3D12Resource> = (0..6)
            // SAFETY: the allocator is live over `device`.
            .map(|_| unsafe { place_texture(allocator, &device, &desc) })
            .collect();
        assert_eq!(
            heaps_and_empty(allocator),
            [3, 0],
            "six textures of 4 MB in heaps of 8 MB"
        );

        for _ in 0..3 {
            drop(textures.drain(..2));
            std::thread::sleep(Duration::from_millis(300));
        }
        assert_eq!(
            heaps_and_empty(allocator),
            [3, 3],
            "no heap is given back as it empties"
        );
        // SAFETY: the allocator is live.
        assert_eq!(
            unsafe { larp_d3d12ma_empty_bytes(allocator) },
            3 * TEST_BLOCK
        );

        let first = oldest_empty_ms(allocator);
        keep_empty_in(allocator, 3 * TEST_BLOCK);
        assert_eq!(
            heaps_and_empty(allocator),
            [3, 3],
            "at the ceiling, none goes"
        );

        keep_empty_in(allocator, 2 * TEST_BLOCK + TEST_BLOCK / 2);
        let second = oldest_empty_ms(allocator);
        assert_eq!(
            heaps_and_empty(allocator),
            [2, 2],
            "one heap past the ceiling goes"
        );
        assert!(
            second + 200 <= first,
            "the heap emptied first went: the oldest was empty for {first} ms and is now {second} ms"
        );

        keep_empty_in(allocator, TEST_BLOCK);
        let third = oldest_empty_ms(allocator);
        assert_eq!(heaps_and_empty(allocator), [1, 1]);
        assert!(
            third + 200 <= second,
            "the heap emptied second went: {second} ms then {third} ms"
        );

        keep_empty_in(allocator, 0);
        assert_eq!(
            heaps_and_empty(allocator),
            [0, 0],
            "with no ceiling, all go"
        );
        assert_eq!(oldest_empty_ms(allocator), 0);
    }

    /// A texture of `desc` with what `grow` allows (the shim's numbers), and
    /// the shim's `how`.
    fn placed_as(allocator: *mut c_void, device: &ID3D12Device, desc: &D3D12_RESOURCE_DESC, grow: i32) -> (ID3D12Resource, u32) {
        let mut texture = std::ptr::null_mut();
        let (mut bytes, mut how, mut saved) = (0u64, 0u32, 0u64);
        // SAFETY: the allocator is live over `device`; the out pointers are ours.
        unsafe {
            larp_d3d12ma_texture(
                allocator,
                device.as_raw(),
                desc,
                D3D12_RESOURCE_STATE_COMMON.0,
                grow,
                &mut texture,
                &mut bytes,
                &mut how,
                &mut saved,
            )
            .ok()
            .unwrap();
            (ID3D12Resource::from_raw(texture), how)
        }
    }

    /// While no heap may be made, a texture takes the free space of the
    /// other pool's heaps before one is made for it or it is put aside, and
    /// one put aside comes back into that space; a target takes none of it.
    #[test]
    #[ignore = "requires a hardware D3D12 adapter"]
    fn with_no_heap_to_be_made_the_other_pools_free_space_is_taken() {
        let (device, allocator) = device_and_allocator();
        let large = texture_of_four_megabytes(D3D12_RESOURCE_FLAG_NONE);
        let small = D3D12_RESOURCE_DESC { Width: 64, Height: 64, ..large };
        let target = texture_of_four_megabytes(D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET);
        let (_small, how) = placed_as(allocator, &device, &small, 1);
        if how & 4 == 0 {
            eprintln!("this host places no texture on 4 KiB: one pool only, skipped");
            return;
        }
        assert_eq!(heaps_and_empty(allocator), [1, 0]);
        for grow in [0, 2] {
            let (first, how) = placed_as(allocator, &device, &large, grow);
            assert_eq!(how, 16, "grow {grow}: the heap of 8 MB has 4 MB free");
            assert!(!is_aside(&first));
            assert_eq!(heaps_and_empty(allocator), [1, 0], "grow {grow}: no heap made");
        }
        let (in_the_way, how) = placed_as(allocator, &device, &large, 0);
        assert_eq!(how, 16);
        let (aside, how) = placed_as(allocator, &device, &large, 2);
        assert_eq!((how, is_aside(&aside)), (8, true), "the other pool is full too");
        let free = || {
            let (mut texture, mut size) = (std::ptr::null_mut(), 0u64);
            // SAFETY: as above.
            unsafe {
                let state = D3D12_RESOURCE_STATE_COMMON.0;
                larp_d3d12ma_move(allocator, device.as_raw(), aside.as_raw(), state, 2, &mut texture, &mut size)
                    .is_ok()
                    .then(|| ID3D12Resource::from_raw(texture))
            }
        };
        assert!(free().is_none());
        drop(in_the_way);
        assert!(!is_aside(&free().expect("the room there is now")));
        assert_eq!(heaps_and_empty(allocator), [1, 0]);

        let (_target, how) = placed_as(allocator, &device, &target, 0);
        assert_eq!(how, 1, "a target's heap holds targets only");
        assert_eq!(heaps_and_empty(allocator), [2, 0]);
    }

    /// With no free space either, a small heap is made in place of a whole
    /// one while the card has room for that (`grow` 0 and 3), and none
    /// where it has not (2). Empty ones are counted at their own size.
    #[test]
    #[ignore = "requires a hardware D3D12 adapter"]
    fn a_small_heap_is_made_before_a_whole_one_or_a_place_in_the_pcs_memory() {
        let (device, allocator) = device_and_allocator_of(BLOCK);
        let bytes = || {
            let (mut all, mut taken) = (0u64, 0u64);
            // SAFETY: the allocator is live; the out pointers are ours.
            unsafe { larp_d3d12ma_bytes(allocator, &mut all, &mut taken) };
            all
        };
        let desc = texture_of_four_megabytes(D3D12_RESOURCE_FLAG_NONE);
        // SAFETY: the allocator is live.
        if unsafe { larp_d3d12ma_has_aside(allocator) } == 0 {
            // Nothing is put in the PC's memory here: a small heap is made for it on the card.
            let (_texture, how) = placed_as(allocator, &device, &desc, 2);
            assert_eq!((how, bytes()), (1 + 32, SMALL_HEAP));
            return;
        }
        let mut textures = Vec::new();
        for (grow, how_wanted) in [(0, 1 + 32), (3, 16), (0, 16), (2, 16), (3, 1 + 32)] {
            let (texture, how) = placed_as(allocator, &device, &desc, grow);
            assert_eq!(how, how_wanted, "texture {}", textures.len());
            assert!(!is_aside(&texture));
            textures.push(texture);
        }
        assert_eq!(bytes(), 2 * SMALL_HEAP);
        // 32 MB fit no small heap.
        let large = D3D12_RESOURCE_DESC { Width: 2048, Height: 4096, ..desc };
        let (aside, how) = placed_as(allocator, &device, &large, 3);
        assert_eq!((how, is_aside(&aside)), (8, true));
        let (whole, how) = placed_as(allocator, &device, &large, 0);
        assert_eq!((how, bytes()), (1, 2 * SMALL_HEAP + BLOCK));

        drop(textures);
        std::thread::sleep(Duration::from_millis(300));
        drop(whole);
        assert_eq!(heaps_and_empty(allocator), [3, 3]);
        // SAFETY: the allocator is live.
        assert_eq!(unsafe { larp_d3d12ma_empty_bytes(allocator) }, 2 * SMALL_HEAP + BLOCK);
        keep_empty_in(allocator, BLOCK);
        assert_eq!((heaps_and_empty(allocator), bytes()), ([1, 1], BLOCK), "the small ones emptied first");
    }

    /// A texture asked for with no room on the card is put aside, and one
    /// moves there and back, pooled or with a heap of its own.
    #[test]
    #[ignore = "requires a hardware D3D12 adapter"]
    fn textures_are_put_aside_and_moved_back() {
        let pooled = texture_of_four_megabytes(D3D12_RESOURCE_FLAG_NONE);
        let own = D3D12_RESOURCE_DESC { Width: 2048, Height: 2048, ..pooled };
        let small = D3D12_RESOURCE_DESC { Width: 64, Height: 64, ..pooled };
        for (desc, how_wanted) in [(&pooled, 8), (&own, 2 + 8), (&small, 4 + 8)] {
            // Pools of its own each: the heaps one leaves empty have room for the next.
            let (device, allocator) = device_and_allocator();
            // SAFETY: the allocator is live.
            assert_eq!(unsafe { larp_d3d12ma_has_aside(allocator) }, 1);
            let mut texture = std::ptr::null_mut();
            let (mut bytes, mut how, mut saved) = (0u64, 0u32, 0u64);
            let state = D3D12_RESOURCE_STATE_COMMON.0;
            // SAFETY: the allocator is live over `device`; the out pointers are ours.
            let aside = unsafe {
                larp_d3d12ma_texture(
                    allocator, device.as_raw(), desc, state, 2, &mut texture, &mut bytes, &mut how, &mut saved,
                )
                .ok()
                .unwrap();
                ID3D12Resource::from_raw(texture)
            };
            assert!(how == how_wanted || how == 8, "{} wide: how {how}", desc.Width);
            assert!(is_aside(&aside));
            let moved = |from: &ID3D12Resource, to: i32| {
                let mut texture = std::ptr::null_mut();
                let mut size = 0u64;
                // SAFETY: as above.
                unsafe {
                    larp_d3d12ma_move(allocator, device.as_raw(), from.as_raw(), state, to, &mut texture, &mut size)
                        .ok()
                        .unwrap();
                    assert_eq!(size, bytes);
                    ID3D12Resource::from_raw(texture)
                }
            };
            let back = moved(&aside, 0);
            assert!(!is_aside(&back));
            assert!(is_aside(&moved(&back, 1)));
            // The pooled one's heap of 8 MB has room for another; no heap is made for one that
            // finds none, and one with a heap of its own never does.
            let free = |from: &ID3D12Resource| {
                let mut texture = std::ptr::null_mut();
                let mut size = 0u64;
                // SAFETY: as above.
                unsafe {
                    larp_d3d12ma_move(allocator, device.as_raw(), from.as_raw(), state, 2, &mut texture, &mut size)
                        .is_ok()
                        .then(|| ID3D12Resource::from_raw(texture))
                }
            };
            let [heaps, _] = heaps_and_empty(allocator);
            let mut filled = Vec::new();
            while let Some(t) = free(&aside).filter(|_| filled.len() < 4096) {
                assert!(!is_aside(&t));
                filled.push(t);
            }
            assert_eq!(heaps_and_empty(allocator)[0], heaps, "no heap made");
            assert_eq!(filled.is_empty(), desc.Width == 2048, "{} wide", desc.Width);
            assert!(filled.len() < 4096);
            drop(aside);
            let (mut all, mut taken) = (0u64, 0u64);
            // SAFETY: as above.
            unsafe { larp_d3d12ma_aside_bytes(allocator, &mut all, &mut taken) };
            assert_eq!((all >= TEST_BLOCK, taken), (desc.Width != 2048, 0), "{} wide: all let go", desc.Width);
        }
    }

    /// Textures put aside take the PC's memory and none of the card's, by
    /// the system's count; on a host that cannot, nothing is put aside.
    #[test]
    #[ignore = "requires a hardware D3D12 adapter"]
    fn textures_put_aside_take_nothing_of_the_card() {
        use windows::Win32::Graphics::Dxgi::*;
        let (device, allocator) = device_and_allocator();
        // SAFETY: plain queries; the out pointers are ours.
        let in_use = || unsafe {
            let adapter: IDXGIAdapter3 = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0))
                .unwrap()
                .EnumAdapterByLuid(device.GetAdapterLuid())
                .unwrap();
            [DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL].map(|group| {
                let mut info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
                adapter.QueryVideoMemoryInfo(0, group, &mut info).unwrap();
                info.CurrentUsage >> 20
            })
        };
        // SAFETY: the allocator is live.
        if unsafe { larp_d3d12ma_has_aside(allocator) } == 0 {
            eprintln!("[ASIDE] this host puts nothing aside");
            return;
        }
        let pooled = texture_of_four_megabytes(D3D12_RESOURCE_FLAG_NONE);
        let own = D3D12_RESOURCE_DESC { Width: 2048, Height: 2048, ..pooled };
        for (name, desc, count) in [("in heaps", &pooled, 64u64), ("with a heap of its own", &own, 16)] {
            let before = in_use();
            let textures: Vec<ID3D12Resource> = (0..count)
                .map(|_| {
                    let mut texture = std::ptr::null_mut();
                    let (mut bytes, mut how, mut saved) = (0u64, 0u32, 0u64);
                    // SAFETY: the allocator is live over `device`; the out pointers are ours.
                    unsafe {
                        larp_d3d12ma_texture(
                            allocator,
                            device.as_raw(),
                            desc,
                            D3D12_RESOURCE_STATE_COMMON.0,
                            2,
                            &mut texture,
                            &mut bytes,
                            &mut how,
                            &mut saved,
                        )
                        .ok()
                        .unwrap();
                        assert!(how & 8 != 0);
                        ID3D12Resource::from_raw(texture)
                    }
                })
                .collect();
            let after = in_use();
            let [card, pc] = [0, 1].map(|i| after[i] as i64 - before[i] as i64);
            eprintln!("[ASIDE] 256 MB put aside {name}: the card's use {card:+} MB, the PC's {pc:+} MB");
            assert!(card < 32, "{name}: {card} MB of the card");
            assert!(pc >= 224, "{name}: {pc} MB of the PC's memory");
            drop(textures);
        }
    }

    /// Runs `record` on the card and waits for it: the milliseconds it took.
    fn on_the_card(
        device: &ID3D12Device,
        record: impl FnOnce(&windows::Win32::Graphics::Direct3D12::ID3D12GraphicsCommandList),
    ) -> f64 {
        use windows::Win32::Graphics::Direct3D12::*;
        // SAFETY: plain creation and submission; all is live until the wait ends.
        unsafe {
            let queue: ID3D12CommandQueue = device
                .CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() })
                .unwrap();
            let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
            let list: ID3D12GraphicsCommandList =
                device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None).unwrap();
            record(&list);
            list.Close().unwrap();
            let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            let from = std::time::Instant::now();
            queue.ExecuteCommandLists(&[Some(list.cast().unwrap())]);
            queue.Signal(&fence, 1).unwrap();
            while fence.GetCompletedValue() < 1 {
                std::thread::yield_now();
            }
            from.elapsed().as_secs_f64() * 1e3
        }
    }

    /// What a texture holds is the same after a move to the PC's memory and
    /// one back, read from each place.
    #[test]
    #[ignore = "requires a hardware D3D12 adapter"]
    fn a_texture_put_aside_keeps_what_it_holds() {
        use windows::Win32::Graphics::Direct3D12::*;
        const ROW: usize = 1024 * 4;
        let (device, allocator) = device_and_allocator();
        let desc = texture_of_four_megabytes(D3D12_RESOURCE_FLAG_NONE);
        let buffer = |heap, state| {
            let desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                Width: 4 << 20,
                Height: 1,
                DepthOrArraySize: 1,
                MipLevels: 1,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                ..Default::default()
            };
            let heap = D3D12_HEAP_PROPERTIES { Type: heap, ..Default::default() };
            let mut b: Option<ID3D12Resource> = None;
            // SAFETY: plain creation; the out pointer is ours.
            unsafe { device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut b) }.unwrap();
            b.unwrap()
        };
        let upload = buffer(D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ);
        let read = buffer(D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_STATE_COPY_DEST);
        let bytes = |b: &ID3D12Resource| {
            let mut at = std::ptr::null_mut();
            // SAFETY: a mappable buffer of 4 MB, mapped until it goes.
            unsafe {
                b.Map(0, None, Some(&mut at)).unwrap();
                std::slice::from_raw_parts_mut(at.cast::<u8>(), 4 << 20)
            }
        };
        let want = bytes(&upload);
        for (i, b) in want.iter_mut().enumerate() {
            *b = (i.wrapping_mul(2_654_435_761) >> 13) as u8;
        }
        let in_buffer = |b: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::ManuallyDrop::new(Some(b.clone())),
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                    Offset: 0,
                    Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                        Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                        Width: 1024,
                        Height: 1024,
                        Depth: 1,
                        RowPitch: ROW as u32,
                    },
                },
            },
        };
        let in_texture = |t: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::ManuallyDrop::new(Some(t.clone())),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        };
        // Each texture starts in the common state and is promoted by the copy; it decays at the
        // end of each submission.
        let copy = |to: &D3D12_TEXTURE_COPY_LOCATION, from: &D3D12_TEXTURE_COPY_LOCATION, times: u32| {
            on_the_card(&device, |l| {
                for _ in 0..times {
                    // SAFETY: live resources of one size, in states a copy promotes to.
                    unsafe { l.CopyTextureRegion(to, 0, 0, 0, from, None) };
                }
            }) / f64::from(times)
        };
        // SAFETY: the allocator is live over `device`; the out pointers are ours.
        let moved = |from: &ID3D12Resource, aside: i32| unsafe {
            let (mut t, mut size) = (std::ptr::null_mut(), 0u64);
            let state = D3D12_RESOURCE_STATE_COMMON.0;
            larp_d3d12ma_move(allocator, device.as_raw(), from.as_raw(), state, aside, &mut t, &mut size).ok().unwrap();
            ID3D12Resource::from_raw(t)
        };
        // SAFETY: as above.
        let first = unsafe { place_texture(allocator, &device, &desc) };
        copy(&in_texture(&first), &in_buffer(&upload), 1);
        let aside = moved(&first, 1);
        let out = copy(&in_texture(&aside), &in_texture(&first), 1);
        let back = moved(&aside, 0);
        let home = copy(&in_texture(&back), &in_texture(&aside), 1);
        for (t, at) in [(&aside, "the PC's memory"), (&back, "the card again")] {
            bytes(&read).fill(0);
            copy(&in_buffer(&read), &in_texture(t), 1);
            assert!(bytes(&read) == bytes(&upload), "read from {at}: not what was put in");
        }
        let other = moved(&aside, 0);
        let from_pc = copy(&in_texture(&other), &in_texture(&aside), 200);
        let on_card = copy(&in_texture(&other), &in_texture(&back), 200);
        assert!(from_pc > on_card * 2.0, "read as fast as from the card: {from_pc} and {on_card} ms");
        eprintln!(
            "[ASIDE] 4 MB: out {out:.3} ms, home {home:.3} ms; 200 copies each: from the PC's memory {from_pc:.3} ms \
             ({:.1} GB/s), on the card {on_card:.3} ms ({:.1} GB/s)",
            4.194 / from_pc,
            4.194 / on_card
        );
    }

    /// The ceiling is over the pools together: a heap empty in one pool and
    /// one in another make two heaps against it, and the one empty the
    /// longest goes whichever pool holds it.
    #[test]
    #[ignore = "requires a hardware D3D12 adapter"]
    fn the_ceiling_holds_the_empty_heaps_of_all_the_pools_together() {
        let (device, allocator) = device_and_allocator();
        let target = texture_of_four_megabytes(D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET);
        let plain = texture_of_four_megabytes(D3D12_RESOURCE_FLAG_NONE);
        // SAFETY: the allocator is live over `device`.
        let (in_targets, in_plain) = unsafe {
            (
                place_texture(allocator, &device, &target),
                place_texture(allocator, &device, &plain),
            )
        };
        assert_eq!(heaps_and_empty(allocator), [2, 0], "a heap in each pool");

        drop(in_targets);
        std::thread::sleep(Duration::from_millis(300));
        drop(in_plain);
        assert_eq!(heaps_and_empty(allocator), [2, 2]);

        keep_empty_in(allocator, TEST_BLOCK);
        assert_eq!(
            heaps_and_empty(allocator),
            [1, 1],
            "one empty heap for the pools together, not one for each"
        );
        assert!(
            oldest_empty_ms(allocator) < 200,
            "the heap kept is the one emptied last"
        );

        // SAFETY: as above.
        let again = unsafe { place_texture(allocator, &device, &target) };
        assert_eq!(
            heaps_and_empty(allocator),
            [2, 1],
            "a target makes a heap again: the targets' pool kept none"
        );
        drop(again);
    }
}

#[cfg(test)]
mod search_tests {
    //! The allocator's search of one heap (`BlockMetadata_TLSF::
    //! CreateAllocationRequest`), on virtual blocks: no device.
    use std::ffi::c_void;
    use std::time::{Duration, Instant};

    unsafe extern "C" {
        fn larp_d3d12ma_test_heap(pieces: u32, piece: u64) -> *mut c_void;
        fn larp_d3d12ma_test_ask(heap: *mut c_void, bytes: u64, align: u64, rounds: u32) -> u32;
        fn larp_d3d12ma_test_heap_of(sizes: *const u64, count: u32, holes: u32) -> *mut c_void;
        fn larp_d3d12ma_test_place(heap: *mut c_void, bytes: u64, align: u64, flags: u32) -> u64;
        fn larp_d3d12ma_test_heap_free(heap: *mut c_void);
    }

    /// `ALLOCATION_FLAG_STRATEGY_MIN_MEMORY` and `_MIN_TIME`.
    const MIN_MEMORY: u32 = 0x0001_0000;
    const MIN_TIME: u32 = 0x0002_0000;

    const PIECE: u64 = 64 << 10;

    /// A heap of `pieces` 64 KiB pieces with every other one free.
    struct Fragmented(*mut c_void);

    impl Fragmented {
        fn new(pieces: u32) -> Self {
            // SAFETY: a plain function of the shim's; no device is used.
            let heap = unsafe { larp_d3d12ma_test_heap(pieces, PIECE) };
            assert!(!heap.is_null());
            Self(heap)
        }

        /// How many of `rounds` requests for `bytes` the heap refuses.
        fn refused(&self, bytes: u64, rounds: u32) -> u32 {
            // SAFETY: the heap is live until drop.
            unsafe { larp_d3d12ma_test_ask(self.0, bytes, PIECE, rounds) }
        }

        /// What one refusal of two pieces' bytes takes: the least of
        /// several timed runs.
        fn refusal(&self, rounds: u32) -> Duration {
            let run = || {
                let from = Instant::now();
                assert_eq!(self.refused(2 * PIECE, rounds), rounds);
                from.elapsed() / rounds
            };
            (0..7).map(|_| run()).min().unwrap()
        }
    }

    impl Drop for Fragmented {
        fn drop(&mut self) {
            // SAFETY: made by `new`, freed once.
            unsafe { larp_d3d12ma_test_heap_free(self.0) }
        }
    }

    #[test]
    fn a_fragmented_heap_places_what_fits_and_refuses_what_does_not() {
        let heap = Fragmented::new(1024);
        assert_eq!(heap.refused(PIECE / 4, 64), 0);
        assert_eq!(heap.refused(PIECE, 64), 0);
        assert_eq!(heap.refused(PIECE + 1, 64), 64);
        assert_eq!(heap.refused(2 * PIECE, 64), 64);
        assert_eq!(heap.refused(PIECE, 64), 0, "a refusal leaves the heap as it was");
    }

    /// The search still goes on to the lists of larger pieces when the
    /// first one it finds does not fit: a 96 KiB hole at 64 KiB cannot
    /// hold 64 KiB on 256 KiB, the 128 KiB hole at 256 KiB can, and it is
    /// in a later list.
    #[test]
    fn a_piece_in_a_later_list_is_found_when_the_first_fails_alignment() {
        const K: u64 = 1 << 10;
        let sizes = [64 * K, 96 * K, 96 * K, 128 * K, 128 * K];
        // SAFETY: plain functions of the shim's; no device is used.
        let heap = Fragmented(unsafe { larp_d3d12ma_test_heap_of(sizes.as_ptr(), 5, 0b01010) });
        assert!(!heap.0.is_null());
        // SAFETY: the heap is live until drop.
        let place = |bytes, align, flags| unsafe { larp_d3d12ma_test_place(heap.0, bytes, align, flags) };
        assert_eq!(place(96 * K, 1, MIN_MEMORY), 64 * K, "the first hole is where the test means it to be");
        assert_eq!(place(128 * K, 1, MIN_MEMORY), 256 * K, "and the second");
        for (flags, name) in [(0, "default"), (MIN_TIME, "MIN_TIME"), (MIN_MEMORY, "MIN_MEMORY")] {
            assert_eq!(place(64 * K, 256 * K, flags), 256 * K, "{name}");
        }
        assert_eq!(place(64 * K, 512 * K, 0), u64::MAX, "no hole starts on 512 KiB");
    }

    /// The search gives the same answers as the released file's, so
    /// only its cost can be told apart: it must not walk every free
    /// piece of a heap to refuse. The assertion is on the ratio of two
    /// times measured here, each the least of seven runs: about 1 now,
    /// about 300 with the released file (113 us against 0.36 us).
    #[test]
    fn a_refusal_does_not_walk_the_free_pieces() {
        let (few, many) = (Fragmented::new(16), Fragmented::new(64 << 10));
        let (few, many) = (few.refusal(20_000), many.refusal(200));
        println!("a refusal by a heap of 8 free pieces {few:?}, of 32,768 free pieces {many:?}");
        assert!(many < few * 32, "8 free pieces {few:?}, 32,768 free pieces {many:?}");
    }
}

#[cfg(test)]
mod compaction_tests {
    use super::*;

    // LarpCity PR #5691: heap compaction.
    #[test]
    fn compaction_waits_for_stranded_space() {
        const B: u64 = 32 << 20;
        // Full heaps, or one heap's worth free: nothing to gain.
        assert!(!super::compaction_wanted(20 * B, 20 * B, B, false));
        assert!(!super::compaction_wanted(20 * B, 19 * B, B, false));
        // A drive on a 6 GB card: 37 heaps holding 16 heaps' worth.
        assert!(super::compaction_wanted(37 * B, 16 * B, B, false));
        // Three heaps free of forty: under a quarter.
        assert!(!super::compaction_wanted(40 * B, 37 * B, B, false));
        // No heaps, or an allocator not made.
        assert!(!super::compaction_wanted(0, 0, B, false));
        assert!(!super::compaction_wanted(10 * B, 0, 0, false));
    }

    // LarpCity PR #5691: heap compaction.
    #[test]
    fn past_the_cards_target_the_slack_alone_decides() {
        const B: u64 = 32 << 20;
        // 31 heaps with 182 MB free: under a quarter, taken only when the card is over.
        let (heaps, taken) = (31 * B, 31 * B - (182 << 20));
        assert!(!super::compaction_wanted(heaps, taken, B, false));
        assert!(super::compaction_wanted(heaps, taken, B, true));
        // The allocator's own slack is never moved for.
        assert!(!super::compaction_wanted(40 * B, 38 * B, B, true));
        assert!(!super::compaction_wanted(10 * B, 0, 0, true));
    }

    #[test]
    fn small_blocks_compact_earlier_before_target() {
        const B: u64 = 4 << 20;
        let heaps = 330 * B; // 1320 MiB
        assert!(!super::compaction_wanted(heaps, heaps - (60 << 20), B, false));
        assert!(!super::compaction_wanted(heaps, heaps - (100 << 20), B, false));
        assert!(super::compaction_wanted(heaps, heaps - (140 << 20), B, false));
        assert!(super::compaction_wanted(heaps, heaps - (64 << 20), B, true));
    }

    unsafe extern "C" {
        fn larp_d3d12ma_fail_growths(count: i32);
    }

    /// On WARP, which every Windows has: textures in two heaps, the fuller one with room. The one in the emptier heap
    /// moves to the fuller, its old heap empties once it is let go, and a failed growth of the shim's counts is an
    /// answer that gives the piece back.
    #[test]
    fn a_texture_moves_to_the_fuller_heap_and_its_own_empties() {
        use super::*;
        use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
        use windows::Win32::Graphics::Direct3D12::*;
        use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC};
        use windows::Win32::Graphics::Dxgi::CreateDXGIFactory1;
        const MIB: u64 = 1 << 20;
        // SAFETY: plain DXGI and D3D12 calls; the shim's on a device and allocator made here, with pointers to live
        // locals.
        unsafe {
            let Ok(adapter) = CreateDXGIFactory1::<IDXGIFactory4>().and_then(|f| f.EnumWarpAdapter::<IDXGIAdapter>()) else {
                eprintln!("no WARP adapter: skipped");
                return;
            };
            let mut device: Option<ID3D12Device> = None;
            if D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_11_0, &mut device).is_err() {
                eprintln!("no WARP device: skipped");
                return;
            }
            let device = device.expect("device");
            let mut heaps = std::ptr::null_mut();
            larp_d3d12ma_create(device.as_raw(), adapter.as_raw(), 4 * MIB, 0, &mut heaps).ok().expect("allocator");
            // 1 MiB each: four fill a heap.
            let desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                Width: 512,
                Height: 512,
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                ..Default::default()
            };
            let place = || {
                let (mut texture, mut bytes, mut how, mut saved) = (std::ptr::null_mut(), 0, 0, 0);
                let made = larp_d3d12ma_texture(
                    heaps, device.as_raw(), &desc, D3D12_RESOURCE_STATE_COMMON.0, 1, &mut texture, &mut bytes, &mut how, &mut saved,
                );
                made.ok().map(|()| ID3D12Resource::from_raw(texture))
            };
            let heap_of = |t: &ID3D12Resource| {
                let (mut heap, mut taken, mut size) = (0, 0, 0);
                larp_d3d12ma_where(heaps, t.as_raw(), &mut heap, &mut taken, &mut size);
                (heap, taken, size)
            };
            let held = || {
                let (mut all, mut taken) = (0, 0);
                larp_d3d12ma_bytes(heaps, &mut all, &mut taken);
                (all, taken)
            };

            larp_d3d12ma_fail_growths(1);
            assert!(place().is_err(), "a count that cannot grow is a failure");
            assert_eq!(held().1, 0, "the allocator's piece is given back");

            let mut textures: Vec<ID3D12Resource> = (0..5).map(|_| place().expect("placed")).collect();
            let last = textures.pop().expect("five");
            let (full, taken, size) = heap_of(&textures[0]);
            assert_eq!((taken, size), (4 * MIB, 4 * MIB));
            let (lone, taken, _) = heap_of(&last);
            assert_eq!(taken, MIB);
            assert_ne!(full, lone);

            let sparse = || {
                let (mut found, mut count, mut free) = ([0u64; 4], 0, 0);
                larp_d3d12ma_sparse(heaps, 500, found.as_mut_ptr(), 4, &mut count, &mut free);
                (found[..count as usize].to_vec(), free)
            };
            // No room in the full heap yet.
            assert_eq!(sparse(), (vec![lone], 0));
            let relocate = |old: &ID3D12Resource| {
                let (mut texture, mut bytes) = (std::ptr::null_mut(), 0);
                let made = larp_d3d12ma_relocate(
                    heaps, device.as_raw(), old.as_raw(), D3D12_RESOURCE_STATE_COPY_DEST.0, &mut texture, &mut bytes,
                );
                made.ok().map(|()| ID3D12Resource::from_raw(texture))
            };
            assert!(relocate(&last).is_err(), "no heap is made for a move");

            drop(textures.pop());
            assert_eq!(sparse(), (vec![lone], MIB));
            let moved = relocate(&last).expect("moved");
            assert_eq!(heap_of(&moved).0, full);
            assert_eq!(heap_of(&moved).1, 4 * MIB);
            drop(last);
            assert_eq!(sparse().0, Vec::<u64>::new(), "its old heap holds nothing");
            assert_eq!(held().1, 4 * MIB);
            drop(moved);
            drop(textures);
            assert_eq!(held().1, 0);
        }
    }

    /// A title texture is a piece only where it fits a heap of this run's
    /// size: on a small card's 32 MB heaps a 48 MB one stays committed.
    #[test]
    fn a_title_piece_fits_the_heaps_of_this_card() {
        let big = 48 << 20;
        assert!(!fits_a_heap(big, 64 << 10, BLOCK_LOW_VRAM));
        assert!(fits_a_heap(big, 64 << 10, BLOCK));
        assert!(fits_a_heap(BLOCK_SMALL_CARD, 64 << 10, BLOCK_SMALL_CARD));
        assert!(!fits_a_heap(BLOCK_SMALL_CARD + 1, 64 << 10, BLOCK_SMALL_CARD));
        assert!(!fits_a_heap(u64::MAX, 64 << 10, BLOCK));
        assert!(!fits_a_heap(4096, 0, BLOCK));
    }

    /// #1181: the title reads some textures after it releases them. A title
    /// texture placed in a piece gives the piece back when the host destroys
    /// it, while its heap stays as long as another texture has a piece of it
    /// (so a late read lands in mapped memory); the next texture takes the
    /// freed space with no new heap; once every texture is gone the heaps go
    /// back by the allocator's own rule (at most one empty heap a pool),
    /// nothing held past it; and a piece no texture took goes back. With the
    /// debug layer, where there is one: no warning or error, and the device
    /// stays.
    #[test]
    #[ignore = "requires a D3D12 device"]
    fn title_pieces_are_taken_again_and_their_heaps_go_back_by_the_allocators_rule() {
        use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
        use windows::Win32::Graphics::Direct3D12::{
            D3D12_BARRIER_LAYOUT_COMMON, D3D12_INFO_QUEUE_FILTER, D3D12_INFO_QUEUE_FILTER_DESC,
            D3D12_MESSAGE_SEVERITY, D3D12_MESSAGE_SEVERITY_INFO, D3D12_MESSAGE_SEVERITY_MESSAGE,
            D3D12_RESOURCE_DESC1, D3D12_RESOURCE_DIMENSION_TEXTURE2D, D3D12_TEXTURE_LAYOUT_UNKNOWN,
            D3D12CreateDevice, D3D12GetDebugInterface, ID3D12Debug, ID3D12Device, ID3D12Device10, ID3D12InfoQueue,
            ID3D12Resource,
        };
        use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_BC3_UNORM, DXGI_SAMPLE_DESC};
        use windows::Win32::Graphics::Dxgi::{
            CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, IDXGIAdapter, IDXGIFactory4,
        };
        use windows::core::Interface;
        // The debug layer removes the devices the process made before it
        // (descriptor::host's test): a process of its own.
        const CHILD: &str = "LARP_TEST_DEBUG_LAYER_CHILD";
        const NAME: &str =
            "texheap::compaction_tests::title_pieces_are_taken_again_and_their_heaps_go_back_by_the_allocators_rule";
        if std::env::var_os(CHILD).is_none() {
            let out = std::process::Command::new(std::env::current_exe().expect("this test binary"))
                .args(["--exact", NAME, "--ignored", "--test-threads=1", "--nocapture"])
                .env(CHILD, "1")
                .output()
                .expect("the test binary started again");
            let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
            assert!(out.status.success() && said.contains("1 passed;"), "{said}");
            return;
        }
        // SAFETY: plain D3D12 calls on objects made here; the allocator is
        // made on this device and outlives every piece taken of it.
        unsafe {
            let mut debug: Option<ID3D12Debug> = None;
            if D3D12GetDebugInterface(&mut debug).is_ok()
                && let Some(debug) = &debug
            {
                debug.EnableDebugLayer();
            }
            let mut device: Option<ID3D12Device> = None;
            D3D12CreateDevice(None, D3D_FEATURE_LEVEL_12_0, &mut device).expect("a device");
            let device = device.expect("a device");
            let queue: Option<ID3D12InfoQueue> = device.cast().ok();
            println!("debug layer: {}", if queue.is_some() { "on" } else { "none on this host" });
            if let Some(queue) = &queue {
                let mut deny: [D3D12_MESSAGE_SEVERITY; 2] =
                    [D3D12_MESSAGE_SEVERITY_INFO, D3D12_MESSAGE_SEVERITY_MESSAGE];
                let filter = D3D12_INFO_QUEUE_FILTER {
                    DenyList: D3D12_INFO_QUEUE_FILTER_DESC {
                        NumSeverities: deny.len() as u32,
                        pSeverityList: deny.as_mut_ptr(),
                        ..Default::default()
                    },
                    ..Default::default()
                };
                queue.PushStorageFilter(&filter).expect("a storage filter");
                queue.ClearStoredMessages();
            }
            let placer: ID3D12Device10 = device.cast().expect("CreatePlacedResource2 (ID3D12Device10)");
            let adapter: IDXGIAdapter = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0))
                .and_then(|f| f.EnumAdapterByLuid(device.GetAdapterLuid()))
                .expect("the device's adapter");
            let mut raw = std::ptr::null_mut();
            larp_d3d12ma_create(device.as_raw(), adapter.as_raw(), BLOCK, 0, &mut raw).ok().expect("the allocator");
            let allocator = Allocator(raw);
            let heaps = || {
                let (mut count, mut bytes, mut spare) = (0u64, 0u64, 0u64);
                larp_d3d12ma_blocks(raw, &mut count, &mut bytes, &mut spare);
                count
            };
            let taken = || {
                let (mut all, mut taken) = (0u64, 0u64);
                larp_d3d12ma_bytes(raw, &mut all, &mut taken);
                taken
            };
            let quiet = |what: &str| {
                if let Some(queue) = &queue {
                    let n = queue.GetNumStoredMessages();
                    assert_eq!(n, 0, "{what}: {n} warnings or errors from the debug layer");
                }
                device.GetDeviceRemovedReason().expect(what);
            };
            // The report's texture: 2048x2048 BC3 with its levels, read 8 to
            // 11 s after the title released it.
            let bc3 = D3D12_RESOURCE_DESC1 {
                Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                Width: 2048,
                Height: 2048,
                DepthOrArraySize: 1,
                MipLevels: 12,
                Format: DXGI_FORMAT_BC3_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
                ..Default::default()
            };
            let size = device.GetResourceAllocationInfo(0, &[plain_desc(&bc3)]).SizeInBytes;
            // A texture placed as `crate::resource` `host_texture` places it:
            // its heap (as a pointer) and the texture.
            let place = || -> (usize, ID3D12Resource) {
                let mut desc = bc3;
                let info = device.GetResourceAllocationInfo(0, &[plain_desc(&desc)]);
                let piece = piece_for(&allocator, &device, &mut desc, info.SizeInBytes, info.Alignment, true, true)
                    .expect("a piece");
                let heap = piece.heap().as_raw() as usize;
                let mut texture: Option<ID3D12Resource> = None;
                placer
                    .CreatePlacedResource2(
                        piece.heap(),
                        piece.offset(),
                        &desc,
                        D3D12_BARRIER_LAYOUT_COMMON,
                        None,
                        None,
                        &mut texture,
                    )
                    .expect("a texture placed in the piece");
                let texture = texture.expect("a texture placed in the piece");
                assert!(piece.attach(&texture), "the texture holds its piece");
                (heap, texture)
            };

            let (heap_a, a) = place();
            let (heap_b, b) = place();
            assert_eq!(heap_a, heap_b, "two textures of this size share a heap");
            assert_eq!(heaps(), 1);
            let held = taken();
            assert_eq!(held, 2 * size);
            quiet("two textures placed");

            // The title releases one: its piece goes back, its heap stays
            // while the other has a piece of it.
            drop(a);
            assert_eq!(taken(), held - size, "the released texture's piece went back to the allocator");
            assert_eq!(heaps(), 1, "the heap stays while another texture has a piece of it");

            // The next texture takes free space of that heap: no new heap.
            let (heap_c, c) = place();
            assert_eq!(heap_c, heap_a, "the next texture is placed in the heap there is");
            assert_eq!(heaps(), 1, "no heap made for it");
            assert_eq!(taken(), held);

            // A piece no texture took goes back.
            let mut desc = bc3;
            let piece = piece_for(&allocator, &device, &mut desc, size, 64 << 10, true, true).expect("a piece");
            assert_eq!(taken(), held + size);
            drop(piece);
            assert_eq!(taken(), held, "a piece no texture took went back");

            // Several heaps' worth, then every texture gone: the heaps go
            // back by the allocator's rule, at most one empty heap kept.
            let many: Vec<_> = (0..2 * (BLOCK / size) + 1).map(|_| place()).collect();
            assert!(heaps() >= 2, "{} heaps for {} textures", heaps(), many.len() + 2);
            quiet("several heaps of textures placed");
            drop((b, c, many));
            assert_eq!(taken(), 0, "every piece went back");
            assert!(heaps() <= 1, "{} empty heaps kept: none is held past the allocator's rule", heaps());
            quiet("every texture released");
        }
    }
}
