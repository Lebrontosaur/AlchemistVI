// The layer's use of D3D12 Memory Allocator (D3D12MemAlloc.h, D3D12MemAlloc.cpp: AMD's, v3.3.0, as
// released but for one change, marked `larp:`, in `BlockMetadata_TLSF::CreateAllocationRequest`;
// LICENSE.txt, NOTICES.txt), as C functions for `larp_gpu::texheap`.
//
// A texture is placed in a piece of a heap of one of the pools of the allocator's: by what the heap
// may hold (textures that are targets, and those that are not: as the lowest heap tier wants them),
// and the textures placed on 4 KiB apart from the others (below). Where no whole heap may be made, a
// texture that is no target takes the free space of the other such pools before a heap is made for
// it, and then a small one (`without_a_whole_heap`).
// The pools have a fixed heap size. That is what keeps the allocator's own budget rule out: in its
// default pools, and in a pool that sizes its heaps itself, an allocation made while the process is
// over the system's budget gets a heap of its own before the heaps there are looked at
// (`CalcAllocationParams`, `AllocateMemory`), so their free space is never taken again and every
// texture is a heap. A pool with a fixed heap size has no such path. Whether a pool may make a heap
// is the caller's word (`grow`).
//
// A small texture is placed on 4 KiB where the host allows it (`on_4k`): at the default alignment
// every texture takes a multiple of 64 KiB, and most streamed textures are smaller than that. The
// allocator asks for it only on its own `CreateResource` path, which would own the texture; here
// the caller's `AllocateMemory` is given the sizes the device answers. These textures have heaps of
// their own: tens of thousands of pieces of a few KiB, taken and given back among pieces of
// megabytes, leave free space in which no large texture fits, and a heap is then made for one with
// hundreds of megabytes free (a drive as a Series S: 12 heaps made so with 600 to 870 MB free). Only
// with the card full do the two mix: there a heap more costs more than such space.
//
// The piece is the texture's private data, so it goes back to the allocator when the host destroys
// the texture, whoever held it last. The piece also counts what each heap of the pools holds: a heap
// goes back to the system only once it is empty, so the layer moves the textures out of the heaps
// that hold little (`larp_d3d12ma_sparse`, `larp_d3d12ma_relocate`, `crate::mips` `compact`), and
// those heaps empty. (LarpCity PR #5691, as VODKA v0.7.0 has it.)
//
// No exception leaves this file: its functions are called from Rust, and an exception unwound
// across that boundary ends the process. The counts of the heaps grow a map and a vector, which may
// throw `std::bad_alloc` when the process is short of memory, as it is when the card is past its
// budget; each exported function catches what is thrown, gives back what it took (the allocator's
// allocation of a piece not yet held), and answers `E_OUTOFMEMORY` (`E_FAIL` for anything else),
// or for those that answer nothing, the empty answer. (LarpCity PR #5691.)
//
// Two more pools lie in the PC's memory (`ASIDE`): the textures put aside when the card is past the
// layer's ceiling (`crate::cardmem` `may_put_aside`), read by the card over the bus until they are
// moved back (`larp_d3d12ma_move`). Their heaps are in none of the counts of the card's heaps.
#include "D3D12MemAlloc.h"

#include <algorithm>
#include <atomic>
#include <mutex>
#include <new>
#include <unordered_map>
#include <utility>
#include <vector>

// For the tests (`texheap`): the next this many growths of the heaps' counts throw as an
// allocation that fails would. Zero otherwise. (LarpCity PR #5691.)
static std::atomic<int> fail_growths{0};

extern "C" void larp_d3d12ma_fail_growths(int count) { fail_growths = count; }

// Before each growth of the heaps' counts: throws where the tests asked it to.
static void growth() {
    int left = fail_growths.load();
    while (left > 0) {
        if (fail_growths.compare_exchange_weak(left, left - 1)) throw std::bad_alloc();
    }
}

// What `body` answers, or what it threw, as an HRESULT.
template <class Body>
static HRESULT guarded(Body&& body) noexcept {
    try {
        return body();
    } catch (const std::bad_alloc&) {
        return E_OUTOFMEMORY;
    } catch (...) {
        return E_FAIL;
    }
}


// {5C2E8E1B-93F4-4B0C-A6D1-3E7F0B2A9C44}
static const GUID PIECE = { 0x5c2e8e1b, 0x93f4, 0x4b0c, { 0xa6, 0xd1, 0x3e, 0x7f, 0x0b, 0x2a, 0x9c, 0x44 } };

// The pools on the card: 0 textures at the default alignment, 1 targets, 2 textures on 4 KiB, and
// `SMALL`, of heaps of `SMALL_HEAP` for textures of 0 and 2 while there is no room for a whole heap
// (null where the others' heaps are no larger). Then the first of the two in the PC's memory:
// textures at the default alignment, then those on 4 KiB. Null where the host makes no such pool.
static const int SMALL = 3;
static const int ON_CARD = 4;
static const int ASIDE = 4;
static const int POOLS = 6;
static const UINT64 SMALL_HEAP = 16ull << 20;
// The empty heaps of the pools in the PC's memory kept for a late read of the title's.
static const UINT64 ASIDE_EMPTY = 8;

struct Heaps {
    D3D12MA::Allocator* allocator;
    // [0] textures that are no targets, [1] targets, [2] textures placed on 4 KiB (no targets).
    D3D12MA::Pool* pools[POOLS];
    UINT64 block;
    // How the PC's memory is asked for (`pc_memory`); of the unknown page property with no way.
    D3D12_HEAP_PROPERTIES pc;
    // Each pool's heap size, by pool.
    UINT64 sizes[POOLS];
    // The bytes of pieces taken in each heap of the pools, by heap.
    std::mutex lock;
    struct Held {
        UINT64 taken;
        int pool;
    };
    std::unordered_map<ID3D12Heap*, Held> taken;
};

