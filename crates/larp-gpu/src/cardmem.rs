//! The card's memory as one budget for the whole layer: what the system
//! allows, what the layer aims to stay under, and what each pool may be
//! asked to give up for it.
//!
//! The system accounts a budget of the card's own memory to the process and
//! does not refuse what goes past it: it moves the excess to the PC's
//! memory, the card then reads it from there, and frames take seconds until
//! the device is removed (two release runs on a card with a budget of
//! 7.1 GB, as a Series S: 11.8 and 13.6 GB in use at the removal). Nothing
//! of the title's sizes itself by the host's card (its budgets are constants
//! by console), so the bound is the layer's to keep. `crate::hostmem` is
//! the account of what each pool holds; this module is what is done with it.
//!
//! **The figures.** The system's budget and use ([`figures`]) are asked once
//! a frame and held: every reader in a frame goes by the same figures, and
//! a copy made on a title thread costs no call into the system. The launch
//! may name a lower budget (`larp run --card-budget`, [`ask`]): for a
//! card other programs share, and for a run on a large card that is to
//! behave as a small one.
//!
//! **The target** is the budget less a margin ([`Figures::target`]): the
//! system's budget moves by hundreds of MB while a title runs, and what no
//! pool names (the runtime's and the driver's own) grows with it. The layer
//! aims to keep the use at or under the target.
//!
//! **The classes.** A pool is of one class ([`Class`]), which says what is
//! done with it when the use nears the target, in this order:
//! - a cache is dropped (the kept mip textures, `crate::mips` `Store::trim`;
//!   free space of the layer's heaps);
//! - what can be placed in the PC's memory instead is placed there
//!   ([`may_place`], asked when a copy is made);
//! - the title's own demand is left to the title, which bounds it by its
//!   stream budget: that budget stepped down while the world ran had the
//!   title retry refused loads tens of thousands of times a frame and shed
//!   slowly, so nothing here moves it; the player can ask for coarser
//!   streamed textures (the texture detail, [`ask_texture_drop`]), and the
//!   streaming pressure ([`Pressure`]) thins far textures first while the
//!   pool refuses or the card is past its target, which the title then
//!   streams by its own level choice;
//! - the rest is required and is never refused.
//!
//! What was given up is counted in every build and said with the account's
//! line ([`line`]).

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

use crate::hostmem::Pool;

pub(crate) mod trim;

/// What may be done with a pool's memory when the use nears the target
/// (module comment), in the order it is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Class {
    /// Held to save work, made again from what the title or the layer still
    /// has: dropped first.
    Cache = 0,
    /// On the card for speed, with a variant in the PC's memory.
    Placeable,
    /// What the title streams, bounded by its own stream budget.
    TitleDemand,
    /// What the title's frame cannot do without.
    Required,
}

/// Every class, in [`Class`]'s order, with its name in the line.
pub(crate) const CLASSES: [(Class, &str); 4] = [
    (Class::Cache, "cache"),
    (Class::Placeable, "placeable"),
    (Class::TitleDemand, "the title's streaming"),
    (Class::Required, "required"),
];

/// The class of `pool`'s memory on the card. The streamed textures are two
/// classes in one pool: the kept ones are a cache, counted apart by the
/// caller (`crate::mips::kept_bytes`).
pub(crate) fn class(pool: Pool) -> Class {
    match pool {
        Pool::Streamed | Pool::Geometry => Class::TitleDemand,
        Pool::Copies | Pool::Bind => Class::Placeable,
        Pool::Textures
        | Pool::FedHeap
        | Pool::RayTracing
        | Pool::FrameGen
        | Pool::Sharpen
        | Pool::Upload
        | Pool::ReadBack
        | Pool::Diagnostics
        | Pool::AliasPool => Class::Required,
    }
}

/// The budget the launch asked for, in bytes; 0: the system's.
static ASKED: AtomicU64 = AtomicU64::new(0);

/// The launch names a budget of the card's memory (`larp run
/// --card-budget`), in bytes: it takes the place of the system's where it
/// is lower. Call before the title runs.
pub fn ask(budget: Option<u64>) {
    ASKED.store(budget.unwrap_or(0), Relaxed);
    if let Some(b) = budget {
        tracing::info!("card memory: budget {} MB (--card-budget); the lower of it and the system's holds", b >> 20);
    }
}

/// The card's memory as the layer goes by it, in bytes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Figures {
    /// The budget: the system's, or the launch's where that is lower.
    pub(crate) budget: u64,
    /// The system's own budget.
    pub(crate) system: u64,
    /// The card's own memory in use, by the system's count.
    pub(crate) used: u64,
    /// The budget is the layer's ceiling ([`ceiling`]).
    pub(crate) ceiling: bool,
    /// What the use is not to pass: past it streamed textures are put in the
    /// PC's memory ([`most_of`]); 0: nothing is.
    pub(crate) most: u64,
}

impl Figures {
    /// The figures by the system's budget and use, the launch's budget (0:
    /// none) and the ceiling (0: none): the lowest budget holds.
    fn of(system: u64, used: u64, asked: u64, ceiling: u64, bounded: bool) -> Self {
        let launch = if asked == 0 { system } else { system.min(asked) };
        let ceiling_holds = ceiling != 0 && ceiling < launch;
        let budget = if ceiling_holds { ceiling } else { launch };
        Figures { budget, system, used, ceiling: ceiling_holds, most: most_of(budget, ceiling, bounded) }
    }

    /// The use is past the ceiling itself, not only the target under
    /// it: the system is about to move memory off the card. On Windows the
    /// system's budget is that line.
    fn past_most(&self) -> bool {
        self.most != 0 && self.used > self.most
    }

    /// What of the streamed textures is to change place now: to the PC's
    /// memory while the use is past the ceiling, and then a batch
    /// ([`ASIDE_BATCH`]) more than it is past by; else back, with the bytes
    /// the card's use may grow by for it: up to a little under the ceiling.
    /// That may be none, and free space in heaps there are is taken all the
    /// same. Not only well under the ceiling: the use stays between the
    /// target and the ceiling for minutes, and what lay in the PC's memory
    /// then is in use each frame, read over the bus.
    fn to_move(&self) -> Option<Move> {
        if self.most == 0 {
            return None;
        }
        if self.used > self.most {
            return Some(Move::Aside(self.used - self.most + ASIDE_BATCH));
        }
        let back_under = self.most.saturating_sub((self.most / 128).max(BACK_MARGIN));
        Some(Move::Back(back_under.saturating_sub(self.used)))
    }

    /// What the layer aims to stay under: the budget less a thirty-second
    /// of it, at least [`MARGIN_LEAST`], and less the burst room of the
    /// frame generation configured ([`fg_headroom`]).
    pub(crate) fn target(&self) -> u64 {
        target_for(self.budget, configured_fg_headroom())
    }

    /// Whether the card's reported use is above the active budget. A zero
    /// budget is no limit.
    pub(crate) fn over_budget(&self) -> bool {
        self.budget != 0 && self.used > self.budget
    }

    /// The free space the streamed textures' heaps are held at while the
    /// use is near the target (`crate::mips` `Store::trim`): what the
    /// textures of the next frames take with no heap made. A sixteenth of
    /// the budget, between [`RESERVE_LEAST`] and [`RESERVE_MOST`].
    pub(crate) fn reserve(&self) -> u64 {
        (self.budget / 16).clamp(RESERVE_LEAST, RESERVE_MOST)
    }
}

/// The most of the card the layer plans with, in bytes of the system's count
/// of its use; 0: no ceiling, the system's budget alone.
///
/// Under Wine on an Arc the system's budget is no bound: it is the process's
/// own use and most of what is free now, so it rises as the use does, and
/// again when the kernel has moved the process's memory to the PC's (that
/// memory still counts as used, and its place on the card as free). There
/// the ceiling is `counted`, what the kernel's count of the whole card
/// leaves the layer (`crate::kernelmem`; 0 until there is one), and until
/// then 49/64 of the card: what is left beside the driver's own memory and a
/// desktop.
///
/// `LARP_CARD_CEILING_MB` (`asked`) sets it in MB on any card, 0 for none. An
/// adapter of under 6 GB has none of its own accord: an integrated one
/// reports only a reservation.
fn ceiling_of(asked: Option<u64>, arc_on_wine: bool, dedicated: u64, counted: u64) -> u64 {
    match asked {
        Some(mb) => mb.saturating_mul(1 << 20),
        None if !arc_on_wine || dedicated < 6 << 30 => 0,
        None if counted != 0 => counted,
        None => dedicated / 64 * 49,
    }
}

/// `LARP_CARD_CEILING_MB`'s value; `None` for what is no number.
fn ceiling_asked(value: Option<&str>) -> Option<u64> {
    value?.trim().parse().ok()
}

/// The ceiling by the kernel's count of the card, in bytes; 0: none yet.
static COUNTED: AtomicU64 = AtomicU64::new(0);

/// The kernel's count of the card leaves the layer `most` bytes, by the
/// system's count of its use: the ceiling from the next look on
/// ([`ceiling_of`]). Said by `crate::kernelmem`, every few seconds.
pub(crate) fn kernel_leaves(most: u64) {
    COUNTED.store(most, Relaxed);
}

/// What the use is not to pass ([`Figures::most`]), from the budget in force
/// and the ceiling (0: none). `bounded`: the system's budget is a bound of
/// itself, as on Windows, where it falls as other programs take the card
/// and never rose with our use (11,349 to 10,657 MB in a run on a B580).
/// Under Wine it is none ([`ceiling_of`]): the ceiling there, if any.
fn most_of(budget: u64, ceiling: u64, bounded: bool) -> u64 {
    if bounded { budget } else { ceiling }
}

/// [`ceiling_of`] now; the switch and the card are read at the first look,
/// which starts the kernel's count where the ceiling goes by it.
fn ceiling(host: &crate::host::Host) -> u64 {
    static BY: std::sync::OnceLock<(Option<u64>, bool, u64)> = std::sync::OnceLock::new();
    let &(asked, arc_on_wine, dedicated) = BY.get_or_init(|| {
        let asked = ceiling_asked(std::env::var("LARP_CARD_CEILING_MB").ok().as_deref());
        // An integrated card has no memory apart from the PC's, whatever size it reports.
        let arc_on_wine = crate::host::is_intel_vendor() && larp_core::wine::on_wine() && !host.is_uma();
        let dedicated = host.adapter_memory();
        if arc_on_wine {
            crate::kernelmem::start(dedicated);
        }
        let c = ceiling_of(asked, arc_on_wine, dedicated, 0);
        if c != 0 {
            tracing::info!(
                "card memory: the layer plans with {} MB of the card at most, whatever the system's budget{} \
                 (LARP_CARD_CEILING_MB sets it, 0 for none)",
                c >> 20,
                if asked.is_none() { ", until the kernel's count of the card says how much" } else { "" }
            );
        }
        (asked, arc_on_wine, dedicated)
    });
    ceiling_of(asked, arc_on_wine, dedicated, COUNTED.load(Relaxed))
}

