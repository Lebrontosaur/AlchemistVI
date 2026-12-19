//! The card's memory as the Linux kernel counts it, under Wine: what every
//! program has on the card, what of it is ours, and what that leaves the
//! layer.
//!
//! **Why not the system's figures.** Through Wine (`Host::video_memory`) they
//! count what this process allocated, wherever it lies now, and the budget is
//! that and most of what looks free: it rises with the use, and again once
//! the kernel has moved the process's memory to the PC's. Neither shows the
//! driver's own memory (its heaps, compression data, page tables), which is
//! 1 to 2 GB past the system's count of ours.
//!
//! **What is read**, every [`EVERY`], on a thread of its own:
//! - the whole card's use by all programs: the kernel's accounting of device
//!   memory by control group (`dmem`), whose root any program may read
//!   ([`WHOLE`]);
//! - where the kernel or the card's driver has none (it came with Linux
//!   6.14, and not for every driver): what the system's budget says is free
//!   ([`by_budget`]). Not a sum over the other programs' `fdinfo`: in the
//!   container Steam runs games in, theirs may not be read;
//! - ours on the card and in the PC's memory (`/proc/<pid>/fdinfo`,
//!   `drm-resident-*`).
//!
//! **What is left** ([`left`]). Of the card, all that is in use and not in
//! the system's count of our use is not the layer's to give: other programs'
//! and the driver's own. Memory of ours that the kernel moved to the PC's is
//! still in that count, so it is added to what the card holds: without it, a
//! card that has spilled looks to have room. The most of that share in the
//! last [`WINDOW`] and a reserve are taken off the card, and the rest is the
//! ceiling (`crate::cardmem::kernel_leaves`).
//!
//! Wine opens files in its server, so `/proc/self` is the server's; this
//! process is found by the program its command line names, among those that
//! have the card open. (Not by `comm`: that is the first thread's name, which
//! the title or the layer may change.)

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_secs(2);
const LINE: Duration = Duration::from_secs(60);
/// How long after the start this process is first looked for (the device is
/// being made as the thread starts), and how long between two looks for it.
const FIRST: Duration = Duration::from_secs(20);
const AGAIN: Duration = Duration::from_secs(60);
/// How long a share of the card that is not the layer's is held against it:
/// what another program or the driver let go of it may take again.
const WINDOW: Duration = Duration::from_secs(60);
/// What goes from the card to the PC's memory between two looks to be said.
const LEAST_MOVED: u64 = 32 << 20;
/// What the use may change by while the kernel's files are read for the two
/// to be of one moment.
const STEADY: u64 = 32 << 20;
/// The least the ceiling rises by: smaller changes of other programs would
/// have textures go to and fro.
const LEAST_RISE: u64 = 64 << 20;

/// The use of device memory by all programs, by region.
const WHOLE: &str = "Z:\\sys\\fs\\cgroup\\dmem.current";

/// Bytes on the card and in the PC's memory.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Resident {
    card: u64,
    pc: u64,
}

/// A program's connection to a card: its number, the card's address on the
/// bus, and what it has resident.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Client {
    id: u64,
    device: String,
    resident: Resident,
}

/// The client of one file of `fdinfo`; `None` for a file of no card.
fn client(text: &str) -> Option<Client> {
    let mut id = None;
    let mut device = String::new();
    let mut r = Resident::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once(':') else { continue };
        if key == "drm-client-id" {
            id = value.trim().parse().ok();
        } else if key == "drm-pdev" {
            value.trim().clone_into(&mut device);
        } else if let Some(region) = key.strip_prefix("drm-resident-") {
            let mut words = value.split_whitespace();
            let Some(n) = words.next().and_then(|n| n.parse::<u64>().ok()) else { continue };
            let unit = match words.next() {
                Some("KiB") => 1 << 10,
                Some("MiB") => 1 << 20,
                Some("GiB") => 1 << 30,
                _ => 1,
            };
            let bytes = n.saturating_mul(unit);
            if region.starts_with("vram") || region.starts_with("local") {
                r.card = r.card.saturating_add(bytes);
            } else if region == "gtt" || region.starts_with("system") {
                r.pc = r.pc.saturating_add(bytes);
            }
        }
    }
    Some(Client { id: id?, device, resident: r })
}