// A texture's piece, as its private data: the allocator's allocation, and for a piece of a pool's
// heap its count in `Heaps::taken`, given back with the piece. (LarpCity PR #5691.)
struct Piece final : IUnknown {
    std::atomic<ULONG> refs{1};
    Heaps* heaps;
    D3D12MA::Allocation* allocation;
    ID3D12Heap* heap;
    UINT64 size;
    // The pool it is of; -1: a heap of its own.
    int pool;

    Piece(Heaps* h, D3D12MA::Allocation* a, int p) : heaps(h), allocation(a), heap(a->GetHeap()), size(a->GetSize()), pool(p) {
        if (pool >= 0) {
            std::lock_guard<std::mutex> g(heaps->lock);
            growth();
            Heaps::Held& held = heaps->taken[heap];
            held.taken += size;
            held.pool = pool;
        }
    }
    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID riid, void** out) override {
        if (IsEqualIID(riid, IID_IUnknown)) {
            *out = static_cast<IUnknown*>(this);
            AddRef();
            return S_OK;
        }
        *out = nullptr;
        return E_NOINTERFACE;
    }
    ULONG STDMETHODCALLTYPE AddRef() override { return ++refs; }
    ULONG STDMETHODCALLTYPE Release() override {
        const ULONG left = --refs;
        if (left == 0) {
            if (pool >= 0) {
                std::lock_guard<std::mutex> g(heaps->lock);
                auto it = heaps->taken.find(heap);
                if (it != heaps->taken.end()) {
                    it->second.taken -= (std::min)(it->second.taken, size);
                    if (it->second.taken == 0) heaps->taken.erase(it);
                }
            }
            allocation->Release();
            delete this;
        }
        return left;
    }
};

// The piece holding `allocation`, of `pool`; none where it could not be made (its count in
// `Heaps::taken`, or the piece itself, wanted memory there was not), and the allocation is then
// given back, as nothing holds it. Throws nothing.
static Piece* piece_for(Heaps* heaps, D3D12MA::Allocation* allocation, int pool) noexcept {
    try {
        return new Piece(heaps, allocation, pool);
    } catch (...) {
        // A constructor that throws leaves no count behind: the map's growth is the last step.
        allocation->Release();
        return nullptr;
    }
}

// The piece `texture` holds, with a reference; none for a texture not placed here.
static Piece* piece_of(ID3D12Resource* texture) {
    IUnknown* held = nullptr;
    UINT size = sizeof(held);
    if (FAILED(texture->GetPrivateData(PIECE, &size, &held)) || size != sizeof(held) || !held) return nullptr;
    return static_cast<Piece*>(held);
}

static D3D12_HEAP_FLAGS holds(int target) {
    return target ? D3D12_HEAP_FLAG_ALLOW_ONLY_RT_DS_TEXTURES : D3D12_HEAP_FLAG_ALLOW_ONLY_NON_RT_DS_TEXTURES;
}

static D3D12_RESOURCE_ALLOCATION_INFO allocation_info(ID3D12Device* device, const D3D12_RESOURCE_DESC* desc);

// Whether a heap of `properties` with a texture in it stays off the card, by the system's count of the
// card's memory in use before and after. What else is made meanwhile can only add to that count, so one
// look of three is enough to say it does.
static bool stays_off_the_card(ID3D12Device* device, IDXGIAdapter3* adapter, const D3D12_HEAP_PROPERTIES& properties) {
    D3D12_RESOURCE_DESC desc = {};
    desc.Dimension = D3D12_RESOURCE_DIMENSION_TEXTURE2D;
    desc.Width = 4096;
    desc.Height = 2048;
    desc.DepthOrArraySize = 1;
    desc.MipLevels = 1;
    desc.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
    desc.SampleDesc.Count = 1;
    const D3D12_RESOURCE_ALLOCATION_INFO info = allocation_info(device, &desc);
    if (info.SizeInBytes == UINT64_MAX || info.SizeInBytes == 0) return false;
    for (int i = 0; i < 3; ++i) {
        DXGI_QUERY_VIDEO_MEMORY_INFO before = {}, after = {};
        if (FAILED(adapter->QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &before))) return false;
        D3D12_HEAP_DESC heap = {};
        heap.SizeInBytes = info.SizeInBytes;
        heap.Properties = properties;
        heap.Flags = holds(0);
        ID3D12Heap* at = nullptr;
        if (FAILED(device->CreateHeap(&heap, IID_PPV_ARGS(&at)))) return false;
        ID3D12Resource* texture = nullptr;
        HRESULT hr = device->CreatePlacedResource(at, 0, &desc, D3D12_RESOURCE_STATE_COPY_DEST, nullptr, IID_PPV_ARGS(&texture));
        if (SUCCEEDED(hr)) hr = adapter->QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &after);
        if (texture) texture->Release();
        at->Release();
        if (FAILED(hr)) return false;
        if (after.CurrentUsage < before.CurrentUsage + info.SizeInBytes / 2) return true;
    }
    return false;
}