/// Room left for a map load and the first generated frames on resume, by
/// the frames generated to each of the title's: 384 MB for one, 64 MB more
/// for each further.
pub(crate) fn fg_headroom(generated: u32) -> u64 {
    match generated {
        0 => 0,
        n => (384 + 64 * u64::from(n - 1)) << 20,
    }
}

/// The budget less a thirty-second of it (at least [`MARGIN_LEAST`]) and
/// less the frame generation's `headroom`.
fn target_for(budget: u64, headroom: u64) -> u64 {
    budget.saturating_sub((budget / 32).max(MARGIN_LEAST)).saturating_sub(headroom)
}

/// The frames generated to each of the title's that the layer holds room
/// for: what runs now, or what XeSS-FG's swap chain is set up for (kept
/// through a menu that pauses generation).
fn configured_fg_headroom() -> u64 {
    fg_headroom(crate::dlssfg::generated_each().max(crate::xess::fg::reserved_generated_each()))
}

/// The least margin between the budget and the target. (A sixteenth of the
/// budget, at least 256 MB, held a 6 GB card at 4.7-4.8 GB of a budget of
/// 5226 MB that never moved, with streamed textures thinned for want of
/// room.)
const MARGIN_LEAST: u64 = 160 << 20;
/// The bounds of [`Figures::reserve`].
const RESERVE_LEAST: u64 = 256 << 20;
const RESERVE_MOST: u64 = 1 << 30;

/// How long figures are held when no frame begins (a load).
const HELD: Duration = Duration::from_millis(50);

/// The last look at the system: the frame and the time of it, what it
/// gave, and the bytes of the streamed textures' heaps then.
#[derive(Clone, Copy, Default)]
struct Look {
    frame: u64,
    at: Option<Instant>,
    figures: Option<Figures>,
    heaps: u64,
    /// The frame the use first passed the target with the frame generation
    /// headroom in it, and the one it first passed the ordinary margin
    /// ([`target_for`] with none), each unbroken since.
    over_since: Option<u64>,
    margin_since: Option<u64>,
}

static LOOK: Mutex<Look> =
    Mutex::new(Look { frame: 0, at: None, figures: None, heaps: 0, over_since: None, margin_since: None });

/// The figures of this frame and the streamed textures' heaps' bytes at the
/// look that gave them; the system is asked at the first call of a frame
/// (and after [`HELD`] where none begins). `None`: the system reports none,
/// or no host is made yet (the frame line's telemetry asks too, and must
/// not make one).
fn look() -> (Option<Figures>, u64) {
    // The trim thread reads the last look and never makes one: a look resets the frame's placement
    // accounting and asks the system.
    if trim::on_trim_thread() {
        return LOOK.try_lock().map_or((None, 0), |l| (l.figures, l.heaps));
    }
    // Before the look is kept: a later caller with a host gets its own.
    let Some(host) = crate::host::host_if_initialized() else {
        return (None, 0);
    };
    let frame = crate::frame::current();
    let mut l = LOOK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if l.at.is_some_and(|at| l.frame == frame && at.elapsed() < HELD) {
        return (l.figures, l.heaps);
    }
    let asked = ASKED.load(Relaxed);
    let ceiling = ceiling(host);
    // Intel's discrete cards only. An integrated card's memory is the PC's: there is nowhere to
    // put a texture aside.
    let bounded = crate::host::is_intel_vendor() && !larp_core::wine::on_wine() && !host.is_uma();
    let figures = host.video_memory().map(|[system, used, ..]| Figures::of(system, used, asked, ceiling, bounded));
    l.record(frame, figures);
    l.heaps = crate::texheap::bytes().map_or(0, |[heaps, _]| heaps);
    PLACED_SINCE.store(0, Relaxed);
    l.at = Some(Instant::now());
    add(LOOKS, 1);
    if l.figures.is_some_and(|f| f.used > f.target()) {
        add(LOOKS_OVER, 1);
    }
    let (figures, heaps) = (l.figures, l.heaps);
    drop(l);
    crate::texheap::keep_empty(spare_bytes_for(figures, crate::texheap::empty_bytes(), crate::texheap::block_bytes()));
    (figures, heaps)
}

/// The most bytes of empty heaps the streamed textures' pools keep
/// together, however much room the card has.
pub(crate) const SPARE_MOST: u64 = 1 << 30;
/// The bytes of empty heaps the pools keep together however tight the card
/// is: the two heaps emptied last.
#[cfg(test)]
pub(crate) const SPARE_LEAST: u64 = 2 * crate::texheap::BLOCK;

/// How many bytes of empty heaps the streamed textures' pools keep
/// together, by the card's room: half of what the use other than the
/// `kept` empty heaps leaves under the target, between [`SPARE_LEAST`] and
/// [`SPARE_MOST`]; with no figures, [`SPARE_LEAST`]. The kept heaps are
/// left out of the use so that keeping them does not shrink their own
/// allowance, and held to half the room they leave the other half to the
/// textures to come. Said to the allocator at each look (`crate::texheap`
/// `keep_empty`), the one place the layer reads the use against the target
/// once a frame.
pub(crate) fn spare_bytes_for(figures: Option<Figures>, kept: u64, block: u64) -> u64 {
    let least = block.saturating_mul(2).min(SPARE_MOST);
    let mult = if block <= (4 << 20) { 4 } else { 16 };
    let most = block.saturating_mul(mult).clamp(least, SPARE_MOST);
    let room = figures.map_or(0, |f| {
        f.target().saturating_sub(f.used.saturating_sub(kept))
    });
    (room / 2).clamp(least, most)
}

#[cfg(test)]
pub(crate) fn spare_bytes(figures: Option<Figures>, kept: u64) -> u64 {
    spare_bytes_for(figures, kept, crate::texheap::BLOCK)
}

/// The card's memory as the layer goes by it this frame; `None`: the
/// system reports no figures.
pub(crate) fn figures() -> Option<Figures> {
    look().0
}

/// Last available sample for logging. Calling look here could refresh the
/// budget and reset the allocation counters just to produce a report.
pub(crate) fn last_figures() -> Option<Figures> {
    LOOK.try_lock().ok()?.figures
}

/// The texture detail the player asked for (`larp_game` `settings.rs`
/// `Target::TextureDetail`): how many levels below the title's choice every
/// streamed texture is asked for, 0 to 2. The title's own band choice is
/// replaced whole by one that takes this many bands off its answer
/// (`apps/larp` `hooks.rs` `stream_band`); the title then drops the
/// levels through its own jobs and sets its own views. Textures loaded
/// whole with their resource have no bands and keep every level.
static TEXTURE_DROP: AtomicU64 = AtomicU64::new(0);

/// Whether the title's band choice is the layer's (`stream_band` placed).
static TEXTURE_DROP_PLACED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The player's texture detail: `levels` below the title's choice.
pub fn ask_texture_drop(levels: u32) {
    let levels = levels.min(MOST_TEXTURE_DROP);
    if TEXTURE_DROP.swap(u64::from(levels), Relaxed) != u64::from(levels) {
        tracing::info!("card memory: streamed textures {levels} levels below the title's choice");
    }
}

/// The most levels [`ask_texture_drop`] takes: the bands are four, and the
/// coarsest stays.
const MOST_TEXTURE_DROP: u32 = 2;

/// The levels below the title's choice; read at every band the title
/// chooses.
pub fn texture_drop() -> u32 {
    TEXTURE_DROP.load(Relaxed) as u32
}

/// The levels below the title's choice for a texture the title put in
/// `band` (0 the coarsest, 3 the finest and nearest): the player's texture
/// detail, or the streaming pressure's where that asks for more
/// ([`Pressure`]). Called at every band the title chooses; the pressure is
/// stepped by the frame ([`pressure_tick`]), not here: the title chooses
/// bands only when it looks at a texture again, which may be seldom.
pub fn band_drop(band: u32) -> u32 {
    BAND_CALLS.fetch_add(1, Relaxed);
    texture_drop().max(adaptive_drop(PRESSURE_LEVEL.load(Relaxed) as u32, band))
}

/// Bands chosen since the start, for the pressure's periodic line.
static BAND_CALLS: AtomicU64 = AtomicU64::new(0);

/// The levels the streaming pressure `level` takes off a texture in `band`:
/// the farthest bands first, the nearest last, so what is in front of the
/// camera keeps its detail longest.
///
/// | level | bands 0-1 (far) | band 2 | band 3 (near) |
/// |-------|-----------------|--------|---------------|
/// | 0     | 0               | 0      | 0             |
/// | 1     | 1               | 0      | 0             |
/// | 2     | 1               | 1      | 0             |
/// | 3     | 2               | 1      | 1             |
/// | 4     | 2               | 2      | 2             |
pub(crate) fn adaptive_drop(level: u32, band: u32) -> u32 {
    let far = band <= 1;
    match level {
        0 => 0,
        1 => u32::from(far),
        2 => u32::from(band <= 2),
        3 => 1 + u32::from(far),
        _ => MOST_TEXTURE_DROP,
    }
}

/// The streaming pressure: how far the streamed textures are thinned below
/// the title's choice, by distance ([`adaptive_drop`]), so the title's
/// streamed pool and the card hold what is near and needed now.
///
/// The title's streaming is sized for a console's memory. On a small card
/// its pool fills, and the title then retries the loads refused at the
/// pool's budget without end: tens of millions of refusals a minute, each
/// under its pager's lock, the CPU spent on them and the refused models
/// (roads, faces) and their lighting left out (#3080). Thinning far textures
/// gives that room back to what is near, which the title then streams by its
/// own jobs; its own priorities and prefetch by motion stay its own.
///
/// Stepped once a frame: up one level after [`RAISE_FRAMES`] frames in a row
/// with refusals at the pool's budget or the card below its
/// [pressure floor](CardPressure::floor). Down one after a calm of
/// [`LOWER_FRAMES`] frames without refusals above the card's floor.
/// Emergency levels (3 and 4) need confirmed room below the usual margin;
/// the frame generation's reserve alone allows recovery to level 2, even
/// with a busy pool. The calm asked for doubles each time a lowering is
/// undone within its bounce window ([`BOUNCE_FRAMES`], or
/// [`EMERGENCY_BOUNCE_FRAMES`] after an emergency level), up to
/// [`MOST_BOUNCES`] doublings, and halves for each full window a lowering
/// holds. A card with room stays at level 0: nothing changes there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Pressure {
    pub(crate) level: u32,
    /// Frames in a row under pressure, and calm.
    hot: u32,
    calm: u32,
    /// Lowerings undone soon after, which lengthen the calm asked for.
    bounces: u32,
    /// Frames since the last lowering (saturating); `u32::MAX` once it was
    /// undone, or before the first.
    since_lower: u32,
    /// Whether the last lowering stepped down from an emergency level.
    lowered_emergency: bool,
}

