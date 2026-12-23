// Written for AlchemistVI. Copyright (C) 2026 Lebrontosaur. SPDX-License-Identifier: GPL-3.0-or-later
// Additional term under GPL section 7(b): this attribution must be preserved.
//
// The parts the GpuParticleEmit replacements share: the views, the fetch of a mesh triangle (plain or
// cluster indices, float or packed positions, bones) and the test of a triangle against an emitter's volumes.
// Offsets in comments are those of the console program 7842e2ce8ccd9280 unless another is named.
//
// Float forms: the console's v_fma/v_fmac are `mad`, its separate multiplies and adds stay separate, all precise.
// Deviation: v_mul_legacy_f32 (0 times anything is 0) is a plain multiply, but where a program multiplies by
// a reciprocal square root that can be infinite; the two differ only for an infinite or NaN operand.
#ifndef LARP_GPU_PARTICLE_EMIT_INCLUDED
#define LARP_GPU_PARTICLE_EMIT_INCLUDED

#include "view_heap_layout.hlsli"

cbuffer UserData : register(b0, space0) { uint4 ud[2]; };
ByteAddressBuffer table_lists : register(t252, space1);
ByteAddressBuffer view_shifts : register(t253, space1);
ByteAddressBuffer view_strides : register(t255, space1);

static const uint VIEW_STRIDE_BITS = 0x3fffffffu;
static const uint VIEW_SIGNED = 0x40000000u;
static const uint VIEW_INTEGER = 0x80000000u;

// ---- views -------------------------------------------------------------------------------------------

struct RawView { uint slot; uint shift; };

// The view at byte `b` of the table at `table` (README "Descriptors"): a constant view in the heap view has
// its top bit set and begins at entry << 4 there.
uint table_entry(uint table, uint b) { return table_lists.Load(((table + b) >> 5u) << 2u); }

RawView table_view(uint table, uint b)
{
    uint e = table_entry(table, b);
    bool in_heap = (e >> 31u) != 0u;
    RawView v;
    v.slot = min(in_heap ? HEAP_VIEW_SLOT : e, NULL_SLOT);
    v.shift = in_heap ? e << 4u : view_shifts.Load(min(e, 2097151u) << 2u);
    return v;
}

// A view the program picks by an index it read: a title slot.
RawView title_view(uint index)
{
    RawView v;
    v.slot = min(index & 0x07ffffffu, TITLE_LIMIT);
    v.shift = view_shifts.Load(v.slot << 2u);
    return v;
}

uint view_at(RawView v, uint off)
{
    uint at = off + v.shift;
    return at < v.shift ? off : at;
}

uint load1(RawView v, uint off) { ByteAddressBuffer b = ResourceDescriptorHeap[v.slot]; return b.Load(view_at(v, off)); }
uint2 load2(RawView v, uint off) { ByteAddressBuffer b = ResourceDescriptorHeap[v.slot]; return b.Load2(view_at(v, off)); }
uint3 load3(RawView v, uint off) { ByteAddressBuffer b = ResourceDescriptorHeap[v.slot]; return b.Load3(view_at(v, off)); }
uint4 load4(RawView v, uint off) { ByteAddressBuffer b = ResourceDescriptorHeap[v.slot]; return b.Load4(view_at(v, off)); }

struct ConstantBytes { uint4 row[4096]; };

// Constants read through a title slot: a slot with no element size holds a constant buffer view.
uint4 title_constants(RawView v, uint row)
{
    if ((view_strides.Load(v.slot << 2u) & VIEW_STRIDE_BITS) != 0u)
        return load4(v, row << 4u);
    ConstantBuffer<ConstantBytes> c = ResourceDescriptorHeap[v.slot];
    return c.row[row];
}

// buffer_atomic_add on dword `index` of the table's view at byte `b`; the value before it.
uint add_counter(uint table, uint b, uint index, uint value)
{
    uint slot = min(table_entry(table, b), NULL_SLOT);
    uint kind = view_strides.Load(min(slot, 2097151u) << 2u);
    uint before;
    if ((kind & VIEW_STRIDE_BITS) == 4u && (kind & VIEW_INTEGER) != 0u)
    {
        if ((kind & VIEW_SIGNED) != 0u)
        {
            RWBuffer<int> i = ResourceDescriptorHeap[slot];
            int was;
            InterlockedAdd(i[index], int(value), was);
            before = uint(was);
        }
        else
        {
            RWBuffer<uint> u = ResourceDescriptorHeap[slot];
            InterlockedAdd(u[index], value, before);
        }
    }
    else
    {
        RawView v = { slot, view_shifts.Load(min(slot, 2097151u) << 2u) };
        RWByteAddressBuffer raw = ResourceDescriptorHeap[slot];
        raw.InterlockedAdd(view_at(v, index * 4u), value, before);
    }
    return before;
}