// How this host holds sampled textures in the PC's memory, read by the card over the bus: a custom
// heap (the upload and read-back types hold no such textures), without the CPU's access first, as
// Windows' own runtime limits what textures the others take. Each is measured, not trusted: a plain
// vkd3d-proton puts the first on the card, and gives a texture in the second memory on the card as
// well as the PC's, so that every texture put aside took more of the card (2026-12-15: 1.8 GB put
// aside, the card's use up by 1 GB, 17 to 5 fps). With neither, nothing is put aside.
static D3D12_HEAP_PROPERTIES pc_memory(ID3D12Device* device, IDXGIAdapter* adapter) {
    IDXGIAdapter3* counts = nullptr;
    if (!adapter || FAILED(adapter->QueryInterface(IID_PPV_ARGS(&counts)))) return {};
    D3D12_HEAP_PROPERTIES found = {};
    for (const D3D12_CPU_PAGE_PROPERTY way : { D3D12_CPU_PAGE_PROPERTY_NOT_AVAILABLE, D3D12_CPU_PAGE_PROPERTY_WRITE_COMBINE }) {
        D3D12_HEAP_PROPERTIES p = {};
        p.Type = D3D12_HEAP_TYPE_CUSTOM;
        p.CPUPageProperty = way;
        p.MemoryPoolPreference = D3D12_MEMORY_POOL_L0;
        if (!stays_off_the_card(device, counts, p)) continue;
        found = p;
        break;
    }
    counts->Release();
    return found;
}

// The allocator and its pools of heaps of `block` bytes.
static HRESULT create(ID3D12Device* device, IDXGIAdapter* adapter, UINT64 block, INT32 non_target_priority, Heaps** heaps) {
    D3D12MA::ALLOCATOR_DESC desc = {};
    desc.pDevice = device;
    desc.pAdapter = adapter;
    // A heap is not zeroed at its making: a piece holds what the texture before it held anyway.
    // MSAA textures always go committed so non-MSAA texture heaps use 64 KiB alignment instead
    // of D3D12's 4 MiB MSAA alignment (which otherwise rounds 2 MiB 4K-pool blocks up to 4 MiB
    // and oversized 6 MiB textures up to 8 MiB in Intel Arc VRAM).
    desc.Flags = D3D12MA_RECOMMENDED_ALLOCATOR_FLAGS;
    Heaps* made = new Heaps();
    made->allocator = nullptr;
    for (D3D12MA::Pool*& pool : made->pools) pool = nullptr;
    made->block = block;
    HRESULT hr = D3D12MA::CreateAllocator(&desc, &made->allocator);
    for (int i = 0; SUCCEEDED(hr) && i < ON_CARD; ++i) {
        if (i == SMALL && block <= SMALL_HEAP) continue;
        D3D12MA::POOL_DESC pool = {};
        pool.Flags = D3D12MA_RECOMMENDED_POOL_FLAGS;
        pool.HeapProperties.Type = D3D12_HEAP_TYPE_DEFAULT;
        pool.HeapFlags = holds(i == 1) | D3D12MA_RECOMMENDED_HEAP_FLAGS;
        // Smaller 2 MiB blocks for the 4 KiB small-texture pool on small VRAM cards so empty heaps
        // return to WDDM 4x faster instead of trapping hundreds of MiB in fragmented 8 MiB blocks.
        pool.BlockSize = i == SMALL ? SMALL_HEAP : (i == 2 && block <= (4ull << 20)) ? (2ull << 20) : block;
        made->sizes[i] = pool.BlockSize;
        pool.MinBlockCount = 0;
        if (i != 1 && non_target_priority != 0) {
            pool.ResidencyPriority = static_cast<D3D12_RESIDENCY_PRIORITY>(non_target_priority);
        }
        hr = made->allocator->CreatePool(&pool, &made->pools[i]);
    }
    // Without these nothing is put aside, and the rest is as it was.
    if (SUCCEEDED(hr)) made->pc = pc_memory(device, adapter);
    for (int i = ASIDE; SUCCEEDED(hr) && made->pc.Type == D3D12_HEAP_TYPE_CUSTOM && i < POOLS; ++i) {
        D3D12MA::POOL_DESC pool = {};
        pool.Flags = D3D12MA_RECOMMENDED_POOL_FLAGS;
        pool.HeapProperties = made->pc;
        pool.HeapFlags = holds(0) | D3D12MA_RECOMMENDED_HEAP_FLAGS;
        pool.BlockSize = block;
        made->sizes[i] = block;
        // Both pools or neither: the first is what says whether anything can be put aside.
        if (i > ASIDE && !made->pools[ASIDE]) break;
        if (FAILED(made->allocator->CreatePool(&pool, &made->pools[i]))) made->pools[i] = nullptr;
    }
    if (FAILED(hr)) {
        for (D3D12MA::Pool* pool : made->pools)
            if (pool) pool->Release();
        if (made->allocator) made->allocator->Release();
        delete made;
        return hr;
    }
    *heaps = made;
    return S_OK;
}

extern "C" HRESULT larp_d3d12ma_create(ID3D12Device* device, IDXGIAdapter* adapter, UINT64 block,
                                       INT32 non_target_priority, Heaps** heaps) {
    *heaps = nullptr;
    return guarded([&] { return create(device, adapter, block, non_target_priority, heaps); });
}

// The most a texture takes at the default alignment for the small alignment to be asked for it.
// The host allows 4 KiB for a texture whose most detailed level is 64 KiB at most, and such a
// texture with all its levels takes under 128 KiB; the device says whether one asked is allowed.
static const UINT64 SMALL_MOST = 128 << 10;

// DirectX-Headers exposes the COM return buffer explicitly on Windows GNU.
static D3D12_RESOURCE_ALLOCATION_INFO allocation_info(ID3D12Device* device, const D3D12_RESOURCE_DESC* desc) {
#if defined(_MSC_VER) || !defined(_WIN32)
    return device->GetResourceAllocationInfo(0, 1, desc);
#else
    D3D12_RESOURCE_ALLOCATION_INFO info;
    return *device->GetResourceAllocationInfo(&info, 0, 1, desc);
#endif
}