/// The sum over `clients`, each counted once however many files are of it;
/// `None` with no client.
fn sum(clients: impl Iterator<Item = Client>) -> Option<Resident> {
    let each: HashMap<u64, Resident> = clients.map(|c| (c.id, c.resident)).collect();
    (!each.is_empty()).then(|| {
        each.values().fold(Resident::default(), |a, r| Resident {
            card: a.card.saturating_add(r.card),
            pc: a.pc.saturating_add(r.pc),
        })
    })
}

/// The bytes all programs have on the card at `device` on the bus, by the
/// kernel's lines of `text` (`drm/<address>/vram0 <bytes>`). With no address
/// known yet, those of the only card there is.
fn on_the_card(text: &str, device: Option<&str>) -> Option<u64> {
    let mut all: Option<(&str, u64)> = None;
    for line in text.lines() {
        let Some((region, bytes)) = line.trim().rsplit_once(' ') else { continue };
        let Some((card, part)) = region.strip_prefix("drm/").and_then(|r| r.rsplit_once('/')) else { continue };
        let Ok(bytes) = bytes.parse::<u64>() else { continue };
        if !part.starts_with("vram") || device.is_some_and(|d| d != card) {
            continue;
        }
        all = match all {
            Some((one, _)) if one != card => return None,
            Some((one, sum)) => Some((one, sum.saturating_add(bytes))),
            None => Some((card, bytes)),
        };
    }
    all.map(|(_, bytes)| bytes)
}

/// The bytes all programs have on a card of `card` bytes, by the system's
/// budget and our use: Mesa's Vulkan driver for Intel gives as the budget our
/// use and nine tenths of what the kernel says is free. (A budget under the
/// use: nothing is.)
fn by_budget(card: u64, budget: u64, used: u64) -> u64 {
    card.saturating_sub(budget.saturating_sub(used) / 9 * 10)
}

/// What went from the card to the PC's memory between two looks: the lesser
/// of what one lost and the other gained, so neither a texture let go nor
/// an upload is taken for it.
fn moved_off(before: Resident, now: Resident) -> u64 {
    before.card.saturating_sub(now.card).min(now.pc.saturating_sub(before.pc))
}

/// One look at the card, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sample {
    /// What all programs have on the card.
    all: u64,
    /// What we have, by the kernel's count; `None`: not found.
    ours: Option<Resident>,
    /// Our use of the card and of the PC's memory, by the system's count.
    used: u64,
    shared: u64,
}

impl Sample {
    /// Of ours, what the kernel moved to the PC's memory: what is there past
    /// what the layer put there.
    fn moved(&self) -> u64 {
        self.ours.map_or(0, |o| o.pc.saturating_sub(self.shared))
    }

    /// What of the card is not in the system's count of our use, were what
    /// the kernel moved back on it: other programs' and the driver's own.
    fn not_the_layers(&self) -> u64 {
        self.all.saturating_add(self.moved()).saturating_sub(self.used)
    }
}

/// What of a card of `card` bytes is left to the layer beside `not_the_layers`
/// of it: the rest less a sixty-fourth of the card (191 MB of 12 GB), what the
/// driver and the desktop take between two looks. Never under half the card:
/// a program that takes more than that has to share it by the kernel's rule.
fn left(card: u64, not_the_layers: u64) -> u64 {
    card.saturating_sub(card / 64).saturating_sub(not_the_layers).max(card / 2)
}

/// The ceiling over a run of looks ([`left`] by the most not the layer's in
/// the last [`WINDOW`]): it falls at once, and rises by [`LEAST_RISE`] or more.
#[derive(Debug, Default)]
struct Ceiling {
    looks: VecDeque<(Duration, u64)>,
    now: u64,
}

impl Ceiling {
    /// The ceiling with `sample` of a card of `card` bytes, seen `at` since
    /// the start.
    fn step(&mut self, card: u64, sample: &Sample, at: Duration) -> u64 {
        while self.looks.front().is_some_and(|&(then, _)| at.saturating_sub(then) > WINDOW) {
            self.looks.pop_front();
        }
        self.looks.push_back((at, sample.not_the_layers()));
        let most = self.looks.iter().map(|&(_, share)| share).max().unwrap_or(0);
        let c = left(card, most);
        if self.now == 0 || c < self.now || c >= self.now.saturating_add(LEAST_RISE) {
            self.now = c;
        }
        self.now
    }
}

/// Whether a command line (its words ended by zeros) is of the program
/// `exe`, whatever folder it names it in and however.
fn names(line: &[u8], exe: &str) -> bool {
    line.split(|&b| b == 0).any(|word| {
        let word = String::from_utf8_lossy(word);
        word.rsplit(['\\', '/']).next().is_some_and(|file| file.eq_ignore_ascii_case(exe))
    })
}

