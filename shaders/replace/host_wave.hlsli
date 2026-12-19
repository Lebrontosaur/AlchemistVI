// host_wave.hlsli: the host wave a replacement with ray queries runs in.
//
// The replacements that trace (README "Ray tracing") are written for host waves of 32 lanes:
// [WaveSize(32)], a console wave of 32 as one host wave, one of 64 as two. LARP_HOST_WAVE (32 unless
// the build names another: 16) is the size they declare. With 32 nothing here changes anything: the
// macros below are empty or the value itself, and the compiled container is what it was.
//
// Why 16: Intel's Xe2 cards (Arc B-series) run ray queries 8 or 16 lanes wide. A compute program that
// declares 32 is compiled 32 wide by the driver, and its first dispatch with a ray query does not
// come back: the driver resets the engine and the device is removed (Mesa ANV, December 2026:
// "Engine reset: engine_class=rcs", "Timedout job"). A program that declares 16 runs.
//
// With 16 a console wave of 32 runs as two host waves, each of which sees its own 16 lanes and the
// other 16 as lanes that are not active. The code keeps its console lane numbers:
//
// - WaveGetLaneIndex() is the console lane (0..31): the thread's index in its group, which is what
//   the host lane was with waves of 32 (a host wave holds consecutive threads; the code this was made
//   from says so itself, `first thread & ~31` + lane).
// - WaveActiveBallot(c).x has the wave's bits at its console lanes (the host's ballot moved up by the
//   wave's first console lane): `firstbitlow(ballot) == lane` elects a lane of this host wave, and
//   `countbits(ballot & (lanes below))` ranks within it.
// - WaveReadLaneAt(v, lane) takes a console lane and reads this host wave's lane for it. The lanes the
//   code names are its own wave's: the first set bit of its ballot, or a lane of its own quad of four.
// - WaveReadLaneFirst, WaveActiveSum, WaveActiveMin, WaveActiveMax and WaveActiveCountBits are the
//   host's, over the 16 lanes.
//
// What differs from one wave of 32: what the code does once a wave (an election, a sum, a minimum) it
// does once for each 16 lanes. A lane's own work is the same.
//
// The three places a replacement names this file's macros beside the include:
// - LARP_WAVE_ENTER(i) at the start of `main`, with the thread's SV_GroupIndex;
// - LARP_WAVE_BASE(v) around the group-shared counter that numbers the host waves of a group of 64
//   threads (each wave's lane 0 adds 32 and the wave reads what was there): with 16 the wave's console
//   wave is told by its threads' indices, as four host waves cannot be numbered by one add each;
// - LARP_STORE_OR(slot, ballot) and LARP_STORE_ADD(slot, sum) where a host wave leaves its ballot or
//   its sum in group-shared memory for the group's other wave: with 16 two host waves leave them for
//   one console wave's half, so the slot is cleared and they are combined.
//
// A program whose thread group is one console wave of 32 (numthreads(32, 1, 1)) and that hands what
// a wave operation gave it to one lane for the whole group (CS_TraceShadowRays_Checkerboard: lane 0
// decides the 8 x 8 tile from the wave's minimum, sums, count and whether all lanes agree) needs
// that operation over all 32 threads. With 16 each host wave has only its own half: lane 0 decided
// the tile from half of its pixels, and the other half took that decision (tile-sized blocks of
// wrong shadow, 2026-12-13). The LARP_GROUP32_* below are those operations over the group; with 32
// they are the wave operations themselves. Every thread of the group must reach each call (a group
// barrier), as at the top of `main`. LARP_GROUP32_SYNC() is the console's GroupMemoryBarrier()
// between the wave's lanes: with 16 the two host waves are not in step, so it is a group barrier.

#ifndef LARP_HOST_WAVE_HLSLI
#define LARP_HOST_WAVE_HLSLI

#ifndef LARP_HOST_WAVE
#define LARP_HOST_WAVE 16
#endif

#if LARP_HOST_WAVE == 32