// What `desc` takes placed on 4 KiB, where that is allowed and is less than `whole` (what it takes
// at the default alignment): `desc` then names that alignment, as the placed texture's description
// must. Not for a target (the host allows those only the default) nor a texture of several samples.
// A host that cannot place on 4 KiB answers with the default alignment, with a size made larger so
// that it can align the texture itself (vkd3d-proton, where the driver wants more), or with no
// size: each leaves `desc` as it was.
static bool on_4k(ID3D12Device* device, D3D12_RESOURCE_DESC* desc, D3D12_RESOURCE_ALLOCATION_INFO* whole) {
    if (whole->SizeInBytes > SMALL_MOST || desc->Alignment != 0 || desc->SampleDesc.Count != 1 ||
        desc->Layout != D3D12_TEXTURE_LAYOUT_UNKNOWN || desc->Dimension == D3D12_RESOURCE_DIMENSION_BUFFER ||
        (desc->Flags & (D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET | D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL)))
        return false;
    desc->Alignment = D3D12_SMALL_RESOURCE_PLACEMENT_ALIGNMENT;
    const D3D12_RESOURCE_ALLOCATION_INFO on = allocation_info(device, desc);
    if (on.SizeInBytes != UINT64_MAX && on.Alignment == D3D12_SMALL_RESOURCE_PLACEMENT_ALIGNMENT &&
        on.SizeInBytes < whole->SizeInBytes) {
        *whole = on;
        return true;
    }
    desc->Alignment = 0;
    return false;
}

// A texture of `desc` in `state` placed at `piece`, which it holds from then on; the piece is given
// back where it cannot be made. (LarpCity PR #5691.)
static HRESULT made_at(ID3D12Device* device, Piece* piece, const D3D12_RESOURCE_DESC* desc,
                       D3D12_RESOURCE_STATES state, ID3D12Resource** texture) {
    *texture = nullptr;
    HRESULT hr = device->CreatePlacedResource(piece->heap, piece->allocation->GetOffset(), desc, state, nullptr,
                                              IID_PPV_ARGS(texture));
    if (SUCCEEDED(hr)) hr = (*texture)->SetPrivateDataInterface(PIECE, piece);
    // The texture holds the piece now; where it does not, this gives the piece back.
    piece->Release();
    if (FAILED(hr) && *texture) {
        (*texture)->Release();
        *texture = nullptr;
    }
    return hr;
}

// A piece of `info`'s size and alignment in pool `pool`, in the free space of its heaps or, with
// `make`, in a heap made for it.
static HRESULT piece_in(Heaps* heaps, const D3D12_RESOURCE_ALLOCATION_INFO* info, int pool, bool make,
                        D3D12MA::Allocation** out) {
    if (!heaps->pools[pool] || info->SizeInBytes > heaps->sizes[pool]) return E_OUTOFMEMORY;
    D3D12MA::ALLOCATION_DESC in = {};
    in.CustomPool = heaps->pools[pool];
    in.Flags = (make ? D3D12MA::ALLOCATION_FLAG_NONE : D3D12MA::ALLOCATION_FLAG_NEVER_ALLOCATE)
             | D3D12MA::ALLOCATION_FLAG_STRATEGY_MIN_MEMORY;
    return heaps->allocator->AllocateMemory(&in, info, out);
}

// A piece in free space of the card's heaps there are: of pool `own`, else, for a texture that is no
// target, of the other pools such textures may lie in: their heaps hold the same kind of resource, and
// only the alignment their textures come with differs. The small heaps are looked at first, so that
// few small textures come to lie among the large ones. `pool` is the one the piece is of.
static HRESULT in_free_space(Heaps* heaps, const D3D12_RESOURCE_ALLOCATION_INFO* info, int own,
                             D3D12MA::Allocation** out, int* pool) {
    const int order[] = { own, SMALL, own == 0 ? 2 : 0 };
    const int tried = own == 1 ? 1 : 3;
    HRESULT hr = E_OUTOFMEMORY;
    for (int i = 0; i < tried; ++i) {
        hr = piece_in(heaps, info, order[i], false, out);
        if (SUCCEEDED(hr)) {
            *pool = order[i];
            return hr;
        }
    }
    return hr;
}

// What `how` (`larp_d3d12ma_texture`) has added for a piece in the free space of another pool than the
// texture's own, and for a small heap made for it.
static const UINT32 ELSEWHERE = 16;
static const UINT32 SMALL_MADE = 32;

// A piece on the card while no whole heap is to be made if it can be helped: free space of the heaps
// there are, then, with `make`, a small heap made for it. `how` as `larp_d3d12ma_texture`'s.
// (After larc's `place_giving_back`, git.gtahub.st/Ritchietos/larc-linux, GPL-3.0.)
static HRESULT without_a_whole_heap(Heaps* heaps, const D3D12_RESOURCE_ALLOCATION_INFO* info, int own, bool make,
                                    D3D12MA::Allocation** out, int* pool, UINT32* how) {
    HRESULT hr = in_free_space(heaps, info, own, out, pool);
    if (SUCCEEDED(hr)) {
        if (*pool != own) *how = ELSEWHERE;
        return hr;
    }
    if (!make || own == 1) return hr;
    hr = piece_in(heaps, info, SMALL, true, out);
    if (SUCCEEDED(hr)) {
        *pool = SMALL;
        *how = 1 + SMALL_MADE;
    }
    return hr;
}