/// The clients of process `pid`, each once, with the file each was read
/// from; none where this user may not read them.
fn clients_of(pid: u32) -> Vec<(String, Client)> {
    let Ok(open) = std::fs::read_dir(format!("Z:\\proc\\{pid}\\fdinfo")) else { return Vec::new() };
    let mut found: Vec<(String, Client)> = Vec::new();
    for f in open.flatten() {
        let Some(fd) = f.file_name().to_str().map(str::to_owned) else { continue };
        let path = format!("Z:\\proc\\{pid}\\fdinfo\\{fd}");
        let Some(c) = std::fs::read_to_string(&path).ok().as_deref().and_then(client) else { continue };
        if !found.iter().any(|(_, known)| known.id == c.id) {
            found.push((path, c));
        }
    }
    found
}

/// This process as the kernel knows it.
#[derive(Debug)]
struct Own {
    /// The card's address on the bus.
    device: String,
    /// Its files of `fdinfo` that are of that card, one a client.
    files: Vec<String>,
}

impl Own {
    /// This process, found by its program's name; another of that name
    /// beside it: the one with most on a card.
    fn find() -> Option<Own> {
        let exe = std::env::current_exe().ok()?;
        let exe = exe.file_name()?.to_str()?;
        let mut best: Option<(u64, Own)> = None;
        for process in std::fs::read_dir("Z:\\proc").ok()?.flatten() {
            let Some(pid) = process.file_name().to_str().and_then(|p| p.parse().ok()) else { continue };
            if !std::fs::read(format!("Z:\\proc\\{pid}\\cmdline")).is_ok_and(|line| names(&line, exe)) {
                continue;
            }
            let clients = clients_of(pid);
            let Some(device) = clients.iter().max_by_key(|(_, c)| c.resident.card).map(|(_, c)| c.device.clone()) else {
                continue;
            };
            let of_card = || clients.iter().filter(|(_, c)| c.device == device);
            let bytes = of_card().fold(0u64, |sum, (_, c)| sum.saturating_add(c.resident.card));
            if best.as_ref().is_none_or(|(most, _)| bytes >= *most) {
                let files = of_card().map(|(path, _)| path.clone()).collect();
                best = Some((bytes, Own { device, files }));
            }
        }
        best.map(|(_, own)| own)
    }

    /// What it has now; `None` once its files are gone.
    fn look(&self) -> Option<Resident> {
        sum(self.files.iter().filter_map(|f| client(&std::fs::read_to_string(f).ok()?)))
    }
}

/// The thread's state between two looks.
#[derive(Default)]
struct Watch {
    own: Option<Own>,
    /// When this process was last looked for, since the start.
    sought: Option<Duration>,
}

impl Watch {
    /// One look at the card of `card` bytes, `at` since the start; `None`
    /// where the system reports no figures, or our use changed while the
    /// kernel's files were read.
    fn look(&mut self, host: &crate::host::Host, card: u64, at: Duration) -> Option<Sample> {
        if self.own.is_none() && at >= self.sought.map_or(FIRST, |then| then + AGAIN) {
            self.sought = Some(at);
            self.own = Own::find();
            match &self.own {
                Some(own) => tracing::info!(
                    clients = own.files.len(),
                    "the kernel's count of the card's memory: found for this process"
                ),
                None => tracing::debug!("the kernel's count of the card's memory: this process is not found yet"),
            }
        }
        let [[_, before, ..], _] = host.video_memory_groups()?;
        let ours = self.own.as_ref().and_then(Own::look);
        if ours.is_none() {
            self.own = None;
        }
        let device = self.own.as_ref().map(|own| own.device.as_str());
        let whole = std::fs::read_to_string(WHOLE).ok().and_then(|text| on_the_card(&text, device));
        let [[budget, used, ..], [_, shared, ..]] = host.video_memory_groups()?;
        let all = whole.unwrap_or_else(|| by_budget(card, budget, used));
        (used.abs_diff(before) <= STEADY).then_some(Sample { all, ours, used, shared })
    }
}

