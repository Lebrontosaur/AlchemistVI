// Written for AlchemistVI. Copyright (C) 2026 Lebrontosaur. SPDX-License-Identifier: GPL-3.0-or-later
// Additional term under GPL section 7(b): this attribution must be preserved.
//
// 5e3dd99e0f067aee, compute: GpuParticleEmit:CS_Emit_Dynamic_Model_AttachMesh_Skinned_bc12bdd6_Wrapped
// (64 x 1 x 1). Offsets are the console program's.
//
// What it does: a group is one console wave over 64 triangles of a skinned mesh instance. As 7842e2ce8ccd9280 does,
// each triangle that touches one of the emitter's volumes asks for particles by its area. The group then takes
// that many places from the emitter's counter (table 1 +0x1c0), as far as the emitter's room goes, and its
// lanes share the particles out: each takes one particle of the next triangle that has any left, writes it
// (96 bytes, table 1 +0x1a0) and goes on until none is left.
//
// Wave-size-agnostic: thread l is console lane l. The console keeps its lanes' order by being one wave; here a
// barrier stands where one part reads what every lane of the part before wrote:
// - the volumes and the counters set to 0 (0x11c-0x44c), before the triangles;
// - the touched triangles (0x15a0-0x161c), before lane 0 takes the places (0x16d4-0x176c);
// - the places, before the lanes share them out (0x178c).
// The sharing (0x1910-0x2d58) needs none: a lane's claim on a triangle (0x191c, 0x1978) is atomic, and nothing
// else written there is read by another lane. The console numbers the particles by an add the lanes make in
// order, 64 a pass (0x19d4): lane l takes l, l + 64, and so on, which each thread counts for itself here. A
// lane's seed gives its particles their place and velocity, so an uneven share would show as clumps. Which
// triangle a lane claims, where several want its last particle, is the order of the atomics: the particles of
// each triangle are the same, their lanes may not be.
//
// Taken out: the touched triangles' corners (0x15f4-0x1614) and the dword 0x175c lowers, which nothing reads.
#include "view_heap_layout.hlsli"
#include "gpu_particle_emit.hlsli"

groupshared float4 volume_centre[MAX_VOLUMES]; // w: the radius squared
groupshared float3 volume_above[MAX_VOLUMES];
groupshared float3 volume_below[MAX_VOLUMES];
groupshared uint touched;                      // triangles in the two lists
groupshared uint wanted;                       // their particles; from 0x1744, those there is room for
groupshared uint first_place;                  // the group's first particle in the buffer
groupshared uint touched_triangle[64];
groupshared int touched_left[64];

// A random number of the lane's seed for use `k` (0x2768-0x2830), 0 up to 1.
float random(uint seed, uint k)
{
    uint s = RAND_ADD + RAND_MUL * k;
    uint a = mad24(RAND_MUL, s, mad24(seed, RAND_MUL, RAND_ADD));
    uint b = mad24(RAND_MUL, a, s);
    a ^= a >> 12u;
    b ^= b >> 12u;
    uint c = mad24(RAND_MUL, b, a);
    precise float r = float((c & 0xffffffu) ^ (c >> 12u)) * TWO_POW_MINUS_24;
    return r;
}

float random_between(uint seed, uint k, float2 range)
{
    precise float r = mad(range.y - range.x, random(seed, k), range.x);
    return r;
}

uint hash_wang(uint x)
{
    x = (x ^ 61u) * 9u;
    x ^= x >> 4u;
    x *= 0x27d4eb2du;
    return x ^ (x >> 15u);
}