// A piece of `info`'s size and alignment of a heap of the pool of targets (`target`), of the textures
// on 4 KiB (`on_small`) or of the other textures; `how` as `larp_d3d12ma_texture`'s, without the 4, and
// `pool` the pool it is of (-1: a heap of its own).
static HRESULT allocate(Heaps* heaps, const D3D12_RESOURCE_ALLOCATION_INFO* info, bool on_small, int target, BOOL grow,
                        D3D12MA::Allocation** out, UINT32* how, int* pool) {
    *out = nullptr;
    *how = 0;
    const int own_pool = on_small ? 2 : target;
    *pool = own_pool;
    D3D12MA::Allocation* piece = nullptr;
    HRESULT hr;
    if (info->SizeInBytes > heaps->block) {
        D3D12MA::ALLOCATION_DESC own = {};
        own.HeapType = D3D12_HEAP_TYPE_DEFAULT;
        own.ExtraHeapFlags = holds(target);
        own.Flags = D3D12MA::ALLOCATION_FLAG_COMMITTED;
        hr = heaps->allocator->AllocateMemory(&own, info, &piece);
        *how = 2;
        *pool = -1;
    } else {
        hr = grow ? E_OUTOFMEMORY : without_a_whole_heap(heaps, info, own_pool, true, &piece, pool, how);
        if (FAILED(hr)) {
            hr = piece_in(heaps, info, own_pool, true, &piece);
            *pool = own_pool;
            *how = grow ? 0 : 1;
        }
    }
    if (SUCCEEDED(hr)) *out = piece;
    return hr;
}

// A texture of `desc` in `state`, placed in a piece of `info`'s size and alignment (what the device
// answered for `desc`) of a heap, of the pool of the textures on 4 KiB with `on_small`; `how` as
// `larp_d3d12ma_texture`'s, without the 4.
//
// `grow` 2 and 3 are for a texture that may be put aside: it takes free space on the card if there is
// any, with 3 a small heap made for it, else a piece in the PC's memory (`how` has 8 added), and only
// where that fails too (or the host puts nothing there) is it placed as with 0.
static HRESULT place(Heaps* heaps, ID3D12Device* device, const D3D12_RESOURCE_DESC* desc,
                     const D3D12_RESOURCE_ALLOCATION_INFO* info, bool on_small, D3D12_RESOURCE_STATES state, int grow,
                     ID3D12Resource** texture, UINT32* how) {
    *texture = nullptr;
    *how = 0;
    const int target = (desc->Flags & (D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET | D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL)) != 0;
    int pool = on_small ? 2 : target;
    const int aside = on_small ? ASIDE + 1 : ASIDE;
    const bool may_aside = grow >= 2 && !target;
    D3D12MA::Allocation* allocation = nullptr;
    HRESULT hr;
    if (info->SizeInBytes > heaps->block || desc->SampleDesc.Count > 1) {
        // Direct CreateCommittedResource avoids D3D12MA::AllocateMemory(COMMITTED) creating a
        // 4 MiB MSAA-aligned ID3D12Heap (which pads e.g. 6 MiB 2048^2 BC7 textures to 8 MiB).
        // Caller accounts these via hostmem::committed_sized when (*how & 3) == 2.
        D3D12_HEAP_PROPERTIES hp = {};
        if (may_aside && heaps->pools[ASIDE] && desc->SampleDesc.Count == 1) {
            hp = heaps->pc;
            hr = device->CreateCommittedResource(&hp, D3D12_HEAP_FLAG_NONE, desc, state, nullptr, IID_PPV_ARGS(texture));
            if (SUCCEEDED(hr)) {
                *how = 2 + 8;
                return hr;
            }
            hp = {};
        }
        hp.Type = D3D12_HEAP_TYPE_DEFAULT;
        hr = device->CreateCommittedResource(&hp, D3D12MA_RECOMMENDED_HEAP_FLAGS, desc, state, nullptr, IID_PPV_ARGS(texture));
        if (FAILED(hr) && D3D12MA_RECOMMENDED_HEAP_FLAGS != D3D12_HEAP_FLAG_NONE) {
            hr = device->CreateCommittedResource(&hp, D3D12_HEAP_FLAG_NONE, desc, state, nullptr, IID_PPV_ARGS(texture));
        }
        *how = 2;
        return hr;
    } else {
        const int own = pool;
        hr = grow == 1 ? E_OUTOFMEMORY : without_a_whole_heap(heaps, info, own, grow != 2, &allocation, &pool, how);
        if (FAILED(hr) && may_aside) {
            hr = piece_in(heaps, info, aside, true, &allocation);
            if (SUCCEEDED(hr)) {
                pool = aside;
                *how = 8;
            } else if (grow == 2) {
                hr = without_a_whole_heap(heaps, info, own, true, &allocation, &pool, how);
            }
        }
        if (FAILED(hr)) {
            hr = piece_in(heaps, info, own, true, &allocation);
            pool = own;
            *how = grow == 1 ? 0 : 1;
        }
    }
    if (FAILED(hr)) return hr;
    Piece* piece = piece_for(heaps, allocation, pool);
    if (!piece) return E_OUTOFMEMORY;
    return made_at(device, piece, desc, state, texture);
}

// A texture of `asked` in `state`, placed in a piece of a heap; `bytes` is the piece's size. With
// `grow` 1 its pool may make a heap for it; with 0 it is placed in the heaps there are, those of the
// other pool for such textures too, and only where none has room is a heap made all the same (`how` 1:
// the texture is needed), a small one where it fits; 2 and 3 are `place`'s. A texture larger than a
// heap gets a heap of its own (`how` 2). `how` has 4 added for a texture placed on 4 KiB, 8 for one put
// aside, `ELSEWHERE` and `SMALL_MADE`; `saved` is what 4 KiB took less than the default alignment would
// have. A texture the
// device said it places on 4 KiB and then does not is placed at the default alignment.
static HRESULT texture_placed(Heaps* heaps, ID3D12Device* device, const D3D12_RESOURCE_DESC* asked,
                              D3D12_RESOURCE_STATES state, int grow, ID3D12Resource** texture,
                              UINT64* bytes, UINT32* how, UINT64* saved) {
    D3D12_RESOURCE_DESC desc = *asked;
    const D3D12_RESOURCE_ALLOCATION_INFO whole = allocation_info(device, &desc);
    if (whole.SizeInBytes == UINT64_MAX) return E_INVALIDARG;
    D3D12_RESOURCE_ALLOCATION_INFO info = whole;
    if (on_4k(device, &desc, &info)) {
        *bytes = info.SizeInBytes;
        if (SUCCEEDED(place(heaps, device, &desc, &info, true, state, grow, texture, how))) {
            *how += 4;
            *saved = whole.SizeInBytes - info.SizeInBytes;
            return S_OK;
        }
        desc.Alignment = 0;
    }
    *bytes = whole.SizeInBytes;
    return place(heaps, device, &desc, &whole, false, state, grow, texture, how);
}