// ---- arithmetic --------------------------------------------------------------------------------------

float dot_yxz(float3 a, float3 b)
{
    precise float d = mad(a.z, b.z, mad(a.x, b.x, a.y * b.y));
    return d;
}

float3 cross_fused(float3 a, float3 b)
{
    precise float3 c;
    c.x = mad(b.z, a.y, -(b.y * a.z));
    c.y = mad(b.x, a.z, -(b.z * a.x));
    c.z = mad(b.y, a.x, -(b.x * a.y));
    return c;
}

uint mad24(uint a, uint b, uint c) { return (a & 0xffffffu) * (b & 0xffffffu) + c; }

static const uint RAND_MUL = 0xc083c5u;
static const uint RAND_ADD = 0x3c6ef35fu;
static const float TWO_POW_MINUS_24 = asfloat(0x33800000u);

// ---- the emitter's instance and its mesh -------------------------------------------------------------

static const uint INSTANCE_SIZE = 164u;
static const uint EMITTER_SIZE = 1420u;
static const uint MAX_VOLUMES = 16u;

struct Instance
{
    uint index_view, vertex_view, position_stride, position_offset; // +0
    uint bone_stride, bone_offset;                                  // +24
    uint triangles, bones, bone_map, bone_map_add;                  // +48
    uint flags;                                                     // +64
};

Instance load_instance(RawView instances, uint i)
{
    uint at = i * INSTANCE_SIZE;
    uint4 a = load4(instances, at);
    uint2 b = load2(instances, at + 24u);
    uint4 c = load4(instances, at + 48u);
    Instance r;
    r.index_view = a.x;
    r.vertex_view = a.y;
    r.position_stride = a.z;
    r.position_offset = a.w;
    r.bone_stride = b.x;
    r.bone_offset = b.y;
    r.triangles = c.x;
    r.bones = c.y;
    r.bone_map = c.z;
    r.bone_map_add = c.w;
    r.flags = load1(instances, at + 64u);
    return r;
}

struct Mesh
{
    RawView indices, vertices;
    RawView matrices, bone_maps; // table 0 +0xa0, +0xac0
    uint4 decode_add, decode_mul; // rows 6 and 7 of the vertex view, for packed positions
    uint cluster_word;            // the index view's first dword, for flags & 24 == 24
    uint cluster_base, triangle_base;
};

Mesh open_mesh(Instance inst, uint table0)
{
    Mesh m;
    m.indices = title_view(inst.index_view);
    m.vertices = title_view(inst.vertex_view);
    m.matrices = table_view(table0, 0xa0u);
    m.bone_maps = table_view(table0, 0xac0u);
    m.decode_add = 0u;
    m.decode_mul = 0u;
    if ((inst.flags & 2u) != 0u)
    {
        m.decode_add = title_constants(m.vertices, 6u);
        m.decode_mul = title_constants(m.vertices, 7u);
    }
    m.cluster_word = 0u;
    m.cluster_base = 0u;
    m.triangle_base = 0u;
    if ((inst.flags & 8u) != 0u)
    {
        uint2 head = title_constants(m.indices, 0u).xy;
        m.triangle_base = ((head.x << 4u) & 0x1ffff0u) | 12u;
        m.cluster_base = m.triangle_base + (head.y << 2u);
        if ((inst.flags & 16u) != 0u)
            m.cluster_word = head.x;
    }
    return m;
}

uint load_u16(RawView v, uint at)
{
    uint w = load1(v, at & 0x7ffffffcu);
    return ((at >> 1u) & 1u) != 0u ? w >> 16u : w & 0xffffu;
}

// 0x3fc-0x58c: the triangle's three vertex indices.
uint3 triangle_indices(Instance inst, Mesh m, uint tri)
{
    if ((inst.flags & 8u) == 0u)
    {
        Buffer<float4> b = ResourceDescriptorHeap[m.indices.slot];
        uint first = tri * 3u;
        return uint3(asuint(b[first].x), asuint(b[first + 1u].x), asuint(b[first + 2u].x));
    }
    uint word = load1(m.indices, m.triangle_base + (tri << 2u));
    uint2 cluster = load2(m.indices, ((word >> 17u) & 0x7ff0u) + 12u);
    uint base = ((((cluster.x << 2u) & 0x10000u) | (cluster.y & 0xffffu)) << 1u) + m.cluster_base;
    return uint3(load_u16(m.indices, base + ((word << 1u) & 0xfeu)),
                 load_u16(m.indices, base + ((word >> 6u) & 0xfeu)),
                 load_u16(m.indices, base + ((word >> 13u) & 0xfeu)));
}