/// One frame's figures for [`Pressure::step`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sample {
    /// Hand-outs refused at the pool's budget or for room since the last step.
    pub(crate) refused: u64,
    /// The pool's use in thousandths of its budget.
    pub(crate) pool_milli: u64,
    /// Where the card's use stands.
    pub(crate) card: CardPressure,
}

/// Where the card's use stands against its target, by [`Look::pressure`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CardPressure {
    /// No usable budget: no signal, and no room confirmed.
    Unknown,
    /// Under the target.
    Clear,
    /// Past the target only by the frame generation's burst room.
    FgReserve,
    /// Past the ordinary margin, for fewer than [`SUSTAINED_FRAMES`] frames.
    Margin,
    /// Past the ordinary margin for [`SUSTAINED_FRAMES`] frames in a row, or
    /// past the layer's ceiling (`Figures::past_most`, under Wine).
    Sustained,
    /// Past the budget itself: the system is about to page.
    OverBudget,
}

impl CardPressure {
    /// The least level this pressure holds the streaming at.
    pub(crate) fn floor(self) -> u32 {
        match self {
            Self::Unknown | Self::Clear => 0,
            Self::FgReserve | Self::Margin => CARD_OVER,
            Self::Sustained => EMERGENCY,
            Self::OverBudget => MOST_PRESSURE,
        }
    }
}

pub(crate) const MOST_PRESSURE: u32 = 4;
/// Keep the nearest band whole for short excursions into the margin.
const CARD_OVER: u32 = 2;
const EMERGENCY: u32 = 3;
/// Frames in a row past the ordinary margin that make it sustained.
const SUSTAINED_FRAMES: u64 = 300;
const RAISE_FRAMES: u32 = 8;
const LOWER_FRAMES: u32 = 150;
const BOUNCE_FRAMES: u32 = 300;
// Leaving level 3 resets the margin streak. Returning on sustained
// pressure takes SUSTAINED_FRAMES + RAISE_FRAMES - 1 frames (307).
const EMERGENCY_BOUNCE_FRAMES: u32 = 600;
const MOST_BOUNCES: u32 = 3;

impl Default for Pressure {
    fn default() -> Self {
        Self::NEW
    }
}

impl Pressure {
    /// At level 0, with no lowering behind it.
    const NEW: Pressure =
        Pressure { level: 0, hot: 0, calm: 0, bounces: 0, since_lower: u32::MAX, lowered_emergency: false };

    /// Steps by one frame's figures; the new level if it changed.
    pub(crate) fn step(&mut self, s: Sample) -> Option<u32> {
        self.since_lower = self.since_lower.saturating_add(1);
        // The first raise undoes the last lowering. Use the same window for
        // both decisions so an expired lowering cannot count on a later raise.
        let bounce_frames = if self.lowered_emergency { EMERGENCY_BOUNCE_FRAMES } else { BOUNCE_FRAMES };
        // The lowering held: ask for less calm again, at any level. A small
        // card rarely reaches level 0.
        if self.since_lower != u32::MAX && self.since_lower.is_multiple_of(bounce_frames) {
            self.bounces = self.bounces.saturating_sub(1);
        }
        let floor = if s.refused > 0 { MOST_PRESSURE } else { s.card.floor() };
        if self.level < floor {
            self.calm = 0;
            self.hot += 1;
            if self.hot >= RAISE_FRAMES {
                self.hot = 0;
                if self.since_lower < bounce_frames {
                    self.bounces = (self.bounces + 1).min(MOST_BOUNCES);
                    // One lowering is undone once, and earns no decay.
                    self.since_lower = u32::MAX;
                }
                self.level += 1;
                return Some(self.level);
            }
            return None;
        }
        self.hot = 0;
        // Neither an unknown budget nor a brief dip out of sustained
        // pressure confirms enough room to restore near mips.
        let needs_room = self.level >= EMERGENCY || s.pool_milli >= 900;
        let has_room = matches!(s.card, CardPressure::Clear | CardPressure::FgReserve);
        if self.level == floor || (needs_room && !has_room) {
            self.calm = 0;
            return None;
        }
        self.calm += 1;
        if self.level > 0 && self.calm >= LOWER_FRAMES << self.bounces {
            self.calm = 0;
            self.lowered_emergency = self.level >= EMERGENCY;
            self.level -= 1;
            self.since_lower = 0;
            return Some(self.level);
        }
        None
    }
}

impl Look {
    /// Takes the figures of `frame`. A streak counts only frames in a row
    /// (a repeat of the same frame does not advance it, a skipped one
    /// breaks it).
    fn record(&mut self, frame: u64, figures: Option<Figures>) {
        self.record_with_headroom(frame, figures, configured_fg_headroom());
    }

    fn record_with_headroom(&mut self, frame: u64, figures: Option<Figures>, headroom: u64) {
        let consecutive = frame == self.frame || frame == self.frame.saturating_add(1);
        let streak = |since: Option<u64>, active: bool| {
            active.then_some(if consecutive { since.unwrap_or(frame) } else { frame })
        };
        let card = pressure_figures(figures);
        let above_target = |room| card.is_some_and(|f| f.used > target_for(f.budget, room));
        self.over_since = streak(self.over_since, above_target(headroom));
        self.margin_since = streak(self.margin_since, above_target(0));
        self.frame = frame;
        self.figures = figures;
    }

    /// Only a real budget overrun asks for level 4 without refusals; time
    /// inside the ordinary margin (without the frame generation's room)
    /// counts toward sustained pressure, which asks for level 3. Under
    /// Wine, the use past the layer's ceiling is sustained at once.
    fn pressure(&self) -> CardPressure {
        let Some(f) = pressure_figures(self.figures) else { return CardPressure::Unknown };
        if f.over_budget() {
            return CardPressure::OverBudget;
        }
        if larp_core::wine::on_wine() && f.past_most() {
            return CardPressure::Sustained;
        }
        match self.margin_since {
            Some(first) if self.frame.saturating_sub(first) >= SUSTAINED_FRAMES - 1 => CardPressure::Sustained,
            Some(_) => CardPressure::Margin,
            None if self.over_since.is_some() => CardPressure::FgReserve,
            None => CardPressure::Clear,
        }
    }
}

/// A zero budget gives no pressure signal.
fn pressure_figures(card: Option<Figures>) -> Option<Figures> {
    card.filter(|f| f.budget != 0)
}

/// Where the card's use stands now, by the frame's look.
fn card_pressure() -> CardPressure {
    let _ = look();
    LOOK.lock().unwrap_or_else(std::sync::PoisonError::into_inner).pressure()
}

/// [`Pressure::level`], read at every band.
static PRESSURE_LEVEL: AtomicU64 = AtomicU64::new(0);
/// The frame the pressure was last stepped in.
static PRESSURE_FRAME: AtomicU64 = AtomicU64::new(u64::MAX);
/// The pressure and the refusal count at its last step.
static PRESSURE: Mutex<(Pressure, u64)> = Mutex::new((Pressure::NEW, 0));

/// Steps the pressure once for the title's frame `frame`; called as the
/// frame begins (`crate::frame`). A second call for the same frame does
/// nothing.
pub(crate) fn pressure_tick(frame: u64) {
    let last = PRESSURE_FRAME.load(Relaxed);
    if last == frame || PRESSURE_FRAME.compare_exchange(last, frame, Relaxed, Relaxed).is_err() {
        return;
    }
    trim::start();
    let Some((refused_total, used, budget)) = crate::pager::pressure_sample() else { return };
    let Ok(mut g) = PRESSURE.try_lock() else { return };
    let (p, seen) = &mut *g;
    let refused = refused_total.saturating_sub(*seen);
    *seen = refused_total;
    let card = card_pressure();
    let card_over = card.floor() != 0;
    let pool_milli = if budget == 0 { 0 } else { (u128::from(used) * 1000 / u128::from(budget)) as u64 };
    if frame % 600 == 0 {
        tracing::debug!(
            level = p.level,
            pool_mb = used >> 20,
            budget_mb = budget >> 20,
            refused,
            ?card,
            bands = BAND_CALLS.load(Relaxed),
            "streaming pressure"
        );
    }
    let before = p.level;
    if let Some(level) = p.step(Sample { refused, pool_milli, card }) {
        PRESSURE_LEVEL.store(u64::from(level), Relaxed);
        if level > before {
            trim::wake();
        }
        tracing::info!(
            level,
            pool_mb = used >> 20,
            budget_mb = budget >> 20,
            refused,
            card_over,
            card_over_budget = card == CardPressure::OverBudget,
            "streaming pressure: far streamed textures thinned to level {level} of {MOST_PRESSURE} (0: as the title \
             chooses); the nearest keep their detail longest"
        );
    }
    // The cold textures' demotion makes D3D12 residency calls: the trim
    // thread does it where it runs.
    if frame % 60 == 0 && !trim::demotes_cold_textures() {
        crate::resource::demote_cold_textures();
    }
}

/// The streaming pressure's level now, for the menu and the panel.
pub fn pressure_level() -> u32 {
    PRESSURE_LEVEL.load(Relaxed) as u32
}

/// The title's band choice is the layer's: [`ask_texture_drop`] reaches it.
pub fn texture_drop_placed() {
    TEXTURE_DROP_PLACED.store(true, Relaxed);
}

/// The texture detail's line for the menu: empty when it takes effect.
pub fn texture_drop_status() -> String {
    if TEXTURE_DROP_PLACED.load(Relaxed) {
        String::new()
    } else {
        larp_core::i18n::text("status.texture_drop_inactive").to_owned()
    }
}

/// Whether the streamed textures' heaps may grow by `bytes`: the use, with
/// what those heaps grew by since the frame's look, stays at or under the
/// target. With no figures, they may.
pub(crate) fn may_grow(bytes: u64) -> bool {
    let (Some(f), at_look) = look() else { return true };
    let grown = crate::texheap::bytes().map_or(0, |[heaps, _]| heaps.saturating_sub(at_look));
    f.used + grown + bytes <= f.target()
}

/// What is put aside beyond what the use is past the ceiling by: the ones
/// held longest leave room for those just streamed, which found none.
const ASIDE_BATCH: u64 = 64 << 20;
/// The least the use stays under the ceiling by as textures come back.
const BACK_MARGIN: u64 = 64 << 20;

/// A change of place for streamed textures ([`Figures::to_move`]): the bytes
/// to put aside, or those the card's use may grow by as they come back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Move {
    Aside(u64),
    Back(u64),
}