extern "C" HRESULT larp_d3d12ma_texture(Heaps* heaps, ID3D12Device* device, const D3D12_RESOURCE_DESC* asked,
                                           D3D12_RESOURCE_STATES state, int grow, ID3D12Resource** texture,
                                           UINT64* bytes, UINT32* how, UINT64* saved) {
    *texture = nullptr;
    *how = 0;
    *saved = 0;
    *bytes = 0;
    return guarded([&] { return texture_placed(heaps, device, asked, state, grow, texture, bytes, how, saved); });
}

// The bytes of the allocator's heaps of the card's own memory, and those of them in pieces taken (the
// allocator's own counts; no pass over its heaps).
// Whether `heaps`' pools keep the heaps that empty, for the layer to give back by its ceiling
// (`larp_d3d12ma_keep_empty`); off, the allocator's default, they give them back as upstream does.
extern "C" void larp_d3d12ma_set_keep_empty(Heaps* heaps, int keep) {
    heaps->allocator->LarpSetKeepEmptyBlocks(keep != 0);
}

extern "C" void larp_d3d12ma_bytes(Heaps* heaps, UINT64* all, UINT64* taken) {
    D3D12MA::Budget own = {};
    heaps->allocator->GetBudget(&own, nullptr);
    *all = own.Stats.BlockBytes;
    *taken = own.Stats.AllocationBytes;
}

// Where `texture`'s piece lies: its heap (as a number; 0 for a texture with a heap of its own or not
// placed here), the bytes taken in that heap, and the heap's size. (LarpCity PR #5691.)
extern "C" void larp_d3d12ma_where(Heaps* heaps, ID3D12Resource* texture, UINT64* heap, UINT64* taken, UINT64* size) {
    *heap = 0;
    *taken = 0;
    *size = 0;
    Piece* piece = piece_of(texture);
    if (!piece) return;
    // A lock that cannot be taken answers as for a texture not placed here.
    guarded([&]() -> HRESULT {
        if (piece->pool >= 0) {
            std::lock_guard<std::mutex> g(heaps->lock);
            auto it = heaps->taken.find(piece->heap);
            *heap = reinterpret_cast<UINT64>(piece->heap);
            *taken = it == heaps->taken.end() ? 0 : it->second.taken;
            *size = heaps->sizes[piece->pool];
        }
        return S_OK;
    });
    piece->Release();
}

// The heaps of the pools for textures that are no targets that hold no more than
// `most` thousandths of their size, those that hold least first, at most `cap` of them into
// `sparse` (as numbers, as `larp_d3d12ma_where` gives them); `count` is how many. `free` is the free
// bytes of the other heaps of those pools: what moving the textures out of the sparse ones can take.
// Where the list could not be grown (memory there was not), no heap is found and nothing is free:
// nothing is moved this time, and the next look tries again. (LarpCity PR #5691.)
extern "C" void larp_d3d12ma_sparse(Heaps* heaps, UINT64 most, UINT64* sparse, UINT64 cap, UINT64* count, UINT64* free) {
    *count = 0;
    *free = 0;
    guarded([&]() -> HRESULT {
        std::vector<std::pair<UINT64, ID3D12Heap*>> found;
        UINT64 elsewhere = 0;
        {
            std::lock_guard<std::mutex> g(heaps->lock);
            for (const auto& [heap, held] : heaps->taken) {
                // A target's heap is in the map too; its pieces are never moved.
                if (held.pool == 1 || held.pool >= ASIDE) continue;
                const UINT64 taken = held.taken;
                const UINT64 size = heaps->sizes[held.pool];
                if (taken * 1000 <= size * most) {
                    growth();
                    found.emplace_back(taken, heap);
                } else {
                    elsewhere += size - (std::min)(taken, size);
                }
            }
        }
        std::sort(found.begin(), found.end());
        // Written only once the list is whole: a failure above leaves the empty answer.
        for (const auto& [taken, heap] : found) {
            if (*count == cap) break;
            sparse[(*count)++] = reinterpret_cast<UINT64>(heap);
        }
        *free = elsewhere;
        return S_OK;
    });
}

