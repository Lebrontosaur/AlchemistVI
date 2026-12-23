//! Small device-local buffers that are written before they are read, placed
//! in the heaps of [`crate::heaps`] (`LARP_CARD_POOL`, on by default; `0`
//! disables).
//!
//! A committed buffer in the card's memory costs a kernel allocation, and
//! 64 KiB or more of VRAM (256 KiB on AMD), even for a 256-byte indirect
//! budget or a few dozen bytes of piece hashes. A buffer of at most
//! [`MOST`] bytes is cut instead from a `Kind::Card` heap, packed with its
//! neighbours (64 KiB pieces, the fullest heap first), and its piece goes back
//! when the host destroys it, which waits for the submissions that name it
//! (`crate::host::retire`). `heaps` already is the pool for the layer's
//! card-local buffers, so this module only decides which buffers go there
//! and passes the card-memory trim on; it holds no heaps of its own.
//!
//! What a piece holds when it is taken again is what the buffer before it
//! held: only buffers whose taker writes every byte it reads later may use
//! this (title buffer copies that may be read unwritten stay committed).

use windows::Win32::Graphics::Direct3D12::*;

/// Largest buffer placed here (four 64 KiB pieces).
pub(crate) const MOST: u64 = 256 << 10;

/// Whether small overwrite-before-read device-local buffers use heaps
/// (`LARP_CARD_POOL=0` disables).
pub(crate) fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| larp_core::switch::asked("LARP_CARD_POOL").unwrap_or(true))
}

/// Whether a buffer of `size` bytes is one this module places.
pub(crate) fn eligible(size: u64) -> bool {
    size != 0 && size <= MOST
}

/// A device-local unordered-access buffer of `size` bytes cut from a card
/// heap, starting in `D3D12_RESOURCE_STATE_COMMON` (contents undefined: the
/// taker writes before it reads). `None` if disabled, larger than [`MOST`],
/// or the heap or buffer could not be made; the caller makes a committed one.
pub(crate) fn buffer(device: &ID3D12Device, pool: crate::hostmem::Pool, size: u64) -> Option<ID3D12Resource> {
    if !on() || !eligible(size) {
        return None;
    }
    crate::heaps::buffer(
        device,
        crate::heaps::Kind::Card,
        pool,
        size,
        D3D12_RESOURCE_STATE_COMMON,
        D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
    )
}

/// Releases the empty card heaps beyond `keep_empty` spares per kind (the
/// pool's blocks are `crate::heaps`' heaps). Returns the bytes released.
#[allow(dead_code, reason = "the card-memory trim (`crate::cardmem::trim`) calls it")]
pub(crate) fn trim(keep_empty: usize) -> u64 {
    crate::heaps::drain_empty_card_heaps(keep_empty)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_nonempty_buffers_up_to_four_pieces_are_placed() {
        assert!(!eligible(0));
        assert!(eligible(1));
        assert!(eligible(MOST));
        assert!(!eligible(MOST + 1));
        assert_eq!(MOST, 4 * (64 << 10));
    }
}