// 0x1aa0-0x1be8: the point of the triangle a lane's seed picks, as weights of its corners.
float3 random_weights(uint seed)
{
    const uint M = 0x915f77f5u;
    uint x = seed * M + 0xa85303ffu;
    uint y = x * M + 0xb43f8a20u;
    y = (y ^ (y >> 16u)) * M;
    x = (x ^ (x >> 16u)) + y;
    x = (x ^ (x >> 16u)) * M + 0xde475386u;
    y = x * M + 0x22e0122bu;
    y = (y ^ (y >> 16u)) * M;
    x = (x ^ (x >> 16u)) + y;
    x = hash_wang(x);
    const float SCALE = asfloat(0x37800080u);
    float u = float(x & 0xffffu), v = float(x >> 16u);
    precise float2 w = float2(SCALE * u, SCALE * v);
    precise float both = SCALE * (u + v);
    if (both > 1.0f)
        w = float2(mad(-SCALE, u, 1.0f), mad(-SCALE, v, 1.0f));
    precise float rest = 1.0f - w.x - w.y;
    return float3(w.x, w.y, rest);
}

// 0x2964-0x29cc: the number of the mesh's material.
uint material(uint table0, uint table1)
{
    uint m = load1(table_view(table1, 0xe0u), 4u);
    if (m == 0xffffffffu)
        return 0xffffffu;
    uint named = load1(table_view(table0, 0x5e0u), m << 2u);
    return named < 0x1000000u ? (named & 0xffff0000u) | (m & 0xffffu) : named;
}