#define LARP_WAVE_ENTER(i)
// (The thread's index for LARP_GROUP64_*, which with 32 still has two host waves to join: set by
// LARP_GROUP64_ENTER(i), with the thread's SV_GroupIndex, in a program that uses them.)
static uint larp_thread64;
#define LARP_GROUP64_ENTER(i) larp_thread64 = (i)
#define LARP_THREAD_INDEX larp_thread64
#define LARP_WAVE_BASE(v) (v)
#define LARP_STORE_OR(slot, v) slot = (v)
#define LARP_STORE_ADD(slot, v) slot = (v)
#define LARP_GROUP32_SYNC() GroupMemoryBarrier()
float larp_group32_min(float v) { return WaveActiveMin(v); }
uint larp_group32_min_u(uint v) { return WaveActiveMin(v); }
float larp_group32_sum(float v) { return WaveActiveSum(v); }
uint4 larp_group32_ballot(bool c) { return WaveActiveBallot(c); }
// The group's first thread's `v`, every thread here (the console's WaveReadLaneFirst where the whole wave is).
uint larp_group32_first(uint v) { return WaveReadLaneFirst(v); }
// A console wave's own group-shared scratch, in a group that is one console wave: with 32 the
// group's, with 16 each host wave's own n words past it (LARP_HALF_REGION, the offset to add).
#define LARP_HALF_REGION(n) 0u
bool larp_group32_any(bool d) { return WaveActiveAnyTrue(d); }
// Whether a lane's `v` differs from the wave's first lane's (the console's `WaveReadLaneAt(v,
// firstbitlow(WaveActiveBallot(true).x)) == v` test), as integers or as floats.
bool larp_group32_differs(uint v) { return countbits(WaveActiveBallot(!(WaveReadLaneAt(v, firstbitlow(WaveActiveBallot(true).x)) == v)).x) != 0u; }
bool larp_group32_differs_f(float v) { return countbits(WaveActiveBallot(!(asfloat(WaveReadLaneAt(asuint(v), firstbitlow(WaveActiveBallot(true).x))) == v)).x) != 0u; }

#else

// The thread's index in its group (SV_GroupIndex), set by LARP_WAVE_ENTER.
static uint larp_thread;

// The console lane of this host wave's lane 0 (0 or 16 with waves of 16).
uint larp_wave_start() { return (larp_thread - WaveGetLaneIndex()) & 31u; }
// This thread's console lane.
uint larp_console_lane() { return larp_thread & 31u; }
// A host ballot at its console lanes.
uint4 larp_console_ballot(uint4 host) { return uint4(host.x << larp_wave_start(), 0u, 0u, 0u); }
// The host lane of a console lane of this wave.
uint larp_host_lane(uint console) { return (console - larp_wave_start()) & (LARP_HOST_WAVE - 1u); }

#define LARP_WAVE_ENTER(i) larp_thread = (i)
#define LARP_THREAD_INDEX larp_thread
#define LARP_GROUP64_ENTER(i)
#define LARP_WAVE_BASE(v) (larp_thread & 4294967264u)
#define LARP_STORE_OR(slot, v) { if (larp_console_lane() == 0u) { slot = 0u; } GroupMemoryBarrierWithGroupSync(); InterlockedOr(slot, (v)); }
#define LARP_STORE_ADD(slot, v) { if (larp_console_lane() == 0u) { slot = 0u; } GroupMemoryBarrierWithGroupSync(); if (WaveIsFirstLane()) { InterlockedAdd(slot, (v)); } }