// A texture like `old` (its description and pool) in `state`, placed in the free space of a heap
// there is that holds more than `old`'s heap holds: no heap is made for it. `old` is left as it is;
// the caller copies it into the new texture and lets it go. Fails (E_FAIL) where there is no such
// place, or `old` was not placed in a pool's heap. (LarpCity PR #5691.)
static HRESULT relocate(Heaps* heaps, ID3D12Device* device, ID3D12Resource* old, D3D12_RESOURCE_STATES state,
                       ID3D12Resource** texture, UINT64* bytes) {
    Piece* from = piece_of(old);
    if (!from) return E_FAIL;
    const int pool = from->pool;
    ID3D12Heap* const old_heap = from->heap;
    from->Release();
    if (pool < 0 || pool == 1 || pool >= ASIDE) return E_FAIL;
#if defined(_MSC_VER) || !defined(_WIN32)
    const D3D12_RESOURCE_DESC desc = old->GetDesc();
#else
    D3D12_RESOURCE_DESC desc;
    old->GetDesc(&desc);
#endif
    const D3D12_RESOURCE_ALLOCATION_INFO info = allocation_info(device, &desc);
    if (info.SizeInBytes == UINT64_MAX || info.SizeInBytes == 0) return E_FAIL;
    D3D12MA::ALLOCATION_DESC in = {};
    in.CustomPool = heaps->pools[pool];
    in.Flags = D3D12MA::ALLOCATION_FLAG_STRATEGY_MIN_MEMORY | D3D12MA::ALLOCATION_FLAG_NEVER_ALLOCATE;
    D3D12MA::Allocation* allocation = nullptr;
    HRESULT hr = heaps->allocator->AllocateMemory(&in, &info, &allocation);
    if (FAILED(hr)) return hr;
    // Only into a heap that holds more than the one it leaves, or the move frees nothing.
    bool denser = false;
    try {
        if (allocation->GetHeap() != old_heap) {
            std::lock_guard<std::mutex> g(heaps->lock);
            auto at = heaps->taken.find(allocation->GetHeap());
            auto was = heaps->taken.find(old_heap);
            const UINT64 there = at == heaps->taken.end() ? 0 : at->second.taken;
            const UINT64 here = was == heaps->taken.end() ? 0 : was->second.taken;
            denser = there >= here;
        }
    } catch (...) {
        // Nothing holds the allocation yet.
        allocation->Release();
        throw;
    }
    if (!denser) {
        allocation->Release();
        return E_FAIL;
    }
    *bytes = allocation->GetSize();
    Piece* piece = piece_for(heaps, allocation, pool);
    if (!piece) {
        *bytes = 0;
        return E_OUTOFMEMORY;
    }
    return made_at(device, piece, &desc, state, texture);
}

extern "C" HRESULT larp_d3d12ma_relocate(Heaps* heaps, ID3D12Device* device, ID3D12Resource* old,
                                         D3D12_RESOURCE_STATES state, ID3D12Resource** texture, UINT64* bytes) {
    *texture = nullptr;
    *bytes = 0;
    HRESULT hr = guarded([&] { return relocate(heaps, device, old, state, texture, bytes); });
    if (FAILED(hr)) *bytes = 0;
    return hr;
}

// A texture like `old` (its description) in `state`, in the PC's memory with `to` 1, else on the
// card: with 0 a heap may be made for it, as the caller has looked at the card's room; with 2 it takes
// free space in a heap there is, or fails. `old` is left as it is, as with `relocate`; unlike that,
// textures with a heap of their own are moved too.
static HRESULT move_to(Heaps* heaps, ID3D12Device* device, ID3D12Resource* old, D3D12_RESOURCE_STATES state, int to,
                       ID3D12Resource** texture, UINT64* bytes) {
    const bool aside = to == 1;
#if defined(_MSC_VER) || !defined(_WIN32)
    const D3D12_RESOURCE_DESC desc = old->GetDesc();
#else
    D3D12_RESOURCE_DESC desc;
    old->GetDesc(&desc);
#endif
    if (aside && !heaps->pools[ASIDE]) return E_FAIL;
    if (desc.SampleDesc.Count != 1 || desc.Flags != D3D12_RESOURCE_FLAG_NONE) return E_FAIL;
    const D3D12_RESOURCE_ALLOCATION_INFO info = allocation_info(device, &desc);
    if (info.SizeInBytes == UINT64_MAX || info.SizeInBytes == 0) return E_FAIL;
    *bytes = info.SizeInBytes;
    if (info.SizeInBytes > heaps->block) {
        if (to == 2) return E_OUTOFMEMORY;
        D3D12_HEAP_PROPERTIES hp = {};
        hp.Type = D3D12_HEAP_TYPE_DEFAULT;
        if (aside) hp = heaps->pc;
        return device->CreateCommittedResource(&hp, D3D12_HEAP_FLAG_NONE, &desc, state, nullptr, IID_PPV_ARGS(texture));
    }
    const bool on_small = desc.Alignment == D3D12_SMALL_RESOURCE_PLACEMENT_ALIGNMENT;
    int pool = aside ? (on_small ? ASIDE + 1 : ASIDE) : (on_small ? 2 : 0);
    if (!heaps->pools[pool]) return E_FAIL;
    D3D12MA::Allocation* allocation = nullptr;
    const HRESULT hr = to == 2 ? in_free_space(heaps, &info, pool, &allocation, &pool)
                               : piece_in(heaps, &info, pool, true, &allocation);
    if (FAILED(hr)) return hr;
    Piece* piece = piece_for(heaps, allocation, pool);
    if (!piece) return E_OUTOFMEMORY;
    return made_at(device, piece, &desc, state, texture);
}

extern "C" HRESULT larp_d3d12ma_move(Heaps* heaps, ID3D12Device* device, ID3D12Resource* old,
                                     D3D12_RESOURCE_STATES state, int to, ID3D12Resource** texture, UINT64* bytes) {
    *texture = nullptr;
    *bytes = 0;
    HRESULT hr = guarded([&] { return move_to(heaps, device, old, state, to, texture, bytes); });
    if (FAILED(hr)) *bytes = 0;
    return hr;
}

// Whether textures can be put aside on this host (`pc_memory`).
extern "C" int larp_d3d12ma_has_aside(Heaps* heaps) { return heaps->pools[ASIDE] != nullptr; }

// The bytes of the heaps of the pools in the PC's memory, and those of them in pieces taken (the
// allocator's running counts). Textures with a heap of their own there are in neither.
extern "C" void larp_d3d12ma_aside_bytes(Heaps* heaps, UINT64* all, UINT64* taken) {
    *all = 0;
    *taken = 0;
    for (int i = ASIDE; i < POOLS; ++i) {
        if (!heaps->pools[i]) continue;
        D3D12MA::Statistics s = {};
        heaps->pools[i]->GetStatistics(&s);
        *all += s.BlockBytes;
        *taken += s.AllocationBytes;
    }
}

