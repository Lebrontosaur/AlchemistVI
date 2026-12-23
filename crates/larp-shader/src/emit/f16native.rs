//! The console's f32 -> f16 narrowing toward zero (`v_cvt_pkrtz_f16_f32`, results of 16-bit
//! float operations while MODE rounds toward zero) as a shorter sequence that gives the same
//! bits as the emulation in `Lower::f16_bits` for every input (`Lower::f16_short_rtz`).
//!
//! What it saves: the emulation's path for results below the smallest normal half (a variable
//! shift of the mantissa, about twenty operations) becomes one exact scaling (the exponent
//! field moved up by 24), a `Round_z` and an `fptoui`. Only operations whose results D3D fixes
//! exactly are used, so the bits cannot differ by card: the host's own half conversion is not
//! fixed (D3D lets it round toward zero where the console rounds to nearest even). It applies
//! where the host has no `legacyF32ToF16` fast path (`host_float_bits` bit 3), which already
//! gives the toward-zero bits on a card whose conversion does. Nearest-even narrowing has its
//! own short form (`Lower::f16_bits_rne`).

/// `LARP_F16_NATIVE` (default on; `0`, `off`, `false` or `no` turns it off): whether the short
/// toward-zero narrowing is emitted. A switch of the translation (`crate::SWITCHES`).
pub(crate) fn live() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        !std::env::var("LARP_F16_NATIVE").is_ok_and(|v| matches!(v.trim(), "0" | "off" | "false" | "no"))
    })
}

/// The emulation and the short form on the bits, toward zero, as the lowering emits them.
#[cfg(test)]
mod model {
    pub fn emulated(x: u32) -> u32 {
        let sign = (x >> 16) & 0x8000;
        let a = x & 0x7FFF_FFFF;
        let rebased = a.wrapping_sub(0x3800_0000);
        let normal = rebased >> 13;
        let normal = if normal >= 0x7C00 { 0x7BFF } else { normal };
        let normal = if a == 0x7F80_0000 { 0x7C00 } else { normal };
        let e = a >> 23;
        let s = 126u32.wrapping_sub(e).min(31);
        let mant = if e == 0 { 0 } else { (a & 0x7F_FFFF) | 0x80_0000 };
        let den = mant.wrapping_shr(s);
        let r = if a < 0x3880_0000 { den } else { normal };
        let r = if a > 0x7F80_0000 { ((a >> 13) & 0x3FF) | 0x7E00 } else { r };
        r | sign
    }

    pub fn short(x: u32) -> u32 {
        let sign = (x >> 16) & 0x8000;
        let a = x & 0x7FFF_FFFF;
        let normal = a.wrapping_sub(0x3800_0000) >> 13;
        let normal = if normal >= 0x7C00 { 0x7BFF } else { normal };
        let normal = if a == 0x7F80_0000 { 0x7C00 } else { normal };
        // `Round_z` and `fptoui` of the f32 whose exponent field is 24 higher.
        let scaled = f32::from_bits(a.wrapping_add(0x0C00_0000));
        let den = scaled.trunc() as u32;
        let r = if a < 0x3880_0000 { den } else { normal };
        let r = if a > 0x7F80_0000 { ((a >> 13) & 0x3FF) | 0x7E00 } else { r };
        r | sign
    }
}

#[cfg(test)]
mod tests {
    use super::model::{emulated, short};

    fn on_threads(first: u32, end: u32, check: impl Fn(u32) + Sync) {
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get()) as u32;
        let chunk = (end - first).div_ceil(threads);
        std::thread::scope(|s| {
            for t in 0..threads {
                let (from, check) = (first + t * chunk, &check);
                s.spawn(move || (from..from.saturating_add(chunk).min(end)).for_each(check));
            }
        });
    }

    /// Every f32 the two forms can differ on (every magnitude below the smallest normal half,
    /// where the denormal path is taken, with the exponents that reach it) and a spread over
    /// all the others, both signs.
    #[test]
    fn the_short_form_gives_the_emulations_bits() {
        // Magnitudes below 2^-25 give 0 either way, which the spread and the edge below cover.
        on_threads(0x3300_0000, 0x3900_0000, |a| {
            for x in [a, a | 0x8000_0000] {
                assert_eq!(short(x), emulated(x), "{x:#010x}");
            }
        });
        let spread = (0..=u32::MAX).step_by(65_537);
        let specials = [
            0, 1, 0x007F_FFFF, 0x0080_0000, 0x7F80_0000, 0x7F80_0001, 0x7FC0_0000, 0x7FFF_FFFF, 0x477F_E000,
            0x477F_F000, 0x4780_0000, 0x3380_0000, 0x3380_0001, 0x387F_E000, 0x3880_0000,
        ];
        for x in (0..0x3300_0000u32).step_by(997).chain(spread).chain(specials) {
            for x in [x, x | 0x8000_0000] {
                assert_eq!(short(x), emulated(x), "{x:#010x}");
            }
        }
    }

    /// The denormal half is the largest whole count of 2^-24 not above the magnitude: worked
    /// out in f64, which holds every f32 times 2^24 exactly.
    #[test]
    fn halves_below_the_smallest_normal_truncate_to_units_of_two_to_the_minus_24() {
        on_threads(0, 0x3880_0000, |a| {
            let units = (f64::from(f32::from_bits(a)) * 16_777_216.0).floor() as u32;
            // An f32 denormal reads as zero, as the emulation reads it (they truncate to 0 anyway).
            assert_eq!(short(a), units, "{a:#010x}");
            assert_eq!(short(a | 0x8000_0000), units | 0x8000, "{a:#010x}");
        });
    }
}