// The group's two host waves of 16 (threads 0-15 and 16-31, as LARP_WAVE_ENTER numbers them).
groupshared uint larp_group32_slots[4];
#define LARP_GROUP32_SYNC() GroupMemoryBarrierWithGroupSync()
uint larp_group32_half() { return (larp_thread >> 4u) & 1u; }
// Each host wave builds and reads its own list where the console's wave had the group's scratch to
// itself (two host waves writing the same slots would mix their lists): n words apart.
#define LARP_HALF_REGION(n) (larp_group32_half() * (n))
// Each host wave's first lane leaves its value in its slot; every thread reads both.
uint2 larp_group32_pair(uint v)
{
    if (WaveIsFirstLane()) { larp_group32_slots[larp_group32_half()] = v; }
    GroupMemoryBarrierWithGroupSync();
    uint2 r = uint2(larp_group32_slots[0], larp_group32_slots[1]);
    GroupMemoryBarrierWithGroupSync();
    return r;
}
float larp_group32_min(float v) { uint2 p = larp_group32_pair(asuint(WaveActiveMin(v))); return min(asfloat(p.x), asfloat(p.y)); }
uint larp_group32_min_u(uint v) { uint2 p = larp_group32_pair(WaveActiveMin(v)); return min(p.x, p.y); }
float larp_group32_sum(float v) { uint2 p = larp_group32_pair(asuint(WaveActiveSum(v))); return asfloat(p.x) + asfloat(p.y); }
// The ballot at console lanes (the host's, moved up: larp_console_ballot), the two halves joined.
uint4 larp_group32_ballot(bool c) { uint2 p = larp_group32_pair(larp_console_ballot(WaveActiveBallot(c)).x); return uint4(p.x | p.y, 0u, 0u, 0u); }
// The group's first thread (lane 0: every thread is here) leaves its `v`; each compares its own.
uint larp_group32_first(uint v)
{
    if (larp_thread == 0u) { larp_group32_slots[2] = v; }
    GroupMemoryBarrierWithGroupSync();
    uint r = larp_group32_slots[2];
    GroupMemoryBarrierWithGroupSync();
    return r;
}
bool larp_group32_any(bool d) { uint2 p = larp_group32_pair(WaveActiveAnyTrue(d) ? 1u : 0u); return (p.x | p.y) != 0u; }
bool larp_group32_differs(uint v) { return larp_group32_any(larp_group32_first(v) != v); }
bool larp_group32_differs_f(float v) { return larp_group32_any(!(asfloat(larp_group32_first(asuint(v))) == v)); }

// From here on the three names are the console's. A macro's own name in its text is not expanded
// again, so each still ends at the host's intrinsic.
#define WaveGetLaneIndex() larp_console_lane()
#define WaveActiveBallot(c) larp_console_ballot(WaveActiveBallot(c))
#define WaveReadLaneAt(v, lane) WaveReadLaneAt(v, larp_host_lane(lane))

#endif


// A program whose thread group is one console wave of 64 (numthreads(64, 1, 1)): 64 / LARP_HOST_WAVE host
// waves (two with 32, four with 16). Where lane 0 decides for the group from a sum, a minimum or a vote
// of the console's wave (CS_TraceShadowRays_Full: a sum over the 64 lanes times 1/64), each host wave
// has only its part: LARP_GROUP64_* are those operations over the group, through group-shared memory.
// Every thread of the group must reach each call.
#define LARP_GROUP64_WAVES (64u / LARP_HOST_WAVE)
groupshared uint larp_group64_slots[4];
// Each host wave's first lane leaves `v` in its slot; every thread reads them (with two, .z and .w repeat .x).
uint4 larp_group64_gather(uint v)
{
    if (WaveIsFirstLane()) { larp_group64_slots[LARP_THREAD_INDEX / LARP_HOST_WAVE] = v; }
    GroupMemoryBarrierWithGroupSync();
    uint4 r = uint4(larp_group64_slots[0], larp_group64_slots[1], larp_group64_slots[0], larp_group64_slots[0]);
    if (LARP_GROUP64_WAVES > 2u) { r.z = larp_group64_slots[2]; r.w = larp_group64_slots[3]; }
    GroupMemoryBarrierWithGroupSync();
    return r;
}
float larp_group64_min(float v) { uint4 p = larp_group64_gather(asuint(WaveActiveMin(v))); return min(min(asfloat(p.x), asfloat(p.y)), min(asfloat(p.z), asfloat(p.w))); }
uint larp_group64_min_u(uint v) { uint4 p = larp_group64_gather(WaveActiveMin(v)); return min(min(p.x, p.y), min(p.z, p.w)); }
float larp_group64_sum(float v)
{
    uint4 p = larp_group64_gather(asuint(WaveActiveSum(v)));
    return asfloat(p.x) + asfloat(p.y) + ((LARP_GROUP64_WAVES > 2u) ? (asfloat(p.z) + asfloat(p.w)) : 0.0f);
}
bool larp_group64_any(bool d) { uint4 p = larp_group64_gather(WaveActiveAnyTrue(d) ? 1u : 0u); return (p.x | p.y | p.z | p.w) != 0u; }
// The group's first thread's `v` (thread 0: every thread is here).
uint larp_group64_first(uint v)
{
    if (LARP_THREAD_INDEX == 0u) { larp_group64_slots[0] = v; }
    GroupMemoryBarrierWithGroupSync();
    uint r = larp_group64_slots[0];
    GroupMemoryBarrierWithGroupSync();
    return r;
}

#endif
