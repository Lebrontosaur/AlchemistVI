// Written for AlchemistVI. Copyright (C) 2026 Lebrontosaur. SPDX-License-Identifier: GPL-3.0-or-later
// Additional term under GPL section 7(b): this attribution must be preserved.
//
// How finely a sprite's tile of the light atlas is lit, and how its texels are made from the points lit.
// A deliberate deviation from the console, which lights every texel: a tile of 16 texels a side or more is
// lit at a half (16, 32) or a quarter (64) of them a side and the texels between are filtered from the points.
// Smoke's lighting is smooth over a sprite and the atlas is itself read filtered; a tile's texels are 64 a
// thread group, so one of 64 a side takes 64 groups of a costly program on an Intel Arc A750, and lit at a
// quarter 4. A smaller tile is lit at every texel, exactly as on the console.
//
// A group lights 8 x 8 points and fills the block of 8 << `dropped` texels a side they stand for, from its own
// points alone. The points are spread so that the outer ones are at the middles of the block's outer texels:
// every texel lies between points, and two blocks meet at texels both lit, not at a step.

// Doublings left out of a tile of 1 << `size_log2` texels a side. What is lit is at least 8 a side, so where
// this is not 0 a thread group is one block of 8x8 points of one sprite.
uint light_detail_dropped(uint size_log2)
{
    return (size_log2 < 4u) ? 0u : ((size_log2 < 6u) ? 1u : (size_log2 - 4u));
}

groupshared float3 light_points[64];

// The texel of the tile, along one side, that point `at` is lit at (its middle is 0.5 further). With nothing
// left out it is `at`.
float light_point_texel(uint at, uint dropped)
{
    if (dropped == 0u)
    {
        return float(at);
    }
    uint side = 8u << dropped;
    return float((at >> 3u) * side) + float((at & 7u) * (side - 1u)) / 7.0f;
}

// The light at `offset` texels into the `1 << dropped` a side that the point at `cell` of the group's block
// stands for: between the four points around that texel.
float3 light_between(uint2 cell, uint2 offset, uint dropped)
{
    float2 at = float2(((cell << dropped) + offset) * 7u) / float((8u << dropped) - 1u);
    uint2 low = min(uint2(at), 6u);
    uint2 high = low + 1u;
    float2 part = at - float2(low);
    float3 top = lerp(light_points[low.y * 8u + low.x], light_points[low.y * 8u + high.x], part.x);
    float3 bottom = lerp(light_points[high.y * 8u + low.x], light_points[high.y * 8u + high.x], part.x);
    return lerp(top, bottom, part.y);
}