/// `LARP_TEXTURES_ASIDE=0`: no streamed texture is put in the PC's memory.
fn aside_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_TEXTURES_ASIDE").ok().and_then(|v| larp_core::switch::on_off(&v)) != Some(false))
}

/// Whether a streamed texture that finds no room in the heaps on the card is
/// put in the PC's memory, rather than a heap of `bytes` made on the card:
/// with it the use would pass the ceiling. Past it the kernel moves memory
/// of its own choice, a render target as soon as a far texture; this way
/// what moves is a texture, and it comes back ([`to_move`]).
pub(crate) fn may_put_aside(bytes: u64) -> bool {
    if !aside_on() {
        return false;
    }
    let (Some(f), at_look) = look() else { return false };
    let grown = crate::texheap::bytes().map_or(0, |[heaps, _]| heaps.saturating_sub(at_look));
    f.most != 0 && f.used + grown + bytes > f.most
}

/// What of the streamed textures is to change place ([`Figures::to_move`]).
pub(crate) fn to_move() -> Option<Move> {
    if aside_on() { figures()?.to_move() } else { None }
}

/// Whether a copy of title memory of `bytes` may be made in the card's
/// memory instead of the PC's (`crate::shadow`): with it the use stays
/// under four fifths of the budget. Copies are made as the world loads,
/// before its textures and targets are on the card: the fifth is theirs.
/// With no figures, it may. What was allowed since the frame's look is
/// counted with the use: a load makes many copies between two looks.
pub(crate) fn may_place(bytes: u64) -> bool {
    use std::sync::atomic::Ordering::{AcqRel, Acquire};
    let Some(f) = figures() else { return true };
    let limit = copy_placement_cap(f.budget, feature_reserve_bytes(reserved_fg_generated()));
    PLACED_SINCE
        .fetch_update(AcqRel, Acquire, |cur| {
            let next = cur.checked_add(bytes)?;
            (f.used.saturating_add(next) <= limit).then_some(next)
        })
        .is_ok()
}

/// The frames generated to each of the title's that the layer holds room
/// for ([`fg_headroom`]'s count).
fn reserved_fg_generated() -> u32 {
    crate::dlssfg::generated_each().max(crate::xess::fg::reserved_generated_each())
}

const FG_BASE_ROOM: u64 = 512 << 20;
const FG_EXTRA_FRAME_ROOM: u64 = 128 << 20;
/// What a card under [`SHARE_UNDER`] keeps from the copies however little
/// is on: its own targets and what the driver makes for itself.
const TIGHT_COPY_ROOM: u64 = 512 << 20;

/// What frame generation's runtime makes for itself on the card, in no pool
/// of `hostmem`: its resources and the input copies it holds. An estimate:
/// 512 MB for one generated frame, 128 MB more for each of the next two. 0
/// with generation off.
fn feature_reserve_bytes(fg_generated_each: u32) -> u64 {
    if fg_generated_each == 0 {
        return 0;
    }
    let extra = u64::from(fg_generated_each.saturating_sub(1).min(2));
    FG_BASE_ROOM + extra * FG_EXTRA_FRAME_ROOM
}

/// The use a copy may take the card's to: four fifths of the budget, less
/// the frame generation's reserve, and on a card under [`SHARE_UNDER`] less
/// at least [`TIGHT_COPY_ROOM`]; never under half the budget. A copy past it
/// is placed in the PC's memory.
fn copy_placement_cap(budget: u64, features: u64) -> u64 {
    let room = if budget >= SHARE_UNDER { features } else { features.max(TIGHT_COPY_ROOM) };
    (budget / 10 * 8).saturating_sub(room).max(budget / 2)
}

/// Releases a prior [`may_place`] reservation when the card allocation did not happen.
pub(crate) fn unplace(bytes: u64) {
    let _ = PLACED_SINCE.fetch_update(Relaxed, Relaxed, |cur| Some(cur.saturating_sub(bytes)));
}

/// Whether the card's budget is under [`SHARE_UNDER`] (a card of 8 GB, say),
/// by the first figures there are: smaller texture heap blocks and fewer
/// allocators kept.
pub(crate) fn small_card() -> bool {
    static SMALL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    match SMALL.get() {
        Some(&small) => small,
        None => figures().is_some_and(|f| *SMALL.get_or_init(|| f.budget < SHARE_UNDER)),
    }
}

/// Whether the card's use is past the target. The heap reaper, spare and
/// staging limits key off this, not a share of the budget: an 8 GB card sits
/// above 85% in steady play and must not run in the over-target mode there.
pub(crate) fn over_target() -> bool {
    figures().is_some_and(|f| f.used > f.target())
}

/// Alias pool sharing mode (`LARP_ALIAS_SHARE=0|buffers|uav|1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AliasShare {
    None,
    BuffersOnly,
    Uav,
    All,
}

/// Whether the host copies of the title's alias pool textures share memory as
/// the title's resources share pages (`crate::poolheap`), as far as is known
/// now: where the pool shares ([`share_pool_why`]) and all textures share
/// ([`shared_mode`]).
pub(crate) fn share_pool() -> bool {
    share_pool_why().is_some() && shared_mode() == AliasShare::All
}

/// Whether the host copies of the title's alias pool non-RT/DS UAV textures
/// share memory (`crate::poolheap`): `LARP_ALIAS_SHARE=uav` or `all`/`1`.
pub(crate) fn share_pool_uav() -> bool {
    share_pool_why().is_some() && matches!(shared_mode(), AliasShare::Uav | AliasShare::All)
}

/// Whether the host copies of the title's alias pool buffers share memory
/// (`crate::poolheap`): where the pool shares, in either mode.
pub(crate) fn share_pool_buffers() -> bool {
    share_pool_why().is_some() && shared_mode() != AliasShare::None
}

/// What of the pool shares where it shares: what `LARP_ALIAS_SHARE` says,
/// else only the buffers on an Intel card (a texture that shares needs
/// `ALLOW_SIMULTANEOUS_ACCESS`, which turns off the card's compression,
/// +2-5 ms on Arc, and leaks texture heaps at a frame reset, for little
/// memory saved over textures made when first used), else all of it.
fn shared_mode() -> AliasShare {
    asked_mode().unwrap_or_else(|| {
        if crate::host::is_intel_vendor() { AliasShare::BuffersOnly } else { AliasShare::All }
    })
}

/// Whether the pool shares, with the reason: on a UMA host (its card memory
/// is the system's), on a card whose budget is under [`share_under`], and
/// from the first placement of the pool whose members need it
/// ([`share_pool_of`]). Sharing saves memory and nothing else, so a card with
/// room keeps a host copy of its own for each resource. `LARP_ALIAS_SHARE=1`,
/// `buffers` or `0` (also `all`, `none` and the switch words) says it for the
/// run, whatever the card.
pub(crate) fn share_pool_why() -> Option<&'static str> {
    by_card().or_else(|| BY_NEED.get().copied())
}

/// Why the pool shares by the card alone ([`share_decision`]), if it does.
fn by_card() -> Option<&'static str> {
    // By the first figures there are, and then for the run: the budget
    // moves while the title runs, and a pool laid out is not taken apart.
    static DECIDED: std::sync::OnceLock<Option<&str>> = std::sync::OnceLock::new();
    if let Some(&why) = DECIDED.get() {
        return why;
    }
    let asked = share_asked();
    // The look at the system is taken only when nothing above it decides.
    let uma = asked.is_none() && crate::host::is_uma_if_ready();
    let budget = if asked.is_none() && !uma { figures().map(|f| f.budget) } else { None };
    let decision = share_decision(asked, uma, budget, crate::host::on_wine())?;
    *DECIDED.get_or_init(|| {
        let said = match (decision.share, shared_mode()) {
            (false, _) | (true, AliasShare::None) => "off",
            (true, AliasShare::BuffersOnly) => "on for buffers",
            (true, AliasShare::Uav) => "on for buffers and UAV textures",
            (true, AliasShare::All) => "on",
        };
        match decision.source {
            ShareSource::Override => tracing::info!("alias pool: host memory sharing {said} (LARP_ALIAS_SHARE set)"),
            ShareSource::Uma => {
                tracing::info!("alias pool: host memory sharing {said} (UMA host); LARP_ALIAS_SHARE=0 turns it off");
            }
            ShareSource::Budget { budget, threshold } => tracing::info!(
                "alias pool: host memory sharing {said} (card budget {} MB, threshold {} MB, wine {}){}; \
                 LARP_ALIAS_SHARE=1, buffers or 0 sets it",
                budget >> 20,
                threshold >> 20,
                crate::host::on_wine(),
                // Whether a pool of any size would share here by its need:
                // the line of its layout then says the opposite of "off".
                if !decision.share && shares_by_need(may_share_by_need(), budget, u64::MAX).is_some() {
                    format!("; a pool whose members would take over {SHARE_OVER}% of that budget still shares")
                } else {
                    String::new()
                }
            ),
        }
        decision.share.then(|| decision.source.why())
    })
}

/// What `LARP_ALIAS_SHARE` says, if anything.
fn asked_mode() -> Option<AliasShare> {
    static ASKED: std::sync::LazyLock<Option<AliasShare>> =
        std::sync::LazyLock::new(|| parse_alias_share_override(std::env::var_os("LARP_ALIAS_SHARE").as_deref()));
    *ASKED
}

/// Whether `LARP_ALIAS_SHARE` asks for sharing (either mode) or not, if it says.
fn share_asked() -> Option<bool> {
    asked_mode().map(|mode| mode != AliasShare::None)
}

/// Whether [`share_pool`] may still become true by what a placement of the
/// pool needs ([`share_pool_of`]): only there is a placement's need worked
/// out before its members get memory of their own. A discrete NVIDIA card's
/// on Windows' own driver: no other was measured sharing above
/// [`share_under`]. Not before there are figures to go by.
pub(crate) fn may_share_by_need() -> bool {
    // Asked for every member placed while the pool does not share; the
    // card is the same one for the run.
    static NVIDIA: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    share_asked().is_none()
        && figures().is_some()
        && !crate::host::on_wine()
        && crate::host::host().is_some_and(|h| *NVIDIA.get_or_init(|| h.is_discrete_nvidia()))
}

/// Whether the members of a placement of the pool share memory, whose host
/// copies come to `own` bytes with memory of their own each: the reason, if
/// they do. Asked once for a placement, before any host copy of it is made.
/// Once one shares, every later one does. `budget`: the card's
/// ([`figures`]), as the caller read it for the line it logs, so the line
/// and the decision go by one figure.
pub(crate) fn share_pool_of(own: u64, budget: Option<u64>) -> Option<&'static str> {
    share_pool_why().or_else(|| {
        let why = shares_by_need(may_share_by_need(), budget?, own)?;
        Some(*BY_NEED.get_or_init(|| why))
    })
}

