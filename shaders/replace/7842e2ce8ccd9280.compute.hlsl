// Written for AlchemistVI. Copyright (C) 2026 Lebrontosaur. SPDX-License-Identifier: GPL-3.0-or-later
// Additional term under GPL section 7(b): this attribution must be preserved.
//
// 7842e2ce8ccd9280, compute: GpuParticleEmit:CS_EmitCounts_Dynamic_Triangle_7dc2171b_Wrapped (64 x 1 x 1).
// Offsets are the console program's.
//
// What it does: a group is one console wave over 64 triangles of a mesh instance. Each triangle that touches one
// of the emitter's volumes asks for particles by its area, and the group adds their number to the emitter's
// counter (table 1 +0x80).
//
// Wave-size-agnostic: thread l is console lane l. The console keeps its lanes' order by being one wave; here one
// barrier does, between the volumes (0x144-0x3dc) and the triangles that read them. Two things of the console's
// go:
// - the list of touched triangles (0x1538-0x15b4), which nothing reads;
// - the group's sum in group memory (0x1548, read at 0x15f0 by lane 0): each host wave adds its own sum to the
//   counter. The counter's value before the add is not read (0x15fc without glc), so the parts may come in any
//   order.
#include "view_heap_layout.hlsli"
#include "gpu_particle_emit.hlsli"

groupshared float4 volume_centre[MAX_VOLUMES]; // w: the radius squared

[numthreads(64, 1, 1)]
void main(uint3 group : SV_GroupID, uint lane : SV_GroupIndex)
{
    uint table0 = ud[1].x, table1 = ud[1].y, emitter = ud[1].z;
    uint instance = ud[1].w + group.z;
    RawView emitters = table_view(table1, 0x60u);
    RawView instances = table_view(table1, 0x20u);
    uint at = emitter * EMITTER_SIZE;

    uint volumes = min(load1(emitters, at + 0x220u), MAX_VOLUMES);
    bool placed = instance < load1(table_view(table1, 0xa0u), 0u);      // 0x74-0x98
    // With no instance the console has no triangles (0xec), with no volumes it touches none (0x1050).
    if (!placed || volumes == 0u)
        return;

    Instance inst = load_instance(instances, instance);
    if ((group.x << 6u) >= inst.triangles)                             // 0x3e4
        return;

    if (lane < volumes)
    {
        Volume v = load_volume(table_view(table1, 0u), instances, true, emitter, instance, lane);
        precise float r2 = v.radius * v.radius;
        volume_centre[lane] = float4(v.centre, r2);
    }
    GroupMemoryBarrierWithGroupSync();

    uint particles = 0u;
    uint tri = (group.x << 6u) + lane;
    if (tri < inst.triangles)                                          // 0x3f4
    {
        Mesh mesh = open_mesh(inst, table0);
        float3 a, b, c;
        triangle_positions(inst, mesh, load1(emitters, at + 12u), tri, a, b, c);
        Triangle t = make_triangle(a, b, c);

        // 0x1130-0x1454: the volumes from one the triangle's number picks, up to the first touched.
        uint seed = load1(emitters, at + 0x260u) + tri;
        uint volume = seed % volumes;
        for (uint i = 0u; i < volumes; i++)
        {
            float4 s = volume_centre[volume];
            if (touches(t, s.xyz, s.w))
            {
                particles = particles_of(t, asfloat(load1(emitters, at + 0x234u)), tri, seed, volume);
                break;
            }
            volume = volume + 1u == volumes ? 0u : volume + 1u;
        }
    }

    uint sum = WaveActiveSum(particles);
    if (sum != 0u && WaveIsFirstLane())
        add_counter(table1, 0x80u, emitter, sum);                      // 0x15fc
}