/// Starts the thread, for a card of `card` bytes. Once a run, under Wine.
pub(crate) fn start(card: u64) {
    let started = std::thread::Builder::new().name("larp-kernelmem".into()).spawn(move || {
        #[cfg(windows)]
        // SAFETY: the calling thread's own priority.
        unsafe {
            use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
        }
        let start = Instant::now();
        let mut watch = Watch::default();
        let mut ceiling = Ceiling::default();
        let mut last: Option<Resident> = None;
        let mut said: Option<Instant> = None;
        loop {
            std::thread::sleep(EVERY);
            let Some(host) = crate::host::host_if_initialized() else { continue };
            let from = Instant::now();
            let Some(now) = watch.look(host, card, start.elapsed()) else { continue };
            let took = from.elapsed();
            let most = ceiling.step(card, &now, start.elapsed());
            crate::cardmem::kernel_leaves(most);
            let off = last.zip(now.ours).map_or(0, |(before, ours)| moved_off(before, ours));
            last = now.ours;
            if off >= LEAST_MOVED {
                tracing::warn!(
                    "the kernel moved about {} MB of ours off the card: {} MB of ours it moved are in the PC's memory now; \
                     frames are slower while the card reads that over the bus",
                    off >> 20,
                    now.moved() >> 20
                );
            }
            if said.is_none_or(|at| at.elapsed() >= LINE) {
                said = Some(Instant::now());
                say(card, &now, most, took);
            }
        }
    });
    if let Err(e) = started {
        tracing::warn!(error = %e, "the kernel's count of the card's memory: no thread; the layer goes by a share of the card");
    }
}