/// Set by the first placement of the pool that shares by its need
/// ([`share_pool_of`]).
static BY_NEED: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();

/// [`share_pool_of`]'s rule past the card's own ([`share_decision`]): why a
/// pool shares whose members come to `own` bytes with memory of their own
/// each, on a card with `budget`. `by_need`: the card is one whose pool
/// shares by what it needs ([`may_share_by_need`]). Only under
/// [`SHARE_BY_NEED_UNDER`]: a card above it has room for the pool.
fn shares_by_need(by_need: bool, budget: u64, own: u64) -> Option<&'static str> {
    (by_need && budget < SHARE_BY_NEED_UNDER && own > budget / 100 * SHARE_OVER)
        .then_some("memory of their own each would take too much of the card's budget")
}

/// What decided [`share_pool`], for the log line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ShareSource {
    /// `LARP_ALIAS_SHARE`.
    Override,
    /// The host is UMA.
    Uma,
    /// The card's budget against the threshold, both in bytes.
    Budget { budget: u64, threshold: u64 },
}

impl ShareSource {
    /// The reason in words, for the line of the pool's layout
    /// (`crate::poolheap`).
    fn why(self) -> &'static str {
        match self {
            ShareSource::Override => "LARP_ALIAS_SHARE",
            ShareSource::Uma => "the card's memory is the system's",
            ShareSource::Budget { threshold: SHARE_UNDER_WINE, .. } => "the card's budget is under 16 GB",
            ShareSource::Budget { .. } => "the card's budget is under 10 GB",
        }
    }
}

/// [`share_pool`]'s answer and what decided it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ShareDecision {
    share: bool,
    source: ShareSource,
}

/// [`share_pool`]'s rule, in the order it applies: the override, then a UMA
/// host, then the card's `budget` against [`share_under`]. `None` when only
/// the budget could decide and there are no figures yet.
fn share_decision(asked: Option<bool>, uma: bool, budget: Option<u64>, wine: bool) -> Option<ShareDecision> {
    if let Some(share) = asked {
        return Some(ShareDecision { share, source: ShareSource::Override });
    }
    if uma {
        return Some(ShareDecision { share: true, source: ShareSource::Uma });
    }
    let budget = budget?;
    let threshold = share_under(wine);
    Some(ShareDecision { share: budget < threshold, source: ShareSource::Budget { budget, threshold } })
}

/// Whether the small host copies are packed into heaps they share
/// (`crate::copyheaps`): on an AMD card whose budget is under
/// [`SHARE_UNDER`], on Windows ([`packs_on`]), where a committed buffer of 64 KiB takes
/// 256 KiB. `LARP_PACK_COPIES=1` or `0` says it for the run, whatever the card.
pub(crate) fn pack_copies() -> bool {
    static ASKED: std::sync::LazyLock<Option<bool>> =
        std::sync::LazyLock::new(|| pack_copies_asked(std::env::var("LARP_PACK_COPIES").ok().as_deref()));
    // By the first figures there are, and then for the run, as
    // [`share_pool`].
    static BY_CARD: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    ASKED.unwrap_or_else(|| match BY_CARD.get() {
        Some(&pack) => pack,
        None => figures().is_some_and(|f| {
            *BY_CARD.get_or_init(|| {
                packs_on(crate::host::host().is_some_and(|h| h.is_amd()), crate::host::on_wine(), f.budget)
            })
        }),
    })
}

/// What `LARP_PACK_COPIES`'s value `value` asks for: `1` packs, `0` does
/// not, and anything else (unset or not text included) leaves it to the
/// card. The spaces around the word are gone first: cmd keeps the one after
/// `set LARP_PACK_COPIES=1 && ...`, which would otherwise read as the card's
/// rule. No other word is taken, as before (`on` included).
fn pack_copies_asked(value: Option<&str>) -> Option<bool> {
    match value.map(str::trim) {
        Some("1") => Some(true),
        Some("0") => Some(false),
        _ => None,
    }
}

/// [`pack_copies`]' rule by the card: an AMD card's, with a budget under
/// [`SHARE_UNDER`], on Windows' own driver. Under Wine the calls go to
/// vkd3d-proton, whose small committed buffers were not measured, so there
/// each copy stays committed (`LARP_PACK_COPIES=1` still packs them).
fn packs_on(amd: bool, wine: bool, budget: u64) -> bool {
    amd && !wine && budget < SHARE_UNDER
}

/// Parses `LARP_ALIAS_SHARE` using the shared switch words (case-insensitive,
/// surrounding whitespace ignored), and `all`, `buffers` and `none`. Blank or
/// unrecognised values return `None` so the automatic budget rule applies
/// ([`share_under`]).
fn parse_alias_share_override(value: Option<&std::ffi::OsStr>) -> Option<AliasShare> {
    const WORDS: [&str; 12] = ["1", "true", "on", "yes", "all", "uav", "buffers", "0", "false", "off", "no", "none"];
    match larp_core::switch::word_in("LARP_ALIAS_SHARE", value, &WORDS) {
        Some("1" | "true" | "on" | "yes" | "all") => Some(AliasShare::All),
        Some("uav") => Some(AliasShare::Uav),
        Some("buffers") => Some(AliasShare::BuffersOnly),
        Some("0" | "false" | "off" | "no" | "none") => Some(AliasShare::None),
        _ => None,
    }
}

/// The budget under which the AMD card's small host copies are packed
/// ([`pack_copies`]) and, on native Windows, the alias pool's host copies
/// share memory ([`share_pool`]): as a Series S, with a host copy each, the
/// layer held 9.4 to 9.7 GB on the card. (The system's budget is under the
/// card's size: a card of 10 GB has about 9.)
const SHARE_UNDER: u64 = 10 << 30;

/// The budget under which the alias pool's host copies share memory under
/// Wine ([`share_pool`]). Native Windows keeps [`SHARE_UNDER`]. A budget is
/// under its card's size, so a card of 16 GB is under this line and shares.
const SHARE_UNDER_WINE: u64 = 16 << 30;

/// The percentage of the budget past which the members of the alias pool
/// share memory on a larger card ([`shares_by_need`]). What they come to
/// follows the sizes the title renders at: as a Series X about half of a
/// 12 GB card's budget at native 4K and three tenths of it at 1440p, where a
/// session without sharing went over the budget; an estimated 1.8 GB as a
/// Series S at 1080p. The line of the pool's layout (`crate::poolheap`)
/// says the figure for a run.
const SHARE_OVER: u64 = 25;

/// The budget from which the alias pool no longer shares by what it needs
/// ([`shares_by_need`]). A budget is under its card's size, so a card of
/// 16 GB is under this line and one of 20 GB or more is not. Sharing by need
/// was measured at budgets of 11 to 12 GB. On a card of 24 GB the pool at
/// native 4K as a Series X comes to a quarter of the budget, give or take
/// what else is on the card at that moment: by [`SHARE_OVER`] alone it would
/// share in one run and not in the next, on a card with room either way.
const SHARE_BY_NEED_UNDER: u64 = 16 << 30;

/// The budget under which the alias pool's host copies share memory.
fn share_under(wine: bool) -> u64 {
    if wine { SHARE_UNDER_WINE } else { SHARE_UNDER }
}

/// The bytes [`may_place`] allowed since the last look at the system.
static PLACED_SINCE: AtomicU64 = AtomicU64::new(0);

// What was given up and what went past the target, since the last line.
const LOOKS: usize = 0;
const LOOKS_OVER: usize = 1;
/// Kept textures dropped for the target, and their bytes.
pub(crate) const KEPT_DROPPED: usize = 2;
pub(crate) const KEPT_DROPPED_BYTES: usize = 3;
/// Textures placed in a heap made past the target (no room in the heaps
/// there were), and textures larger than a heap, given one of their own.
pub(crate) const PAST_TARGET: usize = 4;
pub(crate) const OWN_HEAP: usize = 5;
/// Streamed textures placed; those of them placed on 4 KiB, and the bytes
/// that took less than the default alignment would have
/// (`crate::texheap`).
pub(crate) const PLACED: usize = 6;
pub(crate) const PLACED_SMALL: usize = 7;
pub(crate) const PLACED_SMALL_SAVED: usize = 8;
/// Streamed textures put in the PC's memory at their making
/// ([`may_put_aside`]), and their bytes.
pub(crate) const PUT_ASIDE: usize = 9;
pub(crate) const PUT_ASIDE_BYTES: usize = 10;
/// Streamed textures moved to the PC's memory and back (`crate::mips`
/// `change_places`), and the bytes of each.
pub(crate) const MOVED_ASIDE: usize = 11;
pub(crate) const MOVED_ASIDE_BYTES: usize = 12;
pub(crate) const MOVED_BACK: usize = 13;
pub(crate) const MOVED_BACK_BYTES: usize = 14;
/// Textures that took the free space of another pool's heap as no heap was
/// to be made, and their bytes; small heaps made for one (counted with
/// [`PAST_TARGET`] too).
pub(crate) const ELSEWHERE: usize = 15;
pub(crate) const ELSEWHERE_BYTES: usize = 16;
pub(crate) const SMALL_HEAPS: usize = 17;
/// Kept textures shown again with no read and no upload, and their bytes.
pub(crate) const KEPT_REUSED: usize = 18;
pub(crate) const KEPT_REUSED_BYTES: usize = 19;
const COUNTS: usize = 20;

static COUNT: [AtomicU64; COUNTS] = [const { AtomicU64::new(0) }; COUNTS];

/// Counts `n` of `what` (one of the constants above).
pub(crate) fn add(what: usize, n: u64) {
    COUNT[what].fetch_add(n, Relaxed);
}