// The pools' heaps: their count and bytes (a pass over them, for a line said now and then), and how
// many of them are empty and kept. What `larp_d3d12ma_bytes` counts beyond these bytes is in heaps
// of one texture.
extern "C" void larp_d3d12ma_blocks(Heaps* heaps, UINT64* count, UINT64* bytes, UINT64* spare) {
    *count = 0;
    *bytes = 0;
    *spare = 0;
    for (int i = 0; i < ON_CARD; ++i) {
        D3D12MA::Pool* pool = heaps->pools[i];
        if (!pool) continue;
        D3D12MA::Statistics s = {};
        pool->GetStatistics(&s);
        *count += s.BlockCount;
        *bytes += s.BlockBytes;
        *spare += pool->GetEmptyBlockCount();
    }
}

// The bytes of the pools' empty heaps together: how many there are, which the pools keep as heaps
// empty and fill (no pass over the heaps), by each pool's size of heap.
extern "C" UINT64 larp_d3d12ma_empty_bytes(Heaps* heaps) {
    UINT64 empty = 0;
    for (int i = 0; i < ON_CARD; ++i)
        if (heaps->pools[i]) empty += heaps->pools[i]->GetEmptyBlockCount() * heaps->sizes[i];
    return empty;
}

// The pool (its index) holding the heap that has been empty the longest, and when it emptied
// (`GetTickCount64`, ms); -1 with no empty heap. A pass over the heaps.
static int oldest_empty(Heaps* heaps, UINT64* since) {
    int oldest = -1;
    *since = UINT64_MAX;
    for (int i = 0; i < ON_CARD; ++i) {
        UINT64 at = 0;
        if (heaps->pools[i] && heaps->pools[i]->GetOldestEmptySince(&at) && at < *since) {
            oldest = i;
            *since = at;
        }
    }
    return oldest;
}

// How long, in ms, the heap that has been empty the longest has been empty, whichever pool holds
// it; 0 with none. A pass over the heaps: for a line, not a frame.
extern "C" UINT64 larp_d3d12ma_oldest_empty_ms(Heaps* heaps) {
    UINT64 since = 0;
    return oldest_empty(heaps, &since) >= 0 ? GetTickCount64() - since : 0;
}

// Gives empty heaps back to the driver until the pools together hold `max_bytes` of them or fewer,
// the heap that has been empty the longest first, whichever pool holds it (the ceiling is
// `crate::cardmem`'s word, by the card's room). A pool gives no heap back when it empties: a heap
// given back the moment it emptied had a late read of the title's land in its range, so the heaps
// emptied last are the ones kept. Cheap while the pools hold no more than `max_bytes`.
extern "C" void larp_d3d12ma_keep_empty(Heaps* heaps, UINT64 max_bytes) {
    UINT64 empty = larp_d3d12ma_empty_bytes(heaps);
    while (empty > max_bytes) {
        UINT64 since = 0;
        const int oldest = oldest_empty(heaps, &since);
        if (oldest < 0 || !heaps->pools[oldest]->ReleaseOldestEmptyBlock()) break;
        empty -= (std::min)(empty, heaps->sizes[oldest]);
    }
    for (int i = ASIDE; i < POOLS; ++i) {
        D3D12MA::Pool* pool = heaps->pools[i];
        while (pool && pool->GetEmptyBlockCount() > ASIDE_EMPTY && pool->ReleaseOldestEmptyBlock()) {
        }
    }
}

// A piece of `size` bytes on `alignment` for a texture the caller places itself (the title's texture
// objects, `larp_gpu::texheap::title_piece`): of the pool of targets (`target`), of the textures on
// 4 KiB (`on_4k_pool`) or of the other textures; `how` as `larp_d3d12ma_texture`'s, without the 4. The
// heap is the piece's (no reference of the caller's). The caller gives the piece to the texture
// (`larp_d3d12ma_attach`) or lets it go (`larp_d3d12ma_let_go`).
extern "C" HRESULT larp_d3d12ma_piece(Heaps* heaps, UINT64 size, UINT64 alignment, int target, int on_4k_pool,
                                         BOOL grow, Piece** piece, ID3D12Heap** heap, UINT64* offset,
                                         UINT32* how) {
    *heap = nullptr;
    *offset = 0;
    D3D12_RESOURCE_ALLOCATION_INFO info = {};
    info.SizeInBytes = size;
    info.Alignment = alignment;
    *piece = nullptr;
    D3D12MA::Allocation* allocation = nullptr;
    int pool = -1;
    HRESULT hr = allocate(heaps, &info, on_4k_pool != 0, target, grow, &allocation, how, &pool);
    if (FAILED(hr)) return hr;
    // Counted in its heap as every other piece is (`Heaps::taken`): the compaction reads a texture's
    // private data as a `Piece`, and weighs a heap by what is counted there.
    Piece* held = piece_for(heaps, allocation, pool);
    if (!held) return E_OUTOFMEMORY;
    *heap = held->heap;
    *offset = held->allocation->GetOffset();
    *piece = held;
    return S_OK;
}

// `piece` becomes `texture`'s private data, given back when the host destroys the texture; the
// caller's reference on the piece goes either way.
extern "C" HRESULT larp_d3d12ma_attach(Piece* piece, ID3D12Resource* texture) {
    const HRESULT hr = texture->SetPrivateDataInterface(PIECE, piece);
    piece->Release();
    return hr;
}

// A piece no texture took.
extern "C" void larp_d3d12ma_let_go(Piece* piece) {
    piece->Release();
}