[numthreads(64, 1, 1)]
void main(uint3 group : SV_GroupID, uint lane : SV_GroupIndex)
{
    uint table0 = ud[1].x, table1 = ud[1].y, emitter = ud[1].z;
    uint instance = ud[1].w + group.z;
    RawView emitters = table_view(table1, 0x120u);
    RawView instances = table_view(table1, 0x60u);
    uint at = emitter * EMITTER_SIZE;

    uint volumes = min(load1(emitters, at + 0x220u), MAX_VOLUMES);
    bool placed = instance < load1(table_view(table1, 0x200u), 0u);    // 0x80-0xac
    // The group makes nothing with no instance (0x1658-0x16d0), with no volumes (0x10b8), and with an
    // instance of no triangles or with bit 31 of its flags (0x1664-0x16cc).
    if (!placed || volumes == 0u)
        return;
    Instance inst = load_instance(instances, instance);
    if ((group.x << 6u) >= inst.triangles || (inst.flags >> 31u) != 0u) // 0x454, 0x16b8
        return;

    if (lane == 0u)
    {
        touched = 0u;
        wanted = 0u;
        first_place = 0u;
    }
    if (lane < volumes)
    {
        Volume v = load_volume(table_view(table1, 0x20u), instances, true, emitter, instance, lane);
        precise float r2 = v.radius * v.radius;
        volume_centre[lane] = float4(v.centre, r2);
        volume_above[lane] = v.above;
        volume_below[lane] = v.below;
    }
    GroupMemoryBarrierWithGroupSync();

    // ---- the triangles that touch a volume (0x450-0x162c) ----
    uint emitter_flags = load1(emitters, at + 12u);
    uint tri = (group.x << 6u) + lane;
    uint lane_number = load1(emitters, at + 0x260u) + tri;             // 0x9c
    Mesh mesh = open_mesh(inst, table0);
    if (tri < inst.triangles)
    {
        float3 a, b, c;
        triangle_positions(inst, mesh, emitter_flags, tri, a, b, c);
        Triangle t = make_triangle(a, b, c);
        uint volume = lane_number % volumes;
        for (uint i = 0u; i < volumes; i++)
        {
            float4 s = volume_centre[volume];
            if (touches(t, s.xyz, s.w))
            {
                uint count = particles_of(t, asfloat(load1(emitters, at + 0x234u)), tri, lane_number, volume);
                if (count != 0u)
                {
                    uint place;
                    InterlockedAdd(touched, 1u, place);
                    InterlockedAdd(wanted, count);
                    touched_triangle[place] = tri;
                    touched_left[place] = int(count);
                }
                break;
            }
            volume = volume + 1u == volumes ? 0u : volume + 1u;
        }
    }
    GroupMemoryBarrierWithGroupSync();

    // ---- the places in the emitter's buffer (0x124-0x1a0, 0x1630-0x176c) ----
    if (lane == 0u && touched != 0u)
    {
        Buffer<float4> starts = ResourceDescriptorHeap[min(table_entry(table1, 0xc0u), NULL_SLOT)];
        uint2 span = load2(table_view(table1, 0x100u), emitter * 12u);
        uint room = span.x - span.y + asuint(starts[emitter].x);
        uint used = add_counter(table1, 0x1c0u, emitter, wanted);
        first_place = span.y + used;
        if (used + wanted > room)
            wanted = room >= used ? room - used : 0u;
    }
    GroupMemoryBarrierWithGroupSync();

    uint particles = wanted;
    uint triangles = touched;
    if (particles == 0u)                                               // 0x178c-0x17a4
        return;

    // ---- the particles (0x17a8-0x2ddc) ----
    uint seed = hash_wang(lane_number ^ (lane_number >> 16u));         // 0x17b0-0x18f8
    float3 weights = (emitter_flags & 4u) != 0u ? asfloat(0x3eaaaaabu) : random_weights(seed);
    bool as_mesh = inst.bones == 0xffffffffu || (emitter_flags & 16u) != 0u; // 0x25a8, 0x268c-0x26d4

    uint instance_at = instance * INSTANCE_SIZE;
    float4 to_world_x = asfloat(load4(instances, instance_at + 68u));
    float4 to_world_y = asfloat(load4(instances, instance_at + 84u));
    float4 to_world_z = asfloat(load4(instances, instance_at + 100u));

    float2 when = asfloat(load2(emitters, at + 0x188u));
    float when_scale = asfloat(load1(emitters, at + 0x228u));
    float away = random_between(seed, 15u, asfloat(load2(emitters, at + 0x198u)));
    float speed = random_between(seed, 23u, asfloat(load2(emitters, at + 0x148u)));
    precise float3 velocity = asfloat(load3(emitters, at + 0x158u)) * speed;
    precise float speed2 = mad(velocity.z, velocity.z, mad(velocity.x, velocity.x, velocity.y * velocity.y));
    float4 direction = float4(0.0f, 0.0f, 1.0f, 0.0f);                 // w: its length
    if (speed2 >= asfloat(0x38d1b717u))                                // 0x2a7c
    {
        precise float4 d = float4(velocity * rsqrt(speed2), sqrt(speed2));
        direction = d;
    }
    uint how = load1(emitters, at + 0x258u);
    float size = random_between(seed, 24u, asfloat(load2(emitters, at + 0x138u)));
    float2 frames = asfloat(load2(emitters, at + 0x190u));
    precise float frame_at = mad(random(seed, 26u), frames.y - frames.x, frames.x + 0.5f);
    uint frame = uint(floor(frame_at));
    uint3 last = load3(emitters, at + 0x4d8u);
    uint tint = material(table0, table1);
    uint word268 = load1(emitters, at + 0x268u);

    uint out_slot = min(table_entry(table1, 0x1a0u), NULL_SLOT);
    RawView out_view = { out_slot, view_shifts.Load(min(out_slot, 2097151u) << 2u) };
    RWByteAddressBuffer particles_out = ResourceDescriptorHeap[out_slot];

    uint first = lane % triangles;                                     // 0x1830-0x18e0
    uint at_triangle = first;
    // While a number is below the count some triangle has a particle left, so each pass finds one.
    for (uint number = lane; number < particles; number += 64u)     // 0x19d4-0x19e8
    {
        // 0x1910-0x19b0: a particle of this triangle, else of the next one down that has any.
        int left;
        InterlockedAdd(touched_left[at_triangle], -1, left);
        if (left < 1)
        {
            bool round = false;
            do
            {
                at_triangle = (at_triangle == 0u ? triangles : at_triangle) - 1u;
                round = at_triangle == first;
                InterlockedAdd(touched_left[at_triangle], -1, left);
            } while (left <= 0 && !round);
            if (round)
                break;
        }

        uint source = touched_triangle[at_triangle];
        uint3 v = triangle_indices(inst, mesh, source);
        float3 a = mesh_position(inst, mesh, v.x);
        float3 b = mesh_position(inst, mesh, v.y);
        float3 c = mesh_position(inst, mesh, v.z);
        precise float3 in_mesh = mad(c, weights.z, mad(b, weights.y, a * weights.x));
        Skinned sa = skin(inst, mesh, vertex_bone(inst, mesh, v.x), a);
        Skinned sb = skin(inst, mesh, vertex_bone(inst, mesh, v.y), b);
        Skinned sc = skin(inst, mesh, vertex_bone(inst, mesh, v.z), c);
        precise float3 skinned = mad(sc.position, weights.z, mad(sb.position, weights.y, sa.position * weights.x));

        // 0x2690-0x2718: the skinned triangle's normal, 0 for a triangle of no area.
        precise float3 e1 = sb.position - sa.position, e2 = sc.position - sa.position;
        float3 n = cross_fused(e1, e2);
        float n2 = dot_yxz(n, n);
        precise float3 normal = n2 > 0.0f ? n * rsqrt(n2) : 0.0f;
        float3 facing = float3(dot_yxz(normal, to_world_x.xyz), dot_yxz(normal, to_world_y.xyz),
                               dot_yxz(normal, to_world_z.xyz));
        precise float3 world = mad(skinned.x, float3(to_world_x.x, to_world_y.x, to_world_z.x),
                                   mad(skinned.y, float3(to_world_x.y, to_world_y.y, to_world_z.y),
                                       mad(skinned.z, float3(to_world_x.z, to_world_y.z, to_world_z.z),
                                           float3(to_world_x.w, to_world_y.w, to_world_z.w))));
        world = mad(away, facing, world);

        // 0x2848-0x2958: whether the point lies in one of the volumes, each axis scaled by its side.
        bool inside = false;
        if (sa.placed && sb.placed && sc.placed)
        {
            float3 p = as_mesh ? in_mesh : skinned;
            for (uint i = 0u; i < volumes; i++)
            {
                precise float3 d = p - volume_centre[i].xyz;
                precise float3 s = d * select(d < 0.0f, volume_below[i], volume_above[i]);
                inside = inside || dot_yxz(s, s) < volume_centre[i].w;
            }
        }

        precise float when_at = mad(when.y, float(number) * (1.0f / float(particles)), when.x);
        precise float third = when_scale * when_at;
        if ((how & 0x200u) != 0u)                                      // 0x2b58-0x2bd4
        {
            third = size * random(seed, 25u);
        }
        // 0x2b10-0x2b50: along the triangle's normal, or the emitter's direction. The latter is the direction
        // times its length, so a velocity too small to have one is 0.
        precise float3 along = (how & 0x4000u) != 0u ? direction.w * direction.xyz : facing;

        uint to = view_at(out_view, (first_place + number) * 96u);
        particles_out.Store4(to, asuint(world.xyzx));
        particles_out.Store4(to + 16u, asuint(float4(world.yz, along.xy)));
        particles_out.Store4(to + 32u, asuint(float4(along.z, direction.xyz)));
        particles_out.Store4(to + 48u, uint4(asuint(direction.w),
                                             ((source << 8u) & 0xffff00u) | (instance & 0xffu) | 0x7f000000u, seed, 0u));
        particles_out.Store4(to + 64u, uint4(asuint(size), asuint(third), (frame << 8u) | frame,
                                             last.x | (inside ? 16u : 8u)));
        particles_out.Store4(to + 80u, uint4(last.y, last.z, tint, word268));
    }
}