/// The line of one look.
fn say(card: u64, now: &Sample, most: u64, took: Duration) {
    let ours = now.ours.map_or(String::new(), |o| {
        format!(
            ": {} MB other programs', {} MB ours ({} MB past the layer's count of {} MB: the driver's own); {} MB of ours \
             in the PC's memory, {} MB of it moved there by the kernel",
            now.all.saturating_sub(o.card) >> 20,
            o.card >> 20,
            o.card.saturating_add(now.moved()).saturating_sub(now.used) >> 20,
            now.used >> 20,
            o.pc >> 20,
            now.moved() >> 20,
        )
    });
    tracing::info!(
        "the kernel's count of the card's memory: {} of {} MB in use{ours}; that leaves the layer {} MB at most; read in \
         {:.1} ms",
        now.all >> 20,
        card >> 20,
        most >> 20,
        took.as_secs_f64() * 1e3
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const XE: &str = "pos:\t0\ndrm-driver:\txe\ndrm-client-id:\t24\ndrm-pdev:\t0000:03:00.0\ndrm-total-gtt:\t9 MiB\n\
                      drm-resident-gtt:\t15928 KiB\ndrm-total-vram0:\t900 MiB\ndrm-resident-vram0:\t140136 KiB\n\
                      drm-resident-stolen:\t0\n";
    const MB: u64 = 1 << 20;
    const B580: u64 = 12216 * MB;

    #[test]
    fn a_process_is_known_by_the_program_on_its_command_line() {
        assert!(names(b"Z:\\games\\release\\larp.exe\0run\0--execute\0", "larp.exe"));
        assert!(names(b"/usr/bin/wine-preloader\0/games/Larp.exe\0run\0", "larp.exe"));
        assert!(!names(b"cmd.exe\0/c\0Z:\\logs\\run-larp.exe.bat\0", "larp.exe"));
        assert!(!names(b"", "larp.exe"));
    }

    /// This process is found, with what it holds on the card, which is part
    /// of what all programs hold there; and what is made next is in both.
    #[test]
    #[ignore = "requires a hardware D3D12 adapter, under Wine"]
    fn this_process_is_found_by_the_kernels_count() {
        use windows::Win32::Graphics::{Direct3D::D3D_FEATURE_LEVEL_12_0, Direct3D12::*, Dxgi::*};
        let mut device: Option<ID3D12Device> = None;
        // SAFETY: plain creation on the default adapter.
        unsafe { D3D12CreateDevice(None, D3D_FEATURE_LEVEL_12_0, &mut device) }.unwrap();
        let device = device.unwrap();
        let from = Instant::now();
        let own = Own::find().expect("this process");
        eprintln!("[KERNELMEM] found in {:?}: {own:?}", from.elapsed());
        let whole = || on_the_card(&std::fs::read_to_string(WHOLE).ok()?, Some(&own.device));
        let (before, all) = (own.look().unwrap(), whole());
        eprintln!("[KERNELMEM] {before:?}, whole card {all:?}");
        // SAFETY: plain queries; the out pointers are ours.
        let (card, info) = unsafe {
            let adapter: IDXGIAdapter3 = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0))
                .unwrap()
                .EnumAdapterByLuid(device.GetAdapterLuid())
                .unwrap();
            let mut info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
            adapter.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut info).unwrap();
            (adapter.GetDesc1().unwrap().DedicatedVideoMemory as u64, info)
        };
        let budget = by_budget(card, info.Budget, info.CurrentUsage);
        eprintln!("[KERNELMEM] by the budget {} of {} MB for all programs", budget / MB, card / MB);
        let (mut heap, size) = (None::<ID3D12Heap>, 256 * MB);
        let desc = D3D12_HEAP_DESC {
            SizeInBytes: size,
            Properties: D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() },
            ..Default::default()
        };
        // SAFETY: plain creation; the out pointer is ours.
        unsafe { device.CreateHeap(&desc, &mut heap) }.unwrap();
        let grown = own.look().unwrap().card - before.card;
        assert!((size..size + 64 * MB).contains(&grown), "ours grew by {grown}");
        if let Some(all) = all {
            assert!(all >= before.card);
            assert!(all.abs_diff(budget) <= 128 * MB, "the kernel's {all} and the budget's {budget}");
            let grown = whole().unwrap().saturating_sub(all);
            assert!(grown >= size - 64 * MB, "the whole card's grew by {grown}");
        } else {
            eprintln!("[KERNELMEM] no count of the whole card on this kernel");
        }
        drop(heap);
    }

    /// On an Arc under Wine, a look by the layer's own host gives a ceiling
    /// and the layer's figures go by it.
    #[test]
    #[ignore = "requires a hardware D3D12 adapter, under Wine"]
    fn the_kernels_count_is_the_layers_ceiling() {
        let Some(host) = crate::host::host().filter(|h| !h.is_uma() && crate::host::is_intel_vendor()) else {
            eprintln!("no discrete Arc: skipped");
            return;
        };
        let card = host.adapter_memory();
        let mut watch = Watch::default();
        let look = (0..10).find_map(|_| watch.look(host, card, FIRST)).expect("a look with a steady use");
        assert!(look.ours.is_some(), "{look:?}");
        let most = Ceiling::default().step(card, &look, FIRST);
        say(card, &look, most, Duration::ZERO);
        eprintln!("[KERNELMEM] {look:?} leaves {} MB", most / MB);
        assert!((card / 2..card).contains(&most));
        crate::cardmem::kernel_leaves(most);
        let figures = crate::cardmem::figures().unwrap();
        // The layer's own thread may have looked again since.
        assert!(figures.most.abs_diff(most) <= 256 * MB, "{figures:?}");
    }

    #[test]
    fn a_clients_resident_memory_is_read_and_counted_once() {
        let r = Resident { card: 140136 << 10, pc: 15928 << 10 };
        let xe = client(XE).unwrap();
        assert_eq!(xe, Client { id: 24, device: "0000:03:00.0".to_owned(), resident: r });
        assert_eq!(client("pos:\t0\nflags:\t02\n"), None);
        assert_eq!(sum([xe.clone(), xe.clone()].into_iter()), Some(r));
        let other = Client { id: 25, ..xe.clone() };
        assert_eq!(sum([xe, other].into_iter()).unwrap().card, 2 * r.card);
        assert_eq!(sum(std::iter::empty()), None);
    }

    #[test]
    fn the_whole_cards_use_is_read_for_our_card_only() {
        let one = "drm/0000:03:00.0/vram0 1161183232\n";
        assert_eq!(on_the_card(one, None), Some(1161183232));
        assert_eq!(on_the_card(one, Some("0000:03:00.0")), Some(1161183232));
        assert_eq!(on_the_card(one, Some("0000:04:00.0")), None);
        // Two parts of one card, another card, a region that is not the card's own memory.
        let two = "drm/0000:03:00.0/vram0 5\ndrm/0000:03:00.0/vram1 7\ndrm/0000:03:00.0/stolen 100\ndrm/0000:04:00.0/vram0 11\n";
        assert_eq!(on_the_card(two, Some("0000:03:00.0")), Some(12));
        assert_eq!(on_the_card(two, Some("0000:04:00.0")), Some(11));
        assert_eq!(on_the_card(two, None), None, "which card is ours is not known");
        assert_eq!(on_the_card("", None), None);
        assert_eq!(on_the_card("drm/0000:03:00.0/vram0 max\n", None), None);
    }

    /// The budget and the use of a recorded session on a B580, with the
    /// kernel's count of ours beside them: 9,548 and 9,139 MB with 10,742 of
    /// ours leave some 1,020 to other programs, as 9,507 and 1,984 with 2,715
    /// did at its start.
    #[test]
    fn what_is_free_by_the_budget_says_what_all_programs_have() {
        let others = |budget: u64, used: u64, ours: u64| by_budget(B580, budget * MB, used * MB) / MB - ours;
        assert_eq!(others(9548, 9139, 10742), 1019);
        assert_eq!(others(9507, 1984, 2715), 1142);
        // No room by the budget: the card is full.
        assert_eq!(by_budget(B580, 9000 * MB, 9100 * MB), B580);
    }

    #[test]
    fn only_what_left_the_card_for_the_pc_is_a_move() {
        let at = |card: u64, pc: u64| Resident { card: card * MB, pc: pc * MB };
        // A spill: 99 MB gone from the card, 198 more in the PC's.
        assert_eq!(moved_off(at(11613, 398), at(11514, 596)) / MB, 99);
        assert_eq!(moved_off(at(11000, 400), at(10500, 400)), 0);
        assert_eq!(moved_off(at(11000, 400), at(11100, 700)), 0);
    }

    /// A look with `others` MB of other programs', and ours by both counts.
    fn sample(others: u64, card: u64, pc: u64, used: u64, shared: u64) -> Sample {
        Sample {
            all: (others + card) * MB,
            ours: Some(Resident { card: card * MB, pc: pc * MB }),
            used: used * MB,
            shared: shared * MB,
        }
    }

    /// The figures of a recorded spill on a B580 (the kernel's count of ours
    /// on the card and in the PC's memory, the system's of both), with 600 MB
    /// of other programs': as the kernel moves 650 MB of ours off the card,
    /// the system's budget rises from 9,465 to 10,196 MB. What is left to the
    /// layer does not rise, and the use is past it from before the first move.
    #[test]
    fn a_card_that_has_spilled_does_not_look_to_have_room() {
        let before = sample(600, 10887, 386, 9107, 384);
        let loading = sample(600, 11323, 386, 9537, 384);
        let after = sample(600, 11237, 1052, 10027, 400);
        assert_eq!(after.moved(), 652 * MB);
        let mut c = Ceiling::default();
        let first = c.step(B580, &before, Duration::from_secs(0));
        // 12216 less 190.875, 600 and 10887 + 2 - 9107.
        assert_eq!(first / MB, 9643);
        assert!(before.used < first);
        let mut at = 0;
        for s in [loading, after, after, after] {
            at += 45;
            let now = c.step(B580, &s, Duration::from_secs(at));
            assert!(now <= first + 16 * MB, "{now}");
        }
        assert!(after.used > c.now);
        // Without what the kernel moved, the same look leaves more than the card has.
        let blind = Sample { ours: None, ..after };
        assert!(left(B580, blind.not_the_layers()) > after.used);
    }

    #[test]
    fn what_other_programs_take_is_taken_off_at_once_and_given_back_after_a_while() {
        let at = |others: u64| sample(others, 10000, 400, 8200, 400);
        let mut c = Ceiling::default();
        let quiet = c.step(B580, &at(500), Duration::from_secs(0));
        assert_eq!(c.step(B580, &at(1500), Duration::from_secs(2)), quiet - 1000 * MB);
        // Held while the window has it, then given back.
        assert_eq!(c.step(B580, &at(500), Duration::from_secs(4)), quiet - 1000 * MB);
        assert_eq!(c.step(B580, &at(500), Duration::from_secs(62)), quiet - 1000 * MB);
        assert_eq!(c.step(B580, &at(500), Duration::from_secs(63)), quiet);
        // A little less taken does not raise it; a little more lowers it.
        let mut c = Ceiling::default();
        c.step(B580, &at(500), Duration::from_secs(0));
        assert_eq!(c.step(B580, &at(440), Duration::from_secs(100)), quiet);
        assert_eq!(c.step(B580, &at(510), Duration::from_secs(102)), quiet - 10 * MB);
    }

    #[test]
    fn the_layer_is_left_half_the_card_whatever_others_take() {
        for card in [6 << 30, 8 << 30, 10 << 30, B580, 16 << 30] {
            assert_eq!(left(card, card), card / 2);
            assert_eq!(left(card, 0), card - card / 64);
        }
    }
}