/// The budget's part of the account's line (`crate::hostmem` `line`), with
/// `kept` bytes of kept textures and the account `a`; the counts are since
/// the last call.
pub(crate) fn line(a: &crate::hostmem::Account, kept: u64) -> String {
    let c: [u64; COUNTS] = std::array::from_fn(|i| COUNT[i].swap(0, Relaxed));
    let mb = |b: u64| b >> 20;
    let Some(f) = figures() else {
        return "; the card's budget: the system reports no figures, so nothing is bounded".to_owned();
    };
    let mut by = [0u64; CLASSES.len()];
    for (pool, bytes) in a.largest(crate::hostmem::Place::Card) {
        by[class(pool) as usize] += bytes;
    }
    // The kept textures are the streamed pool's cache; the heaps' free
    // space is nobody's.
    let kept = kept.min(by[Class::TitleDemand as usize]);
    by[Class::TitleDemand as usize] -= kept;
    by[Class::Cache as usize] += kept + a.free[crate::hostmem::Place::Card as usize];
    let named: u64 = by.iter().sum();
    by[Class::Required as usize] += f.used.saturating_sub(named);
    let classes = CLASSES.iter().map(|&(class, name)| format!("{name} {}", mb(by[class as usize]))).collect::<Vec<_>>().join(", ");
    let heaps = crate::texheap::blocks().zip(crate::texheap::empty_since_line()).map_or(
        String::new(),
        |([blocks, pooled, all, spare], [most, ceiling, oldest])| {
            let taken = crate::texheap::bytes().map_or(0, |[_, taken]| taken);
            let [moved, moved_bytes, dropped, no_room] = crate::mips::compacted();
            format!(
                "; the streamed textures' heaps: {blocks} of {} MB ({} MB, {} MB of them taken), {spare} of them empty \
                 and kept (the oldest for {} s; at most {} MB of empty heaps at a look since the last line, under a \
                 ceiling of {} MB now), {} MB in heaps of one texture; compacted since the start: {moved} textures \
                 moved ({} MB), {dropped} kept ones dropped from sparse heaps, {no_room} moves with no room",
                mb(crate::texheap::block_bytes()),
                mb(pooled),
                mb(taken),
                oldest / 1000,
                mb(most),
                mb(ceiling),
                mb(all.saturating_sub(pooled)),
                mb(moved_bytes)
            )
        },
    );
    format!(
        "; the card's budget: target {} of a budget of {}{}, the use {} it by {}; by class: {classes} (what no pool names \
         is with the required){heaps}; since the last line: {} of {} looks over the target, {} kept textures dropped for \
         it ({} MB) and {} ({} MB) shown again from there, {} textures ({} MB) placed in another pool's free space, {} in a heap made past it ({} of these \
         small), {} given a heap of their own; of {} streamed textures \
         placed {} on 4 KiB, {} MB less than at 64 KiB; put in the PC's memory {} ({} MB) at their making and {} ({} MB) \
         later, {} ({} MB) moved back",
        mb(f.target()),
        mb(f.budget),
        if f.ceiling {
            " (the layer's ceiling)"
        } else if f.budget < f.system {
            " (--card-budget)"
        } else {
            ""
        },
        if f.used > f.target() { "over" } else { "under" },
        mb(f.used.abs_diff(f.target())),
        c[LOOKS_OVER],
        c[LOOKS],
        c[KEPT_DROPPED],
        mb(c[KEPT_DROPPED_BYTES]),
        c[KEPT_REUSED],
        mb(c[KEPT_REUSED_BYTES]),
        c[ELSEWHERE],
        mb(c[ELSEWHERE_BYTES]),
        c[PAST_TARGET],
        c[SMALL_HEAPS],
        c[OWN_HEAP],
        c[PLACED],
        c[PLACED_SMALL],
        mb(c[PLACED_SMALL_SAVED]),
        c[PUT_ASIDE],
        mb(c[PUT_ASIDE_BYTES]),
        c[MOVED_ASIDE],
        mb(c[MOVED_ASIDE_BYTES]),
        c[MOVED_BACK],
        mb(c[MOVED_BACK_BYTES]),
    ) + &trim::summary_line()
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use super::*;

    #[test]
    fn copies_are_packed_only_on_an_amd_card_short_of_memory() {
        let gb = |n: u64| n << 30;
        // An 8 GB AMD card (a budget of about 6.5 to 7.4 GB): packed.
        assert!(packs_on(true, false, gb(6) + (512 << 20)));
        assert!(packs_on(true, false, gb(10) - 1));
        // A larger AMD card, and any other vendor's: as before.
        assert!(!packs_on(true, false, gb(10)));
        assert!(!packs_on(true, false, gb(15)));
        assert!(!packs_on(false, false, gb(6)));
        assert!(!packs_on(false, false, gb(23)));
    }

    #[test]
    fn copies_are_not_packed_by_default_under_wine() {
        let gb = |n: u64| n << 30;
        // The same 8 GB AMD card under vkd3d-proton: not measured there, so
        // as before.
        assert!(!packs_on(true, true, gb(6) + (512 << 20)));
        assert!(!packs_on(true, true, gb(10) - 1));
        assert!(!packs_on(false, true, gb(6)));
    }

    #[test]
    fn pack_copies_asked_is_trimmed_one_or_zero_only() {
        // `1` and `0`, the spaces around them gone (cmd keeps the trailing
        // one after `set LARP_PACK_COPIES=1 && ...`).
        for (value, asked) in [("1", true), ("1 ", true), (" 1 ", true), ("0", false), ("0 ", false), (" 0", false)] {
            assert_eq!(pack_copies_asked(Some(value)), Some(asked), "{value:?}");
        }
        // Nothing else is taken: the card's rule decides, as before.
        for value in [None, Some(""), Some("   "), Some("on"), Some("true"), Some("2"), Some("11")] {
            assert_eq!(pack_copies_asked(value), None, "{value:?}");
        }
    }

    #[test]
    fn alias_share_override_accepts_switch_words_and_whitespace() {
        for on in ["1", "true", "TRUE", "on", " yes ", " 1 ", "All"] {
            assert_eq!(parse_alias_share_override(Some(OsStr::new(on))), Some(AliasShare::All), "{on:?}");
        }
        for off in ["0", "false", "FALSE", "off", " no ", " 0 ", "none"] {
            assert_eq!(parse_alias_share_override(Some(OsStr::new(off))), Some(AliasShare::None), "{off:?}");
        }
        assert_eq!(parse_alias_share_override(Some(OsStr::new("buffers"))), Some(AliasShare::BuffersOnly));
        assert_eq!(parse_alias_share_override(Some(OsStr::new("uav"))), Some(AliasShare::Uav));
        assert_eq!(parse_alias_share_override(Some(OsStr::new(" UAV "))), Some(AliasShare::Uav));
        for auto in [None, Some(""), Some("   "), Some("auto"), Some("maybe")] {
            assert_eq!(parse_alias_share_override(auto.map(OsStr::new)), None, "{auto:?}");
        }
    }

    /// What [`share_decision`] answers for a card's budget.
    fn shares(asked: Option<bool>, uma: bool, budget: Option<u64>, wine: bool) -> Option<bool> {
        share_decision(asked, uma, budget, wine).map(|d| d.share)
    }

    #[test]
    fn alias_pool_shares_below_16_gib_under_wine_and_below_10_gib_natively() {
        let gib = |n: u64| n << 30;
        // Wine: a 12 GiB card (a budget near 10.3 GB, then a full 12) shares.
        assert_eq!(shares(None, false, Some(gib(10) + (300 << 20)), true), Some(true));
        assert_eq!(shares(None, false, Some(gib(12)), true), Some(true));
        assert_eq!(shares(None, false, Some(gib(16) - 1), true), Some(true));
        // Wine: a 16 GB card's budget is under its size (about 15 GiB): shares.
        assert_eq!(shares(None, false, Some(gib(15) + (512 << 20)), true), Some(true));
        // Wine: a budget of 16 GiB and larger does not (a 24 GB card).
        assert_eq!(shares(None, false, Some(gib(16)), true), Some(false));
        assert_eq!(shares(None, false, Some(gib(24)), true), Some(false));
        // Native: 12 GiB does not; the 10 GiB line is as it was.
        assert_eq!(shares(None, false, Some(gib(12)), false), Some(false));
        assert_eq!(shares(None, false, Some(gib(10)), false), Some(false));
        assert_eq!(shares(None, false, Some(gib(10) - 1), false), Some(true));
        assert_eq!(shares(None, false, Some(gib(8)), false), Some(true));
        // No figures and nothing else to go by: undecided.
        assert_eq!(shares(None, false, None, true), None);
        assert_eq!(shares(None, false, None, false), None);
    }

    #[test]
    fn alias_pool_override_wins_both_ways_and_uma_always_shares() {
        let gib = |n: u64| n << 30;
        for wine in [false, true] {
            for budget in [None, Some(gib(8)), Some(gib(12)), Some(gib(24))] {
                // Asked on or off, whatever the card, the host or the figures.
                assert_eq!(shares(Some(true), false, budget, wine), Some(true), "{wine} {budget:?}");
                assert_eq!(shares(Some(false), false, budget, wine), Some(false), "{wine} {budget:?}");
                assert_eq!(shares(Some(false), true, budget, wine), Some(false), "{wine} {budget:?}");
                // A UMA host shares, with or without figures, however large.
                assert_eq!(shares(None, true, budget, wine), Some(true), "{wine} {budget:?}");
            }
        }
    }

    #[test]
    fn alias_pool_decision_names_what_decided_it() {
        let gib = |n: u64| n << 30;
        let source = |asked, uma, budget, wine| share_decision(asked, uma, budget, wine).map(|d| d.source);
        assert_eq!(source(Some(true), true, Some(gib(8)), true), Some(ShareSource::Override));
        assert_eq!(source(None, true, Some(gib(24)), false), Some(ShareSource::Uma));
        assert_eq!(
            source(None, false, Some(gib(12)), true),
            Some(ShareSource::Budget { budget: gib(12), threshold: gib(16) })
        );
        assert_eq!(
            source(None, false, Some(gib(12)), false),
            Some(ShareSource::Budget { budget: gib(12), threshold: gib(10) })
        );
    }

    #[test]
    fn a_larger_card_shares_its_pool_only_where_the_pool_takes_much_of_it() {
        let mb = |n: u64| n << 20;
        // A 12 GB NVIDIA card on Windows: at native 4K and at 1440p as a
        // Series X, whatever the budget at the first placement, and at
        // 1080p as a Series S.
        assert!(shares_by_need(true, mb(11323), mb(5500)).is_some());
        assert!(shares_by_need(true, mb(11323), mb(3400)).is_some());
        assert!(shares_by_need(true, mb(12200), mb(3400)).is_some());
        assert!(shares_by_need(true, mb(11323), mb(1800)).is_none());
        // One of 24 GB has room for the pool at native 4K, on either side of
        // the quarter of its budget that pool comes to.
        assert!(shares_by_need(true, mb(23400), mb(5855)).is_none());
        assert!(shares_by_need(true, mb(23500), mb(5855)).is_none());
        // A card of 16 GB is under the line the rule stops at; from that
        // line on, no pool shares by its need.
        assert!(shares_by_need(true, mb(15200), mb(5855)).is_some());
        assert!(shares_by_need(true, mb(16383), mb(5855)).is_some());
        assert!(shares_by_need(true, mb(16384), mb(5855)).is_none());
        assert!(shares_by_need(true, mb(16384), u64::MAX).is_none());
        // Another vendor's card, or Wine: as before, by the budget alone.
        assert!(shares_by_need(false, mb(11323), mb(5500)).is_none());
        assert!(shares_by_need(false, mb(15500), mb(15000)).is_none());
    }

    #[test]
    fn a_sharing_decision_gives_its_reason_in_words() {
        let gib = |n: u64| n << 30;
        let why = |asked, uma, budget, wine| {
            share_decision(asked, uma, budget, wine).filter(|d| d.share).map(|d| d.source.why())
        };
        assert_eq!(why(Some(true), false, None, false), Some("LARP_ALIAS_SHARE"));
        assert_eq!(why(None, true, None, false), Some("the card's memory is the system's"));
        assert_eq!(why(None, false, Some(gib(8)), false), Some("the card's budget is under 10 GB"));
        assert_eq!(why(None, false, Some(gib(12)), true), Some("the card's budget is under 16 GB"));
        // No reason where it does not share: the need of a placement may give one.
        assert_eq!(why(None, false, Some(gib(12)), false), None);
        assert_eq!(why(Some(false), true, Some(gib(8)), true), None);
    }

    const PRESSED: Sample = Sample { refused: 1000, pool_milli: 1000, card: CardPressure::Clear };
    const CALM: Sample = Sample { refused: 0, pool_milli: 700, card: CardPressure::Clear };
    const OVER_TARGET: Sample = Sample { card: CardPressure::Margin, ..CALM };

    fn run(p: &mut Pressure, s: Sample, frames: u32) -> Vec<u32> {
        (0..frames).filter_map(|_| p.step(s)).collect()
    }

    #[test]
    fn far_bands_are_thinned_first_and_the_nearest_last() {
        for level in 0..=MOST_PRESSURE {
            for band in 0..3 {
                assert!(adaptive_drop(level, band) >= adaptive_drop(level, band + 1), "level {level} band {band}");
            }
            if level < MOST_PRESSURE {
                for band in 0..=3 {
                    assert!(adaptive_drop(level, band) <= adaptive_drop(level + 1, band));
                }
            }
        }
        assert_eq!((0..=3).map(|b| adaptive_drop(0, b)).collect::<Vec<_>>(), [0, 0, 0, 0]);
        assert_eq!((0..=3).map(|b| adaptive_drop(1, b)).collect::<Vec<_>>(), [1, 1, 0, 0]);
        assert_eq!((0..=3).map(|b| adaptive_drop(MOST_PRESSURE, b)).collect::<Vec<_>>(), [2, 2, 2, 2]);
    }

    #[test]
    fn a_card_with_room_is_never_thinned() {
        let mut p = Pressure::default();
        assert!(run(&mut p, CALM, 10_000).is_empty());
        assert!(run(&mut p, Sample { pool_milli: 950, ..CALM }, 10_000).is_empty());
        assert_eq!(p.level, 0);
    }

    #[test]
    fn refusals_raise_fast_and_calm_lowers_slowly() {
        let mut p = Pressure::default();
        assert_eq!(run(&mut p, PRESSED, RAISE_FRAMES * MOST_PRESSURE), [1, 2, 3, 4]);
        // Held at the most.
        assert!(run(&mut p, PRESSED, 1000).is_empty());
        // A full pool that takes what it asks for holds the level.
        assert!(run(&mut p, Sample { pool_milli: 990, card: CardPressure::Unknown, ..CALM }, 10_000).is_empty());
        assert_eq!(run(&mut p, CALM, LOWER_FRAMES - 1), Vec::<u32>::new());
        assert_eq!(run(&mut p, CALM, 1), [3]);
        // The card past its target presses as refusals do.
        let mut q = Pressure::default();
        assert_eq!(run(&mut q, OVER_TARGET, RAISE_FRAMES), [1]);
    }

    #[test]
    fn a_small_cards_target_leaves_a_thirty_second_of_its_budget() {
        let f = |budget: u64| Figures { budget, system: budget, used: 0, ceiling: false, most: 0 };
        // A 6 GB laptop's budget: 5226 MB, the target 163 MB under it.
        assert_eq!(f(5226 << 20).target() >> 20, 5226 - 5226 / 32 - 1);
        // A small budget keeps the least margin.
        assert_eq!(f(4096 << 20).target(), (4096 - 160) << 20);
        // A large one a thirty-second.
        assert_eq!(f(16 << 30).target(), (16 << 30) - (512 << 20));
    }

    #[test]
    fn the_card_past_its_margin_thins_far_bands_only_and_holds_while_short_of_room() {
        let mut p = Pressure::default();
        // Raised to the margin's floor and held there.
        assert_eq!(run(&mut p, OVER_TARGET, 100_000), (1..=CARD_OVER).collect::<Vec<_>>());
        // Refusals raise past it; emergency levels do not lower while the
        // card is inside the margin, however long.
        let hot = Sample { refused: 5, pool_milli: 1000, card: CardPressure::Margin };
        assert_eq!(run(&mut p, hot, RAISE_FRAMES * 2), [3, 4]);
        assert!(run(&mut p, OVER_TARGET, 100_000).is_empty());
        // Room confirmed: down, one level at a time.
        assert_eq!(run(&mut p, CALM, LOWER_FRAMES), [3]);
    }

    #[test]
    fn the_card_past_its_ceiling_thins_the_near_band_too_then_lets_it_back() {
        const FAR: Sample = Sample { refused: 0, pool_milli: 500, card: CardPressure::Sustained };
        let mut p = Pressure::default();
        assert_eq!(run(&mut p, FAR, 100_000), (1..=EMERGENCY).collect::<Vec<_>>());
        // Back inside the margin: the emergency level holds until room.
        assert!(run(&mut p, OVER_TARGET, 100_000).is_empty());
        assert_eq!(run(&mut p, CALM, LOWER_FRAMES), [CARD_OVER]);
    }

    #[test]
    fn the_card_past_its_budget_asks_for_the_top_level_without_refusals() {
        let over = Sample { card: CardPressure::OverBudget, ..CALM };
        let mut p = Pressure::default();
        assert_eq!(run(&mut p, over, 100_000), (1..=MOST_PRESSURE).collect::<Vec<_>>());
    }

    #[test]
    fn fg_headroom_lowers_the_target_only() {
        let budget = 7_270 << 20;
        let plain = target_for(budget, fg_headroom(0));
        assert_eq!(plain, budget - budget / 32);
        for (generated, mib) in [(1, 384), (2, 448), (3, 512)] {
            let headroom = fg_headroom(generated);
            assert_eq!(headroom, mib << 20);
            assert_eq!(target_for(budget, headroom), plain - headroom);
            assert_eq!(target_for(256 << 20, headroom), 0);
        }
        let f = Figures { budget, system: budget, used: budget, ceiling: false, most: 0 };
        assert!(!f.over_budget());
        assert!(Figures { used: budget + 1, ..f }.over_budget());
        // No budget is no limit.
        assert!(!Figures { budget: 0, used: 1, ..f }.over_budget());
    }

    fn run_fg(look: &mut Look, p: &mut Pressure, f: Figures, refused: u64, frames: u32) -> Vec<u32> {
        (0..frames)
            .filter_map(|_| {
                look.record_with_headroom(look.frame + 1, Some(f), fg_headroom(1));
                p.step(Sample { card: look.pressure(), refused, ..CALM })
            })
            .collect()
    }

    const EIGHT_GB_BUDGET: u64 = 7_270 << 20;

    #[test]
    fn fg_reserve_alone_holds_far_thinning_and_recovers_to_level_zero() {
        let budget = EIGHT_GB_BUDGET;
        let target = target_for(budget, fg_headroom(1));
        let base = target_for(budget, 0);
        let card = |used| Figures { budget, system: budget, used, ceiling: false, most: 0 };
        let (mut look, mut p) = (Look::default(), Pressure::default());
        assert_eq!(run_fg(&mut look, &mut p, card(target + 1), 0, 900), [1, 2]);
        // Between the reserve and the ordinary margin: held at 2, never 3.
        for used in [base, target + 1] {
            assert!(run_fg(&mut look, &mut p, card(used), 0, 900).is_empty());
            assert_eq!(look.pressure(), CardPressure::FgReserve);
            assert_eq!(adaptive_drop(p.level, 3), 0);
        }
        // Recovery once the full reserve is free.
        assert_eq!(run_fg(&mut look, &mut p, card(target), 0, LOWER_FRAMES * 2), [1, 0]);
    }

    #[test]
    fn sustained_margin_reaches_level_3_without_crossing_budget() {
        let (mut look, mut p) = (Look::default(), Pressure::default());
        let mut f = Figures { budget: EIGHT_GB_BUDGET, system: EIGHT_GB_BUDGET, used: 0, ceiling: false, most: 0 };
        f.used = f.target() + 1;
        assert!(!f.over_budget());
        // A skipped frame breaks the streak. Repeated samples do not advance it.
        look.record(1, Some(f));
        for elapsed in 0..(SUSTAINED_FRAMES + 100) {
            let frame = 3 + elapsed;
            look.record(frame, Some(f));
            look.record(frame, Some(f));
            let card = look.pressure();
            assert_eq!(card.floor(), if elapsed < SUSTAINED_FRAMES - 1 { CARD_OVER } else { EMERGENCY });
            p.step(Sample { card, ..CALM });
        }
        assert_eq!(p.level, 3);
        look.record(look.frame + 1, Some(Figures { used: f.target(), ..f }));
        assert_eq!(look.pressure(), CardPressure::Clear);
        look.record(look.frame + 1, Some(f));
        assert_eq!(look.pressure(), CardPressure::Margin);
    }

    #[test]
    fn sustained_level_3_reraise_damps_instead_of_cycling() {
        // The first emergency sample also counts as the first hot frame.
        let reraise = SUSTAINED_FRAMES as u32 - 1 + RAISE_FRAMES;
        assert_eq!(reraise, 307);
        let mut p = Pressure { level: 3, ..Pressure::default() };
        let mut look = Look::default();
        let mut f = Figures { budget: 8 << 30, system: 8 << 30, used: 0, ceiling: false, most: 0 };
        f.used = f.target() + 1;
        assert_eq!(run(&mut p, CALM, LOWER_FRAMES), [2]);
        for bounce in 1..=2 {
            look.record(look.frame + 1, Some(Figures { used: f.target(), ..f }));
            assert_eq!(look.pressure(), CardPressure::Clear);
            for frame in 1..=reraise {
                look.record(look.frame + 1, Some(f));
                let sample = Sample { card: look.pressure(), ..CALM };
                assert_eq!(p.step(sample), (frame == reraise).then_some(3));
            }
            assert_eq!(p.bounces, bounce);
            assert!(run(&mut p, CALM, (LOWER_FRAMES << bounce) - 1).is_empty());
            assert_eq!(p.step(CALM), Some(2));
        }
    }

    #[test]
    fn emergency_levels_hold_inside_the_margin() {
        for level in [3, 4] {
            let mut p = Pressure::default();
            run(&mut p, PRESSED, RAISE_FRAMES * level);
            assert_eq!(p.level, level);
            for card in [CardPressure::Margin, CardPressure::Sustained, CardPressure::Unknown] {
                assert!(run(&mut p, Sample { card, ..CALM }, LOWER_FRAMES * 2).is_empty());
            }
            assert!(run(&mut p, CALM, LOWER_FRAMES - 1).is_empty());
            assert_eq!(run(&mut p, CALM, 1), [level - 1]);
        }
    }

    #[test]
    fn copies_keep_room_for_frame_generation_on_a_tight_card() {
        let budget = EIGHT_GB_BUDGET;
        let base = budget / 10 * 8;
        // Off: the card's floor of 512 MB.
        assert_eq!(feature_reserve_bytes(0), 0);
        assert_eq!(copy_placement_cap(budget, feature_reserve_bytes(0)), base - (512 << 20));
        // 1x to 3x generated: 512, 640, 768 MB.
        for (generated, mib) in [(1, 512), (2, 640), (3, 768), (5, 768)] {
            assert_eq!(feature_reserve_bytes(generated), mib << 20);
            assert_eq!(copy_placement_cap(budget, feature_reserve_bytes(generated)), base - (mib << 20));
        }
        // Never under half the budget; a card with room keeps all but the reserve.
        assert_eq!(copy_placement_cap(1 << 30, 768 << 20), 1 << 29);
        assert_eq!(copy_placement_cap(24 << 30, 0), (24u64 << 30) / 10 * 8);
        assert_eq!(copy_placement_cap(24 << 30, 512 << 20), (24u64 << 30) / 10 * 8 - (512 << 20));
    }

    #[test]
    fn the_ceiling_is_of_the_card_on_an_arc_under_wine_or_as_asked() {
        let b580 = 12216 * MB;
        let counted = 9100 * MB;
        // A share of the card only until the kernel's count says.
        assert_eq!(ceiling_of(None, true, b580, 0) >> 20, 9352);
        assert_eq!(ceiling_of(None, true, b580, counted), counted);
        assert_eq!(ceiling_of(None, true, b580, 10_400 * MB), 10_400 * MB);
        for counted in [0, counted] {
            assert_eq!(ceiling_of(None, false, b580, counted), 0);
            assert_eq!(ceiling_of(None, true, 128 * MB, counted), 0);
            assert_eq!(ceiling_of(Some(0), true, b580, counted), 0);
            assert_eq!(ceiling_of(Some(9000), false, b580, counted), 9000 * MB);
            assert_eq!(ceiling_of(Some(9000), true, b580, counted), 9000 * MB);
        }
        assert_eq!(ceiling_asked(Some(" 9000 ")), Some(9000));
        assert_eq!(ceiling_asked(Some("0")), Some(0));
        assert_eq!((ceiling_asked(Some("much")), ceiling_asked(None)), (None, None));
    }

    #[test]
    fn a_system_budget_that_rises_with_the_use_does_not_move_the_ceiling() {
        let ceiling = 9352 * MB;
        // The figures of the spill of 2026-12-15: before, as it loads, after.
        for (system, used, far) in [(9466, 9075, false), (9951, 9920, true), (10201, 9697, true)] {
            let f = Figures::of(system * MB, used * MB, 0, ceiling, false);
            assert_eq!((f.budget, f.ceiling), (ceiling, true));
            assert!(f.used > f.target());
            assert_eq!(f.past_most(), far);
        }
        // A lower budget, the system's or the launch's, holds instead; the
        // ceiling is still what the use is past or not.
        let f = Figures::of(9000 * MB, 9100 * MB, 0, ceiling, false);
        assert_eq!((f.budget, f.past_most()), (9000 * MB, false));
        assert!(Figures::of(9000 * MB, 9400 * MB, 0, ceiling, false).past_most());
        assert_eq!(Figures::of(9466 * MB, 0, 8000 * MB, ceiling, false).budget, 8000 * MB);
        assert_eq!(Figures::of(9466 * MB, 0, 0, 0, false).budget, 9466 * MB);
    }

    #[test]
    fn textures_move_aside_past_the_ceiling_and_back_under_it() {
        let at = |used: u64| Figures::of(10_000 * MB, used * MB, 0, 9352 * MB, false).to_move();
        assert_eq!(at(9500), Some(Move::Aside(148 * MB + ASIDE_BATCH)));
        // Between the target (9060) and the ceiling they come back, and the
        // use stays 73 MB under it; nearer, into free space only.
        assert!(matches!(at(9100), Some(Move::Back(b)) if b / MB == 178));
        assert_eq!((at(9352), at(9280)), (Some(Move::Back(0)), Some(Move::Back(0))));
        // What is put aside leaves room under that line for what comes back.
        assert!(ASIDE_BATCH >= BACK_MARGIN);
        // On Windows the system's budget is the line, with no ceiling, and
        // moves with it.
        let windows = |budget: u64, used: u64| Figures::of(budget * MB, used * MB, 0, 0, true).to_move();
        assert!(matches!(windows(11_349, 11_000), Some(Move::Back(b)) if b / MB == 260));
        assert_eq!(windows(10_657, 10_786), Some(Move::Aside(129 * MB + ASIDE_BATCH)));
        // A card of any size: well under its budget, what was put aside comes back.
        for budget in [5_226, 7_300, 11_349, 15_000, 23_000] {
            assert!(matches!(windows(budget, budget / 2), Some(Move::Back(_))), "{budget}");
            assert!(matches!(windows(budget, budget + 1), Some(Move::Aside(_))), "{budget}");
        }
        // Wine with no ceiling, no moves.
        assert_eq!(Figures::of(10_000 * MB, 12_000 * MB, 0, 0, false).to_move(), None);
    }

    #[test]
    fn a_lowering_undone_soon_after_asks_for_a_longer_calm() {
        let mut p = Pressure::default();
        run(&mut p, PRESSED, RAISE_FRAMES * 2);
        assert_eq!(p.level, 2);
        assert_eq!(run(&mut p, CALM, LOWER_FRAMES), [1]);
        // Pressed again at once: a bounce.
        assert_eq!(run(&mut p, PRESSED, RAISE_FRAMES), [2]);
        assert_eq!(p.bounces, 1);
        assert!(run(&mut p, CALM, LOWER_FRAMES * 2 - 1).is_empty());
        assert_eq!(run(&mut p, CALM, 1), [1]);
        // Bounces are bounded.
        for _ in 0..10 {
            run(&mut p, PRESSED, RAISE_FRAMES);
            run(&mut p, CALM, LOWER_FRAMES << MOST_BOUNCES);
        }
        assert!(p.bounces <= MOST_BOUNCES);
    }

    use super::{Figures, SPARE_LEAST, SPARE_MOST, spare_bytes};

    const GB: u64 = 1 << 30;
    const MB: u64 = 1 << 20;

    fn figures(budget: u64, used: u64) -> Option<Figures> {
        Some(Figures {
            budget,
            system: budget,
            used,
            ceiling: false,
            most: 0,
        })
    }

    fn target(budget: u64) -> u64 {
        figures(budget, 0).unwrap().target()
    }

    #[test]
    fn the_ceiling_is_half_the_room_on_cards_of_4_8_and_16_gib() {
        // The room is the target (the budget less a thirty-second of it, at least 160 MB) less
        // what is in use: 3936, 7936 and 15872 MB, less 3, 6 and 14 GB.
        assert_eq!(spare_bytes(figures(4 * GB, 3 * GB), 0), 432 * MB);
        assert_eq!(spare_bytes(figures(8 * GB, 6 * GB), 0), 896 * MB);
        assert_eq!(spare_bytes(figures(16 * GB, 14 * GB), 0), 768 * MB);
    }

    #[test]
    fn the_ceiling_never_passes_its_most_in_bytes() {
        assert_eq!(spare_bytes(figures(16 * GB, 8 * GB), 0), SPARE_MOST);
        assert_eq!(spare_bytes(figures(16 * GB, 0), 0), SPARE_MOST);
    }

    #[test]
    fn the_ceiling_drops_to_its_least_at_the_target_and_past_it() {
        for budget in [4 * GB, 8 * GB, 16 * GB] {
            for used in [target(budget), target(budget) + 1, budget, 2 * budget] {
                assert_eq!(
                    spare_bytes(figures(budget, used), 0),
                    SPARE_LEAST,
                    "{} GiB card, {} MB in use",
                    budget / GB,
                    used / MB
                );
            }
        }
    }

    #[test]
    fn the_ceiling_is_its_least_with_no_figures() {
        assert_eq!(spare_bytes(None, 0), SPARE_LEAST);
        assert_eq!(spare_bytes(None, 4 * GB), SPARE_LEAST);
    }

    /// Over every use from none to the budget, on cards of 4, 8 and 16 GiB,
    /// the ceiling stays in bytes between its least and its most and never
    /// passes half the room above its least.
    #[test]
    fn the_ceiling_is_bounded_in_bytes_for_every_use() {
        for budget in [4 * GB, 8 * GB, 16 * GB] {
            for used in (0..=budget).step_by(32 << 20) {
                let most = spare_bytes(figures(budget, used), 0);
                let half_room = target(budget).saturating_sub(used) / 2;
                assert!(
                    (SPARE_LEAST..=SPARE_MOST).contains(&most)
                        && most <= half_room.max(SPARE_LEAST),
                    "{} GiB card, {} MB in use: {} MB",
                    budget / GB,
                    used / MB,
                    most / MB
                );
            }
        }
    }

    #[test]
    fn the_heaps_kept_do_not_shrink_their_own_ceiling() {
        let without = spare_bytes(figures(8 * GB, 6 * GB), 0);
        assert_eq!(
            spare_bytes(figures(8 * GB, 6 * GB + without), without),
            without
        );
    }

    /// With the heaps kept at the ceiling, the use stays under the target
    /// wherever half the room is more than the least.
    #[test]
    fn heaps_kept_at_the_ceiling_leave_the_use_under_the_target() {
        for budget in [4 * GB, 8 * GB, 16 * GB] {
            for other in (0..=target(budget)).step_by(32 << 20) {
                let kept = spare_bytes(figures(budget, other), 0);
                if (target(budget) - other) / 2 >= SPARE_LEAST {
                    assert!(
                        other + kept <= target(budget),
                        "{} GiB card, {} MB in use besides the heaps",
                        budget / GB,
                        other / MB
                    );
                }
            }
        }
    }

    #[test]
    fn small_card_block_scales_empty_heap_floor_and_cap() {
        let block = 4 * MB;
        assert_eq!(super::spare_bytes_for(figures(8 * GB, target(8 * GB)), 0, block), 8 * MB);
        assert_eq!(super::spare_bytes_for(figures(8 * GB, 6 * GB), 0, block), 16 * MB);
        assert_eq!(super::spare_bytes_for(None, 0, block), 8 * MB);
    }
}