// 0x59c-0x6a4: the vertex's position in the mesh.
float3 mesh_position(Instance inst, Mesh m, uint vertex)
{
    uint at = vertex * inst.position_stride + inst.position_offset;
    if ((inst.flags & 2u) == 0u)
        return asfloat(load3(m.vertices, at));
    uint2 p = load2(m.vertices, at);
    float3 q = float3(float(p.y >> 16u), float((p.x & 0xffu) | ((p.y & 0xffffu) << 8u)), float(p.x >> 8u));
    // The console's multiplier for x is the third constant of the row, for y the second, for z the first.
    precise float3 v = mad(q, asfloat(m.decode_mul.zyx), asfloat(m.decode_add.zyx));
    if (m.decode_add.w == 0u)
        return v;
    return m.decode_add.w == 1u ? v.yxz : v.zyx;
}

// 0x758-0xa48: the number of the vertex's bone matrix, before the instance's first.
uint vertex_bone(Instance inst, Mesh m, uint vertex)
{
    uint bone = 0u;
    if (int(inst.bone_offset) >= 0)
    {
        if ((m.cluster_word & 0x40000000u) != 0u)
        {
            uint field = (m.cluster_word >> 17u) & 0xfffu;
            if ((m.cluster_word & 0x20000000u) != 0u)
                bone = field;
            else
            {
                uint at = (vertex << (field & 31u)) + inst.bone_offset;
                bone = (load1(m.vertices, at & ~3u) >> ((at << 3u) & 24u)) & (field != 0u ? 0xffffu : 0xffu);
            }
        }
        else
        {
            uint w = load1(m.vertices, vertex * inst.bone_stride + inst.bone_offset);
            bone = inst.bone_stride == 4u ? w & 0xffu : inst.bone_stride == 8u ? w & 0xffffu : w;
        }
    }
    if (inst.bone_map != 0xffffffffu)
    {
        bone += inst.bone_map_add;
        uint w = load1(m.bone_maps, inst.bone_map + ((bone >> 2u) & 0x3fcu));
        uint bit = 1u << (bone & 15u);
        bone &= 0xfffff000u;
        if ((w & 0xffffu & bit) != 0u)
            bone |= (w >> 16u) + countbits(w & 0xffffu & (bit - 1u)) + 1u;
    }
    return bone;
}

struct Skinned { float3 position; bool placed; }; // placed: the matrix's first row is not all zeros

Skinned skin(Instance inst, Mesh m, uint bone, float3 p)
{
    uint at = (inst.bones + (bone & 0xfffu)) * 48u;
    float4 x = asfloat(load4(m.matrices, at));
    float4 y = asfloat(load4(m.matrices, at + 16u));
    float4 z = asfloat(load4(m.matrices, at + 32u));
    precise float3 s = mad(float3(x.z, y.z, z.z), p.z, mad(float3(x.y, y.y, z.y), p.y, float3(x.x, y.x, z.x) * p.x));
    s += float3(x.w, y.w, z.w);
    Skinned r;
    r.position = s;
    r.placed = any(x != 0.0f);
    return r;
}

// The triangle as the volumes are tested against it: skinned, unless the emitter asks for the mesh as it is
// (bit 4 of its dword at +12) or the instance has no bones (0x594-0x103c).
void triangle_positions(Instance inst, Mesh m, uint emitter_flags, uint tri, out float3 a, out float3 b, out float3 c)
{
    uint3 v = triangle_indices(inst, m, tri);
    a = mesh_position(inst, m, v.x);
    b = mesh_position(inst, m, v.y);
    c = mesh_position(inst, m, v.z);
    if (inst.bones != 0xffffffffu && (emitter_flags & 16u) == 0u)
    {
        // 0xa50-0xa74: the number passes through a float here, unlike in the emission.
        a = skin(inst, m, uint(float(vertex_bone(inst, m, v.x))), a).position;
        b = skin(inst, m, uint(float(vertex_bone(inst, m, v.y))), b).position;
        c = skin(inst, m, uint(float(vertex_bone(inst, m, v.z))), c).position;
    }
}

// ---- volumes -----------------------------------------------------------------------------------------

struct Volume
{
    float3 centre;
    float radius;
    float3 above, below; // the scale of each axis, for a point at or above, and below, the centre
};

// 0x148-0x3dc: volume i of the emitter, its centre moved into the mesh by the instance's inverse (+116).
Volume load_volume(RawView volumes, RawView instances, bool placed, uint emitter, uint instance, uint i)
{
    uint at = ((emitter << 4u) + i) * 40u;
    float4 a = asfloat(load4(volumes, at));
    float3 p = a.xyz;
    if (placed)
    {
        uint to_mesh = instance * INSTANCE_SIZE + 116u;
        float4 x = asfloat(load4(instances, to_mesh));
        float4 y = asfloat(load4(instances, to_mesh + 16u));
        float4 z = asfloat(load4(instances, to_mesh + 32u));
        precise float3 moved = mad(p.x, float3(x.x, y.x, z.x), mad(p.y, float3(x.y, y.y, z.y),
                                   mad(p.z, float3(x.z, y.z, z.z), float3(x.w, y.w, z.w))));
        p = moved;
    }
    Volume v;
    v.centre = p;
    v.radius = a.w;
    v.above = asfloat(load3(volumes, at + 16u));
    v.below = asfloat(load3(volumes, at + 28u));
    return v;
}

// What the test needs of a triangle that does not depend on the volume (0x1060-0x111c).
struct Triangle
{
    float3 a, b, c;
    float3 ab, bc, ca;
    float3 normal;
    float ab2, bc2, ca2, normal2;
};

Triangle make_triangle(float3 a, float3 b, float3 c)
{
    Triangle t;
    t.a = a;
    t.b = b;
    t.c = c;
    precise float3 ab = b - a, bc = c - b, ca = a - c, ac = c - a;
    t.ab = ab;
    t.bc = bc;
    t.ca = ca;
    t.normal = cross_fused(ab, ac);
    t.ab2 = dot_yxz(ab, ab);
    t.bc2 = dot_yxz(bc, bc);
    t.ca2 = dot_yxz(ca, ca);
    t.normal2 = dot_yxz(t.normal, t.normal);
    return t;
}

// Whether the edge `e` from p, of squared length e2, separates the sphere: d is the edge's part of the test's
// offset and `other` the third corner, all from the sphere's centre.
bool edge_separates(float3 p, float3 e, float e2, float d, float3 other, float r2)
{
    precise float3 q = mad(e2, p, -(d * e));
    precise float3 o = mad(e2, other, -q);
    precise float limit = e2 * e2 * r2;
    return dot_yxz(q, q) > limit && dot_yxz(q, o) > 0.0f;
}

// 0x1130-0x1428: the triangle against a sphere, by the seven separating axes. A NaN separates nothing.
bool touches(Triangle t, float3 centre, float r2)
{
    precise float3 a = t.a - centre, b = t.b - centre, c = t.c - centre;
    float aa = dot_yxz(a, a), ab = dot_yxz(a, b), ac = dot_yxz(a, c);
    float bb = dot_yxz(b, b), bc = dot_yxz(b, c), cc = dot_yxz(c, c);
    float plane = dot_yxz(a, t.normal);
    precise float d_ab = ab - aa, d_bc = bc - bb, d_ca = ac - cc;
    precise float plane2 = plane * plane, plane_limit = t.normal2 * r2;
    bool apart = plane2 > plane_limit;
    apart = apart || (aa > r2 && ab > aa && ac > aa);
    apart = apart || (bb > r2 && ab > bb && bc > bb);
    apart = apart || (cc > r2 && ac > cc && bc > cc);
    apart = apart || edge_separates(a, t.ab, t.ab2, d_ab, c, r2);
    apart = apart || edge_separates(b, t.bc, t.bc2, d_bc, a, r2);
    apart = apart || edge_separates(c, t.ca, t.ca2, d_ca, b, r2);
    return !apart;
}

// 0x1468-0x152c: the particles a touched triangle gives: its area times the emitter's rate, the fraction
// settled by a random number of the triangle (`seed`: its number after the emitter's first) and the volume.
uint particles_of(Triangle t, float rate, uint tri, uint seed, uint volume)
{
    precise float3 n2 = t.normal * t.normal;
    precise float area = sqrt(n2.y + n2.z + n2.x) * 0.5f;
    area = (asuint(area) & 0x7f800000u) == 0x7f800000u ? 0.0f : area;
    precise float wanted = area * rate;

    uint x = mad24(RAND_MUL, tri, RAND_ADD);
    uint y = mad24(RAND_MUL, volume, RAND_ADD);
    uint z = mad24(RAND_MUL, seed, RAND_ADD);
    z = mad24(x, y, z);
    x = mad24(z, y, x);
    y = mad24(z, x, y);
    z ^= z >> 12u;
    x ^= x >> 12u;
    y ^= y >> 12u;
    z = mad24(x, y, z);
    precise float chance = float(z & 0xffffffu) * TWO_POW_MINUS_24;
    precise float whole = floor(wanted);
    precise float part = min(wanted - whole, asfloat(0x3f7fffffu)); // v_fract_f32
    return uint(whole) + (chance < part ? 1u : 0u);
}

#endif
