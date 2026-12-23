// Gather_Classified replacement (SEEO) recovered from the original 87df99711607dd60 translation.
// Native instruction 0xac scales the classified tile offset by 19 (_19) or 3 (_3).
// Resource bindings match the original b0, t252/t253, s0-s7 and typed bindless views.
// The 71 annotated loads read the same title constants in every active lane:
// their heap index and byte offsets depend only on b0 and the table entry at +3232.
// Keep the 8x4 group, volume-mask reductions, and all RGBA writes.
// 32 KiB to 4 KiB of scratch a lane on Alchemist.
#include "view_heap_layout.hlsli"
static uint _792;
static bool _11751;

static const uint _84[75] = { 0u, 2u, 1u, 3u, 0u, 0u, 0u, 1056964608u, 0u, 0u, 0u, 1056964608u, 0u, 0u, 0u, 1056964608u, 1056964608u, 1056964608u, 0u, 1056964608u, 0u, 1056964608u, 0u, 1056964608u, 1056964608u, 1056964608u, 1056964608u, 1056964608u, 0u, 0u, 0u, 3212902400u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u, 3214868480u };

ByteAddressBuffer heap_raw(uint index) { return ResourceDescriptorHeap[index]; }
ByteAddressBuffer table_lists : register(t252, space1);
ByteAddressBuffer view_shifts : register(t253, space1);
cbuffer UserData : register(b0, space0)
{
    uint4 ud[2] : packoffset(c0);
};

Buffer<float4> heap_float_buffer(uint index) { return ResourceDescriptorHeap[index]; }
Texture2D<float4> heap_tex2d(uint index) { return ResourceDescriptorHeap[index]; }
Texture2D<uint4> heap_uint_tex2d(uint index) { return ResourceDescriptorHeap[index]; }
Texture2DArray<float4> heap_tex2d_array(uint index) { return ResourceDescriptorHeap[index]; }
Texture3D<float4> heap_tex3d(uint index) { return ResourceDescriptorHeap[index]; }
Texture3D<uint4> heap_uint_tex3d(uint index) { return ResourceDescriptorHeap[index]; }
Texture1D<float4> heap_tex1d(uint index) { return ResourceDescriptorHeap[index]; }
RWTexture3D<float4> heap_rwt3d(uint index) { return ResourceDescriptorHeap[index]; }
RWTexture2D<float4> heap_rwt2d(uint index) { return ResourceDescriptorHeap[index]; }
SamplerState _68 : register(s0, space0);
SamplerState _69 : register(s1, space0);
SamplerState _70 : register(s2, space0);
SamplerState _71 : register(s3, space0);
SamplerState _72 : register(s4, space0);
SamplerState _73 : register(s5, space0);
SamplerState _74 : register(s6, space0);
SamplerComparisonState _75 : register(s7, space0);

static uint3 gl_WorkGroupID;
static uint3 gl_LocalInvocationID;
struct SPIRV_Cross_Input
{
    uint3 gl_WorkGroupID : SV_GroupID;
    uint3 gl_LocalInvocationID : SV_GroupThreadID;
};

uint spvPackHalf2x16(float2 value)
{
    uint2 Packed = f32tof16(value);
    return Packed.x | (Packed.y << 16);
}

float2 spvUnpackHalf2x16(uint value)
{
    return f16tof32(uint2(value & 0xffff, value >> 16));
}

void comp_main()
{
    uint4 _97 = ud[1u];
    uint _105 = _97.y;
    uint _106 = _97.x;
    uint _120 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 3232u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
    bool _124 = (_120 >> 31u) != 0u;
    uint _129 = _124 ? (_120 << 4u) : 0u;
    uint _130 = min((_124 ? HEAP_VIEW_SLOT : _120), NULL_SLOT);
    uint _137 = min((_129 + 432u), 2147483584u) >> 2u;
    float2 _146 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load2(_137 << 2u)));
    uint _152 = min((_129 + 2400u), 2147483584u) >> 2u;
    float4 _165 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_152 << 2u)));
    uint _167 = asuint(_165.w);
    uint _171 = min((_129 + 2416u), 2147483584u) >> 2u;
    float2 _178 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load2(_171 << 2u)));
    uint _192 = asuint(asfloat(table_lists.Load<uint>((min((((_105 + 64u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
    bool _194 = (_192 >> 31u) != 0u;
    uint _197 = min((_194 ? HEAP_VIEW_SLOT : _192), NULL_SLOT);
    uint _208 = _194 ? (_192 << 4u) : asuint(asfloat(view_shifts.Load<uint>((min((min(_192, 2097151u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
    uint _209 = 40u + _208;
    uint _218 = 44u + _208;
    uint _227 = 48u + _208;
    uint _236 = 52u + _208;
    float _244 = asfloat(heap_raw(_197).Load<uint>((min(((_236 < _208) ? 52u : _236), 2147483584u) >> 2u) * 4 + 0));
    uint _246 = 68u + _208;
    uint _255 = 72u + _208;
    uint _273 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 288u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
    bool _275 = (_273 >> 31u) != 0u;
    uint _278 = min((_275 ? HEAP_VIEW_SLOT : _273), NULL_SLOT);
    uint _288 = _275 ? (_273 << 4u) : asuint(asfloat(view_shifts.Load<uint>((min((min(_273, 2097151u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
    uint _289 = 900u + _288;
    uint _299 = 904u + _288;
    uint _309 = 16u + _208;
    uint _318 = 20u + _208;
    uint _327 = 24u + _208;
    uint _336 = 28u + _208;
    uint _345 = 32u + _208;
    uint _354 = 36u + _208;
    uint _366 = asuint(asfloat(heap_raw(_278).Load<uint>((min(((_289 < _288) ? 900u : _289), 2147483584u) >> 2u) * 4 + 0))) + 4294967295u;
    uint _369 = asuint(asfloat(heap_raw(_278).Load<uint>((min(((_299 < _288) ? 904u : _299), 2147483584u) >> 2u) * 4 + 0))) + 4294967295u;
    uint _387 = asuint(heap_float_buffer(min(asuint(asfloat(table_lists.Load<uint>((min((((_105 + 32u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0))), NULL_SLOT)).Load(min((((asuint(_178.x) * asuint(_178.y)) * GATHER_TILE_CLASS) + (gl_WorkGroupID.x + _97.w)), 134217727u)).x);
    uint _396 = (((_387 >> 8u) & 255u) << 2u) + gl_LocalInvocationID.y;
    uint _397 = ((_387 << 3u) & 2040u) + gl_LocalInvocationID.x;
    uint _398 = _396 << 1u;
    uint _409 = min(asuint(asfloat(table_lists.Load<uint>((min((((_105 + 160u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0))), NULL_SLOT);
    float4 _413 = heap_tex2d(_409).Load(int3(uint2(_397, _396), 0u));
    float _416 = _413.y;
    uint _417 = asuint(_416);
    uint _418 = _397 << 1u;
    uint _432 = uint((2863311531ull * uint64_t(_397)) >> 32ull) >> 1u;
    uint _433 = uint((2863311531ull * uint64_t(_396)) >> 32ull) >> 1u;
    uint _435 = (_432 << 1u) + _432;
    uint _437 = (_433 << 1u) + _433;
    uint _438 = 1u + _435;
    float4 _439 = heap_tex2d(_409).Load(int3(uint2(_435, _437), 0u));
    float _441 = _439.y;
    uint _443 = 2u + _435;
    uint _444 = 1u + _437;
    uint _445 = 2u + _437;
    float4 _446 = heap_tex2d(_409).Load(int3(uint2(_438, _437), 0u));
    float _448 = _446.y;
    uint _449 = asuint(_448);
    float4 _450 = heap_tex2d(_409).Load(int3(uint2(_443, _437), 0u));
    float _452 = _450.y;
    uint _453 = asuint(_452);
    float4 _454 = heap_tex2d(_409).Load(int3(uint2(_435, _444), 0u));
    float _456 = _454.y;
    uint _457 = asuint(_456);
    float4 _458 = heap_tex2d(_409).Load(int3(uint2(_438, _444), 0u));
    float _460 = _458.y;
    uint _461 = asuint(_460);
    uint _462 = uint(_413.x);
    bool _464 = 2u == _462;
    bool _465 = 3u == _462;
    uint _469 = (_465 || _464) ? (1u | _398) : _398;
    float4 _470 = heap_tex2d(_409).Load(int3(uint2(_435, _445), 0u));
    float _472 = _470.y;
    uint _473 = asuint(_472);
    float4 _474 = heap_tex2d(_409).Load(int3(uint2(_443, _444), 0u));
    float _476 = _474.y;
    uint _477 = asuint(_476);
    float4 _478 = heap_tex2d(_409).Load(int3(uint2(_438, _445), 0u));
    float _480 = _478.y;
    uint _481 = asuint(_480);
    uint _482 = _465 ? _418 : ((_464 || (1u == _462)) ? (1u | _418) : _418);
    float4 _484 = heap_tex2d(_409).Load(int3(uint2(_443, _445), 0u));
    float _486 = _484.y;
    uint _487 = asuint(_486);
    float _493 = ((asuint(_441) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _441);
    uint _494 = asuint(_493);
    float _496 = 0.5f + float(_469);
    float _504 = (((_494 | _449) & 2147483647u) == 0u) ? asfloat(_494 & _449) : max(_493, _448);
    uint _506 = asuint(_504);
    float _512 = (((_506 | _453) & 2147483647u) == 0u) ? asfloat(_506 & _453) : max(_504, _452);
    uint _513 = asuint(_512);
    float _514 = 0.5f + float(_482);
    float _515 = _146.y * _496;
    float _522 = (((_513 | _457) & 2147483647u) == 0u) ? asfloat(_513 & _457) : max(_512, _456);
    uint _524 = asuint(_522);
    float _530 = (((_524 | _461) & 2147483647u) == 0u) ? asfloat(_524 & _461) : max(_522, _460);
    uint _531 = asuint(_530);
    float _532 = _146.x * _514;
    float _533 = asfloat(heap_raw(_197).Load<uint>((min(((_255 < _208) ? 72u : _255), 2147483584u) >> 2u) * 4 + 0)) * _515;
    float _534 = asfloat(heap_raw(_197).Load<uint>((min(((_246 < _208) ? 68u : _246), 2147483584u) >> 2u) * 4 + 0)) * _532;
    uint _535 = uint(_533);
    float _536 = mad(_532, 2.0f, -1.0f);
    uint _539 = uint(_534);
    uint _540 = _535 >> 4u;
    float _570 = (((_531 | _477) & 2147483647u) == 0u) ? asfloat(_531 & _477) : max(_530, _476);
    uint _572 = asuint(_570);
    float _578 = (((_572 | _473) & 2147483647u) == 0u) ? asfloat(_572 & _473) : max(_570, _472);
    uint _579 = asuint(_578);
    float _580 = mad(_515, -2.0f, 1.0f);
    float _589 = (((_579 | _481) & 2147483647u) == 0u) ? asfloat(_579 & _481) : max(_578, _480);
    uint _591 = asuint(_589);
    bool _602 = _416 == ((((_591 | _487) & 2147483647u) == 0u) ? asfloat(_591 & _487) : max(_589, _486));
    float _603 = mad(asfloat(heap_raw(_197).Load<uint>((min(((_309 < _208) ? 16u : _309), 2147483584u) >> 2u) * 4 + 0)), _536, mad(_580, asfloat(heap_raw(_197).Load<uint>((min(((_318 < _208) ? 20u : _318), 2147483584u) >> 2u) * 4 + 0)), asfloat(heap_raw(_197).Load<uint>((min(((_327 < _208) ? 24u : _327), 2147483584u) >> 2u) * 4 + 0))));
    float _604 = mad(asfloat(heap_raw(_197).Load<uint>((min(((_336 < _208) ? 28u : _336), 2147483584u) >> 2u) * 4 + 0)), _536, mad(_580, asfloat(heap_raw(_197).Load<uint>((min(((_345 < _208) ? 32u : _345), 2147483584u) >> 2u) * 4 + 0)), asfloat(heap_raw(_197).Load<uint>((min(((_354 < _208) ? 36u : _354), 2147483584u) >> 2u) * 4 + 0))));
    float _605 = mad(asfloat(heap_raw(_197).Load<uint>((min(((_209 < _208) ? 40u : _209), 2147483584u) >> 2u) * 4 + 0)), _536, mad(_580, asfloat(heap_raw(_197).Load<uint>((min(((_218 < _208) ? 44u : _218), 2147483584u) >> 2u) * 4 + 0)), asfloat(heap_raw(_197).Load<uint>((min(((_227 < _208) ? 48u : _227), 2147483584u) >> 2u) * 4 + 0))));
    uint _686;
    if (0u != (heap_uint_tex2d(min(asuint(asfloat(table_lists.Load<uint>((min((((_106 + 2272u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0))), NULL_SLOT)).Load(int3(uint2((_366 < _539) ? _366 : _539, (_369 < _540) ? _369 : _540), 0u)).x & (1u << (15u & _535))))
    {
        float4 _625 = heap_tex2d(min(asuint(asfloat(table_lists.Load<uint>((min((((_105 + 128u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0))), NULL_SLOT)).GatherRed(_68, float2(_532, _515));
        float _626 = _625.x;
        float _628 = _625.y;
        float _630 = _625.z;
        float _632 = _625.w;
        uint _635 = asuint(_626) | asuint(_628);
        float _639 = ((_635 & 2147483647u) == 0u) ? asfloat(_635) : min(_626, _628);
        uint _642 = asuint(_639) | asuint(_630);
        float _646 = ((_642 & 2147483647u) == 0u) ? asfloat(_642) : min(_639, _630);
        uint _649 = asuint(_646) | asuint(_632);
        float _653 = ((_649 & 2147483647u) == 0u) ? asfloat(_649) : min(_646, _632);
        uint _11748;
        if (0.0f < _653)
        {
            uint _655 = 8u + _208;
            float _662 = asfloat(heap_raw(_197).Load<uint>((min(((_655 < _208) ? 8u : _655), 2147483584u) >> 2u) * 4 + 0));
            uint _663 = 12u + _208;
            float _672 = asfloat(heap_raw(_197).Load<uint>((min(((_663 < _208) ? 12u : _663), 2147483584u) >> 2u) * 4 + 0)) + 1.0f;
            float _673 = _672 - _653;
            float _674 = 1.0f / _673;
            float _675 = _662 * _674;
            float _679 = _675;
            _11748 = asuint(((asuint(_679) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _679));
        }
        else
        {
            _11748 = 0u;
        }
        _686 = _11748;
    }
    else
    {
        _686 = 0u;
    }
    float _687 = _604 * _604;
    float _689 = mad(_605, _605, mad(_603, _603, _687));
    float _690 = 4.0f * _689;
    uint _702 = asuint(asfloat(table_lists.Load<uint>((min((((_105 + 640u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
    bool _704 = (_702 >> 31u) != 0u;
    uint _707 = _704 ? (_702 << 4u) : 0u;
    uint _708 = min((_704 ? HEAP_VIEW_SLOT : _702), NULL_SLOT);
    uint _713 = min((_707 + 192u), 2147483584u) >> 2u;
    float3 _724 = asfloat(heap_raw(_708).Load3(_713 << 2u));
    float _725 = _724.x;
    float _726 = _724.y;
    float _727 = _724.z;
    uint _737 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 256u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
    bool _739 = (_737 >> 31u) != 0u;
    uint _742 = min((_739 ? HEAP_VIEW_SLOT : _737), NULL_SLOT);
    uint _752 = _739 ? (_737 << 4u) : asuint(asfloat(view_shifts.Load<uint>((min((min(_737, 2097151u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
    uint _753 = 600u + _752;
    float _761 = asfloat(heap_raw(_742).Load<uint>((min(((_753 < _752) ? 600u : _753), 2147483584u) >> 2u) * 4 + 0));
    uint _762 = 604u + _752;
    float _770 = asfloat(heap_raw(_742).Load<uint>((min(((_762 < _752) ? 604u : _762), 2147483584u) >> 2u) * 4 + 0));
    uint _774 = min((_129 + 992u), 2147483584u) >> 2u;
    float3 _784 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load3(_774 << 2u)));
    float _785 = _784.x;
    float _787 = _784.z;
    uint _791 = min((_129 + 2320u), 2147483584u) >> 2u;
    float4 _803 = asfloat(uint4(_792, heap_raw(_130).Load<uint>((_791 + 1u) * 4 + 0), heap_raw(_130).Load<uint>((_791 + 2u) * 4 + 0), heap_raw(_130).Load<uint>((_791 + 3u) * 4 + 0)));
    uint _805 = asuint(_803.y);
    float _806 = _803.z;
    float _807 = _803.w;
    float _808 = 0.0f - _725;
    float _809 = (-0.0f) - _726;
    float _811 = _809 - _770;
    float _812 = (-0.0f) - _725;
    float _813 = _812 - _761;
    float _814 = (-0.0f) - _727;
    float _815 = _806 + _814;
    float _816 = _784.y + _806;
    float _817 = _811 * _811;
    float _818 = _813 * _813;
    float _819 = _815 * _815;
    float _820 = _811 * _604;
    float _825 = _816 * _816;
    float _826 = 0.0f - _726;
    float _827 = _817 + _818;
    float _828 = 0.0f - _727;
    float _830 = _819 + _827;
    float _832 = mad(_815, _605, mad(_813, _603, _820)) * 2.0f;
    float _833 = _830 - _825;
    float _834 = _833 * _690;
    float _839 = (-0.0f) - (_834);
    float _840 = mad(_832, _832, _839);
    bool _842 = !(0.0f == _689);
    bool _843 = (0.0f > _840) ? false : _842;
    float _845 = sqrt(_840);
    float _846 = _689 + _689;
    float _848 = 1.0f / (_843 ? _846 : (-1.0f));
    float _849 = (-0.0f) - _832;
    float _850 = _849 - _845;
    float _851 = _845 - _832;
    float _852 = _850 * _848;
    float _857 = _843 ? (_852) : (-1.0f);
    uint _858 = asuint(_857);
    float _859 = _851 * _848;
    float _863 = _843 ? (_859) : (-1.0f);
    uint _864 = asuint(_863);
    float _865 = 0.001000000047497451305389404296875f * _828;
    float _867 = 0.001000000047497451305389404296875f * _808;
    float _868 = 0.001000000047497451305389404296875f * _826;
    uint _878 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 3168u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
    bool _880 = (_878 >> 31u) != 0u;
    uint _883 = _880 ? (_878 << 4u) : 0u;
    uint _884 = min((_880 ? HEAP_VIEW_SLOT : _878), NULL_SLOT);
    uint _888 = min((_883 + 32u), 2147483584u) >> 2u;
    float4 _901 = asfloat(heap_raw(_884).Load4(_888 << 2u));
    float _902 = _901.x;
    float _906 = _865 - _901.w;
    float _907 = _867 - _901.y;
    float _908 = _868 - _901.z;
    float _909 = _902 + _906;
    float _910 = _907 * _907;
    float _911 = _908 * _908;
    float _912 = _908 * _604;
    float _916 = _909 * _909;
    float _917 = _911 + _910;
    float _918 = _902 * _902;
    float _920 = _916 + _917;
    float _922 = mad(_909, _605, mad(_907, _603, _912)) * 2.0f;
    float _923 = _920 - _918;
    float _924 = _923 * _690;
    float _928 = (-0.0f) - (_924);
    float _929 = mad(_922, _922, _928);
    bool _931 = (0.0f > _929) ? false : _842;
    float _932 = sqrt(_929);
    float _935 = 1.0f / (_931 ? _846 : (-1000.0f));
    float _936 = (-0.0f) - _922;
    float _937 = _936 - _932;
    float _938 = _932 - _922;
    float _939 = _938 * _935;
    float _944 = _937 * _935;
    float _948 = 1000.0f * (_939);
    float _950 = _931 ? _948 : (-1000.0f);
    uint _951 = asuint(_950);
    float _952 = 1000.0f * (_944);
    float _953 = _931 ? _952 : (-1000.0f);
    uint _954 = asuint(_953);
    bool _958 = (0.0f < _950) ? (!(0.0f < _953)) : true;
    uint _987;
    uint _988;
    if (_958)
    {
        _987 = _951;
        _988 = _954;
    }
    else
    {
        uint _960 = 56u + _208;
        bool _969 = asfloat(heap_raw(_197).Load<uint>((min(((_960 < _208) ? 56u : _960), 2147483584u) >> 2u) * 4 + 0)) < _416;
        uint _971 = _417 | _954;
        float _975 = ((_971 & 2147483647u) == 0u) ? asfloat(_971) : min(_416, _953);
        uint _978 = asuint(_975) | _951;
        _987 = asuint(_969 ? (((_978 & 2147483647u) == 0u) ? asfloat(_978) : min(_975, _950)) : _950);
        _988 = uint(!_969);
    }
    bool _990 = 0u != (_958 ? 1u : _988);
    float _997 = (((_858 | _864) & 2147483647u) == 0u) ? asfloat(_858 & _864) : max(_857, _863);
    uint _1000 = asuint(_990 ? _997 : asfloat(_987));
    uint _1004 = _417 | _1000;
    uint _1012 = _990 ? (((0.0f < _857) ? _990 : (0.0f < _863)) ? asuint(((_1004 & 2147483647u) == 0u) ? asfloat(_1004) : min(_416, _997)) : 0u) : _1000;
    uint _1041 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 3200u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
    bool _1043 = (_1041 >> 31u) != 0u;
    uint _1046 = _1043 ? (_1041 << 4u) : 0u;
    uint _1047 = min((_1043 ? HEAP_VIEW_SLOT : _1041), NULL_SLOT);
    uint _1050 = min(_1046, 2147483584u) >> 2u;
    float4 _1058 = asfloat(uint4(_792, _792, heap_raw(_1047).Load<uint>((_1050 + 2u) * 4 + 0), heap_raw(_1047).Load<uint>((_1050 + 3u) * 4 + 0)));
    float _1059 = _1058.z;
    float _1060 = _1058.w;
    uint _1071 = min((_129 + 2048u), 2147483584u) >> 2u;
    float4 _1082 = asfloat(uint4(_792, heap_raw(_130).Load<uint>((_1071 + 1u) * 4 + 0), heap_raw(_130).Load<uint>((_1071 + 2u) * 4 + 0), heap_raw(_130).Load<uint>((_1071 + 3u) * 4 + 0)));
    float _1083 = _1082.y;
    float _1084 = _1082.z;
    float _1086 = _1082.w;
    float _1087 = _1059 * _532;
    float _1092 = _1060 * _515;
    uint _1099 = asuint(_1084) | _1012;
    float _1103 = ((_1099 & 2147483647u) == 0u) ? asfloat(_1099) : min(_1084, asfloat(_1012));
    uint _1104 = asuint(_1103);
    uint _1105 = uint(_1087);
    uint _1106 = uint(_1092);
    uint _1107 = uint(int(asfloat(heap_raw(_130).Load<uint>((min((_129 + 1200u), 2147483584u) >> 2u) * 4 + 0))));
    float4 _1120 = heap_tex2d(min(asuint(asfloat(table_lists.Load<uint>((min((((_105 + 192u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0))), NULL_SLOT)).Load(int3(uint2(_1105, _1106), 0u));
    float _1122 = _1120.x;
    uint _1134 = ((uint((uint64_t(_1107) | (uint64_t(uint(int(_1107) >> int(31u))) << 32ull)) << 2ull) + 19796u) - 19796u) >> 2u;
    uint _1146 = (_167 >> 9u) & 1u;
    float _1148 = 0.25f * float(int(_84[(_1134 > 74u) ? 74u : _1134]));
    float _1150 = _1148 + heap_tex2d_array(min(asuint(asfloat(table_lists.Load<uint>((min((((_106 + 2400u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0))), NULL_SLOT)).Load(int4(uint3(63u & _482, 63u & _469, 0u), 0u)).x;
    float _1151 = frac(_1150);
    float _1153 = (_1151 >= 1.0f) ? 0.999999940395355224609375f : _1151;
    uint _1174;
    uint _1175;
    if ((_167 & 512u) == 0u)
    {
        _1174 = 4294967295u;
        _1175 = _1146;
    }
    else
    {
        uint _1170 = asuint(heap_tex2d(min(asuint(asfloat(table_lists.Load<uint>((min((((_105 + 256u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0))), NULL_SLOT)).Load(int3(uint2(_397, _396), 0u)).x);
        _1174 = _1170;
        _1175 = _1146 & uint(4294967295u != _1170);
    }
    float _1176 = asfloat(_686);
    bool _1177 = _1176 <= _1103;
    uint _1181 = min((_129 + 1040u), 2147483584u) >> 2u;
    float4 _1189 = asfloat(uint4(_792, _792, heap_raw(_130).Load<uint>((_1181 + 2u) * 4 + 0), heap_raw(_130).Load<uint>((_1181 + 3u) * 4 + 0)));
    float _1190 = _1189.z;
    float _1191 = _1189.w;
    bool _1192 = _1190 < 1.0f;
    uint _10090;
    uint _10091;
    uint _10092;
    uint _10093;
    uint _10094;
    uint _10095;
    uint _10096;
    uint _10097;
    uint _10098;
    uint _10099;
    uint _10100;
    uint _10101;
    uint _10102;
    uint _10103;
    uint _10104;
    uint _10105;
    uint _10106;
    uint _10107;
    uint _10108;
    uint _10109;
    uint _10110;
    uint _10111;
    uint _10112;
    uint _10113;
    uint _10114;
    bool _11532;
    if (_1192 ? (!_1177) : true)
    {
        _10090 = 0u;
        _10091 = 0u;
        _10092 = 0u;
        _10093 = 0u;
        _10094 = 0u;
        _10095 = 0u;
        _10096 = 0u;
        _10097 = 0u;
        _10098 = 0u;
        _10099 = 0u;
        _10100 = _686;
        _10101 = 0u;
        _10102 = 0u;
        _10103 = 0u;
        _10104 = 0u;
        _10105 = 1065353216u;
        _10106 = 1065353216u;
        _10107 = 1065353216u;
        _10108 = 0u;
        _10109 = 1065353216u;
        _10110 = 1065353216u;
        _10111 = 1065353216u;
        _10112 = _686;
        _10113 = 0u;
        _10114 = 0u;
        _11532 = true;
    }
    else
    {
        float _1195 = rsqrt(_689);
        float _1196 = _1195 * _604;
        float _1199 = _1196;
        float _1200 = _1195 * _603;
        float _1203 = _1200;
        float _1204 = _1195 * _605;
        float _1207 = _1204;
        uint _1211 = min((_129 + 1168u), 2147483584u) >> 2u;
        float3 _1221 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load3(_1211 << 2u)));
        float _1222 = _1221.x;
        float _1223 = _1221.y;
        float _1224 = _1221.z;
        uint _1228 = min((_129 + 2016u), 2147483584u) >> 2u;
        float4 _1241 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_1228 << 2u)));
        float _1242 = _1241.x;
        float _1243 = _1241.y;
        float _1244 = _1241.z;
        float _1245 = _1241.w;
        float4 _1259 = heap_tex2d(min(asuint(asfloat(table_lists.Load<uint>((min((((_106 + 1728u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0))), NULL_SLOT)).Load(int3(uint2(_1105, _1106), 0u));
        float _1261 = _1259.y;
        uint _1266 = min((_129 + 2560u), 2147483584u) >> 2u;
        float4 _1279 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_1266 << 2u)));
        float _1280 = _1279.x;
        float _1281 = _1279.y;
        float _1282 = _1279.z;
        float _1283 = _1279.w;
        uint _1287 = min((_129 + 1136u), 2147483584u) >> 2u;
        float2 _1294 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load2(_1287 << 2u)));
        uint _1302 = min((_129 + 2848u), 2147483584u) >> 2u;
        float2 _1309 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load2(_1302 << 2u)));
        float _1310 = _1309.x;
        float _1311 = _1309.y;
        uint _1315 = min((_129 + 2448u), 2147483584u) >> 2u;
        float3 _1325 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load3(_1315 << 2u)));
        float _1326 = _1325.x;
        float _1327 = _1325.y;
        float _1328 = _1325.z;
        float4 _1337 = asfloat(uint4(_792, _792, _792, heap_raw(_884).Load<uint>(((min((_883 + 96u), 2147483584u) >> 2u) + 3u) * 4 + 0)));
        float _1338 = _1337.w;
        float _1339 = _1223 * _1199;
        float _1344 = 3.9102900028228759765625f + _1245;
        float _1346 = (-1.6715400218963623046875f) + _1245;
        float _1348 = 5.528250217437744140625f + _1245;
        float _1350 = (-0.641583025455474853515625f) + _1245;
        float _1353 = 1.0f / _1344;
        float _1354 = _1280 * _1280;
        float _1355 = mad(_1224, _1207, mad(_1222, _1203, _1339));
        float _1357 = 1.0f / _1346;
        float _1358 = _1338 * _1338;
        float _1359 = 1.0f - _1354;
        float _1360 = 1.0f + _1354;
        float _1361 = min(_1355, -1.0f);
        float _1372 = asfloat(((asuint(_1355) & 2147483647u) > 2139095040u) ? asuint(min(_1361, 1.0f)) : asuint(max(_1361, min(max(_1355, -1.0f), 1.0f))));
        float _1373 = 3.183724880218505859375f * _1353;
        float _1375 = 1.0f / _1348;
        float _1376 = 2.0f + _1358;
        float _1377 = 1.0f - _1358;
        float _1378 = abs(_1372);
        float _1382 = 1.0f - _1378;
        float _1385 = (-0.618820965290069580078125f) - _1373;
        float _1389 = sqrt(_1382);
        float _1390 = (-0.1429086029529571533203125f) * _1357;
        bool _1392 = _1192 && _1177;
        bool _1393 = (0.0f < _1372) && _1392;
        float _1397 = 11.96409702301025390625f * _1375;
        float _1399 = mad(_1378, mad(_1378, mad(_1378, -0.0187292993068695068359375f, 0.074261002242565155029296875f), -0.212114393711090087890625f), 1.570728778839111328125f);
        float _1401 = exp2(_1385);
        float _1402 = _1372 + _1372;
        float _1403 = 0.119366206228733062744140625f * _1377;
        float _1405 = 5.229610919952392578125f - _1397;
        float _1407 = 1.0f + _1358;
        float _1408 = _1389 * _1399;
        uint _1409 = asuint(_1408);
        float _1410 = (-0.0f) - _1389;
        uint _1413 = asuint(mad(_1410, _1399, 3.1415927410125732421875f));
        float _1414 = exp2(_1390);
        float _1415 = (-0.0f) - _1402;
        float _1418 = _1401 * _1401;
        float _1421 = 1.0f / _1350;
        uint _1424 = min((_1046 + 16u), 2147483584u) >> 2u;
        float2 _1431 = asfloat(heap_raw(_1047).Load2(_1424 << 2u));
        float _1432 = _1431.x;
        float _1433 = _1431.y;
        float _1435 = 1.0f + _1418;
        float _1437 = 2.86478900909423828125f * asfloat(((!(_1378 >= 0.0f)) && _1392) ? _1413 : _1409);
        float _1440 = _1414 * _1414;
        float _1441 = 1.0f / _1376;
        float _1442 = mad(_1372, _1372, 1.0f);
        uint _1454 = min(asuint(asfloat(table_lists.Load<uint>((min((((_106 + 1088u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0))), NULL_SLOT);
        float4 _1460 = heap_tex2d(_1454).SampleLevel(_68, float2(asfloat(_1393 ? 1054867456u : 1058013184u), clamp(_1437, 0.0f, 1.0f)), 0.0f);
        float _1462 = _1460.x;
        float _1463 = _1460.y;
        float _1464 = _1460.z;
        float _1465 = 1.0f + _1440;
        float _1466 = 0.86429691314697265625f * _1421;
        float _1469 = 0.0596831031143665313720703125f * _1442;
        float _1474 = _1403 * _1441;
        float _1478 = _1474;
        float _1480 = _1418 + _1418;
        float _1481 = (-0.96067333221435546875f) - _1466;
        float _1483 = _1372 * _1372;
        float _1484 = _1478 * _1442;
        float _1487 = _1484;
        float _1488 = exp2(_1405);
        float _1489 = 1.5f * log2(mad(_1280, _1415, _1360));
        float _1491 = 1.0f + _1480;
        float _1492 = 1.0f - _1418;
        float _1495 = 1.5f * log2(mad(_1415, _1401, _1435));
        float _1496 = 0.079577468335628509521484375f * _1492;
        float _1501 = 0.3333333432674407958984375f * _1488;
        float _1503 = mad(_1483, _1488, 1.0f);
        float _1505 = (-0.52359879016876220703125f) + asfloat(((!((-0.0f) >= _1372)) && _1392) ? _1413 : _1409);
        float _1508 = _1491 * _1501;
        float _1513 = 1.5f * log2(mad(_1415, _1414, _1465));
        float _1515 = 1.0f - _1440;
        float _1516 = 1.0f + (_1508);
        float _1518 = 1.5f * log2(mad(_1338, _1415, _1407));
        float _1519 = 0.079577468335628509521484375f * _1515;
        float _1521 = 1.0f / exp2(_1489);
        float _1522 = 1.0f / exp2(_1495);
        float _1524 = _1359 * _1521;
        float _1529 = 1.0f / exp2(_1513);
        float _1530 = 1.0f / _1516;
        float _1531 = _1496 * _1522;
        float _1535 = _1531;
        float _1536 = 1.0f / exp2(_1518);
        float _1537 = _1535 * _1503;
        float _1542 = _1519 * _1529;
        float _1546 = _1542;
        float _1547 = 0.079577468335628509521484375f * (_1524);
        float _1548 = (-0.0f) - _1546;
        float _1550 = _1281 * _1547;
        float _1554 = _1550;
        float _1555 = 1.90985929965972900390625f * _1505;
        float _1557 = clamp(_1555, 0.0f, 1.0f);
        float _1558 = mad(exp2(_1481), mad(_1537, _1530, _1548), _1546);
        float _1559 = min(_1261, _244);
        float _1576 = asfloat(((((asuint(_1261) & 2147483647u) > 2139095040u) || ((asuint(_244) & 2147483647u) > 2139095040u)) || ((asuint(_1433) & 2147483647u) > 2139095040u)) ? asuint(min(_1559, _1433)) : asuint(max(_1559, min(max(_1261, _244), _1433)))) - _1432;
        float _1577 = _1487 * _1536;
        float _1581 = _1577;
        float _1582 = 1.0f / _1576;
        float _1583 = asfloat(_1393 ? asuint(_1294.x) : asuint(_1294.y));
        float _1584 = _1583 * _1462;
        float _1588 = _1584;
        float _1589 = _1583 * _1463;
        float _1592 = _1589;
        float _1593 = _1583 * _1464;
        float _1596 = _1593;
        uint _1607;
        uint _1609;
        uint _1611;
        uint _1613;
        uint _1615;
        uint _1617;
        uint _1619;
        uint _1621;
        uint _1623;
        uint _1625;
        uint _1627;
        uint _1629;
        uint _1631;
        uint _1633;
        uint _1644;
        uint _1646;
        uint _1648;
        uint _1662;
        uint _1635;
        uint _1637;
        uint _1639;
        uint _1641;
        uint _1651;
        uint _1653;
        uint _1655;
        uint _1657;
        uint _1659;
        bool _11534;
        uint _11554;
        uint _11556;
        uint _11558;
        uint _11560;
        uint _11562;
        uint _11564;
        uint _11566;
        uint _11568;
        uint _11570;
        uint _11572;
        uint _11574;
        uint _11576;
        uint _11578;
        uint _11580;
        uint _11582;
        uint _11584;
        uint _11586;
        uint _11588;
        uint _11590;
        uint _11592;
        uint _11594;
        uint _11596;
        uint _11598;
        uint _1604 = 0u;
        uint _1606 = 0u;
        uint _1608 = 0u;
        uint _1610 = 0u;
        uint _1612 = 0u;
        uint _1614 = 0u;
        uint _1616 = 0u;
        uint _1618 = _686;
        uint _1620 = 0u;
        uint _1622 = 0u;
        uint _1624 = 0u;
        uint _1626 = 0u;
        uint _1628 = 0u;
        uint _1630 = 0u;
        uint _1632 = _686;
        uint _1634 = 0u;
        uint _1636 = 0u;
        uint _1638 = 0u;
        uint _1640 = 0u;
        uint _1642 = 1065353216u;
        uint _1645 = 1065353216u;
        uint _1647 = 1065353216u;
        uint _1649 = 0u;
        uint _1650 = 0u;
        uint _1652 = 1065353216u;
        uint _1654 = 1065353216u;
        uint _1656 = 1065353216u;
        uint _1658 = _805;
        uint _1660 = 1036831949u;
        float _1663;
        float _1684;
        uint _1685;
        float _1686;
        float _1693;
        float _1694;
        float _1695;
        float _1696;
        float _1697;
        bool _1698;
        uint _1699;
        float _1700;
        bool _1701;
        uint _1702;
        float _1704;
        uint _1705;
        float _1713;
        float _1715;
        bool _1720;
        float _1723;
        bool _1724;
        uint _ht_708__106_2784 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 2784u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__106_1280 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 1280u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__106_2560 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 2560u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__106_2944 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 2944u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__106_2656 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 2656u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__106_832 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 832u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__106_768 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 768u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__106_800 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 800u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__106_1856 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 1856u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__106_160 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 160u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__106_1376 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 1376u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__105_608 = asuint(asfloat(table_lists.Load<uint>((min((((_105 + 608u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__106_2048 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 2048u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__105_0 = asuint(asfloat(table_lists.Load<uint>((min(((_105 >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__106_1600 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 1600u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__106_1344 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 1344u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__106_640 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 640u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__106_2144 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 2144u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__106_192 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 192u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__106_992 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 992u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__106_1152 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 1152u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__106_352 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 352u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__106_2848 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 2848u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__106_2528 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 2528u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__106_3104 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 3104u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__106_2112 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 2112u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__106_1120 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 1120u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__106_1696 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 1696u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__105_384 = asuint(asfloat(table_lists.Load<uint>((min((((_105 + 384u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _ht_708__105_352 = asuint(asfloat(table_lists.Load<uint>((min((((_105 + 352u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _hs_708__105_0 = ((_ht_708__105_0 >> 31u) != 0u) ? (_ht_708__105_0 << 4u) : asuint(asfloat(view_shifts.Load<uint>((min((min(_ht_708__105_0, 2097151u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _hs_708__106_192 = ((_ht_708__106_192 >> 31u) != 0u) ? (_ht_708__106_192 << 4u) : asuint(asfloat(view_shifts.Load<uint>((min((min(_ht_708__106_192, 2097151u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        uint _hs_708__106_352 = ((_ht_708__106_352 >> 31u) != 0u) ? (_ht_708__106_352 << 4u) : asuint(asfloat(view_shifts.Load<uint>((min((min(_ht_708__106_352, 2097151u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
        for (;;)
        {
            _1663 = asfloat(_1618);
            float _1664 = _1103 - _1663;
            uint _1665 = asuint(_1664);
            float _1666 = 0.0500000007450580596923828125f + _902;
            float _1676 = (((1008981770u | _1665) & 2147483647u) == 0u) ? asfloat(1008981770u & _1665) : max(0.00999999977648258209228515625f, _1664);
            uint _1680 = _1660 | asuint(_1676);
            _1684 = ((_1680 & 2147483647u) == 0u) ? asfloat(_1680) : min(asfloat(_1660), _1676);
            _1685 = asuint(_1684);
            _1686 = mad(_1684, _1153, _1663);
            uint _1689 = asuint(_1686) | _1104;
            _1693 = ((_1689 & 2147483647u) == 0u) ? asfloat(_1689) : min(_1686, _1103);
            _1694 = mad(_1693, _604, _826);
            _1695 = mad(_1693, _603, _808);
            _1696 = mad(_1693, _605, _828);
            _1697 = 0.001000000047497451305389404296875f * _1694;
            _1698 = _1694 == 0.0f;
            _1699 = asuint(_1697);
            _1700 = 0.001000000047497451305389404296875f * _1695;
            _1701 = _1695 == 0.0f;
            _1702 = asuint(_1700);
            float _1703 = _806 + _1696;
            _1704 = mad(0.001000000047497451305389404296875f, _1696, _902);
            _1705 = asuint(_1704);
            float _1706 = _1694 - _770;
            float _1707 = _1695 - _761;
            float _1708 = _1706 * _1706;
            float _1710 = _1697 * _1697;
            _1713 = sqrt(mad(_1703, _1703, mad(_1707, _1707, _1708)));
            _1715 = sqrt(mad(_1704, _1704, mad(_1700, _1700, _1710)));
            float _1716 = _1713 - _806;
            float _1717 = _1716 - _785;
            float _1718 = _1717 * _787;
            _1720 = _787 == 0.0f;
            _1723 = clamp(((_1717 == 0.0f) || _1720) ? 0.0f : _1718, 0.0f, 1.0f);
            _1724 = _1666 >= _1715;
            uint _1781;
            uint _1782;
            uint _1783;
            if (_1724)
            {
                float _1725 = _1715 - _902;
                float _1727 = 1.0f / _1715;
                float _1728 = _1697 * _1727;
                float _1732 = _1728;
                float _1740 = asfloat(heap_raw(_884).Load<uint>((min((_883 + 80u), 2147483584u) >> 2u) * 4 + 0)) - _902;
                float _1742 = min(_1725, 0.0500000007450580596923828125f);
                float _1756 = _1700 * _1727;
                float _1759 = _1756;
                float _1760 = _1704 * _1727;
                float _1763 = _1760;
                float _1764 = _902 + asfloat((((asuint(_1725) & 2147483647u) > 2139095040u) || ((asuint(_1740) & 2147483647u) > 2139095040u)) ? asuint(min(_1742, _1740)) : asuint(max(_1742, min(max(_1725, 0.0500000007450580596923828125f), _1740))));
                float _1765 = _1764 * _1759;
                float _1771 = _1764 * _1732;
                float _1776 = _1764 * _1763;
                _1781 = asuint(_1776);
                _1782 = asuint(_1765);
                _1783 = asuint(_1771);
            }
            else
            {
                _1781 = _1705;
                _1782 = _1702;
                _1783 = _1699;
            }
            float _1784 = _1086 * _1693;
            float _1789 = sqrt(_1784);
            float _1790 = asfloat(_1783);
            float _1791 = _1223 * _1790;
            float _1795 = asfloat(_1782);
            float4 _1813 = heap_tex3d(min(_ht_708__106_2784, NULL_SLOT)).SampleLevel(_69, float3(_532, _515, _1789), 0.0f);
            float _1815 = _1813.x;
            float _1816 = _1813.y;
            float _1817 = _1813.z;
            float4 _1832 = heap_tex3d(min(_ht_708__106_1280, NULL_SLOT)).SampleLevel(_69, float3(_532, _515, _1789), 0.0f);
            float _1834 = _1832.x;
            float _1835 = _1832.y;
            float _1836 = _1832.z;
            float _1837 = asfloat(_1781);
            float _1838 = mad(_1224, _1837, mad(_1222, _1795, _1791));
            float4 _1852 = heap_tex3d(min(_ht_708__106_2560, NULL_SLOT)).SampleLevel(_69, float3(_532, _515, _1789), 0.0f);
            float _1854 = _1852.x;
            float _1855 = _1852.y;
            float _1856 = _1852.z;
            float4 _1871 = heap_tex3d(min(_ht_708__106_2944, NULL_SLOT)).SampleLevel(_69, float3(_532, _515, _1789), 0.0f);
            float _1873 = _1871.x;
            float _1874 = _1871.y;
            float _1875 = _1871.z;
            float4 _1890 = heap_tex3d(min(_ht_708__106_2656, NULL_SLOT)).SampleLevel(_69, float3(_532, _515, _1789), 0.0f);
            float _1895 = (-0.0f) - _1838;
            float _1896 = mad(_1895, _1223, _1790);
            float _1897 = mad(_1895, _1222, _1795);
            float _1898 = mad(_1895, _1224, _1837);
            float _1900 = _1896 * _1896;
            float _1903 = 1.0f - _902;
            uint _1907 = min((_883 + 176u), 2147483584u) >> 2u;
            float4 _1918 = asfloat(uint4(_792, heap_raw(_884).Load<uint>((_1907 + 1u) * 4 + 0), heap_raw(_884).Load<uint>((_1907 + 2u) * 4 + 0), heap_raw(_884).Load<uint>((_1907 + 3u) * 4 + 0)));
            float _1920 = _1918.z;
            float _1921 = _1918.w;
            uint _1924 = min((_883 + 192u), 2147483584u) >> 2u;
            float2 _1931 = asfloat(heap_raw(_884).Load2(_1924 << 2u));
            float _1932 = _1931.x;
            uint _1936 = min((_883 + 224u), 2147483584u) >> 2u;
            float3 _1946 = asfloat(heap_raw(_884).Load3(_1936 << 2u));
            float _1947 = _1946.x;
            uint _1951 = (0.0f < _1838) ? 1065353216u : 0u;
            float _1952 = _1903 + sqrt(mad(_1898, _1898, mad(_1897, _1897, _1900)));
            float _1953 = clamp(_1952, 0.0f, 1.0f);
            uint _1954 = asuint(_1953);
            float _1962 = (((_1951 | _1954) & 2147483647u) == 0u) ? asfloat(_1951 & _1954) : max(asfloat(_1951), _1953);
            float _1963 = _1947 * _1693;
            float _1967 = clamp(_1963, 0.0f, 1.0f);
            float _1968 = _1920 - _1967;
            float _1969 = _1921 * _1968;
            float _1973 = _1969;
            float _1974 = _1815 * _1469;
            float _1979 = _1816 * _1469;
            float _1983 = _1817 * _1469;
            float _1987 = _1834 * _1581;
            float _1992 = _1835 * _1581;
            float _1996 = _1836 * _1581;
            bool _2000 = _1920 > _1967;
            float _2001 = _1973 + _1967;
            float _2003 = _1920 * _1967;
            float _2007 = _2003;
            float _2008 = 1.0f / (_2000 ? _2001 : _1973);
            float _2009 = _2007 * _2008;
            bool _2014 = !_2000;
            float _2015 = 1.00000095367431640625f - _1967;
            float _2017 = 1.0f - _1920;
            float _2018 = (-1.0f) + _1967;
            float _2019 = _2015 - _1973;
            float _2021 = _2017 * _2018;
            float _2026 = 1.0f / (_2014 ? _2019 : _2008);
            float _2029 = (_1987) + (_1974);
            float _2030 = (_1996) + (_1983);
            float _2031 = (_1992) + (_1979);
            float _2033 = _1918.y + (-1.0f);
            float _2036 = mad(_2029, _1962, _1890.x);
            float _2037 = mad(_2031, _1962, _1890.y);
            float _2038 = mad(_2030, _1962, _1890.z);
            float _2042 = 9.9999997473787516355514526367188e-05f * mad(_2033, clamp(_2014 ? mad(_2021, _2026, 1.0f) : (_2009), 0.0f, 1.0f), 1.0f);
            uint _2048 = min((_129 + 2592u), 2147483584u) >> 2u;
            float4 _2061 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_2048 << 2u)));
            float _2062 = _2061.x;
            float _2063 = _2061.y;
            float _2064 = _2061.z;
            float _2065 = _2061.w;
            uint _2069 = min((_129 + 1152u), 2147483584u) >> 2u;
            float2 _2076 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load2(_2069 << 2u)));
            float _2077 = _2076.x;
            float _2079 = _1931.y - _1932;
            float _2080 = _2062 * _2036;
            float _2084 = _2080;
            float _2085 = _2063 * _2037;
            float _2089 = _2085;
            float _2090 = _2064 * _2038;
            float _2094 = _2090;
            float _2095 = mad(_2079, clamp(mad(_1713, _1946.y, _1946.z), 0.0f, 1.0f), _1932);
            float _2096 = _2042 * _2095;
            float _2100 = _2096;
            float _2101 = _2100 * _1854;
            float _2105 = _2101;
            uint _2106 = asuint(_2105);
            float _2107 = _2100 * _1855;
            float _2110 = _2107;
            uint _2111 = asuint(_2110);
            float _2112 = _2100 * _1856;
            float _2115 = _2112;
            uint _2116 = asuint(_2115);
            float _2117 = _2100 * _1873;
            float _2120 = _2117;
            float _2122 = _2100 * _1874;
            float _2125 = _2122;
            float _2127 = _2100 * _1875;
            float _2130 = _2127;
            float _2132 = _2094 * _2100;
            float _2135 = _2132;
            float _2142 = (((_2106 | _2111) & 2147483647u) == 0u) ? asfloat(_2106 & _2111) : max(_2105, _2110);
            uint _2144 = asuint(_2142);
            float _2150 = (((_2144 | _2116) & 2147483647u) == 0u) ? asfloat(_2144 & _2116) : max(_2142, _2115);
            float _2152 = _2084 * _2100;
            float _2155 = _2152;
            float _2156 = _2089 * _2100;
            float _2159 = _2156;
            float _2160 = _2077 * _2150;
            uint _3420;
            uint _3421;
            uint _3422;
            uint _3423;
            uint _3424;
            uint _3425;
            uint _3426;
            uint _3427;
            uint _3428;
            uint _3429;
            uint _3430;
            uint _3431;
            uint _3432;
            uint _3433;
            uint _3434;
            if ((_1310 > _1723) ? (!(0.0f < _1723)) : true)
            {
                _3420 = asuint(_2125);
                _3421 = asuint(_2120);
                _3422 = asuint(_2130);
                _3423 = 0u;
                _3424 = 0u;
                _3425 = 0u;
                _3426 = 0u;
                _3427 = 0u;
                _3428 = 0u;
                _3429 = 0u;
                _3430 = asuint(_2150);
                _3431 = 0u;
                _3432 = 0u;
                _3433 = 0u;
                _3434 = 0u;
            }
            else
            {
                float _2173 = asfloat(heap_raw(_130).Load<uint>((min((_129 + 1008u), 2147483584u) >> 2u) * 4 + 0));
                float4 _2190 = heap_tex3d(min(_ht_708__106_832, NULL_SLOT)).SampleLevel(_70, float3(mad(_2173, _1695, 0.5f), mad(_2173, _1694, 0.5f), _1723), 0.0f);
                float _2192 = _2190.x;
                float _2193 = _2190.y;
                float _2194 = _2190.z;
                float _2195 = _2190.w;
                bool _2196 = 0.0f < _2193;
                bool _2197 = 0.0f < _2192;
                bool _2198 = 0.0f < _2194;
                bool _2199 = 0.0f < _2195;
                uint _3257;
                if (_2199 ? false : (_2198 ? false : (_2197 ? false : (!_2196))))
                {
                    _3257 = 0u;
                }
                else
                {
                    float _2204 = _726 + _1694;
                    float _2205 = _725 + _1695;
                    float _2206 = _727 + _1696;
                    float _2207 = _2204 * _2204;
                    uint _2213 = min((_129 + 2624u), 2147483584u) >> 2u;
                    float3 _2223 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load3(_2213 << 2u)));
                    float _2226 = _2223.z;
                    float _2227 = sqrt(mad(_2206, _2206, mad(_2205, _2205, _2207)));
                    float _2228 = 32.0f * _1723;
                    float _2230 = clamp(_2228, 0.0f, 1.0f);
                    float _2231 = _2230 * _2192;
                    float _2235 = _2231;
                    float _2236 = _2230 * _2193;
                    float _2239 = _2236;
                    float _2240 = _2230 * _2194;
                    float _2243 = _2240;
                    float _2244 = _2230 * _2195;
                    float _2247 = _2244;
                    float _2249 = clamp(mad(_2227, _2223.x, _2223.y), 0.0f, 1.0f);
                    bool _2250 = 0.0f < _2249;
                    uint _2330;
                    uint _2331;
                    if (!_2250)
                    {
                        _2330 = 0u;
                        _2331 = 0u;
                    }
                    else
                    {
                        float _2255 = _2243 + _2247;
                        float4 _2270 = heap_tex3d(min(_ht_708__106_768, NULL_SLOT)).SampleLevel(_71, float3(mad(_2226, _1695, _1242), mad(_2226, _1694, _1243), mad(_2226, _1696, _1244)), 0.0f);
                        float _2274 = _2235 + _2239;
                        float _2275 = _2274 + _2255;
                        float _2276 = 1.0f / _2275;
                        uint _2280 = min((_129 + 2608u), 2147483584u) >> 2u;
                        float4 _2293 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_2280 << 2u)));
                        float _2295 = _2293.y;
                        float _2298 = _2295 * _2239;
                        float _2305 = mad(_2293.z, _2243, mad(_2293.w, _2247, mad(_2293.x, _2235, _2298)));
                        float _2306 = _2305 * _2276;
                        float _2310 = _2306;
                        float _2311 = _2310 * _2249;
                        float _2315 = _2311;
                        float _2316 = (-0.5f) + _2270.x;
                        float _2318 = (-0.5f) + _2270.y;
                        float _2319 = _2316 * _2315;
                        float _2325 = _2318 * _2315;
                        _2330 = asuint(_2325);
                        _2331 = asuint(_2319);
                    }
                    bool _2335 = _2250 ? false : (_2199 || (_2198 || (_2197 || _2196)));
                    float _2338 = asfloat(_2335 ? 0u : _2331);
                    float _2339 = _2338 + _1696;
                    float _2341 = asfloat(_2335 ? 0u : _2330) + _1694;
                    float _2342 = _2338 + _1695;
                    uint _2346 = min((_129 + 1968u), 2147483584u) >> 2u;
                    float3 _2356 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load3(_2346 << 2u)));
                    uint _2363 = min((_129 + 1984u), 2147483584u) >> 2u;
                    float3 _2373 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load3(_2363 << 2u)));
                    float _2377 = _165.x;
                    float _2378 = _165.y;
                    float _2379 = _165.z;
                    uint _2395 = min(_ht_708__106_768, NULL_SLOT);
                    float4 _2399 = heap_tex3d(_2395).SampleLevel(_72, float3(mad(_2378, _2342, _2373.x), mad(_2378, _2341, _2373.y), mad(_2378, _2339, _2373.z)), 0.0f);
                    float4 _2403 = heap_tex3d(_2395).SampleLevel(_72, float3(mad(_2377, _2342, _2356.x), mad(_2377, _2341, _2356.y), mad(_2377, _2339, _2356.z)), 0.0f);
                    uint _2437;
                    uint _2438;
                    if (!(_2227 < abs(_1083)))
                    {
                        _2437 = 1056964608u;
                        _2438 = 1056964608u;
                    }
                    else
                    {
                        uint _2413 = min((_129 + 2000u), 2147483584u) >> 2u;
                        float3 _2423 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load3(_2413 << 2u)));
                        float4 _2431 = heap_tex3d(_2395).SampleLevel(_72, float3(mad(_2379, _2342, _2423.x), mad(_2379, _2341, _2423.y), mad(_2379, _2339, _2423.z)), 0.0f);
                        _2437 = asuint(_2431.x);
                        _2438 = asuint(_2431.y);
                    }
                    float _2439 = mad(_2403.x, 2.0f, -1.0f);
                    float _2440 = mad(_2399.x, 2.0f, -1.0f);
                    float _2442 = mad(asfloat(_2437), 2.0f, -1.0f);
                    float _2443 = mad(_2403.y, 2.0f, -1.0f);
                    float _2444 = mad(_2399.y, 2.0f, -1.0f);
                    float _2446 = mad(asfloat(_2438), 2.0f, -1.0f);
                    uint _2647;
                    if (!(0.0f < _2235))
                    {
                        _2647 = 0u;
                    }
                    else
                    {
                        uint _2452 = min((_129 + 2384u), 2147483584u) >> 2u;
                        float4 _2465 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_2452 << 2u)));
                        float _2468 = _2465.z;
                        uint _2473 = min((_129 + 2976u), 2147483584u) >> 2u;
                        float4 _2486 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_2473 << 2u)));
                        float _2487 = _2486.x;
                        float _2488 = _2486.y;
                        float _2489 = _2486.z;
                        float _2490 = _2486.w;
                        uint _2494 = min((_129 + 2992u), 2147483584u) >> 2u;
                        float4 _2507 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_2494 << 2u)));
                        uint _2515 = min((_129 + 3008u), 2147483584u) >> 2u;
                        float4 _2525 = asfloat(uint4(heap_raw(_130).Load<uint>(_2515 * 4 + 0), _792, heap_raw(_130).Load<uint>((_2515 + 2u) * 4 + 0), heap_raw(_130).Load<uint>((_2515 + 3u) * 4 + 0)));
                        float _2526 = _2525.x;
                        uint _2532 = min((_129 + 3024u), 2147483584u) >> 2u;
                        float4 _2545 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_2532 << 2u)));
                        float _2546 = _2545.x;
                        float _2547 = _2545.y;
                        float _2548 = _2545.z;
                        float _2549 = _2545.w;
                        uint _2553 = min((_129 + 3040u), 2147483584u) >> 2u;
                        float4 _2566 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_2553 << 2u)));
                        float _2571 = _2465.w - _2468;
                        float _2572 = _2547 * _2440;
                        float _2577 = _2507.y - _2488;
                        float _2579 = clamp(mad(_1723, _2525.w, _2525.z), 0.0f, 1.0f);
                        float _2580 = _2507.x - _2487;
                        float _2581 = _2546 * _2439;
                        float _2586 = mad(_2566.y, _2444, _2572);
                        float _2587 = _2548 * _2442;
                        float _2592 = mad(_2577, _2579, _2488);
                        float _2593 = _2507.z - _2489;
                        float _2596 = _2566.w - _2549;
                        float _2597 = _2586 * _2592;
                        float _2603 = _2507.w - _2490;
                        float _2607 = _2526 * _2235;
                        float _2612 = clamp(_2607, 0.0f, 1.0f);
                        float _2613 = mad(_2603, _2579, _2490);
                        float _2615 = _2613 * _2612;
                        float _2619 = _2615;
                        float _2620 = mad(_2596, _2235, _2549) + mad(mad(_2566.z, _2446, _2587), mad(_2593, _2579, _2489), mad(mad(_2566.x, _2443, _2581), mad(_2580, _2579, _2487), _2597));
                        float _2621 = _2619 * _2620;
                        float _2625 = _2621;
                        float _2630 = ((asuint(_2625) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _2625);
                        float _2631 = _2235 - _2630;
                        float _2635 = mad(_2571, clamp(mad(abs(_2631), _2465.y, _2465.x), 0.0f, 1.0f), _2468);
                        float _2636 = _2635 * _2630;
                        float _2640 = _2636;
                        _2647 = asuint(((asuint(_2640) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _2640));
                    }
                    uint _2851;
                    if (!(0.0f < _2239))
                    {
                        _2851 = _2647;
                    }
                    else
                    {
                        uint _2652 = min((_129 + 2384u), 2147483584u) >> 2u;
                        float4 _2665 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_2652 << 2u)));
                        float _2668 = _2665.z;
                        uint _2673 = min((_129 + 3088u), 2147483584u) >> 2u;
                        float4 _2686 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_2673 << 2u)));
                        float _2687 = _2686.x;
                        float _2688 = _2686.y;
                        float _2689 = _2686.z;
                        float _2690 = _2686.w;
                        uint _2694 = min((_129 + 3104u), 2147483584u) >> 2u;
                        float4 _2707 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_2694 << 2u)));
                        uint _2715 = min((_129 + 3120u), 2147483584u) >> 2u;
                        float4 _2725 = asfloat(uint4(heap_raw(_130).Load<uint>(_2715 * 4 + 0), _792, heap_raw(_130).Load<uint>((_2715 + 2u) * 4 + 0), heap_raw(_130).Load<uint>((_2715 + 3u) * 4 + 0)));
                        float _2726 = _2725.x;
                        uint _2732 = min((_129 + 3136u), 2147483584u) >> 2u;
                        float4 _2745 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_2732 << 2u)));
                        float _2746 = _2745.x;
                        float _2747 = _2745.y;
                        float _2748 = _2745.z;
                        float _2749 = _2745.w;
                        uint _2753 = min((_129 + 3152u), 2147483584u) >> 2u;
                        float4 _2766 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_2753 << 2u)));
                        float _2771 = _2665.w - _2668;
                        float _2772 = _2747 * _2440;
                        float _2777 = _2707.y - _2688;
                        float _2779 = clamp(mad(_1723, _2725.w, _2725.z), 0.0f, 1.0f);
                        float _2780 = _2707.x - _2687;
                        float _2781 = _2746 * _2439;
                        float _2786 = mad(_2766.y, _2444, _2772);
                        float _2787 = _2748 * _2442;
                        float _2792 = mad(_2777, _2779, _2688);
                        float _2793 = _2707.z - _2689;
                        float _2796 = _2766.w - _2749;
                        float _2797 = _2786 * _2792;
                        float _2803 = _2707.w - _2690;
                        float _2807 = _2726 * _2239;
                        float _2812 = clamp(_2807, 0.0f, 1.0f);
                        float _2813 = mad(_2803, _2779, _2690);
                        float _2815 = _2813 * _2812;
                        float _2819 = _2815;
                        float _2820 = mad(_2796, _2239, _2749) + mad(mad(_2766.z, _2446, _2787), mad(_2793, _2779, _2689), mad(mad(_2766.x, _2443, _2781), mad(_2780, _2779, _2687), _2797));
                        float _2821 = _2819 * _2820;
                        float _2825 = _2821;
                        float _2830 = ((asuint(_2825) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _2825);
                        float _2831 = _2239 - _2830;
                        float _2835 = mad(_2771, clamp(mad(abs(_2831), _2665.y, _2665.x), 0.0f, 1.0f), _2668);
                        float _2836 = _2835 * _2830;
                        float _2840 = _2836;
                        uint _2841 = asuint(_2840);
                        _2851 = asuint((((_2647 | _2841) & 2147483647u) == 0u) ? asfloat(_2647 & _2841) : max(asfloat(_2647), _2840));
                    }
                    uint _3053;
                    if (!(0.0f < _2243))
                    {
                        _3053 = _2851;
                    }
                    else
                    {
                        uint _2856 = min((_129 + 2384u), 2147483584u) >> 2u;
                        float4 _2869 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_2856 << 2u)));
                        float _2872 = _2869.z;
                        uint _2876 = min((_129 + 3200u), 2147483584u) >> 2u;
                        float4 _2889 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_2876 << 2u)));
                        float _2890 = _2889.x;
                        float _2891 = _2889.y;
                        float _2892 = _2889.z;
                        float _2893 = _2889.w;
                        uint _2897 = min((_129 + 3216u), 2147483584u) >> 2u;
                        float4 _2910 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_2897 << 2u)));
                        uint _2917 = min((_129 + 3232u), 2147483584u) >> 2u;
                        float4 _2927 = asfloat(uint4(heap_raw(_130).Load<uint>(_2917 * 4 + 0), _792, heap_raw(_130).Load<uint>((_2917 + 2u) * 4 + 0), heap_raw(_130).Load<uint>((_2917 + 3u) * 4 + 0)));
                        float _2928 = _2927.x;
                        uint _2934 = min((_129 + 3248u), 2147483584u) >> 2u;
                        float4 _2947 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_2934 << 2u)));
                        float _2948 = _2947.x;
                        float _2949 = _2947.y;
                        float _2950 = _2947.z;
                        float _2951 = _2947.w;
                        uint _2955 = min((_129 + 3264u), 2147483584u) >> 2u;
                        float4 _2968 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_2955 << 2u)));
                        float _2973 = _2869.w - _2872;
                        float _2974 = _2949 * _2440;
                        float _2979 = _2910.y - _2891;
                        float _2981 = clamp(mad(_1723, _2927.w, _2927.z), 0.0f, 1.0f);
                        float _2982 = _2910.x - _2890;
                        float _2983 = _2948 * _2439;
                        float _2988 = mad(_2968.y, _2444, _2974);
                        float _2989 = _2950 * _2442;
                        float _2994 = mad(_2979, _2981, _2891);
                        float _2995 = _2910.z - _2892;
                        float _2998 = _2968.w - _2951;
                        float _2999 = _2988 * _2994;
                        float _3005 = _2910.w - _2893;
                        float _3009 = _2928 * _2243;
                        float _3014 = clamp(_3009, 0.0f, 1.0f);
                        float _3015 = mad(_3005, _2981, _2893);
                        float _3017 = _3015 * _3014;
                        float _3021 = _3017;
                        float _3022 = mad(_2998, _2243, _2951) + mad(mad(_2968.z, _2446, _2989), mad(_2995, _2981, _2892), mad(mad(_2968.x, _2443, _2983), mad(_2982, _2981, _2890), _2999));
                        float _3023 = _3021 * _3022;
                        float _3027 = _3023;
                        float _3032 = ((asuint(_3027) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _3027);
                        float _3033 = _2243 - _3032;
                        float _3037 = mad(_2973, clamp(mad(abs(_3033), _2869.y, _2869.x), 0.0f, 1.0f), _2872);
                        float _3038 = _3037 * _3032;
                        float _3042 = _3038;
                        uint _3043 = asuint(_3042);
                        _3053 = asuint((((_2851 | _3043) & 2147483647u) == 0u) ? asfloat(_2851 & _3043) : max(asfloat(_2851), _3042));
                    }
                    uint _11747;
                    if (!(0.0f < _2247))
                    {
                        _11747 = _3053;
                    }
                    else
                    {
                        uint _3058 = min((_129 + 2384u), 2147483584u) >> 2u;
                        float4 _3071 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_3058 << 2u)));
                        float _3074 = _3071.z;
                        uint _3079 = min((_129 + 3312u), 2147483584u) >> 2u;
                        float4 _3092 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_3079 << 2u)));
                        float _3093 = _3092.x;
                        float _3094 = _3092.y;
                        float _3095 = _3092.z;
                        float _3096 = _3092.w;
                        uint _3100 = min((_129 + 3328u), 2147483584u) >> 2u;
                        float4 _3113 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_3100 << 2u)));
                        uint _3121 = min((_129 + 3344u), 2147483584u) >> 2u;
                        float4 _3131 = asfloat(uint4(heap_raw(_130).Load<uint>(_3121 * 4 + 0), _792, heap_raw(_130).Load<uint>((_3121 + 2u) * 4 + 0), heap_raw(_130).Load<uint>((_3121 + 3u) * 4 + 0)));
                        float _3132 = _3131.x;
                        uint _3138 = min((_129 + 3360u), 2147483584u) >> 2u;
                        float4 _3151 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_3138 << 2u)));
                        float _3152 = _3151.x;
                        float _3153 = _3151.y;
                        float _3154 = _3151.z;
                        float _3155 = _3151.w;
                        uint _3159 = min((_129 + 3376u), 2147483584u) >> 2u;
                        float4 _3172 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_3159 << 2u)));
                        float _3177 = _3071.w - _3074;
                        float _3178 = _3153 * _2440;
                        float _3183 = _3113.y - _3094;
                        float _3185 = clamp(mad(_1723, _3131.w, _3131.z), 0.0f, 1.0f);
                        float _3186 = _3113.x - _3093;
                        float _3187 = _3152 * _2439;
                        float _3192 = mad(_3172.y, _2444, _3178);
                        float _3193 = _3154 * _2442;
                        float _3198 = mad(_3183, _3185, _3094);
                        float _3199 = _3113.z - _3095;
                        float _3203 = _3192 * _3198;
                        float _3208 = _3113.w - _3096;
                        float _3209 = _3172.w - _3155;
                        float _3211 = _3132 * _2247;
                        float _3216 = clamp(_3211, 0.0f, 1.0f);
                        float _3218 = mad(_3208, _3185, _3096);
                        float _3221 = _3218 * _3216;
                        float _3225 = _3221;
                        float _3226 = mad(_3209, _2247, _3155) + mad(mad(_3172.z, _2446, _3193), mad(_3199, _3185, _3095), mad(mad(_3172.x, _2443, _3187), mad(_3186, _3185, _3093), _3203));
                        float _3227 = _3225 * _3226;
                        float _3231 = _3227;
                        float _3236 = ((asuint(_3231) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _3231);
                        float _3237 = _2247 - _3236;
                        float _3241 = mad(_3177, clamp(mad(abs(_3237), _3071.y, _3071.x), 0.0f, 1.0f), _3074);
                        float _3242 = _3241 * _3236;
                        float _3246 = _3242;
                        uint _3247 = asuint(_3246);
                        _11747 = asuint((((_3053 | _3247) & 2147483647u) == 0u) ? asfloat(_3053 & _3247) : max(asfloat(_3053), _3246));
                    }
                    _3257 = _11747;
                }
                float _3259 = clamp(asfloat(_3257), 0.0f, 1.0f);
                uint _3264 = min((_129 + 656u), 2147483584u) >> 2u;
                float3 _3274 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load3(_3264 << 2u)));
                float _3275 = _3274.x;
                float _3276 = _3274.y;
                float _3277 = _3274.z;
                uint _3281 = min((_129 + 848u), 2147483584u) >> 2u;
                float3 _3291 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load3(_3281 << 2u)));
                float _3292 = _3291.x;
                float _3293 = _3291.y;
                float _3294 = _3291.z;
                uint _3298 = min((_129 + 944u), 2147483584u) >> 2u;
                float3 _3308 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load3(_3298 << 2u)));
                float _3309 = _3308.x;
                float _3310 = _3308.y;
                float _3311 = _3308.z;
                uint _3315 = min((_129 + 1952u), 2147483584u) >> 2u;
                float3 _3325 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load3(_3315 << 2u)));
                float _3329 = _3292 * _3259;
                float _3333 = _3329;
                uint _3334 = asuint(_3333);
                float _3335 = _3293 * _3259;
                float _3338 = _3335;
                uint _3339 = asuint(_3338);
                float _3340 = _3294 * _3259;
                float _3343 = _3340;
                uint _3344 = asuint(_3343);
                float _3357 = (((_3334 | _3339) & 2147483647u) == 0u) ? asfloat(_3334 & _3339) : max(_3333, _3338);
                uint _3359 = asuint(_3357);
                float _3365 = (((_3359 | _3344) & 2147483647u) == 0u) ? asfloat(_3359 & _3344) : max(_3357, _3343);
                float _3366 = _3310 * _3365;
                float _3370 = _3366;
                float _3371 = _3309 * _3365;
                float _3374 = _3371;
                float _3375 = _3311 * _3365;
                float _3378 = _3375;
                float _3379 = _3275 * _3365;
                float _3384 = _3276 * _3365;
                float _3389 = _3370 * _3370;
                float _3390 = _3277 * _3365;
                float _3395 = _3365 + _2150;
                float _3399 = sqrt(mad(_3378, _3378, mad(_3374, _3374, _3389)));
                float _3401 = (-0.0f) - _3325.x;
                float _3402 = _3399 * _3401;
                float _3408 = (-0.0f) - _3325.y;
                float _3409 = _3399 * _3408;
                float _3414 = (-0.0f) - _3325.z;
                float _3415 = _3399 * _3414;
                _3420 = asuint(mad(_3310, _3259, _2125));
                _3421 = asuint(mad(_3309, _3259, _2120));
                _3422 = asuint(mad(_3311, _3259, _2130));
                _3423 = asuint(_3415);
                _3424 = asuint(_3399);
                _3425 = asuint(_3409);
                _3426 = asuint(_3402);
                _3427 = _3344;
                _3428 = _3339;
                _3429 = _3334;
                _3430 = asuint(_3395);
                _3431 = asuint(_3390);
                _3432 = asuint(_3379);
                _3433 = asuint(_3384);
                _3434 = asuint(_3259);
            }
            uint _3435 = 1756u + _288;
            uint _3765;
            uint _3766;
            uint _3767;
            uint _3768;
            uint _3769;
            uint _3770;
            uint _3771;
            uint _3772;
            uint _3773;
            uint _3774;
            uint _3775;
            uint _3776;
            uint _3777;
            if (asfloat(heap_raw(_278).Load<uint>((min(((_3435 < _288) ? 1756u : _3435), 2147483584u) >> 2u) * 4 + 0)) > _1696)
            {
                float4 _3452 = asfloat(uint4(_792, _792, _792, heap_raw(_130).Load<uint>(((min((_129 + 1968u), 2147483584u) >> 2u) + 3u) * 4 + 0)));
                float _3453 = _3452.w;
                uint _3456 = min((_129 + 2624u), 2147483584u) >> 2u;
                float2 _3463 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load2(_3456 << 2u)));
                float _3467 = clamp(mad(_1693, _3463.x, _3463.y), 0.0f, 1.0f);
                float _3468 = _3453 * _3467;
                float _3472 = _3468;
                uint _3534;
                uint _3535;
                if (0.0f < _3472)
                {
                    uint _3477 = min((_129 + 2032u), 2147483584u) >> 2u;
                    float3 _3487 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load3(_3477 << 2u)));
                    float3 _3499 = asfloat(uint3(_792, _792, heap_raw(_130).Load<uint>(((min((_129 + 2640u), 2147483584u) >> 2u) + 2u) * 4 + 0)));
                    float _3500 = _3499.z;
                    float4 _3517 = heap_tex3d(min(_ht_708__106_768, NULL_SLOT)).SampleLevel(_71, float3(mad(_3500, _1695, _3487.x), mad(_3500, _1694, _3487.y), mad(_3500, _1696, _3487.z)), 0.0f);
                    float _3521 = (-0.5f) + _3517.x;
                    float _3522 = (-0.5f) + _3517.y;
                    float _3523 = _3521 * _3472;
                    float _3529 = _3522 * _3472;
                    _3534 = asuint(_3523);
                    _3535 = asuint(_3529);
                }
                else
                {
                    _3534 = 0u;
                    _3535 = 0u;
                }
                float _3536 = asfloat(_3534);
                float _3537 = _3536 + _1695;
                float _3539 = asfloat(_3535) + _1694;
                float _3540 = _3536 + _1696;
                uint _3544 = min((_129 + 528u), 2147483584u) >> 2u;
                float2 _3551 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load2(_3544 << 2u)));
                uint _3557 = min((_129 + 544u), 2147483584u) >> 2u;
                float2 _3564 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load2(_3557 << 2u)));
                uint _3584 = 56u + _208;
                float _3592 = 1.0f - _3564.y;
                float _3594 = 1.0000000116860974230803549289703e-07f + asfloat(uint4(_792, _792, _792, heap_raw(_130).Load<uint>(((min((_129 + 2672u), 2147483584u) >> 2u) + 3u) * 4 + 0))).w;
                float _3596 = (-0.0f) - _3551.y;
                float _3598 = 1.0f / _3594;
                float4 _3613 = heap_tex2d(min(_ht_708__106_800, NULL_SLOT)).SampleLevel(_73, float2(mad(_3551.x, _3537, _3564.x), mad(_3539, _3596, _3592)), 0.0f);
                float _3616 = _3613.y;
                float _3617 = _3613.z;
                float _3620 = _3616 - asfloat(heap_raw(_130).Load<uint>((min((_129 + 2864u), 2147483584u) >> 2u) * 4 + 0));
                float _3621 = _3613.x - _3540;
                float _3623 = _3621 * _3598;
                float _3628 = clamp(_3623, 0.0f, 1.0f);
                uint _3631 = (_1696 < _3620) ? 0u : 1065353216u;
                float _3633 = _3628 * _3617;
                float _3637 = _3633;
                uint _3638 = (asfloat(heap_raw(_197).Load<uint>((min(((_3584 < _208) ? 56u : _3584), 2147483584u) >> 2u) * 4 + 0)) < _1663) ? (((_3540 < _3616) && (0.0f < _3616)) ? 1065353216u : 0u) : _1650;
                uint _11733;
                uint _11734;
                uint _11735;
                uint _11736;
                uint _11737;
                uint _11738;
                uint _11739;
                uint _11740;
                uint _11741;
                uint _11742;
                uint _11743;
                uint _11744;
                uint _11745;
                uint _11746;
                if (0.0f < _3637)
                {
                    uint _3643 = min((_129 + 624u), 2147483584u) >> 2u;
                    float3 _3653 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load3(_3643 << 2u)));
                    uint _3660 = min((_129 + 720u), 2147483584u) >> 2u;
                    float2 _3667 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load2(_3660 << 2u)));
                    float _3668 = _3667.x;
                    float _3669 = _3667.y;
                    uint _3673 = min((_129 + 816u), 2147483584u) >> 2u;
                    float3 _3683 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load3(_3673 << 2u)));
                    float _3684 = _3683.x;
                    float _3685 = _3683.y;
                    float _3686 = _3683.z;
                    uint _3690 = min((_129 + 912u), 2147483584u) >> 2u;
                    float3 _3700 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load3(_3690 << 2u)));
                    float _3704 = _3684 * _3637;
                    float _3708 = _3704;
                    uint _3709 = asuint(_3708);
                    float _3710 = _3685 * _3637;
                    float _3713 = _3710;
                    uint _3714 = asuint(_3713);
                    float _3715 = _3686 * _3637;
                    float _3718 = _3715;
                    uint _3719 = asuint(_3718);
                    float _3735 = (((_3709 | _3714) & 2147483647u) == 0u) ? asfloat(_3709 & _3714) : max(_3708, _3713);
                    uint _3737 = asuint(_3735);
                    float _3743 = (((_3737 | _3719) & 2147483647u) == 0u) ? asfloat(_3737 & _3719) : max(_3735, _3718);
                    float _3754 = _3668 * _3743;
                    float _3760 = _3669 * _3743;
                    _11733 = _3638;
                    _11734 = asuint(mad(_3700.y, _3637, asfloat(_3420)));
                    _11735 = asuint(mad(_3700.x, _3637, asfloat(_3421)));
                    _11736 = asuint(mad(_3700.z, _3637, asfloat(_3422)));
                    _11737 = _3719;
                    _11738 = _3631;
                    _11739 = _3714;
                    _11740 = _3709;
                    _11741 = asuint(_3743);
                    _11742 = asuint(mad(_3653.z, _3743, asfloat(_3431)));
                    _11743 = asuint(mad(_3653.x, _3743, asfloat(_3432)));
                    _11744 = asuint(mad(_3653.y, _3743, asfloat(_3433)));
                    _11745 = asuint(_3760);
                    _11746 = asuint(_3754);
                }
                else
                {
                    _11733 = _3638;
                    _11734 = _3420;
                    _11735 = _3421;
                    _11736 = _3422;
                    _11737 = 0u;
                    _11738 = _3631;
                    _11739 = 0u;
                    _11740 = 0u;
                    _11741 = 0u;
                    _11742 = _3431;
                    _11743 = _3432;
                    _11744 = _3433;
                    _11745 = 0u;
                    _11746 = 0u;
                }
                _1651 = _11733;
                _3765 = _11734;
                _3766 = _11735;
                _3767 = _11736;
                _3768 = _11737;
                _3769 = _11738;
                _3770 = _11739;
                _3771 = _11740;
                _3772 = _11741;
                _3773 = _11742;
                _3774 = _11743;
                _3775 = _11744;
                _3776 = _11745;
                _3777 = _11746;
            }
            else
            {
                _1651 = _1650;
                _3765 = _3420;
                _3766 = _3421;
                _3767 = _3422;
                _3768 = 0u;
                _3769 = 1065353216u;
                _3770 = 0u;
                _3771 = 0u;
                _3772 = 0u;
                _3773 = _3431;
                _3774 = _3432;
                _3775 = _3433;
                _3776 = 0u;
                _3777 = 0u;
            }
            float _3778 = asfloat(_3772);
            float _3780 = _3778 + asfloat(_3430);
            uint _3781 = asuint(_3780);
            float _3782 = _1693 - _1432;
            float _3783 = _726 + _1694;
            float _3784 = _725 + _1695;
            float _3785 = _3782 * _1582;
            float _3791 = _727 + _1696;
            uint _3793 = asuint(mad(_2076.y, _3778, _2160));
            uint _3797 = min((_129 + 496u), 2147483584u) >> 2u;
            float4 _3810 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_3797 << 2u)));
            float _3815 = _3810.w;
            uint _3818 = min((_129 + 512u), 2147483584u) >> 2u;
            float4 _3831 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_3818 << 2u)));
            float _3832 = _3831.x;
            float _3833 = _3831.y;
            float _3834 = _3831.z;
            float _3835 = _3831.w;
            float _3836 = _3835 * _3778;
            uint _3841 = asuint(_3836);
            float _3842 = 32.0f * clamp(_3785, 0.0f, 1.0f);
            uint _3843 = uint(_3842);
            uint _3846 = (_3843 << 2u) + (_3843 << 1u);
            uint _3858 = min(_ht_708__106_1856, NULL_SLOT);
            uint _3865 = WaveActiveBitOr(heap_uint_tex3d(_3858).Load(int4(uint3(_1105, _1106, 5u + _3846), 0u)).x);
            uint _4836;
            uint _4837;
            uint _4838;
            uint _4839;
            uint _4840;
            uint _4841;
            uint _4842;
            uint _4843;
            uint _4844;
            uint _4845;
            uint _4846;
            uint _4847;
            uint _4848;
            uint _4849;
            uint _4850;
            uint _4851;
            uint _4852;
            uint _4853;
            uint _4854;
            uint _4855;
            uint _4856;
            uint _4857;
            [branch] if (_3865 == 0u)
            {
                _4836 = _3765;
                _4837 = _3766;
                _4838 = _3767;
                _4839 = _2116;
                _4840 = _2111;
                _4841 = _2106;
                _4842 = _3427;
                _4843 = _3428;
                _4844 = _3429;
                _4845 = _3768;
                _4846 = _3770;
                _4847 = _3771;
                _4848 = _3793;
                _4849 = _3773;
                _4850 = _3774;
                _4851 = _3775;
                _4852 = _3776;
                _4853 = _3777;
                _4854 = _3841;
                _4855 = 0u;
                _4856 = _3781;
                _4857 = _3781;
            }
            else
            {
                uint _3867 = firstbithigh(_3865);
                uint _3871 = firstbitlow(_3865);
                uint _3872 = 31u - ((_3867 == 4294967295u) ? 4294967295u : (31u - _3867));
                uint _11711;
                uint _11712;
                uint _11713;
                uint _11714;
                uint _11715;
                uint _11716;
                uint _11717;
                uint _11718;
                uint _11719;
                uint _11720;
                uint _11721;
                uint _11722;
                uint _11723;
                uint _11724;
                uint _11725;
                uint _11726;
                uint _11727;
                uint _11728;
                uint _11729;
                uint _11730;
                uint _11731;
                uint _11732;

                    uint _3877;
                    uint _3879;
                    uint _3881;
                    uint _3883;
                    uint _3885;
                    uint _3887;
                    uint _3889;
                    uint _3891;
                    uint _3893;
                    uint _3895;
                    uint _3897;
                    uint _3899;
                    uint _3901;
                    uint _3903;
                    uint _3905;
                    uint _3907;
                    uint _3909;
                    uint _3911;
                    uint _3913;
                    uint _3915;
                    uint _3917;
                    uint _3919;
                    uint _3921;
                    bool _11538;
                    uint _11600;
                    uint _11602;
                    uint _11604;
                    uint _11606;
                    uint _11608;
                    uint _11610;
                    uint _11612;
                    uint _11614;
                    uint _11616;
                    uint _11618;
                    uint _11620;
                    uint _11622;
                    uint _11624;
                    uint _11626;
                    uint _11628;
                    uint _11630;
                    uint _11632;
                    uint _11634;
                    uint _11636;
                    uint _11638;
                    uint _11640;
                    uint _11642;
                    uint _3874 = 0u;
                    uint _3876 = _3871;
                    uint _3878 = _3765;
                    uint _3880 = _3766;
                    uint _3882 = _3767;
                    uint _3884 = _2116;
                    uint _3886 = _2111;
                    uint _3888 = _2106;
                    uint _3890 = _3427;
                    uint _3892 = _3428;
                    uint _3894 = _3429;
                    uint _3896 = _3768;
                    uint _3898 = _3770;
                    uint _3900 = _3771;
                    uint _3902 = _3793;
                    uint _3904 = _3773;
                    uint _3906 = _3774;
                    uint _3908 = _3775;
                    uint _3910 = _3776;
                    uint _3912 = _3777;
                    uint _3914 = _3841;
                    uint _3916 = 0u;
                    uint _3918 = _3781;
                    uint _3920 = _3781;
                    uint _3926;
                    bool _3927;
                    [loop] for (;;)
                    {
                        _3926 = WaveActiveBitOr(heap_uint_tex3d(_3858).Load(int4(uint3(_1105, _1106, _3876 + _3846), 0u)).x);
                        _3927 = _3926 == 0u;
                        if (_3927)
                        {
                            _3879 = _3878;
                            _3881 = _3880;
                            _3883 = _3882;
                            _3885 = _3884;
                            _3887 = _3886;
                            _3889 = _3888;
                            _3891 = _3890;
                            _3893 = _3892;
                            _3895 = _3894;
                            _3897 = _3896;
                            _3899 = _3898;
                            _3901 = _3900;
                            _3903 = _3902;
                            _3905 = _3904;
                            _3907 = _3906;
                            _3909 = _3908;
                            _3911 = _3910;
                            _3913 = _3912;
                            _3915 = _3914;
                            _3917 = _3916;
                            _3919 = _3918;
                            _3921 = _3920;
                        }
                        else
                        {
                            uint _3931;
                            uint _3933;
                            uint _3935;
                            uint _3937;
                            uint _3951;
                            uint _3953;
                            uint _3955;
                            uint _3957;
                            uint _3961;
                            uint _3963;
                            uint _3965;
                            uint _3967;
                            uint _3969;
                            uint _3971;
                            uint _3973;
                            uint _3975;
                            uint _3939;
                            uint _3941;
                            uint _3943;
                            uint _3945;
                            uint _3947;
                            uint _3949;
                            uint _3959;
                            bool _11537;
                            bool _11750;
                            uint _3928 = 0u;
                            uint _3930 = _3926;
                            uint _3932 = _3878;
                            uint _3934 = _3880;
                            uint _3936 = _3882;
                            uint _3938 = _3884;
                            uint _3940 = _3886;
                            uint _3942 = _3888;
                            uint _3944 = _3890;
                            uint _3946 = _3892;
                            uint _3948 = _3894;
                            uint _3950 = _3896;
                            uint _3952 = _3898;
                            uint _3954 = _3900;
                            uint _3956 = _3902;
                            uint _3958 = _3904;
                            uint _3960 = _3906;
                            uint _3962 = _3908;
                            uint _3964 = _3910;
                            uint _3966 = _3912;
                            uint _3968 = _3914;
                            uint _3970 = _3916;
                            uint _3972 = _3918;
                            uint _3974 = _3920;
                            uint _3981;
                            uint _3988;
                            float _4003;
                            float _4004;
                            float _4005;
                            float _4008;
                            float _4009;
                            float _4010;
                            uint _4043;
                            uint _4052;
                            uint _4061;
                            uint _4070;
                            uint _4079;
                            float _4110;
                            float _4142;
                            float _4174;
                            bool _4235;
                            float _4254;
                            uint _4255;
                            float _4263;
                            uint _4264;
                            float _4271;
                            uint _4272;
                            for (;;)
                            {
                                uint _3977 = firstbitlow(_3930);
                                uint _3978 = _3977 + (_3876 << 5u);
                                uint _3980 = _3978 << 1u;
                                _3981 = _3978 * 9u;
                                uint _3986 = (_3981 + 2u) << 4u;
                                uint _3987 = (_3981 + 7u) << 4u;
                                _3988 = 1u << (_3977 & 31u);
                                uint _3998 = min(_ht_708__106_160, NULL_SLOT);
                                float4 _4002 = heap_float_buffer(_3998).Load(min(_3980, 134217727u));
                                _4003 = _4002.x;
                                _4004 = _4002.y;
                                _4005 = _4002.z;
                                float4 _4007 = heap_float_buffer(_3998).Load(min((_3980 | 1u), 134217727u));
                                _4008 = _4007.x;
                                _4009 = _4007.y;
                                _4010 = _4007.z;
                                _4043 = asuint(asfloat(heap_raw(_1047).Load<uint>((min((_1046 + ((_3986 + 12u) & 4294967292u)), 2147483584u) >> 2u) * 4 + 0)));
                                _4052 = asuint(asfloat(heap_raw(_1047).Load<uint>((min((_1046 + ((_3986 + 16u) & 4294967292u)), 2147483584u) >> 2u) * 4 + 0)));
                                _4061 = asuint(asfloat(heap_raw(_1047).Load<uint>((min((_1046 + ((_3986 + 20u) & 4294967292u)), 2147483584u) >> 2u) * 4 + 0)));
                                _4070 = asuint(asfloat(heap_raw(_1047).Load<uint>((min((_1046 + ((_3986 + 24u) & 4294967292u)), 2147483584u) >> 2u) * 4 + 0)));
                                _4079 = asuint(asfloat(heap_raw(_1047).Load<uint>((min((_1046 + ((_3986 + 28u) & 4294967292u)), 2147483584u) >> 2u) * 4 + 0)));
                                float _4086 = asfloat(heap_raw(_1047).Load<uint>((min((_1046 + (_3987 & 4294967292u)), 2147483584u) >> 2u) * 4 + 0));
                                float _4094 = asfloat(heap_raw(_1047).Load<uint>((min((_1046 + ((_3987 + 4u) & 4294967292u)), 2147483584u) >> 2u) * 4 + 0));
                                float _4102 = asfloat(heap_raw(_1047).Load<uint>((min((_1046 + ((_3987 + 8u) & 4294967292u)), 2147483584u) >> 2u) * 4 + 0));
                                _4110 = asfloat(heap_raw(_1047).Load<uint>((min((_1046 + ((_3987 + 12u) & 4294967292u)), 2147483584u) >> 2u) * 4 + 0));
                                _4142 = asfloat(heap_raw(_1047).Load<uint>((min((_1046 + ((_3987 + 28u) & 4294967292u)), 2147483584u) >> 2u) * 4 + 0));
                                _4174 = asfloat(heap_raw(_1047).Load<uint>((min((_1046 + ((_3987 + 44u) & 4294967292u)), 2147483584u) >> 2u) * 4 + 0));
                                float _4198 = asfloat(heap_raw(_1047).Load<uint>((min((_1046 + ((_3987 + 56u) & 4294967292u)), 2147483584u) >> 2u) * 4 + 0));
                                float _4209 = _3784 - asfloat(heap_raw(_1047).Load<uint>((min((_1046 + (_3986 & 4294967292u)), 2147483584u) >> 2u) * 4 + 0));
                                float _4210 = _3783 - asfloat(heap_raw(_1047).Load<uint>((min((_1046 + ((_3986 + 4u) & 4294967292u)), 2147483584u) >> 2u) * 4 + 0));
                                float _4211 = _3791 - asfloat(heap_raw(_1047).Load<uint>((min((_1046 + ((_3986 + 8u) & 4294967292u)), 2147483584u) >> 2u) * 4 + 0));
                                float _4215 = _4102 * _4209;
                                float _4220 = _4094 * _4209;
                                float _4224 = _4086 * _4209;
                                _4235 = ((_4079 >> 2u) & 1u) != 1u;
                                float _4236 = asfloat(((_4198 < 0.0f) || (_4198 > 0.0f)) ? asuint(_4198) : 953267991u);
                                float _4237 = _4236 + _4236;
                                float _4238 = mad(asfloat(heap_raw(_1047).Load<uint>((min((_1046 + ((_3987 + 40u) & 4294967292u)), 2147483584u) >> 2u) * 4 + 0)), _4211, mad(asfloat(heap_raw(_1047).Load<uint>((min((_1046 + ((_3987 + 24u) & 4294967292u)), 2147483584u) >> 2u) * 4 + 0)), _4210, _4215));
                                float _4239 = mad(asfloat(heap_raw(_1047).Load<uint>((min((_1046 + ((_3987 + 36u) & 4294967292u)), 2147483584u) >> 2u) * 4 + 0)), _4211, mad(asfloat(heap_raw(_1047).Load<uint>((min((_1046 + ((_3987 + 20u) & 4294967292u)), 2147483584u) >> 2u) * 4 + 0)), _4210, _4220));
                                float _4240 = mad(asfloat(heap_raw(_1047).Load<uint>((min((_1046 + ((_3987 + 32u) & 4294967292u)), 2147483584u) >> 2u) * 4 + 0)), _4211, mad(asfloat(heap_raw(_1047).Load<uint>((min((_1046 + ((_3987 + 16u) & 4294967292u)), 2147483584u) >> 2u) * 4 + 0)), _4210, _4224));
                                float _4241 = 1.0f / _4237;
                                float _4243 = 4.0f * _4239;
                                float _4244 = (-0.0f) - _4198;
                                float _4245 = mad(_4244, _4239, mad(asfloat(heap_raw(_1047).Load<uint>((min((_1046 + ((_3987 + 52u) & 4294967292u)), 2147483584u) >> 2u) * 4 + 0)), _4238, 1.0f));
                                float _4246 = _4245 * _4245;
                                float _4249 = sqrt(mad(_4236, _4243, _4246)) - _4245;
                                float _4250 = _4249 * _4241;
                                _4254 = _4250;
                                _4255 = asuint(_4254);
                                float _4258 = 1.0f / mad(_4254, _4198, 1.0f);
                                float _4259 = _4238 * _4258;
                                _4263 = _4259;
                                _4264 = asuint(_4263);
                                float _4266 = 1.0f / mad(asfloat(heap_raw(_1047).Load<uint>((min((_1046 + ((_3987 + 48u) & 4294967292u)), 2147483584u) >> 2u) * 4 + 0)), _4263, mad(_4254, asfloat(heap_raw(_1047).Load<uint>((min((_1046 + ((_3987 + 60u) & 4294967292u)), 2147483584u) >> 2u) * 4 + 0)), 1.0f));
                                float _4267 = _4240 * _4266;
                                _4271 = _4267;
                                _4272 = asuint(_4271);
                                uint _4281;
                                uint _4282;
                                uint _4283;
                                if (_4235)
                                {
                                    float _4276 = _4254 * _4254;
                                    uint _4280 = asuint(sqrt(mad(_4271, _4271, mad(_4263, _4263, _4276))));
                                    _4281 = _4280;
                                    _4282 = _4280;
                                    _4283 = _4280;
                                }
                                else
                                {
                                    _4281 = 2147483647u & _4264;
                                    _4282 = 2147483647u & _4255;
                                    _4283 = 2147483647u & _4272;
                                }
                                _3931 = _3988 ^ _3930;
                                float _4285 = (-0.0f) - asfloat(_4283);
                                float _4289 = (-0.0f) - asfloat(_4282);
                                float _4294 = (-0.0f) - asfloat(_4281);
                                float2 _4299 = spvUnpackHalf2x16((_4043 >> 16u) & 65535u);
                                float _4300 = _4299.x;
                                float _4301 = log2(clamp(mad(_4110, _4285, _4110), 0.0f, 1.0f));
                                float2 _4305 = spvUnpackHalf2x16(_4043 & 65535u);
                                float _4306 = _4305.x;
                                float _4309 = log2(clamp(mad(_4142, _4289, _4142), 0.0f, 1.0f));
                                float2 _4312 = spvUnpackHalf2x16((_4079 >> 16u) & 65535u);
                                float _4313 = _4312.x;
                                float _4323 = log2(clamp(mad(_4174, _4294, _4174), 0.0f, 1.0f));
                                float _4324 = _4300 * _4301;
                                float _4329 = _4306 * _4309;
                                float _4336 = _4313 * _4323;
                                float _4342 = clamp(exp2(_4329), 0.0f, 1.0f);
                                float2 _4344 = spvUnpackHalf2x16(_4061 & 65535u);
                                float _4345 = _4344.x;
                                float _4346 = 0.0039215688593685626983642578125f * clamp(exp2(_4324), 0.0f, 1.0f);
                                float _4349 = clamp(exp2(_4336), 0.0f, 1.0f);
                                float2 _4351 = spvUnpackHalf2x16((_4061 >> 16u) & 65535u);
                                float _4352 = _4351.x;
                                float _4354 = float(asuint(asfloat(heap_raw(_1047).Load<uint>((min((_1046 + ((((_3981 + 6u) << 4u) | 12u) & 4294967292u)), 2147483584u) >> 2u) * 4 + 0))) & 255u);
                                float _4356 = _4346 * _4342;
                                float _4360 = _4356;
                                float _4363 = _4360 * _4349;
                                float _4367 = _4363;
                                float _4369 = _4354 * _4367;
                                float _4373 = _4369;
                                uint _4375 = (_3981 + 4u) << 4u;
                                uint _4487;
                                if ((10000.0f <= _4352) || (0.0f == _4345))
                                {
                                    _4487 = asuint(_4373);
                                }
                                else
                                {
                                    uint _4384 = asuint(asfloat(heap_raw(_1047).Load<uint>((min((_1046 + (_4375 & 4294967292u)), 2147483584u) >> 2u) * 4 + 0)));
                                    uint _4393 = asuint(asfloat(heap_raw(_1047).Load<uint>((min((_1046 + ((_4375 + 4u) & 4294967292u)), 2147483584u) >> 2u) * 4 + 0)));
                                    uint _4402 = asuint(asfloat(heap_raw(_1047).Load<uint>((min((_1046 + ((_4375 + 12u) & 4294967292u)), 2147483584u) >> 2u) * 4 + 0)));
                                    float _4444 = (-1.0f) + _4373;
                                    float _4446 = clamp(mad(heap_tex3d(min(_ht_708__106_1376, NULL_SLOT)).SampleLevel(_72, float3(mad(spvUnpackHalf2x16((_4384 >> 16u) & 65535u).x, _4271, spvUnpackHalf2x16(_4384 & 65535u).x), mad(spvUnpackHalf2x16((_4402 >> 16u) & 65535u).x, _4254, spvUnpackHalf2x16((_4393 >> 16u) & 65535u).x), mad(spvUnpackHalf2x16(_4402 & 65535u).x, _4263, spvUnpackHalf2x16(_4393 & 65535u).x)), 0.0f).x, _4352, _4345), 0.0f, 1.0f);
                                    float _4447 = 1.0f / _4446;
                                    uint _4448 = asuint(_4447);
                                    float _4449 = _4444 + _4446;
                                    uint _4453 = (_4448 >> 23u) & 255u;
                                    bool _4458 = _4453 == 255u;
                                    bool _4459 = (_4448 & 8388607u) == 0u;
                                    uint _4465 = _4458 ? 9u : ((_4453 == 0u) ? (_4459 ? 6u : 7u) : 8u);
                                    float _4479 = asfloat((((516u >> (((!_4459) && _4458) ? uint((_4448 & 4194304u) != 0u) : (((_4448 >> 31u) != 0u) ? (11u - _4465) : _4465))) & 1u) != 0u) ? (2147483647u & _4448) : _4448);
                                    float _4480 = _4479 * _4449;
                                    _4487 = asuint(clamp(_4480, 0.0f, 1.0f));
                                }
                                float _4491 = asfloat(_4487);
                                float _4492 = _4003 * _4491;
                                float _4496 = _4492;
                                uint _4497 = asuint(_4496);
                                float _4499 = _4004 * _4491;
                                float _4502 = _4499;
                                uint _4503 = asuint(_4502);
                                float _4504 = _4005 * _4491;
                                float _4507 = _4504;
                                uint _4508 = asuint(_4507);
                                float _4509 = _4008 * _4491;
                                float _4512 = _4509;
                                float _4514 = _4009 * _4491;
                                float _4517 = _4514;
                                float _4519 = _4010 * _4491;
                                float _4522 = _4519;
                                float _4530 = (((_4497 | _4503) & 2147483647u) == 0u) ? asfloat(_4497 & _4503) : max(_4496, _4502);
                                uint _4532 = asuint(_4530);
                                float _4538 = (((_4532 | _4508) & 2147483647u) == 0u) ? asfloat(_4532 & _4508) : max(_4530, _4507);
                                float2 _4541 = spvUnpackHalf2x16(_4052 & 65535u);
                                float _4542 = _4541.x;
                                uint _4558 = asuint(asfloat(heap_raw(_1047).Load<uint>((min((_1046 + ((((_3981 + 5u) << 4u) | 12u) & 4294967292u)), 2147483584u) >> 2u) * 4 + 0)));
                                float2 _4571 = spvUnpackHalf2x16((_4070 >> 16u) & 65535u);
                                float _4572 = _4571.x;
                                float _4573 = 0.0039215688593685626983642578125f * float(_4070 & 255u);
                                float _4575 = 0.0039215688593685626983642578125f * float((_4070 >> 8u) & 255u);
                                float _4576 = _4542 * _4538;
                                float _4580 = _4576;
                                float _4582 = 0.0322580635547637939453125f * float((_4079 >> 3u) & 31u);
                                float _4584 = _4572 * _4538;
                                float _4587 = _4584;
                                float _4589 = 0.0322580635547637939453125f * float((_4079 >> 8u) & 31u);
                                float _4590 = _4575 * _4538;
                                float _4593 = _4590;
                                float _4595 = _4573 * _4538;
                                float _4598 = _4595;
                                float2 _4602 = spvUnpackHalf2x16(asuint(asfloat(heap_raw(_1047).Load<uint>((min((_1046 + ((_4375 + 8u) & 4294967292u)), 2147483584u) >> 2u) * 4 + 0))) & 65535u);
                                float _4603 = _4602.x;
                                float2 _4606 = spvUnpackHalf2x16(_4558 & 65535u);
                                float _4607 = _4606.x;
                                float2 _4609 = spvUnpackHalf2x16((_4558 >> 16u) & 65535u);
                                float _4610 = _4609.x;
                                float _4612 = _4607 * _4538;
                                float _4615 = _4612;
                                float _4617 = _4610 * _4538;
                                float _4620 = _4617;
                                float _4622 = _4603 * _4538;
                                float _4625 = _4622;
                                uint _4770;
                                uint _4771;
                                uint _4772;
                                uint _4773;
                                uint _4774;
                                uint _4775;
                                uint _4776;
                                uint _4777;
                                uint _4778;
                                uint _4779;
                                uint _4780;
                                uint _4781;
                                uint _4782;
                                uint _4783;
                                if ((_4079 & 3u) == 0u)
                                {
                                    _3939 = _3938;
                                    _3941 = _3940;
                                    _3943 = _3942;
                                    _3945 = _3944;
                                    _3947 = _3946;
                                    _3949 = _3948;
                                    _3959 = _3958;
                                    _4770 = asuint(_4512);
                                    _4771 = asuint(_4517);
                                    _4772 = asuint(_4522);
                                    _4773 = asuint(_4538);
                                    _4774 = _4503;
                                    _4775 = _4508;
                                    _4776 = _4497;
                                    _4777 = asuint(_4580);
                                    _4778 = asuint(_4587);
                                    _4779 = asuint(_4593);
                                    _4780 = asuint(_4598);
                                    _4781 = asuint(_4615);
                                    _4782 = asuint(_4620);
                                    _4783 = asuint(_4625);
                                }
                                else
                                {
                                    float _4627 = 1.0f - _4373;
                                    float _4629 = _4496 - asfloat(_3954);
                                    float _4631 = _4502 - asfloat(_3952);
                                    float _4633 = _4507 - asfloat(_3950);
                                    float _4635 = _4512 - asfloat(_3934);
                                    float _4637 = _4517 - asfloat(_3932);
                                    float _4639 = _4522 - asfloat(_3936);
                                    float _4641 = _4580 - asfloat(_3974);
                                    float _4643 = _4587 - asfloat(_3956);
                                    float _4645 = _4593 - asfloat(_3962);
                                    float _4647 = _4598 - asfloat(_3960);
                                    float _4649 = _4620 - asfloat(_3966);
                                    float _4651 = _4615 - asfloat(_3964);
                                    float _4653 = _4625 - asfloat(_3968);
                                    float _4655 = _4538 - asfloat(_3972);
                                    float _4656 = _4629 * _4373;
                                    float _4662 = _4631 * _4373;
                                    float _4667 = _4633 * _4373;
                                    float _4672 = asfloat(_3948);
                                    float _4673 = _4627 * _4672;
                                    float _4679 = asfloat(_3946);
                                    float _4680 = _4627 * _4679;
                                    float _4685 = asfloat(_3944);
                                    float _4686 = _4627 * _4685;
                                    float _4691 = asfloat(_3942);
                                    float _4692 = _4627 * _4691;
                                    float _4697 = asfloat(_3940);
                                    float _4698 = _4627 * _4697;
                                    float _4703 = asfloat(_3938);
                                    float _4704 = _4627 * _4703;
                                    float _4709 = asfloat(_3958);
                                    float _4710 = _4627 * _4709;
                                    float _4715 = _4635 * _4373;
                                    float _4720 = _4637 * _4373;
                                    float _4725 = _4639 * _4373;
                                    float _4730 = _4641 * _4373;
                                    float _4735 = _4643 * _4373;
                                    float _4740 = _4645 * _4373;
                                    float _4745 = _4647 * _4373;
                                    float _4750 = _4649 * _4373;
                                    float _4755 = _4651 * _4373;
                                    float _4760 = _4653 * _4373;
                                    float _4765 = _4655 * _4373;
                                    _3939 = asuint(_4704);
                                    _3941 = asuint(_4698);
                                    _3943 = asuint(_4692);
                                    _3945 = asuint(_4686);
                                    _3947 = asuint(_4680);
                                    _3949 = asuint(_4673);
                                    _3959 = asuint(_4710);
                                    _4770 = asuint(_4715);
                                    _4771 = asuint(_4720);
                                    _4772 = asuint(_4725);
                                    _4773 = asuint(_4765);
                                    _4774 = asuint(_4662);
                                    _4775 = asuint(_4667);
                                    _4776 = asuint(_4656);
                                    _4777 = asuint(_4730);
                                    _4778 = asuint(_4735);
                                    _4779 = asuint(_4740);
                                    _4780 = asuint(_4745);
                                    _4781 = asuint(_4755);
                                    _4782 = asuint(_4750);
                                    _4783 = asuint(_4760);
                                }
                                float _4786 = asfloat(_3950) + asfloat(_4775);
                                _3951 = asuint(_4786);
                                float _4789 = asfloat(_3952) + asfloat(_4774);
                                _3953 = asuint(_4789);
                                float _4790 = asfloat(_3970);
                                float _4791 = _4790 - _4582;
                                float _4792 = _4582 - _4790;
                                float _4795 = asfloat(_3954) + asfloat(_4776);
                                _3955 = asuint(_4795);
                                float _4798 = asfloat(_3964) + asfloat(_4781);
                                _3965 = asuint(_4798);
                                float _4801 = asfloat(_3966) + asfloat(_4782);
                                _3967 = asuint(_4801);
                                float _4804 = asfloat(_3968) + asfloat(_4783);
                                _3969 = asuint(_4804);
                                float _4808 = asfloat(_3962) + asfloat(_4779);
                                _3963 = asuint(_4808);
                                float _4811 = asfloat(_3960) + asfloat(_4780);
                                _3961 = asuint(_4811);
                                float _4814 = asfloat(_3974) + asfloat(_4777);
                                _3975 = asuint(_4814);
                                float _4817 = asfloat(_3956) + asfloat(_4778);
                                _3957 = asuint(_4817);
                                float _4820 = asfloat(_3936) + asfloat(_4772);
                                _3937 = asuint(_4820);
                                float _4823 = asfloat(_3932) + asfloat(_4771);
                                _3933 = asuint(_4823);
                                float _4826 = asfloat(_3934) + asfloat(_4770);
                                _3935 = asuint(_4826);
                                float _4829 = asfloat(_4773) + asfloat(_3972);
                                _3973 = asuint(_4829);
                                _3971 = asuint(mad(mad(_4589, _4791, _4792), _4373, _4790));
                                if (_3930 == _3988)
                                {
                                    _11750 = false;
                                    _11537 = false;
                                    break;
                                }
                                else
                                {
                                    uint _3929 = _3928 + 1u;
                                    if (_3929 < 4096u)
                                    {
                                        _3928 = _3929;
                                        _3930 = _3931;
                                        _3932 = _3933;
                                        _3934 = _3935;
                                        _3936 = _3937;
                                        _3938 = _3939;
                                        _3940 = _3941;
                                        _3942 = _3943;
                                        _3944 = _3945;
                                        _3946 = _3947;
                                        _3948 = _3949;
                                        _3950 = _3951;
                                        _3952 = _3953;
                                        _3954 = _3955;
                                        _3956 = _3957;
                                        _3958 = _3959;
                                        _3960 = _3961;
                                        _3962 = _3963;
                                        _3964 = _3965;
                                        _3966 = _3967;
                                        _3968 = _3969;
                                        _3970 = _3971;
                                        _3972 = _3973;
                                        _3974 = _3975;
                                        continue;
                                    }
                                    else
                                    {
                                        _11750 = true;
                                        _11537 = true;
                                        break;
                                    }
                                }
                            }
                            if (_11537)
                            {
                                _11538 = _11750;
                                _11600 = _792;
                                _11602 = _792;
                                _11604 = _792;
                                _11606 = _792;
                                _11608 = _792;
                                _11610 = _792;
                                _11612 = _792;
                                _11614 = _792;
                                _11616 = _792;
                                _11618 = _792;
                                _11620 = _792;
                                _11622 = _792;
                                _11624 = _792;
                                _11626 = _792;
                                _11628 = _792;
                                _11630 = _792;
                                _11632 = _792;
                                _11634 = _792;
                                _11636 = _792;
                                _11638 = _792;
                                _11640 = _792;
                                _11642 = _792;
                                break;
                            }
                            _3879 = _3933;
                            _3881 = _3935;
                            _3883 = _3937;
                            _3885 = _3939;
                            _3887 = _3941;
                            _3889 = _3943;
                            _3891 = _3945;
                            _3893 = _3947;
                            _3895 = _3949;
                            _3897 = _3951;
                            _3899 = _3953;
                            _3901 = _3955;
                            _3903 = _3957;
                            _3905 = _3959;
                            _3907 = _3961;
                            _3909 = _3963;
                            _3911 = _3965;
                            _3913 = _3967;
                            _3915 = _3969;
                            _3917 = _3971;
                            _3919 = _3973;
                            _3921 = _3975;
                        }
                        _3877 = _3876 + 1u;
                        if (_3877 > _3872)
                        {
                            _11538 = false;
                            _11600 = _3879;
                            _11602 = _3881;
                            _11604 = _3883;
                            _11606 = _3885;
                            _11608 = _3887;
                            _11610 = _3889;
                            _11612 = _3891;
                            _11614 = _3893;
                            _11616 = _3895;
                            _11618 = _3897;
                            _11620 = _3899;
                            _11622 = _3901;
                            _11624 = _3903;
                            _11626 = _3905;
                            _11628 = _3907;
                            _11630 = _3909;
                            _11632 = _3911;
                            _11634 = _3913;
                            _11636 = _3915;
                            _11638 = _3917;
                            _11640 = _3919;
                            _11642 = _3921;
                            break;
                        }
                        else
                        {
                            uint _3875 = _3874 + 1u;
                            if (_3875 < 4096u)
                            {
                                _3874 = _3875;
                                _3876 = _3877;
                                _3878 = _3879;
                                _3880 = _3881;
                                _3882 = _3883;
                                _3884 = _3885;
                                _3886 = _3887;
                                _3888 = _3889;
                                _3890 = _3891;
                                _3892 = _3893;
                                _3894 = _3895;
                                _3896 = _3897;
                                _3898 = _3899;
                                _3900 = _3901;
                                _3902 = _3903;
                                _3904 = _3905;
                                _3906 = _3907;
                                _3908 = _3909;
                                _3910 = _3911;
                                _3912 = _3913;
                                _3914 = _3915;
                                _3916 = _3917;
                                _3918 = _3919;
                                _3920 = _3921;
                                continue;
                            }
                            else
                            {
                                _11538 = true;
                                _11600 = _3879;
                                _11602 = _3881;
                                _11604 = _3883;
                                _11606 = _3885;
                                _11608 = _3887;
                                _11610 = _3889;
                                _11612 = _3891;
                                _11614 = _3893;
                                _11616 = _3895;
                                _11618 = _3897;
                                _11620 = _3899;
                                _11622 = _3901;
                                _11624 = _3903;
                                _11626 = _3905;
                                _11628 = _3907;
                                _11630 = _3909;
                                _11632 = _3911;
                                _11634 = _3913;
                                _11636 = _3915;
                                _11638 = _3917;
                                _11640 = _3919;
                                _11642 = _3921;
                                break;
                            }
                        }
                    }
                    if (_11538)
                    {
                        _11534 = false;
                        _11554 = _792;
                        _11556 = _792;
                        _11558 = _792;
                        _11560 = _792;
                        _11562 = _792;
                        _11564 = _792;
                        _11566 = _792;
                        _11568 = _792;
                        _11570 = _792;
                        _11572 = _792;
                        _11574 = _792;
                        _11576 = _792;
                        _11578 = _792;
                        _11580 = _792;
                        _11582 = _792;
                        _11584 = _792;
                        _11586 = _792;
                        _11588 = _792;
                        _11590 = _792;
                        _11592 = _792;
                        _11594 = _792;
                        _11596 = _792;
                        _11598 = _792;
                        break;
                    }
                    _11711 = _11600;
                    _11712 = _11602;
                    _11713 = _11604;
                    _11714 = _11606;
                    _11715 = _11608;
                    _11716 = _11610;
                    _11717 = _11612;
                    _11718 = _11614;
                    _11719 = _11616;
                    _11720 = _11618;
                    _11721 = _11620;
                    _11722 = _11622;
                    _11723 = _11624;
                    _11724 = _11626;
                    _11725 = _11628;
                    _11726 = _11630;
                    _11727 = _11632;
                    _11728 = _11634;
                    _11729 = _11636;
                    _11730 = _11638;
                    _11731 = _11640;
                    _11732 = _11642;
                
                _4836 = _11711;
                _4837 = _11712;
                _4838 = _11713;
                _4839 = _11714;
                _4840 = _11715;
                _4841 = _11716;
                _4842 = _11717;
                _4843 = _11718;
                _4844 = _11719;
                _4845 = _11720;
                _4846 = _11721;
                _4847 = _11722;
                _4848 = _11723;
                _4849 = _11724;
                _4850 = _11725;
                _4851 = _11726;
                _4852 = _11727;
                _4853 = _11728;
                _4854 = _11729;
                _4855 = _11730;
                _4856 = _11731;
                _4857 = _11732;
            }
            float _4858 = asfloat(_4856);
            bool _4859 = 0.0f < _4858;
            float _4860 = 1.0f / _4858;
            float _4861 = asfloat(_4848);
            float _4862 = _4860 * _4861;
            float _4867 = _4859 ? (_4862) : _4861;
            float _4868 = asfloat(_4857);
            float _4869 = _4860 * _4868;
            float _4873 = _4859 ? (_4869) : 1.0f;
            uint _4874 = asuint(_4873);
            float _4875 = asfloat(_4854);
            float _4876 = _4860 * _4875;
            float _4880 = _4859 ? (_4876) : _4875;
            float _4881 = asfloat(_4853);
            float _4882 = _4860 * _4881;
            float _4886 = _4859 ? (_4882) : _4881;
            float _4887 = asfloat(_4852);
            float _4888 = _4860 * _4887;
            float _4892 = _4859 ? (_4888) : _4887;
            float _4893 = asfloat(_4850);
            float _4894 = _4860 * _4893;
            float _4898 = _4859 ? (_4894) : _4893;
            float _4899 = asfloat(_4851);
            float _4900 = _4860 * _4899;
            float _4905 = asfloat(_4849);
            float _4906 = _4860 * _4905;
            float _4910 = _4859 ? (_4906) : _4905;
            float _4912 = clamp(mad(_3810.x, _1663, _3810.y), 0.0f, 1.0f);
            uint _5178;
            uint _5179;
            uint _5180;
            uint _5181;
            uint _5182;
            uint _5183;
            if (1.0f > _4912)
            {
                uint _11705;
                uint _11706;
                uint _11707;
                uint _11708;
                uint _11709;
                uint _11710;
                if (((0.0f < _4892) || (0.0f > _4892)) ? (!((0.0f < _4886) || (0.0f > _4886))) : true)
                {
                    _11705 = _4836;
                    _11706 = _4837;
                    _11707 = _4838;
                    _11708 = _4845;
                    _11709 = _4846;
                    _11710 = _4847;
                }
                else
                {
                    float _4922 = 1.0f / _4892;
                    uint _4926 = min((_129 + 480u), 2147483584u) >> 2u;
                    float4 _4934 = asfloat(uint4(_792, _792, heap_raw(_130).Load<uint>((_4926 + 2u) * 4 + 0), heap_raw(_130).Load<uint>((_4926 + 3u) * 4 + 0)));
                    float _4935 = _4934.z;
                    float _4936 = _4934.w;
                    float _4937 = _4935 * _1695;
                    bool _4938 = _4935 == 0.0f;
                    float _4940 = (_4938 || _1701) ? 0.0f : _4937;
                    uint _4941 = asuint(_3810.z) * 3u;
                    float _4942 = _4935 * _1694;
                    float _4944 = (_4938 || _1698) ? 0.0f : _4942;
                    float _4946 = _4936 * _1696;
                    float _4950 = _4946;
                    float _4959 = _3832 * _4880;
                    float _4963 = _4959;
                    uint _4965 = ((uint((uint64_t(_4941) | (uint64_t(uint(int(_4941) >> int(31u))) << 32ull)) << 2ull) + 19812u) - 19796u) >> 2u;
                    uint _4970 = _4941 + 1u;
                    float _4971 = _3815 + (-1.0f);
                    float _4973 = _3833 * _4880;
                    float _4976 = _4973;
                    float _4983 = _3834 * _4880;
                    float _4986 = _4983;
                    float _4988 = _4971 * _4963;
                    uint _4994 = ((uint((uint64_t(_4970) | (uint64_t(uint(int(_4970) >> int(31u))) << 32ull)) << 2ull) + 19812u) - 19796u) >> 2u;
                    uint _4999 = _4941 + 2u;
                    float _5000 = _4971 * _4976;
                    float _5005 = (-0.0f) - (_4988);
                    float _5013 = _4971 * _4986;
                    float _5018 = _3815 * _4963;
                    uint _5023 = ((uint((uint64_t(_4999) | (uint64_t(uint(int(_4999) >> int(31u))) << 32ull)) << 2ull) + 19812u) - 19796u) >> 2u;
                    uint _5028 = _4941 + 3u;
                    float _5029 = _3815 * _4976;
                    float _5033 = _3815 * _4986;
                    float _5042 = (-0.0f) - (_5018);
                    float _5045 = (-0.0f) - (_5000);
                    uint _5048 = ((uint((uint64_t(_5028) | (uint64_t(uint(int(_5028) >> int(31u))) << 32ull)) << 2ull) + 19812u) - 19796u) >> 2u;
                    uint _5053 = _4941 + 4u;
                    float _5054 = (-0.0f) - (_5029);
                    float _5057 = (-0.0f) - (_5013);
                    float _5065 = (-0.0f) - (_5033);
                    uint _5068 = _4941 + 5u;
                    uint _5070 = ((uint((uint64_t(_5053) | (uint64_t(uint(int(_5053) >> int(31u))) << 32ull)) << 2ull) + 19812u) - 19796u) >> 2u;
                    uint _5090 = ((uint((uint64_t(_5068) | (uint64_t(uint(int(_5068) >> int(31u))) << 32ull)) << 2ull) + 19812u) - 19796u) >> 2u;
                    uint _5110 = min(_ht_708__106_1376, NULL_SLOT);
                    float4 _5114 = heap_tex3d(_5110).SampleLevel(_72, float3(mad(asfloat(_84[(_4965 > 74u) ? 74u : _4965]), _4880, mad(_4940, 4.0f, _5042)), mad(asfloat(_84[(_4994 > 74u) ? 74u : _4994]), _4880, mad(_4944, 4.0f, _5054)), mad(asfloat(_84[(_5023 > 74u) ? 74u : _5023]), _4880, mad(_4950, 4.0f, _5065))), 0.0f);
                    float _5116 = _5114.x;
                    float _5120 = _5116 - _4886;
                    float _5121 = heap_tex3d(_5110).SampleLevel(_72, float3(mad(asfloat(_84[(_5048 > 74u) ? 74u : _5048]), _4880, mad(_4940, 4.0f, _5005)), mad(asfloat(_84[(_5070 > 74u) ? 74u : _5070]), _4880, mad(_4944, 4.0f, _5045)), mad(asfloat(_84[(_5090 > 74u) ? 74u : _5090]), _4880, mad(_4950, 4.0f, _5057))), 0.0f).x - _5116;
                    float _5122 = mad(_3815, _5121, _5120);
                    float _5123 = _5122 * _4922;
                    float _5128 = clamp(_5123, 0.0f, 1.0f);
                    float _5129 = _5128 * _5128;
                    float _5130 = (-2.0f) * _5128;
                    float _5131 = _5130 + 3.0f;
                    float _5133 = _5129 * _5131;
                    float _5138 = (-0.0f) - _5129;
                    float _5140 = mad(mad(_5138, _5131, 1.0f), _4912, _5133);
                    float _5141 = asfloat(_4847);
                    float _5142 = _5140 * _5141;
                    float _5148 = asfloat(_4846);
                    float _5149 = _5140 * _5148;
                    float _5154 = asfloat(_4845);
                    float _5155 = _5140 * _5154;
                    float _5160 = asfloat(_4837);
                    float _5161 = _5140 * _5160;
                    float _5166 = asfloat(_4836);
                    float _5167 = _5140 * _5166;
                    float _5172 = asfloat(_4838);
                    float _5173 = _5140 * _5172;
                    _11705 = asuint(_5167);
                    _11706 = asuint(_5161);
                    _11707 = asuint(_5173);
                    _11708 = asuint(_5155);
                    _11709 = asuint(_5149);
                    _11710 = asuint(_5142);
                }
                _5178 = _11705;
                _5179 = _11706;
                _5180 = _11707;
                _5181 = _11708;
                _5182 = _11709;
                _5183 = _11710;
            }
            else
            {
                _5178 = _4836;
                _5179 = _4837;
                _5180 = _4838;
                _5181 = _4845;
                _5182 = _4846;
                _5183 = _4847;
            }
            uint _5193 = _ht_708__105_608;
            bool _5195 = (_5193 >> 31u) != 0u;
            uint _5198 = _5195 ? (_5193 << 4u) : 0u;
            uint _5199 = min((_5195 ? HEAP_VIEW_SLOT : _5193), NULL_SLOT);
            uint _5203 = min((_5198 + 528u), 2147483584u) >> 2u;
            float4 _5216 = asfloat(heap_raw(_5199).Load4(_5203 << 2u));
            float _5217 = _5216.x;
            uint _5223 = min((_5198 + 544u), 2147483584u) >> 2u;
            float4 _5236 = asfloat(heap_raw(_5199).Load4(_5223 << 2u));
            float _5237 = _5236.x;
            uint _5244 = min((_5198 + 560u), 2147483584u) >> 2u;
            float4 _5257 = asfloat(heap_raw(_5199).Load4(_5244 << 2u));
            float _5258 = _5257.x;
            float _5262 = _5217 * _3784;
            float _5267 = _5237 * _3784;
            float _5271 = _5258 * _3784;
            float _5281 = _5216.w + mad(_5216.z, _3791, mad(_5216.y, _3783, _5262));
            float _5282 = _5236.w + mad(_5236.z, _3791, mad(_5236.y, _3783, _5267));
            float _5283 = _5257.w + mad(_5257.z, _3791, mad(_5257.y, _3783, _5271));
            float _5284 = mad(_5281, 2.0f, -1.0f);
            float _5286 = mad(_5282, 2.0f, -1.0f);
            uint _5292 = 2147483647u & asuint(_5284);
            uint _5293 = 2147483647u & asuint(_5286);
            uint _5331;
            uint _5332;
            uint _5333;
            uint _5334;
            if ((abs(_5286) > 1.0f) || (abs(_5284) > 1.0f))
            {
                _5331 = 1065353216u;
                _5332 = 0u;
                _5333 = 0u;
                _5334 = 0u;
            }
            else
            {
                float4 _5308 = heap_tex2d(min(_ht_708__106_2048, NULL_SLOT)).SampleLevel(_68, float2(_5281, _5282), 1.0f);
                float _5325 = (-0.89999997615814208984375f) + ((((_5292 | _5293) & 2147483647u) == 0u) ? asfloat(_5292 & _5293) : max(asfloat(_5292), asfloat(_5293)));
                float _5327 = 10.0f * _5325;
                _5331 = asuint(clamp(_5327, 0.0f, 1.0f));
                _5332 = asuint(_5308.x);
                _5333 = asuint(_5308.y);
                _5334 = asuint(_5308.z);
            }
            float _5337 = (-0.0f) - asfloat(_5332);
            float _5338 = mad(asfloat(_5333), _5283, _5337);
            float _5343 = ((asuint(_5338) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _5338);
            uint _5347 = _5334 | asuint(_5343);
            float _5352 = (-1.44269502162933349609375f) * (((_5347 & 2147483647u) == 0u) ? asfloat(_5347) : min(asfloat(_5334), _5343));
            uint _5356 = min((_129 + 1088u), 2147483584u) >> 2u;
            float3 _5364 = asfloat(uint3(_792, heap_raw(_130).Load<uint>((_5356 + 1u) * 4 + 0), heap_raw(_130).Load<uint>((_5356 + 2u) * 4 + 0)));
            uint _5370 = min((_129 + 2960u), 2147483584u) >> 2u;
            float4 _5378 = asfloat(uint4(_792, _792, heap_raw(_130).Load<uint>((_5370 + 2u) * 4 + 0), heap_raw(_130).Load<uint>((_5370 + 3u) * 4 + 0)));
            float _5392 = _5364.y + exp2(_5352);
            float _5394 = clamp(mad(_1663, _5378.z, _5378.w), 0.0f, 1.0f);
            bool _5395 = asuint(asfloat(uint4(_792, _792, _792, heap_raw(_5199).Load<uint>(((min((_5198 + 48u), 2147483584u) >> 2u) + 3u) * 4 + 0))).w) == 0u;
            float _5396 = clamp(_5392, 0.0f, 1.0f);
            float _5397 = 1.0f - _5392;
            float _5398 = clamp(_5397, 0.0f, 1.0f);
            float _5399 = _5394 * _4873;
            float _5403 = _5399;
            uint _5404 = asuint(_5403);
            float _5405 = _5364.z - _5396;
            float _5406 = asfloat(_5331);
            float _5407 = _5398 * _5406;
            float _5412 = mad(_5405, _5406, _5396);
            uint _6871;
            uint _6872;
            uint _6873;
            uint _6874;
            uint _6875;
            uint _6876;
            if (_5395)
            {
                _6871 = 1065353216u;
                _6872 = 1065353216u;
                _6873 = 1065353216u;
                _6874 = _5404;
                _6875 = _5404;
                _6876 = _5404;
            }
            else
            {
                uint _11674;
                uint _11677;
                uint _11680;
                uint _11683;
                uint _11686;
                uint _11689;
                if (_1282 > _1686)
                {
                    float _5414 = (-16.0f) + _1663;
                    float _5416 = 0.071428574621677398681640625f * _5414;
                    uint _5426 = _ht_708__105_0;
                    bool _5428 = (_5426 >> 31u) != 0u;
                    uint _5431 = min((_5428 ? HEAP_VIEW_SLOT : _5426), NULL_SLOT);
                    uint _5441 = _hs_708__105_0;
                    uint _5442 = 272u + _5441;
                    uint _5451 = 276u + _5441;
                    uint _5460 = 280u + _5441;
                    uint _5479 = asuint(asfloat(uint2(_792, heap_raw(_5199).Load<uint>(((min((_5198 + 448u), 2147483584u) >> 2u) + 1u) * 4 + 0))).y);
                    float3 _5488 = asfloat(uint3(_792, _792, heap_raw(_5199).Load<uint>(((min((_5198 + 368u), 2147483584u) >> 2u) + 2u) * 4 + 0)));
                    float _5489 = _5488.z;
                    float _5490 = (-0.0f) - asfloat(heap_raw(_5431).Load<uint>((min(((_5451 < _5441) ? 276u : _5451), 2147483584u) >> 2u) * 4 + 0));
                    float _5491 = _1199 * _5490;
                    bool _5495 = _5479 != 0u;
                    float _5496 = _5489 + _5489;
                    float _5497 = (-0.0f) - asfloat(heap_raw(_5431).Load<uint>((min(((_5442 < _5441) ? 272u : _5442), 2147483584u) >> 2u) * 4 + 0));
                    float _5500 = 0.5f - _5496;
                    float _5501 = (-0.0f) - asfloat(heap_raw(_5431).Load<uint>((min(((_5460 < _5441) ? 280u : _5460), 2147483584u) >> 2u) * 4 + 0));
                    float _5502 = mad(_1207, _5501, mad(_1203, _5497, _5491));
                    uint _5504 = min(_5198, 2147483584u) >> 2u;
                    float3 _5514 = asfloat(heap_raw(_5199).Load3(_5504 << 2u));
                    float _5515 = _5514.x;
                    float _5516 = _5514.y;
                    float _5517 = _5514.z;
                    uint _5520 = min((_5198 + 16u), 2147483584u) >> 2u;
                    float3 _5530 = asfloat(heap_raw(_5199).Load3(_5520 << 2u));
                    float _5531 = _5530.x;
                    float _5532 = _5530.y;
                    float _5533 = _5530.z;
                    uint _5536 = min((_5198 + 32u), 2147483584u) >> 2u;
                    float3 _5546 = asfloat(heap_raw(_5199).Load3(_5536 << 2u));
                    float _5547 = _5546.x;
                    float _5548 = _5546.y;
                    float _5549 = _5546.z;
                    float _5550 = _5502 * _5502;
                    float _5556 = _1311 + (-2.0f);
                    float _5557 = (-0.0f) - mad(mad(_5550, -0.698131024837493896484375f, -0.872663974761962890625f), _5502, 1.57079637050628662109375f);
                    float _5558 = 0.3183098733425140380859375f * _5557;
                    float _5560 = _5558 + 1.0f;
                    float _5561 = clamp(_5560, 0.0f, 1.0f);
                    float _5562 = _5515 * _3784;
                    float _5566 = _5516 * _3784;
                    float _5570 = _5517 * _3784;
                    uint _5581 = min((_5198 + 144u), 2147483584u) >> 2u;
                    float3 _5591 = asfloat(heap_raw(_5199).Load3(_5581 << 2u));
                    float _5592 = _5591.x;
                    float _5593 = _5591.y;
                    float _5594 = _5591.z;
                    uint _5597 = min((_5198 + 160u), 2147483584u) >> 2u;
                    float3 _5607 = asfloat(heap_raw(_5199).Load3(_5597 << 2u));
                    float _5608 = _5607.x;
                    float _5609 = _5607.y;
                    float _5610 = _5607.z;
                    uint _5613 = min((_5198 + 176u), 2147483584u) >> 2u;
                    float3 _5623 = asfloat(heap_raw(_5199).Load3(_5613 << 2u));
                    float _5624 = _5623.x;
                    float _5625 = _5623.y;
                    float _5626 = _5623.z;
                    uint _5629 = min((_5198 + 192u), 2147483584u) >> 2u;
                    float3 _5639 = asfloat(heap_raw(_5199).Load3(_5629 << 2u));
                    float _5640 = _5639.x;
                    float _5641 = _5639.y;
                    float _5642 = _5639.z;
                    uint _5646 = min((_5198 + 208u), 2147483584u) >> 2u;
                    float3 _5656 = asfloat(heap_raw(_5199).Load3(_5646 << 2u));
                    float _5657 = _5656.x;
                    uint _5658 = asuint(_5657);
                    float _5659 = _5656.y;
                    uint _5660 = asuint(_5659);
                    float _5661 = _5656.z;
                    uint _5662 = asuint(_5661);
                    uint _5665 = min((_5198 + 224u), 2147483584u) >> 2u;
                    float3 _5675 = asfloat(heap_raw(_5199).Load3(_5665 << 2u));
                    float _5676 = _5675.x;
                    float _5677 = _5675.y;
                    float _5678 = _5675.z;
                    uint _5682 = min((_5198 + 240u), 2147483584u) >> 2u;
                    float3 _5692 = asfloat(heap_raw(_5199).Load3(_5682 << 2u));
                    float _5693 = _5692.x;
                    float _5694 = _5692.y;
                    float _5695 = _5692.z;
                    uint _5698 = min((_5198 + 256u), 2147483584u) >> 2u;
                    float3 _5708 = asfloat(heap_raw(_5199).Load3(_5698 << 2u));
                    float _5709 = _5708.x;
                    float _5710 = _5708.y;
                    float _5711 = _5708.z;
                    float _5712 = (-0.0f) - _5561;
                    float _5714 = mad(_5547, _3791, mad(_5531, _3783, _5562));
                    float _5715 = mad(_5548, _3791, mad(_5532, _3783, _5566));
                    float _5716 = mad(_5549, _3791, mad(_5533, _3783, _5570));
                    float _5718 = round(mad(mad(_5712, _5556, -1.0f), clamp(_5416, 0.0f, 1.0f), mad(_5561, _5556, 2.0f)));
                    uint _5719 = asuint(_5718);
                    float _5726 = (((1065353216u | _5719) & 2147483647u) == 0u) ? asfloat(1065353216u & _5719) : max(1.0f, _5718);
                    float _5728 = mad(_5592, _5714, _5657);
                    float _5730 = mad(_5593, _5715, _5659);
                    float _5732 = mad(_5594, _5716, _5661);
                    float _5734 = abs(_5728);
                    float _5735 = abs(_5730);
                    uint _5737 = asuint(_5734);
                    uint _5738 = asuint(_5735);
                    float _5744 = (((_5737 | _5738) & 2147483647u) == 0u) ? asfloat(_5737 & _5738) : max(_5734, _5735);
                    uint _5745 = asuint(_5744);
                    uint _5766;
                    if (_5479 == 0u)
                    {
                        _5766 = _5745;
                    }
                    else
                    {
                        float _5746 = (-0.5f) + _5732;
                        float _5748 = (-0.4000000059604644775390625f) + abs(_5746);
                        float _5755 = 5.000000476837158203125f * (((asuint(_5748) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _5748));
                        uint _5757 = asuint(_5755);
                        _5766 = asuint((((_5757 | _5745) & 2147483647u) == 0u) ? asfloat(_5757 & _5745) : max(_5755, _5744));
                    }
                    uint _5781;
                    if (_5500 > asfloat(_5766))
                    {
                        uint _5769 = 1324u + _288;
                        _5781 = (asuint(asfloat(heap_raw(_278).Load<uint>((min(((_5769 < _288) ? 1324u : _5769), 2147483584u) >> 2u) * 4 + 0))) == 1065353216u) ? 9u : 8u;
                    }
                    else
                    {
                        _5781 = 8u;
                    }
                    float _5782 = mad(_5608, _5714, _5676);
                    float _5784 = mad(_5609, _5715, _5677);
                    float _5786 = mad(_5610, _5716, _5678);
                    float _5788 = abs(_5782);
                    float _5789 = abs(_5784);
                    uint _5791 = asuint(_5788);
                    uint _5792 = asuint(_5789);
                    float _5798 = (((_5791 | _5792) & 2147483647u) == 0u) ? asfloat(_5791 & _5792) : max(_5788, _5789);
                    uint _5799 = asuint(_5798);
                    uint _5818;
                    if (_5495)
                    {
                        float _5800 = (-0.5f) + _5786;
                        float _5802 = (-0.4000000059604644775390625f) + abs(_5800);
                        float _5808 = 5.000000476837158203125f * (((asuint(_5802) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _5802));
                        uint _5809 = asuint(_5808);
                        _5818 = asuint((((_5809 | _5799) & 2147483647u) == 0u) ? asfloat(_5809 & _5799) : max(_5808, _5798));
                    }
                    else
                    {
                        _5818 = _5799;
                    }
                    uint _5822 = (_5500 > asfloat(_5818)) ? (2u | _5781) : _5781;
                    float _5823 = mad(_5624, _5714, _5693);
                    float _5825 = mad(_5625, _5715, _5694);
                    float _5827 = mad(_5626, _5716, _5695);
                    float _5829 = abs(_5823);
                    float _5830 = abs(_5825);
                    uint _5832 = asuint(_5829);
                    uint _5833 = asuint(_5830);
                    float _5839 = (((_5832 | _5833) & 2147483647u) == 0u) ? asfloat(_5832 & _5833) : max(_5829, _5830);
                    uint _5840 = asuint(_5839);
                    uint _5859;
                    if (_5495)
                    {
                        float _5841 = (-0.5f) + _5827;
                        float _5843 = (-0.4000000059604644775390625f) + abs(_5841);
                        float _5849 = 5.000000476837158203125f * (((asuint(_5843) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _5843));
                        uint _5850 = asuint(_5849);
                        _5859 = asuint((((_5850 | _5840) & 2147483647u) == 0u) ? asfloat(_5850 & _5840) : max(_5849, _5839));
                    }
                    else
                    {
                        _5859 = _5840;
                    }
                    float _5864 = mad(_5641, _5715, _5710);
                    float _5866 = mad(_5640, _5714, _5709);
                    float _5868 = mad(_5642, _5716, _5711);
                    float _5870 = abs(_5866);
                    float _5871 = abs(_5864);
                    uint _5873 = asuint(_5870);
                    uint _5874 = asuint(_5871);
                    float _5880 = (((_5873 | _5874) & 2147483647u) == 0u) ? asfloat(_5873 & _5874) : max(_5870, _5871);
                    uint _5881 = asuint(_5880);
                    uint _5900;
                    if (_5495)
                    {
                        float _5882 = (-0.5f) + _5868;
                        float _5884 = (-0.4000000059604644775390625f) + abs(_5882);
                        float _5890 = 5.000000476837158203125f * (((asuint(_5884) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _5884));
                        uint _5891 = asuint(_5890);
                        _5900 = asuint((((_5891 | _5881) & 2147483647u) == 0u) ? asfloat(_5891 & _5881) : max(_5890, _5880));
                    }
                    else
                    {
                        _5900 = _5881;
                    }
                    uint _5901 = firstbitlow((_5500 > asfloat(_5859)) ? (4u | _5822) : _5822);
                    bool _5902 = 1u == _5901;
                    bool _5903 = 2u == _5901;
                    bool _5904 = 3u == _5901;
                    float _5909 = 0.5f + float(int(_5901));
                    uint _5912 = _5903 ? asuint(_5827) : (_5902 ? asuint(_5786) : asuint(_5732));
                    uint _5914 = _5904 ? asuint(_5866) : (_5903 ? asuint(_5823) : (_5902 ? asuint(_5782) : asuint(_5728)));
                    uint _5915 = _5904 ? asuint(_5868) : _5912;
                    float _5917 = _5909 + asfloat(_5904 ? asuint(_5864) : (_5903 ? asuint(_5825) : (_5902 ? asuint(_5784) : asuint(_5730))));
                    float _5919 = 0.5f + asfloat(_5914);
                    uint _5920 = asuint(_5919);
                    float _5921 = 0.25f * _5917;
                    uint _5922 = asuint(_5921);
                    bool _5923 = 1.0f < _5726;
                    uint _6734;
                    uint _6735;
                    uint _6736;
                    uint _6737;
                    uint _6738;
                    uint _6739;
                    uint _6740;
                    uint _6741;
                    uint _6742;
                    uint _6743;
                    uint _6744;
                    uint _6745;
                    if (_5923)
                    {
                        float _5924 = _1684 + _1663;
                        float _5928 = 1.0f / _5726;
                        float _5931 = _725 + mad(_1663, _603, _808);
                        float _5933 = _726 + mad(_1663, _604, _826);
                        float _5934 = _725 + mad(_5924, _603, _808);
                        float _5935 = _726 + mad(_5924, _604, _826);
                        float _5936 = _727 + mad(_5924, _605, _828);
                        float _5937 = _727 + mad(_1663, _605, _828);
                        float _5938 = _1153 * _5928;
                        float _5942 = _5938;
                        float _5943 = _5515 * _5931;
                        float _5947 = _5516 * _5931;
                        float _5950 = _5517 * _5931;
                        float _5953 = _5515 * _5934;
                        float _5957 = _5516 * _5934;
                        float _5960 = _5517 * _5934;
                        float _5969 = mad(_5547, _5937, mad(_5531, _5933, _5943));
                        float _5971 = mad(_5548, _5937, mad(_5532, _5933, _5947));
                        float _5973 = (-1.0f) + _1153;
                        float _5975 = mad(_5549, _5937, mad(_5533, _5933, _5950));
                        float _5976 = mad(_5547, _5936, mad(_5531, _5935, _5953)) - _5969;
                        uint _5977 = asuint(_5976);
                        float _5978 = mad(_5548, _5936, mad(_5532, _5935, _5957)) - _5971;
                        float _5979 = _5973 + _5726;
                        uint _5980 = asuint(_5979);
                        float _5981 = mad(_5549, _5936, mad(_5533, _5935, _5960)) - _5975;
                        float _5982 = mad(_5942, _5976, _5969);
                        uint _5983 = asuint(_5982);
                        float _5984 = mad(_5942, _5978, _5971);
                        float _5985 = _5979 * _5928;
                        float _5988 = _5985;
                        float _5989 = mad(_5942, _5981, _5975);
                        uint _5990 = asuint(_5989);
                        float _5991 = mad(_5592, _5982, _5657);
                        float _5993 = mad(_5593, _5984, _5659);
                        float _5995 = mad(_5988, _5976, _5969);
                        float _5996 = mad(_5988, _5978, _5971);
                        float _5997 = mad(_5988, _5981, _5975);
                        float _5998 = mad(_5594, _5989, _5661);
                        float _6000 = abs(_5991);
                        float _6001 = abs(_5993);
                        uint _6003 = asuint(_6000);
                        uint _6004 = asuint(_6001);
                        float _6010 = (((_6003 | _6004) & 2147483647u) == 0u) ? asfloat(_6003 & _6004) : max(_6000, _6001);
                        uint _6011 = asuint(_6010);
                        uint _6030;
                        if (_5495)
                        {
                            float _6012 = (-0.5f) + _5998;
                            float _6014 = (-0.4000000059604644775390625f) + abs(_6012);
                            float _6020 = 5.000000476837158203125f * (((asuint(_6014) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _6014));
                            uint _6021 = asuint(_6020);
                            _6030 = asuint((((_6021 | _6011) & 2147483647u) == 0u) ? asfloat(_6021 & _6011) : max(_6020, _6010));
                        }
                        else
                        {
                            _6030 = _6011;
                        }
                        uint _6044;
                        if (_5500 > asfloat(_6030))
                        {
                            uint _6033 = 1324u + _288;
                            _6044 = (asuint(asfloat(heap_raw(_278).Load<uint>((min(((_6033 < _288) ? 1324u : _6033), 2147483584u) >> 2u) * 4 + 0))) == 1065353216u) ? 9u : 8u;
                        }
                        else
                        {
                            _6044 = 8u;
                        }
                        float _6045 = mad(_5608, _5982, _5676);
                        float _6047 = mad(_5609, _5984, _5677);
                        float _6049 = mad(_5610, _5989, _5678);
                        float _6051 = abs(_6045);
                        float _6052 = abs(_6047);
                        uint _6054 = asuint(_6051);
                        uint _6055 = asuint(_6052);
                        float _6061 = (((_6054 | _6055) & 2147483647u) == 0u) ? asfloat(_6054 & _6055) : max(_6051, _6052);
                        uint _6062 = asuint(_6061);
                        uint _6081;
                        if (_5495)
                        {
                            float _6063 = (-0.5f) + _6049;
                            float _6065 = (-0.4000000059604644775390625f) + abs(_6063);
                            float _6071 = 5.000000476837158203125f * (((asuint(_6065) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _6065));
                            uint _6072 = asuint(_6071);
                            _6081 = asuint((((_6072 | _6062) & 2147483647u) == 0u) ? asfloat(_6072 & _6062) : max(_6071, _6061));
                        }
                        else
                        {
                            _6081 = _6062;
                        }
                        uint _6085 = (_5500 > asfloat(_6081)) ? (2u | _6044) : _6044;
                        float _6086 = mad(_5624, _5982, _5693);
                        float _6088 = mad(_5625, _5984, _5694);
                        float _6090 = mad(_5626, _5989, _5695);
                        float _6092 = abs(_6086);
                        float _6093 = abs(_6088);
                        uint _6095 = asuint(_6092);
                        uint _6096 = asuint(_6093);
                        float _6102 = (((_6095 | _6096) & 2147483647u) == 0u) ? asfloat(_6095 & _6096) : max(_6092, _6093);
                        uint _6103 = asuint(_6102);
                        uint _6122;
                        if (_5495)
                        {
                            float _6104 = (-0.5f) + _6090;
                            float _6106 = (-0.4000000059604644775390625f) + abs(_6104);
                            float _6112 = 5.000000476837158203125f * (((asuint(_6106) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _6106));
                            uint _6113 = asuint(_6112);
                            _6122 = asuint((((_6113 | _6103) & 2147483647u) == 0u) ? asfloat(_6113 & _6103) : max(_6112, _6102));
                        }
                        else
                        {
                            _6122 = _6103;
                        }
                        float _6127 = mad(_5640, _5982, _5709);
                        float _6129 = mad(_5641, _5984, _5710);
                        float _6131 = mad(_5642, _5989, _5711);
                        float _6133 = abs(_6127);
                        float _6134 = abs(_6129);
                        uint _6136 = asuint(_6133);
                        uint _6137 = asuint(_6134);
                        float _6143 = (((_6136 | _6137) & 2147483647u) == 0u) ? asfloat(_6136 & _6137) : max(_6133, _6134);
                        uint _6144 = asuint(_6143);
                        uint _6163;
                        if (_5495)
                        {
                            float _6145 = (-0.5f) + _6131;
                            float _6147 = (-0.4000000059604644775390625f) + abs(_6145);
                            float _6153 = 5.000000476837158203125f * (((asuint(_6147) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _6147));
                            uint _6154 = asuint(_6153);
                            _6163 = asuint((((_6154 | _6144) & 2147483647u) == 0u) ? asfloat(_6154 & _6144) : max(_6153, _6143));
                        }
                        else
                        {
                            _6163 = _6144;
                        }
                        uint _6164 = firstbitlow((_5500 > asfloat(_6122)) ? (4u | _6085) : _6085);
                        bool _6165 = 1u == _6164;
                        bool _6166 = 2u == _6164;
                        bool _6167 = 3u == _6164;
                        float _6174 = 0.5f + float(int(_6164));
                        float _6178 = mad(_5592, _5995, _5657);
                        float _6180 = mad(_5593, _5996, _5659);
                        float _6183 = _6174 + asfloat(_6167 ? asuint(_6129) : (_6166 ? asuint(_6088) : (_6165 ? asuint(_6047) : asuint(_5993))));
                        float _6185 = mad(_5594, _5997, _5661);
                        float _6188 = 0.5f + asfloat(_6167 ? asuint(_6127) : (_6166 ? asuint(_6086) : (_6165 ? asuint(_6045) : asuint(_5991))));
                        float _6189 = abs(_6178);
                        float _6190 = abs(_6180);
                        uint _6192 = asuint(_6189);
                        uint _6193 = asuint(_6190);
                        float _6199 = (((_6192 | _6193) & 2147483647u) == 0u) ? asfloat(_6192 & _6193) : max(_6189, _6190);
                        uint _6200 = asuint(_6199);
                        float _6201 = 0.25f * _6183;
                        uint _6220;
                        if (_5495)
                        {
                            float _6202 = (-0.5f) + _6185;
                            float _6204 = (-0.4000000059604644775390625f) + abs(_6202);
                            float _6210 = 5.000000476837158203125f * (((asuint(_6204) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _6204));
                            uint _6211 = asuint(_6210);
                            _6220 = asuint((((_6211 | _6200) & 2147483647u) == 0u) ? asfloat(_6211 & _6200) : max(_6210, _6199));
                        }
                        else
                        {
                            _6220 = _6200;
                        }
                        uint _6234;
                        if (_5500 > asfloat(_6220))
                        {
                            uint _6223 = 1324u + _288;
                            _6234 = (asuint(asfloat(heap_raw(_278).Load<uint>((min(((_6223 < _288) ? 1324u : _6223), 2147483584u) >> 2u) * 4 + 0))) == 1065353216u) ? 9u : 8u;
                        }
                        else
                        {
                            _6234 = 8u;
                        }
                        float _6235 = mad(_5608, _5995, _5676);
                        float _6237 = mad(_5609, _5996, _5677);
                        float _6239 = mad(_5610, _5997, _5678);
                        float _6241 = abs(_6235);
                        float _6242 = abs(_6237);
                        uint _6244 = asuint(_6241);
                        uint _6245 = asuint(_6242);
                        float _6251 = (((_6244 | _6245) & 2147483647u) == 0u) ? asfloat(_6244 & _6245) : max(_6241, _6242);
                        uint _6252 = asuint(_6251);
                        uint _6271;
                        if (_5495)
                        {
                            float _6253 = (-0.5f) + _6239;
                            float _6255 = (-0.4000000059604644775390625f) + abs(_6253);
                            float _6261 = 5.000000476837158203125f * (((asuint(_6255) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _6255));
                            uint _6262 = asuint(_6261);
                            _6271 = asuint((((_6262 | _6252) & 2147483647u) == 0u) ? asfloat(_6262 & _6252) : max(_6261, _6251));
                        }
                        else
                        {
                            _6271 = _6252;
                        }
                        uint _6275 = (_5500 > asfloat(_6271)) ? (2u | _6234) : _6234;
                        float _6276 = mad(_5624, _5995, _5693);
                        float _6278 = mad(_5625, _5996, _5694);
                        float _6280 = mad(_5626, _5997, _5695);
                        float _6282 = abs(_6276);
                        float _6283 = abs(_6278);
                        uint _6285 = asuint(_6282);
                        uint _6286 = asuint(_6283);
                        float _6292 = (((_6285 | _6286) & 2147483647u) == 0u) ? asfloat(_6285 & _6286) : max(_6282, _6283);
                        uint _6293 = asuint(_6292);
                        uint _6312;
                        if (_5495)
                        {
                            float _6294 = (-0.5f) + _6280;
                            float _6296 = (-0.4000000059604644775390625f) + abs(_6294);
                            float _6302 = 5.000000476837158203125f * (((asuint(_6296) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _6296));
                            uint _6303 = asuint(_6302);
                            _6312 = asuint((((_6303 | _6293) & 2147483647u) == 0u) ? asfloat(_6303 & _6293) : max(_6302, _6292));
                        }
                        else
                        {
                            _6312 = _6293;
                        }
                        float _6316 = asfloat(_6167 ? asuint(_6131) : (_6166 ? asuint(_6090) : (_6165 ? asuint(_6049) : asuint(_5998))));
                        uint _6320 = firstbitlow((_5500 > asfloat(_6312)) ? (4u | _6275) : _6275);
                        bool _6321 = 1u == _6320;
                        bool _6322 = 2u == _6320;
                        bool _6323 = 3u == _6320;
                        float _6334 = 0.5f + float(int(_6320));
                        float _6341 = _6334 + asfloat(_6323 ? asuint(mad(_5641, _5996, _5710)) : (_6322 ? asuint(_6278) : (_6321 ? asuint(_6237) : asuint(_6180))));
                        uint _6342 = _6323 ? asuint(mad(_5642, _5997, _5711)) : (_6322 ? asuint(_6280) : (_6321 ? asuint(_6239) : asuint(_6185)));
                        float _6344 = 0.5f + asfloat(_6323 ? asuint(mad(_5640, _5995, _5709)) : (_6322 ? asuint(_6276) : (_6321 ? asuint(_6235) : asuint(_6178))));
                        float _6345 = 0.25f * _6341;
                        uint _11693;
                        uint _11694;
                        uint _11695;
                        uint _11696;
                        uint _11697;
                        uint _11698;
                        uint _11699;
                        uint _11700;
                        uint _11701;
                        uint _11702;
                        uint _11703;
                        uint _11704;
                        if (4294967295u == (((0.0f > _6316) ? false : (!(1.0f < _6316))) ? ((abs(asfloat(_6167 ? _6163 : (_6166 ? _6122 : (_6165 ? _6081 : _6030)))) <= 0.5f) ? 4294967295u : 0u) : 0u))
                        {
                            uint _6398;
                            uint _6399;
                            uint _6400;
                            if (heap_tex2d(min(_ht_708__106_1600, NULL_SLOT)).SampleLevel(_74, float2(_5919, _5921), 0.0f).x < asfloat(_5915))
                            {
                                float4 _6390 = heap_tex2d(min(_ht_708__106_1344, NULL_SLOT)).SampleLevel(_68, float2(_5919, _5921), 0.0f);
                                _6398 = asuint(_6390.x);
                                _6399 = asuint(_6390.y);
                                _6400 = asuint(_6390.z);
                            }
                            else
                            {
                                _6398 = 1065353216u;
                                _6399 = 1065353216u;
                                _6400 = 1065353216u;
                            }
                            float _6401 = (-1.0f) + _5726;
                            bool _6403 = 1.0f < _6401;
                            uint _6413 = min(_ht_708__106_640, NULL_SLOT);
                            uint _6423 = asuint(heap_tex2d(_6413).SampleCmpLevelZero(_75, float2(_6188, _6201), _6316).xxxx.x);
                            bool _6424 = _6164 == _6320;
                            uint _6473;
                            uint _6474;
                            uint _6475;
                            uint _6476;
                            uint _6477;
                            uint _6478;
                            if (_6424)
                            {
                                uint _6459;
                                uint _6460;
                                uint _6461;
                                uint _6462;
                                uint _6463;
                                if (_6403)
                                {
                                    bool _11540;
                                    uint _6425 = 0u;
                                    uint _6427 = 1065353216u;
                                    uint _6429 = _6423;
                                    uint _6428;
                                    uint _6430;
                                    uint _6436;
                                    uint _6446;
                                    uint _6448;
                                    bool _6457;
                                    for (;;)
                                    {
                                        float _6431 = 1.0f / _6401;
                                        float _6432 = _6341 - _6183;
                                        float _6433 = _6344 - _6188;
                                        float _6435 = asfloat(_6342) - _6316;
                                        _6436 = asuint(_6435);
                                        float _6437 = 0.25f * _6432;
                                        float _6438 = asfloat(_6427);
                                        float _6439 = _6438 * _6431;
                                        float _6443 = _6439;
                                        float _6444 = 1.0f + _6438;
                                        _6428 = asuint(_6444);
                                        float _6445 = mad(_6443, _6433, _6188);
                                        _6446 = asuint(_6445);
                                        float _6447 = mad(_6437, _6443, _6201);
                                        _6448 = asuint(_6447);
                                        float _6456 = heap_tex2d(_6413).SampleCmpLevelZero(_75, float2(_6445, _6447), mad(_6443, _6435, _6316)).xxxx.x + asfloat(_6429);
                                        _6430 = asuint(_6456);
                                        _6457 = _6444 >= _6401;
                                        if (_6457)
                                        {
                                            _11540 = false;
                                            break;
                                        }
                                        else
                                        {
                                            uint _6426 = _6425 + 1u;
                                            if (_6426 < 4096u)
                                            {
                                                _6425 = _6426;
                                                _6427 = _6428;
                                                _6429 = _6430;
                                                continue;
                                            }
                                            else
                                            {
                                                _11540 = true;
                                                break;
                                            }
                                        }
                                    }
                                    if (_11540)
                                    {
                                        _11534 = false;
                                        _11554 = _792;
                                        _11556 = _792;
                                        _11558 = _792;
                                        _11560 = _792;
                                        _11562 = _792;
                                        _11564 = _792;
                                        _11566 = _792;
                                        _11568 = _792;
                                        _11570 = _792;
                                        _11572 = _792;
                                        _11574 = _792;
                                        _11576 = _792;
                                        _11578 = _792;
                                        _11580 = _792;
                                        _11582 = _792;
                                        _11584 = _792;
                                        _11586 = _792;
                                        _11588 = _792;
                                        _11590 = _792;
                                        _11592 = _792;
                                        _11594 = _792;
                                        _11596 = _792;
                                        _11598 = _792;
                                        break;
                                    }
                                    _6459 = _6448;
                                    _6460 = _6446;
                                    _6461 = _6436;
                                    _6462 = _6428;
                                    _6463 = _6430;
                                }
                                else
                                {
                                    _6459 = _5660;
                                    _6460 = _5662;
                                    _6461 = _5983;
                                    _6462 = _5980;
                                    _6463 = _6423;
                                }
                                float _6471 = heap_tex2d(_6413).SampleCmpLevelZero(_75, float2(_6344, _6345), asfloat(_6342)).xxxx.x + asfloat(_6463);
                                _6473 = asuint(_6471);
                                _6474 = _6459;
                                _6475 = _6460;
                                _6476 = _6461;
                                _6477 = _6462;
                                _6478 = _6463;
                            }
                            else
                            {
                                _6473 = _5658;
                                _6474 = _5660;
                                _6475 = _5662;
                                _6476 = _5983;
                                _6477 = _5980;
                                _6478 = _6423;
                            }
                            uint _6700;
                            uint _6701;
                            uint _6702;
                            if (_6424)
                            {
                                _6700 = _6473;
                                _6701 = _6478;
                                _6702 = _5915;
                            }
                            else
                            {
                                uint _6689;
                                uint _6690;
                                if (_6403)
                                {
                                    uint _6482;
                                    uint _6484;
                                    uint _6684;
                                    bool _11542;
                                    uint _6479 = 0u;
                                    uint _6481 = _6478;
                                    uint _6483 = 1065353216u;
                                    float _6492;
                                    float _6512;
                                    float _6513;
                                    float _6514;
                                    uint _6517;
                                    uint _6520;
                                    float _6522;
                                    uint _6523;
                                    float _6534;
                                    uint _6535;
                                    for (;;)
                                    {
                                        float _6486 = asfloat(_6477) - _1153;
                                        float _6487 = 1.0f / _6401;
                                        float _6488 = _6486 * _5928;
                                        float _6491 = _6488;
                                        _6492 = asfloat(_6483);
                                        float _6493 = _6492 * _6487;
                                        float _6497 = _6493;
                                        float _6498 = _5976 * _6491;
                                        float _6503 = _5978 * _6491;
                                        float _6507 = _5981 * _6491;
                                        _6512 = mad(_6497, _6498, asfloat(_6476));
                                        _6513 = mad(_6497, _6503, _5984);
                                        _6514 = mad(_6497, _6507, _5989);
                                        float _6516 = mad(_5592, _6512, asfloat(_6473));
                                        _6517 = asuint(_6516);
                                        float _6519 = mad(_5593, _6513, asfloat(_6474));
                                        _6520 = asuint(_6519);
                                        _6522 = mad(_5594, _6514, asfloat(_6475));
                                        _6523 = asuint(_6522);
                                        float _6524 = abs(_6516);
                                        float _6525 = abs(_6519);
                                        uint _6527 = asuint(_6524);
                                        uint _6528 = asuint(_6525);
                                        _6534 = (((_6527 | _6528) & 2147483647u) == 0u) ? asfloat(_6527 & _6528) : max(_6524, _6525);
                                        _6535 = asuint(_6534);
                                        uint _6554;
                                        if (_5495)
                                        {
                                            float _6536 = (-0.5f) + _6522;
                                            float _6538 = (-0.4000000059604644775390625f) + abs(_6536);
                                            float _6544 = 5.000000476837158203125f * (((asuint(_6538) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _6538));
                                            uint _6545 = asuint(_6544);
                                            _6554 = asuint((((_6545 | _6535) & 2147483647u) == 0u) ? asfloat(_6545 & _6535) : max(_6544, _6534));
                                        }
                                        else
                                        {
                                            _6554 = _6535;
                                        }
                                        uint _6568;
                                        if (_5500 > asfloat(_6554))
                                        {
                                            uint _6557 = 1324u + _288;
                                            _6568 = (asuint(asfloat(heap_raw(_278).Load<uint>((min(((_6557 < _288) ? 1324u : _6557), 2147483584u) >> 2u) * 4 + 0))) == 1065353216u) ? 9u : 8u;
                                        }
                                        else
                                        {
                                            _6568 = 8u;
                                        }
                                        float _6569 = mad(_5608, _6512, _5676);
                                        float _6571 = mad(_5609, _6513, _5677);
                                        float _6573 = mad(_5610, _6514, _5678);
                                        float _6575 = abs(_6569);
                                        float _6576 = abs(_6571);
                                        uint _6578 = asuint(_6575);
                                        uint _6579 = asuint(_6576);
                                        float _6585 = (((_6578 | _6579) & 2147483647u) == 0u) ? asfloat(_6578 & _6579) : max(_6575, _6576);
                                        uint _6586 = asuint(_6585);
                                        uint _6605;
                                        if (_5495)
                                        {
                                            float _6587 = (-0.5f) + _6573;
                                            float _6589 = (-0.4000000059604644775390625f) + abs(_6587);
                                            float _6595 = 5.000000476837158203125f * (((asuint(_6589) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _6589));
                                            uint _6596 = asuint(_6595);
                                            _6605 = asuint((((_6596 | _6586) & 2147483647u) == 0u) ? asfloat(_6596 & _6586) : max(_6595, _6585));
                                        }
                                        else
                                        {
                                            _6605 = _6586;
                                        }
                                        uint _6609 = (_5500 > asfloat(_6605)) ? (2u | _6568) : _6568;
                                        float _6610 = mad(_5624, _6512, _5693);
                                        float _6612 = mad(_5625, _6513, _5694);
                                        float _6614 = mad(_5626, _6514, _5695);
                                        float _6616 = abs(_6610);
                                        float _6617 = abs(_6612);
                                        uint _6619 = asuint(_6616);
                                        uint _6620 = asuint(_6617);
                                        float _6626 = (((_6619 | _6620) & 2147483647u) == 0u) ? asfloat(_6619 & _6620) : max(_6616, _6617);
                                        uint _6627 = asuint(_6626);
                                        uint _6646;
                                        if (_5495)
                                        {
                                            float _6628 = (-0.5f) + _6614;
                                            float _6630 = (-0.4000000059604644775390625f) + abs(_6628);
                                            float _6636 = 5.000000476837158203125f * (((asuint(_6630) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _6630));
                                            uint _6637 = asuint(_6636);
                                            _6646 = asuint((((_6637 | _6627) & 2147483647u) == 0u) ? asfloat(_6637 & _6627) : max(_6636, _6626));
                                        }
                                        else
                                        {
                                            _6646 = _6627;
                                        }
                                        float _6651 = 1.0f + _6492;
                                        _6484 = asuint(_6651);
                                        uint _6652 = firstbitlow((_5500 > asfloat(_6646)) ? (4u | _6609) : _6609);
                                        bool _6653 = 1u == _6652;
                                        bool _6654 = 2u == _6652;
                                        bool _6655 = 3u == _6652;
                                        float _6666 = 0.5f + float(int(_6652));
                                        float _6673 = _6666 + asfloat(_6655 ? asuint(mad(_5641, _6513, _5710)) : (_6654 ? asuint(_6612) : (_6653 ? asuint(_6571) : _6520)));
                                        float _6676 = 0.5f + asfloat(_6655 ? asuint(mad(_5640, _6512, _5709)) : (_6654 ? asuint(_6610) : (_6653 ? asuint(_6569) : _6517)));
                                        float _6677 = 0.25f * _6673;
                                        float4 _6682 = heap_tex2d(_6413).SampleCmpLevelZero(_75, float2(_6676, _6677), asfloat(_6655 ? asuint(mad(_5642, _6514, _5711)) : (_6654 ? asuint(_6614) : (_6653 ? asuint(_6573) : _6523)))).xxxx;
                                        float _6683 = _6682.x;
                                        _6684 = asuint(_6683);
                                        float _6686 = _6683 + asfloat(_6481);
                                        _6482 = asuint(_6686);
                                        if (_6651 >= _6401)
                                        {
                                            _11542 = false;
                                            break;
                                        }
                                        else
                                        {
                                            uint _6480 = _6479 + 1u;
                                            if (_6480 < 4096u)
                                            {
                                                _6479 = _6480;
                                                _6481 = _6482;
                                                _6483 = _6484;
                                                continue;
                                            }
                                            else
                                            {
                                                _11542 = true;
                                                break;
                                            }
                                        }
                                    }
                                    if (_11542)
                                    {
                                        _11534 = false;
                                        _11554 = _792;
                                        _11556 = _792;
                                        _11558 = _792;
                                        _11560 = _792;
                                        _11562 = _792;
                                        _11564 = _792;
                                        _11566 = _792;
                                        _11568 = _792;
                                        _11570 = _792;
                                        _11572 = _792;
                                        _11574 = _792;
                                        _11576 = _792;
                                        _11578 = _792;
                                        _11580 = _792;
                                        _11582 = _792;
                                        _11584 = _792;
                                        _11586 = _792;
                                        _11588 = _792;
                                        _11590 = _792;
                                        _11592 = _792;
                                        _11594 = _792;
                                        _11596 = _792;
                                        _11598 = _792;
                                        break;
                                    }
                                    _6689 = _6482;
                                    _6690 = _6684;
                                }
                                else
                                {
                                    _6689 = _6478;
                                    _6690 = _5915;
                                }
                                float _6698 = heap_tex2d(_6413).SampleCmpLevelZero(_75, float2(_6344, _6345), asfloat(_6342)).xxxx.x + asfloat(_6689);
                                _6700 = asuint(_6698);
                                _6701 = _6689;
                                _6702 = _6690;
                            }
                            float _6703 = asfloat(_6700);
                            float _6704 = _6703 * _5928;
                            float _6707 = _6704;
                            float _6708 = asfloat(_6398);
                            float _6709 = _6707 * _6708;
                            uint _6714 = asuint(_6709);
                            float _6715 = asfloat(_6399);
                            float _6716 = _6707 * _6715;
                            uint _6720 = asuint(_6716);
                            float _6721 = asfloat(_6400);
                            float _6722 = _6707 * _6721;
                            uint _6726 = asuint(_6722);
                            _11693 = _6714;
                            _11694 = _6720;
                            _11695 = _6726;
                            _11696 = _6720;
                            _11697 = _6714;
                            _11698 = _6726;
                            _11699 = _6477;
                            _11700 = _5977;
                            _11701 = _5990;
                            _11702 = _6701;
                            _11703 = asuint(_6401);
                            _11704 = _6702;
                        }
                        else
                        {
                            _11693 = _4874;
                            _11694 = _4874;
                            _11695 = _4874;
                            _11696 = _4874;
                            _11697 = _4874;
                            _11698 = _4874;
                            _11699 = _5980;
                            _11700 = _5977;
                            _11701 = _5990;
                            _11702 = _5920;
                            _11703 = _5922;
                            _11704 = _5915;
                        }
                        _6734 = _11693;
                        _6735 = _11694;
                        _6736 = _11695;
                        _6737 = _11696;
                        _6738 = _11697;
                        _6739 = _11698;
                        _6740 = _11699;
                        _6741 = _11700;
                        _6742 = _11701;
                        _6743 = _11702;
                        _6744 = _11703;
                        _6745 = _11704;
                    }
                    else
                    {
                        _6734 = _5766;
                        _6735 = _5912;
                        _6736 = _5914;
                        _6737 = asuint(_5726);
                        _6738 = _5658;
                        _6739 = _5660;
                        _6740 = _5818;
                        _6741 = _5900;
                        _6742 = _5859;
                        _6743 = _5920;
                        _6744 = _5922;
                        _6745 = _5915;
                    }
                    uint _11673;
                    uint _11676;
                    uint _11679;
                    uint _11682;
                    uint _11685;
                    uint _11688;
                    if (_5923)
                    {
                        _11673 = _6734;
                        _11676 = _6735;
                        _11679 = _6736;
                        _11682 = _6737;
                        _11685 = _6738;
                        _11688 = _6739;
                    }
                    else
                    {
                        float _6746 = asfloat(_6745);
                        uint _11672;
                        uint _11675;
                        uint _11678;
                        uint _11681;
                        uint _11684;
                        uint _11687;
                        if (4294967295u == (((1.0f < _6746) ? false : (!(0.0f > _6746))) ? ((abs(asfloat(_5904 ? _6741 : (_5903 ? _6742 : (_5902 ? _6740 : _6734)))) <= 0.5f) ? 4294967295u : 0u) : 0u))
                        {
                            float _6773 = asfloat(_6743);
                            float _6774 = asfloat(_6744);
                            float4 _6776 = heap_tex2d(min(_ht_708__106_2144, NULL_SLOT)).SampleLevel(_74, float2(_6773, _6774), 0.0f);
                            uint _6862;
                            uint _6863;
                            uint _6864;
                            if (_6746 <= _6776.y)
                            {
                                uint _6819;
                                uint _6820;
                                uint _6821;
                                if (heap_tex2d(min(_ht_708__106_1600, NULL_SLOT)).SampleLevel(_74, float2(_6773, _6774), 0.0f).x < _6746)
                                {
                                    float4 _6811 = heap_tex2d(min(_ht_708__106_1344, NULL_SLOT)).SampleLevel(_68, float2(_6773, _6774), 0.0f);
                                    _6819 = asuint(_6811.x);
                                    _6820 = asuint(_6811.y);
                                    _6821 = asuint(_6811.z);
                                }
                                else
                                {
                                    _6819 = 1065353216u;
                                    _6820 = 1065353216u;
                                    _6821 = 1065353216u;
                                }
                                uint _11690;
                                uint _11691;
                                uint _11692;
                                if (_6746 >= _6776.x)
                                {
                                    float4 _6838 = heap_tex2d(min(_ht_708__106_640, NULL_SLOT)).SampleCmpLevelZero(_75, float2(_6773, _6774), _6746).xxxx;
                                    float _6839 = _6838.x;
                                    float _6840 = asfloat(_6819);
                                    float _6841 = _6839 * _6840;
                                    float _6847 = asfloat(_6820);
                                    float _6848 = _6839 * _6847;
                                    float _6853 = asfloat(_6821);
                                    float _6854 = _6839 * _6853;
                                    _11690 = asuint(_6841);
                                    _11691 = asuint(_6848);
                                    _11692 = asuint(_6854);
                                }
                                else
                                {
                                    _11690 = _6819;
                                    _11691 = _6820;
                                    _11692 = _6821;
                                }
                                _6862 = _11690;
                                _6863 = _11691;
                                _6864 = _11692;
                            }
                            else
                            {
                                _6862 = 0u;
                                _6863 = 0u;
                                _6864 = 0u;
                            }
                            _11672 = _6862;
                            _11675 = _6863;
                            _11678 = _6864;
                            _11681 = _6863;
                            _11684 = _6862;
                            _11687 = _6864;
                        }
                        else
                        {
                            _11672 = _4874;
                            _11675 = _4874;
                            _11678 = _4874;
                            _11681 = _4874;
                            _11684 = _4874;
                            _11687 = _4874;
                        }
                        _11673 = _11672;
                        _11676 = _11675;
                        _11679 = _11678;
                        _11682 = _11681;
                        _11685 = _11684;
                        _11688 = _11687;
                    }
                    _11674 = _11673;
                    _11677 = _11676;
                    _11680 = _11679;
                    _11683 = _11682;
                    _11686 = _11685;
                    _11689 = _11688;
                }
                else
                {
                    _11674 = 1065353216u;
                    _11677 = 1065353216u;
                    _11680 = 1065353216u;
                    _11683 = _4874;
                    _11686 = _4874;
                    _11689 = _4874;
                }
                _6871 = _11674;
                _6872 = _11677;
                _6873 = _11680;
                _6874 = _11683;
                _6875 = _11686;
                _6876 = _11689;
            }
            float _6877 = 0.00012500000593718141317367553710938f * _1696;
            float _6881 = asfloat(_6874) - _5403;
            float _6883 = asfloat(_6875) - _5403;
            float _6885 = asfloat(_6876) - _5403;
            float _6887 = mad(_1283, _6881, _5403);
            uint _6888 = 1024u + _752;
            float _6896 = asfloat(heap_raw(_742).Load<uint>((min(((_6888 < _752) ? 1024u : _6888), 2147483584u) >> 2u) * 4 + 0));
            uint _6897 = 1028u + _752;
            uint _6914 = _ht_708__106_192;
            bool _6916 = (_6914 >> 31u) != 0u;
            uint _6919 = min((_6916 ? HEAP_VIEW_SLOT : _6914), NULL_SLOT);
            uint _6929 = _hs_708__106_192;
            uint _6930 = 8u + _6929;
            float _6937 = asfloat(heap_raw(_6919).Load<uint>((min(((_6930 < _6929) ? 8u : _6930), 2147483584u) >> 2u) * 4 + 0));
            uint _6938 = 1996u + _752;
            uint _6947 = 2000u + _752;
            uint _6955 = 2004u + _752;
            float _6963 = asfloat(heap_raw(_742).Load<uint>((min(((_6955 < _752) ? 2004u : _6955), 2147483584u) >> 2u) * 4 + 0));
            float _6964 = 0.25f * log2(_6877);
            float _6966 = mad(_6963, _3784, asfloat(heap_raw(_742).Load<uint>((min(((_6938 < _752) ? 1996u : _6938), 2147483584u) >> 2u) * 4 + 0)));
            float _6967 = mad(_6963, _3783, asfloat(heap_raw(_742).Load<uint>((min(((_6947 < _752) ? 2000u : _6947), 2147483584u) >> 2u) * 4 + 0)));
            float4 _6982 = heap_tex2d_array(min(_ht_708__106_992, NULL_SLOT)).SampleLevel(_68, float3(_6966, _6967, 0.0f), 0.0f);
            float4 _7000 = heap_tex2d_array(min(_ht_708__106_1152, NULL_SLOT)).SampleLevel(_68, float3(_6966, _6967, 0.0f), 0.0f);
            float _7002 = _7000.x;
            float _7003 = _7000.y;
            float _7004 = _7000.z;
            uint _7014 = _ht_708__106_352;
            bool _7016 = (_7014 >> 31u) != 0u;
            uint _7019 = min((_7016 ? HEAP_VIEW_SLOT : _7014), NULL_SLOT);
            uint _7029 = _hs_708__106_352;
            uint _7030 = 144u + _7029;
            float _7037 = asfloat(heap_raw(_7019).Load<uint>((min(((_7030 < _7029) ? 144u : _7030), 2147483584u) >> 2u) * 4 + 0));
            uint _7038 = 148u + _7029;
            float _7046 = asfloat(heap_raw(_7019).Load<uint>((min(((_7038 < _7029) ? 148u : _7038), 2147483584u) >> 2u) * 4 + 0));
            uint _7047 = 152u + _7029;
            float _7055 = asfloat(heap_raw(_7019).Load<uint>((min(((_7047 < _7029) ? 152u : _7047), 2147483584u) >> 2u) * 4 + 0));
            uint _7056 = 156u + _7029;
            float _7064 = asfloat(heap_raw(_7019).Load<uint>((min(((_7056 < _7029) ? 156u : _7056), 2147483584u) >> 2u) * 4 + 0));
            float4 _7080 = heap_tex1d(min(_ht_708__106_2848, NULL_SLOT)).SampleLevel(_68, exp2(_6964), 0.0f);
            float _7081 = _7080.x;
            float _7082 = _7080.y;
            float _7083 = _7080.z;
            uint _7087 = min((_129 + 1104u), 2147483584u) >> 2u;
            float4 _7100 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_7087 << 2u)));
            float _7101 = _7100.x;
            float _7102 = _7100.y;
            float _7103 = _7100.z;
            float4 _7112 = asfloat(uint4(_792, _792, _792, heap_raw(_130).Load<uint>(((min((_129 + 2144u), 2147483584u) >> 2u) + 3u) * 4 + 0)));
            float _7113 = _7112.w;
            uint _7121 = _ht_708__105_0;
            bool _7123 = (_7121 >> 31u) != 0u;
            uint _7126 = min((_7123 ? HEAP_VIEW_SLOT : _7121), NULL_SLOT);
            uint _7136 = _hs_708__105_0;
            uint _7137 = 328u + _7136;
            uint _7146 = 332u + _7136;
            uint _7155 = 336u + _7136;
            float _7164 = asfloat(heap_raw(_7126).Load<uint>((min(((_7146 < _7136) ? 332u : _7146), 2147483584u) >> 2u) * 4 + 0)) + (-1.0f);
            float _7165 = asfloat(heap_raw(_7126).Load<uint>((min(((_7155 < _7136) ? 336u : _7155), 2147483584u) >> 2u) * 4 + 0)) + (-1.0f);
            float _7166 = asfloat(_4855);
            float _7167 = mad(_7164, _7166, 1.0f);
            float _7168 = mad(_7165, _7166, 1.0f);
            float _7169 = _6982.y - _7003;
            float _7170 = _6982.x - _7002;
            float _7171 = 0.886227548122406005859375f * _7003;
            float _7173 = _6982.z - _7004;
            float _7174 = _7113 * _1696;
            float _7178 = clamp(_7174, 0.0f, 1.0f);
            float _7179 = 0.886227548122406005859375f * _7169;
            float _7180 = 0.886227548122406005859375f * _7002;
            float _7181 = _6937 * _7171;
            float _7186 = 0.886227548122406005859375f * _7170;
            float _7187 = 0.886227548122406005859375f * _7173;
            float _7188 = _6937 * _7179;
            float _7192 = _6937 * _7180;
            float _7196 = 0.886227548122406005859375f * _7004;
            float _7197 = _6937 * _7186;
            float _7201 = asfloat(heap_raw(_7126).Load<uint>((min(((_7137 < _7136) ? 328u : _7137), 2147483584u) >> 2u) * 4 + 0)) + (-1.0f);
            float _7202 = mad(_7188, _7178, _7181);
            float _7203 = _6937 * _7187;
            float _7207 = _6937 * _7196;
            float _7211 = mad(_7197, _7178, _7192);
            float _7212 = mad(_7201, _7166, 1.0f);
            float _7213 = _7202 * _4873;
            float _7216 = _7213;
            float _7219 = mad(_7203, _7178, _7207);
            float _7220 = _7211 * _4873;
            float _7223 = _7220;
            uint _7225 = 240u + _7029;
            float _7232 = asfloat(heap_raw(_7019).Load<uint>((min(((_7225 < _7029) ? 240u : _7225), 2147483584u) >> 2u) * 4 + 0));
            float _7233 = _7216 * _7216;
            float _7234 = log2(mad(asfloat(heap_raw(_742).Load<uint>((min(((_6897 < _752) ? 1028u : _6897), 2147483584u) >> 2u) * 4 + 0)), _1686, 1.0f));
            float _7235 = _7219 * _4873;
            float _7238 = _7235;
            float _7240 = _7101 * _7212;
            float _7244 = _7240;
            float _7245 = _7103 * _7168;
            float _7249 = _7245;
            float _7251 = _7102 * _7167;
            float _7255 = _7251;
            float _7256 = _7244 * _7081;
            float _7260 = _7256;
            float _7261 = _7249 * _7083;
            float _7265 = _7261;
            float _7267 = _7255 * _7082;
            float _7271 = _7267;
            float _7272 = _6896 * _7234;
            float _7276 = _7272;
            float _7277 = mad(_1283, _6885, _5403);
            float _7278 = mad(_1283, _6883, _5403);
            float _7279 = sqrt(mad(_7238, _7238, mad(_7223, _7223, _7233)));
            float _7280 = _7064 * _7265;
            float _7284 = _7280;
            float _7285 = _7064 * _7271;
            float _7288 = _7285;
            float _7289 = _7064 * _7260;
            float _7292 = _7289;
            uint _7394;
            uint _7395;
            uint _7396;
            if (1.0f > _7276)
            {
                float _7298 = asfloat(heap_raw(_6919).Load<uint>((min(_6929, 2147483584u) >> 2u) * 4 + 0));
                uint _7299 = 1012u + _752;
                float _7310 = 1.0f / float(asuint(asfloat(heap_raw(_742).Load<uint>((min(((_7299 < _752) ? 1012u : _7299), 2147483584u) >> 2u) * 4 + 0))));
                float _7311 = _7276 - _7310;
                float _7313 = (-0.949999988079071044921875f) + _7276;
                float _7319 = 19.999996185302734375f * _7313;
                float _7321 = clamp(_7319, 0.0f, 1.0f);
                float4 _7336 = heap_tex3d(min(_ht_708__106_2528, NULL_SLOT)).SampleLevel(_68, float3(_532, _515, ((asuint(_7311) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _7311)), 0.0f);
                float _7341 = 0.886227548122406005859375f * _7336.z;
                float _7343 = 0.886227548122406005859375f * _7336.y;
                float _7345 = 0.886227548122406005859375f * _7336.x;
                float _7350 = ((asuint(_7341) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _7341);
                float _7354 = ((asuint(_7343) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _7343);
                float _7358 = ((asuint(_7345) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _7345);
                float _7359 = (-0.0f) - _7298;
                float _7361 = _7298 * _7350;
                float _7367 = _7298 * _7354;
                float _7372 = _7298 * _7358;
                float _7376 = mad(mad(_7359, _7350, _7219), _7321, _7361);
                float _7377 = mad(mad(_7359, _7354, _7202), _7321, _7367);
                float _7378 = mad(mad(_7359, _7358, _7211), _7321, _7372);
                float _7379 = _7376 * _4873;
                float _7384 = _7377 * _4873;
                float _7389 = _7378 * _4873;
                _7394 = asuint(_7384);
                _7395 = asuint(_7389);
                _7396 = asuint(_7379);
            }
            else
            {
                _7394 = asuint(_7216);
                _7395 = asuint(_7223);
                _7396 = asuint(_7238);
            }
            bool _7398 = 0.0f < asfloat(_3434);
            float3 _7407 = asfloat(uint3(_792, _792, heap_raw(_130).Load<uint>(((min((_129 + 2576u), 2147483584u) >> 2u) + 2u) * 4 + 0)));
            float _7408 = _7407.z;
            float _7409 = asfloat(_3769);
            float _7410 = _7408 * _7409;
            float _7414 = _7410;
            float _7415 = asfloat(_7394);
            float _7416 = _7414 * _7415;
            float _7420 = _7416;
            float _7421 = asfloat(_7395);
            float _7422 = _7414 * _7421;
            float _7425 = _7422;
            float _7426 = asfloat(_7396);
            float _7427 = _7414 * _7426;
            float _7430 = _7427;
            float _7431 = _2065 * _7420;
            float _7436 = _2065 * _7425;
            float _7440 = _2065 * _7430;
            uint _7485;
            uint _7486;
            uint _7487;
            if (_7398)
            {
                float _7449 = asfloat(heap_raw(_130).Load<uint>((min((_129 + 1008u), 2147483584u) >> 2u) * 4 + 0));
                float4 _7465 = heap_tex3d(min(_ht_708__106_3104, NULL_SLOT)).SampleLevel(_70, float3(mad(_7449, _1695, 0.5f), mad(_7449, _1694, 0.5f), _1723), 0.0f);
                float _7467 = _7465.x;
                float _7468 = _7465.y;
                float _7469 = _7465.z;
                float _7470 = _6937 * _7467;
                float _7475 = _6937 * _7468;
                float _7480 = _6937 * _7469;
                _7485 = asuint(_7480);
                _7486 = asuint(_7475);
                _7487 = asuint(_7470);
            }
            else
            {
                _7485 = 0u;
                _7486 = 0u;
                _7487 = 0u;
            }
            float _7488 = asfloat(_5183);
            float _7489 = asfloat(_5182);
            float _7490 = asfloat(_5181);
            float _7497 = (((_5183 | _5182) & 2147483647u) == 0u) ? asfloat(_5183 & _5182) : max(_7488, _7489);
            uint _7499 = asuint(_7497);
            uint _7509 = min((_129 + 2368u), 2147483584u) >> 2u;
            float4 _7517 = asfloat(uint4(_792, _792, heap_raw(_130).Load<uint>((_7509 + 2u) * 4 + 0), heap_raw(_130).Load<uint>((_7509 + 3u) * 4 + 0)));
            float _7521 = mad(_7517.z, (((_7499 | _5181) & 2147483647u) == 0u) ? asfloat(_7499 & _5181) : max(_7497, _7490), -1.0f) * (-2.0f);
            float _7522 = clamp(_7521, 0.0f, 1.0f);
            float _7523 = _7522 * _4867;
            float _7527 = _7523;
            float _7530 = (-0.0f) - _7527;
            float _7531 = mad(_7530, _7527, 1.0f);
            float _7533 = 1.5f * log2(mad(_1415, _7527, mad(_7527, _7527, 1.0f)));
            float _7535 = 1.0f / exp2(_7533);
            float _7536 = _7531 * _7535;
            float _7541 = 0.079577468335628509521484375f * (_7536);
            uint _7567;
            uint _7568;
            uint _7569;
            if (0.0f < _4898)
            {
                float _7543 = 0.3125f * (_4859 ? (_4900) : _4899);
                float4 _7546 = heap_tex2d(_1454).SampleLevel(_68, float2(_7543, _1557), 0.0f);
                float _7548 = _7546.x;
                float _7549 = _7546.y;
                float _7550 = _7546.z;
                float _7551 = _7548 * _4898;
                float _7557 = _7549 * _4898;
                float _7562 = _7550 * _4898;
                _7567 = asuint(_7562);
                _7568 = asuint(_7557);
                _7569 = asuint(_7551);
            }
            else
            {
                _7567 = 0u;
                _7568 = 0u;
                _7569 = 0u;
            }
            bool _7570 = 0.0f < _4910;
            float _7571 = 1.25f * _1723;
            float _7573 = clamp(_7571, 0.0f, 1.0f);
            float _7574 = _1588 * _4910;
            float _7579 = _1592 * _4910;
            float _7583 = _1596 * _4910;
            float _7587 = asfloat(_7569);
            float _7589 = _7570 ? mad(_7574, _7573, _7587) : _7587;
            float _7590 = asfloat(_7568);
            float _7592 = _7570 ? mad(_7579, _7573, _7590) : _7590;
            float _7593 = asfloat(_7567);
            float _7595 = _7570 ? mad(_7583, _7573, _7593) : _7593;
            float _7596 = _7278 * _5412;
            float _7600 = _7596;
            float _7601 = _5412 + (-0.5f);
            float _7602 = _7601 * 2.0f;
            float _7603 = clamp(_7602, 0.0f, 1.0f);
            float _7604 = _6887 * _5412;
            float _7607 = _7604;
            float _7608 = _7409 * _1554;
            float _7611 = _7608;
            float _7612 = _7600 * _7260;
            float _7615 = _7612;
            float _7616 = _7603 * _7589;
            float _7621 = _7607 * _7271;
            float _7624 = _7621;
            float _7625 = mad(_7603, _7589, _7541);
            float _7626 = mad(_7603, _7592, _7541);
            float _7627 = _7232 * _7615;
            float _7631 = _7627;
            float _7632 = _7603 * _7592;
            float _7636 = _7603 * _7595;
            float _7640 = mad(_7603, _7595, _7541);
            float _7641 = _7611 * _7278;
            float _7644 = _7641;
            float _7645 = _7631 * _7625;
            float _7650 = _7611 * _6887;
            float _7652 = _7650;
            float _7653 = _7232 * _7624;
            float _7656 = _7653;
            float _7657 = _7611 * _7277;
            float _7660 = _7657;
            float _7661 = _7644 * _7212;
            float _7664 = _7661;
            float _7665 = _7277 * _5412;
            float _7667 = _7665;
            float _7668 = _7652 * _7167;
            float _7671 = _7668;
            float _7672 = _7656 * _7626;
            float _7677 = _7660 * _7168;
            float _7680 = _7677;
            float _7681 = _7664 * _7279;
            float _7685 = _7681;
            float _7686 = _7667 * _7265;
            float _7689 = _7686;
            float _7690 = 1.0f - _5412;
            float _7691 = _7671 * _7279;
            float _7694 = _7691;
            float _7695 = _7680 * _7279;
            float _7698 = _7695;
            float _7699 = _7037 * _7685;
            float _7703 = _7699;
            float _7704 = mad(0.5f, _7690, _5412);
            float _7705 = _7232 * _7689;
            float _7708 = _7705;
            float _7709 = _7046 * _7694;
            float _7713 = _7709;
            float _7714 = _7055 * _7698;
            float _7718 = _7714;
            float _7719 = _7703 * _7704;
            float _7724 = _7708 * _7640;
            float _7729 = _7713 * _7704;
            float _7733 = _7718 * _7704;
            uint _8985;
            uint _8986;
            uint _8987;
            if (_7398)
            {
                float _7746 = (((_1642 | _1645) & 2147483647u) == 0u) ? asfloat(_1642 & _1645) : max(asfloat(_1642), asfloat(_1645));
                uint _7748 = asuint(_7746);
                float _7755 = (-0.0f) - _1686;
                float _7756 = 0.00019999999494757503271102905273438f * _7755;
                float _7758 = _7756 + 1.0f;
                float _7760 = sqrt((((_7748 | _1647) & 2147483647u) == 0u) ? asfloat(_7748 & _1647) : max(_7746, asfloat(_1647)));
                float _7761 = 8.0f * clamp(_7758, 0.0f, 1.0f);
                float _7763 = _7761 * _7760;
                float _7767 = _7763;
                uint _7768 = asuint(_7767);
                uint _7777 = uint(int((((1082130432u | _7768) & 2147483647u) == 0u) ? asfloat(1082130432u & _7768) : max(4.0f, _7767)));
                uint _8768;
                uint _8769;
                uint _8770;
                if (int(0u) < int(_7777))
                {
                    uint _7782 = min((_129 + 1184u), 2147483584u) >> 2u;
                    float3 _7792 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load3(_7782 << 2u)));
                    float _7793 = _7792.x;
                    float _7794 = _7792.y;
                    float _7795 = _7792.z;
                    float _7802 = asfloat(heap_raw(_130).Load<uint>((min((_129 + 3072u), 2147483584u) >> 2u) * 4 + 0));
                    float _7809 = asfloat(heap_raw(_130).Load<uint>((min((_129 + 3184u), 2147483584u) >> 2u) * 4 + 0));
                    float _7816 = asfloat(heap_raw(_130).Load<uint>((min((_129 + 3296u), 2147483584u) >> 2u) * 4 + 0));
                    float _7823 = asfloat(heap_raw(_130).Load<uint>((min((_129 + 3408u), 2147483584u) >> 2u) * 4 + 0));
                    uint _7827;
                    uint _7829;
                    uint _7831;
                    uint _7833;
                    bool _11544;
                    bool _11546;
                    uint _7824 = 0u;
                    uint _7826 = 0u;
                    uint _7828 = 1065353216u;
                    uint _7830 = 1065353216u;
                    uint _7832 = 1065353216u;
                    uint _7834 = 0u;
                    uint _7835;
                    float _7846;
                    float _7848;
                    float _7849;
                    float _7853;
                    float _7864;
                    bool _7868;
                    for (;;)
                    {
                        float _7837 = 0.5f + float(int(_7826));
                        float _7839 = 1.0f / float(int(_7777));
                        float _7840 = _7837 * _7839;
                        float _7844 = _7840;
                        float _7845 = _7844 * _7844;
                        _7846 = 500.0f * _7845;
                        _7835 = asuint(_7846);
                        _7848 = mad(_7794, _7846, _1694);
                        _7849 = mad(_7793, _7846, _1695);
                        float _7850 = _7848 - _770;
                        float _7851 = _7849 - _761;
                        float _7852 = _7850 * _7850;
                        _7853 = mad(_7795, _7846, _1696);
                        float _7855 = _806 + _7853;
                        float _7858 = sqrt(mad(_7855, _7855, mad(_7851, _7851, _7852))) - _806;
                        float _7859 = _7858 - _785;
                        float _7860 = _7859 * _787;
                        _7864 = clamp(((_7859 == 0.0f) || _1720) ? 0.0f : _7860, 0.0f, 1.0f);
                        _7868 = (1.0f > _7864) ? (!(0.0f < _7864)) : true;
                        uint _8718;
                        uint _8719;
                        uint _8720;
                        if (_7868)
                        {
                            _8718 = 0u;
                            _8719 = 0u;
                            _8720 = 0u;
                        }
                        else
                        {
                            float _7874 = asfloat(heap_raw(_130).Load<uint>((min((_129 + 1008u), 2147483584u) >> 2u) * 4 + 0));
                            float4 _7890 = heap_tex3d(min(_ht_708__106_832, NULL_SLOT)).SampleLevel(_70, float3(mad(_7874, _7849, 0.5f), mad(_7874, _7848, 0.5f), _7864), 0.0f);
                            float _7892 = _7890.x;
                            float _7893 = _7890.y;
                            float _7894 = _7890.z;
                            float _7895 = _7890.w;
                            uint _8683;
                            if ((0.0f < _7895) ? false : ((0.0f < _7894) ? false : ((0.0f < _7892) ? false : (!(0.0f < _7893)))))
                            {
                                _8683 = 0u;
                            }
                            else
                            {
                                uint _7906 = min((_129 + 1968u), 2147483584u) >> 2u;
                                float3 _7916 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load3(_7906 << 2u)));
                                float _7920 = _165.x;
                                float _7921 = _165.y;
                                uint _7924 = min((_129 + 1984u), 2147483584u) >> 2u;
                                float3 _7934 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load3(_7924 << 2u)));
                                uint _7953 = min(_ht_708__106_768, NULL_SLOT);
                                float4 _7957 = heap_tex3d(_7953).SampleLevel(_72, float3(mad(_7920, _7849, _7916.x), mad(_7920, _7848, _7916.y), mad(_7920, _7853, _7916.z)), 2.0f);
                                float4 _7961 = heap_tex3d(_7953).SampleLevel(_72, float3(mad(_7921, _7849, _7934.x), mad(_7921, _7848, _7934.y), mad(_7921, _7853, _7934.z)), 2.0f);
                                float _7965 = 32.0f * _7864;
                                float _7966 = clamp(_7965, 0.0f, 1.0f);
                                float _7967 = _7966 * _7892;
                                float _7971 = _7967;
                                float _7972 = _7966 * _7893;
                                float _7975 = _7972;
                                float _7976 = _7966 * _7894;
                                float _7979 = _7976;
                                float _7980 = _7966 * _7895;
                                float _7983 = _7980;
                                float _7984 = mad(_7957.x, 2.0f, -1.0f);
                                float _7985 = mad(_7957.y, 2.0f, -1.0f);
                                float _7986 = mad(_7961.y, 2.0f, -1.0f);
                                float _7987 = mad(_7961.x, 2.0f, -1.0f);
                                uint _8158;
                                if (!(0.0f < _7971))
                                {
                                    _8158 = 0u;
                                }
                                else
                                {
                                    uint _7992 = min((_129 + 2384u), 2147483584u) >> 2u;
                                    float4 _8005 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_7992 << 2u)));
                                    float _8008 = _8005.z;
                                    uint _8012 = min((_129 + 2976u), 2147483584u) >> 2u;
                                    float4 _8022 = asfloat(uint4(heap_raw(_130).Load<uint>(_8012 * 4 + 0), heap_raw(_130).Load<uint>((_8012 + 1u) * 4 + 0), _792, heap_raw(_130).Load<uint>((_8012 + 3u) * 4 + 0)));
                                    float _8023 = _8022.x;
                                    float _8024 = _8022.y;
                                    float _8025 = _8022.w;
                                    uint _8028 = min((_129 + 2992u), 2147483584u) >> 2u;
                                    float4 _8038 = asfloat(uint4(heap_raw(_130).Load<uint>(_8028 * 4 + 0), heap_raw(_130).Load<uint>((_8028 + 1u) * 4 + 0), _792, heap_raw(_130).Load<uint>((_8028 + 3u) * 4 + 0)));
                                    uint _8044 = min((_129 + 3008u), 2147483584u) >> 2u;
                                    float4 _8054 = asfloat(uint4(heap_raw(_130).Load<uint>(_8044 * 4 + 0), _792, heap_raw(_130).Load<uint>((_8044 + 2u) * 4 + 0), heap_raw(_130).Load<uint>((_8044 + 3u) * 4 + 0)));
                                    float _8055 = _8054.x;
                                    uint _8060 = min((_129 + 3024u), 2147483584u) >> 2u;
                                    float4 _8070 = asfloat(uint4(heap_raw(_130).Load<uint>(_8060 * 4 + 0), heap_raw(_130).Load<uint>((_8060 + 1u) * 4 + 0), _792, heap_raw(_130).Load<uint>((_8060 + 3u) * 4 + 0)));
                                    float _8071 = _8070.x;
                                    float _8072 = _8070.y;
                                    float _8073 = _8070.w;
                                    uint _8076 = min((_129 + 3040u), 2147483584u) >> 2u;
                                    float4 _8086 = asfloat(uint4(heap_raw(_130).Load<uint>(_8076 * 4 + 0), heap_raw(_130).Load<uint>((_8076 + 1u) * 4 + 0), _792, heap_raw(_130).Load<uint>((_8076 + 3u) * 4 + 0)));
                                    float _8090 = _8038.y - _8024;
                                    float _8091 = _8086.w - _8073;
                                    float _8092 = _8038.x - _8023;
                                    float _8093 = _8038.w - _8025;
                                    float _8094 = _8072 * _7987;
                                    float _8100 = clamp(mad(_7864, _8054.w, _8054.z), 0.0f, 1.0f);
                                    float _8101 = _8071 * _7984;
                                    float _8109 = mad(_8093, _8100, _8025);
                                    float _8110 = _8055 * _7971;
                                    float _8115 = clamp(_8110, 0.0f, 1.0f);
                                    float _8119 = _8109 * _8115;
                                    float _8123 = _8119;
                                    float _8124 = mad(mad(_8086.x, _7985, _8101), mad(_8092, _8100, _8023), mad(mad(_8086.y, _7986, _8094), mad(_8090, _8100, _8024), mad(_8091, _7971, _8073)));
                                    float _8125 = _8005.w - _8008;
                                    float _8126 = _8123 * _8124;
                                    float _8130 = _8126;
                                    float _8135 = ((asuint(_8130) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _8130);
                                    float _8136 = (-0.0f) - _8135;
                                    float _8138 = _7802 * _8135;
                                    float _8142 = _8138;
                                    float _8146 = mad(_8125, clamp(mad(abs(mad(_8136, _7802, _7971)), _8005.y, _8005.x), 0.0f, 1.0f), _8008);
                                    float _8147 = _8146 * _8142;
                                    float _8151 = _8147;
                                    _8158 = asuint(((asuint(_8151) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _8151));
                                }
                                uint _8333;
                                if (!(0.0f < _7975))
                                {
                                    _8333 = _8158;
                                }
                                else
                                {
                                    uint _8163 = min((_129 + 2384u), 2147483584u) >> 2u;
                                    float4 _8176 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_8163 << 2u)));
                                    float _8179 = _8176.z;
                                    uint _8183 = min((_129 + 3088u), 2147483584u) >> 2u;
                                    float4 _8193 = asfloat(uint4(heap_raw(_130).Load<uint>(_8183 * 4 + 0), heap_raw(_130).Load<uint>((_8183 + 1u) * 4 + 0), _792, heap_raw(_130).Load<uint>((_8183 + 3u) * 4 + 0)));
                                    float _8194 = _8193.x;
                                    float _8195 = _8193.y;
                                    float _8196 = _8193.w;
                                    uint _8199 = min((_129 + 3104u), 2147483584u) >> 2u;
                                    float4 _8209 = asfloat(uint4(heap_raw(_130).Load<uint>(_8199 * 4 + 0), heap_raw(_130).Load<uint>((_8199 + 1u) * 4 + 0), _792, heap_raw(_130).Load<uint>((_8199 + 3u) * 4 + 0)));
                                    uint _8215 = min((_129 + 3120u), 2147483584u) >> 2u;
                                    float4 _8225 = asfloat(uint4(heap_raw(_130).Load<uint>(_8215 * 4 + 0), _792, heap_raw(_130).Load<uint>((_8215 + 2u) * 4 + 0), heap_raw(_130).Load<uint>((_8215 + 3u) * 4 + 0)));
                                    float _8226 = _8225.x;
                                    uint _8231 = min((_129 + 3136u), 2147483584u) >> 2u;
                                    float4 _8241 = asfloat(uint4(heap_raw(_130).Load<uint>(_8231 * 4 + 0), heap_raw(_130).Load<uint>((_8231 + 1u) * 4 + 0), _792, heap_raw(_130).Load<uint>((_8231 + 3u) * 4 + 0)));
                                    float _8242 = _8241.x;
                                    float _8243 = _8241.y;
                                    float _8244 = _8241.w;
                                    uint _8247 = min((_129 + 3152u), 2147483584u) >> 2u;
                                    float4 _8257 = asfloat(uint4(heap_raw(_130).Load<uint>(_8247 * 4 + 0), heap_raw(_130).Load<uint>((_8247 + 1u) * 4 + 0), _792, heap_raw(_130).Load<uint>((_8247 + 3u) * 4 + 0)));
                                    float _8261 = _8209.y - _8195;
                                    float _8262 = _8257.w - _8244;
                                    float _8263 = _8209.x - _8194;
                                    float _8264 = _8209.w - _8196;
                                    float _8265 = _8243 * _7987;
                                    float _8271 = clamp(mad(_7864, _8225.w, _8225.z), 0.0f, 1.0f);
                                    float _8272 = _8242 * _7984;
                                    float _8280 = mad(_8264, _8271, _8196);
                                    float _8281 = _8226 * _7975;
                                    float _8286 = clamp(_8281, 0.0f, 1.0f);
                                    float _8290 = _8280 * _8286;
                                    float _8294 = _8290;
                                    float _8295 = mad(mad(_8257.x, _7985, _8272), mad(_8263, _8271, _8194), mad(mad(_8257.y, _7986, _8265), mad(_8261, _8271, _8195), mad(_8262, _7975, _8244)));
                                    float _8296 = _8176.w - _8179;
                                    float _8297 = _8294 * _8295;
                                    float _8301 = _8297;
                                    float _8306 = ((asuint(_8301) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _8301);
                                    float _8307 = (-0.0f) - _8306;
                                    float _8309 = _7809 * _8306;
                                    float _8313 = _8309;
                                    float _8317 = mad(_8296, clamp(mad(abs(mad(_8307, _7809, _7975)), _8176.y, _8176.x), 0.0f, 1.0f), _8179);
                                    float _8318 = _8317 * _8313;
                                    float _8322 = _8318;
                                    uint _8323 = asuint(_8322);
                                    _8333 = asuint((((_8158 | _8323) & 2147483647u) == 0u) ? asfloat(_8158 & _8323) : max(asfloat(_8158), _8322));
                                }
                                uint _8508;
                                if (!(0.0f < _7979))
                                {
                                    _8508 = _8333;
                                }
                                else
                                {
                                    uint _8338 = min((_129 + 2384u), 2147483584u) >> 2u;
                                    float4 _8351 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_8338 << 2u)));
                                    float _8354 = _8351.z;
                                    uint _8358 = min((_129 + 3200u), 2147483584u) >> 2u;
                                    float4 _8368 = asfloat(uint4(heap_raw(_130).Load<uint>(_8358 * 4 + 0), heap_raw(_130).Load<uint>((_8358 + 1u) * 4 + 0), _792, heap_raw(_130).Load<uint>((_8358 + 3u) * 4 + 0)));
                                    float _8369 = _8368.x;
                                    float _8370 = _8368.y;
                                    float _8371 = _8368.w;
                                    uint _8374 = min((_129 + 3216u), 2147483584u) >> 2u;
                                    float4 _8384 = asfloat(uint4(heap_raw(_130).Load<uint>(_8374 * 4 + 0), heap_raw(_130).Load<uint>((_8374 + 1u) * 4 + 0), _792, heap_raw(_130).Load<uint>((_8374 + 3u) * 4 + 0)));
                                    uint _8390 = min((_129 + 3232u), 2147483584u) >> 2u;
                                    float4 _8400 = asfloat(uint4(heap_raw(_130).Load<uint>(_8390 * 4 + 0), _792, heap_raw(_130).Load<uint>((_8390 + 2u) * 4 + 0), heap_raw(_130).Load<uint>((_8390 + 3u) * 4 + 0)));
                                    float _8401 = _8400.x;
                                    uint _8406 = min((_129 + 3248u), 2147483584u) >> 2u;
                                    float4 _8416 = asfloat(uint4(heap_raw(_130).Load<uint>(_8406 * 4 + 0), heap_raw(_130).Load<uint>((_8406 + 1u) * 4 + 0), _792, heap_raw(_130).Load<uint>((_8406 + 3u) * 4 + 0)));
                                    float _8417 = _8416.x;
                                    float _8418 = _8416.y;
                                    float _8419 = _8416.w;
                                    uint _8422 = min((_129 + 3264u), 2147483584u) >> 2u;
                                    float4 _8432 = asfloat(uint4(heap_raw(_130).Load<uint>(_8422 * 4 + 0), heap_raw(_130).Load<uint>((_8422 + 1u) * 4 + 0), _792, heap_raw(_130).Load<uint>((_8422 + 3u) * 4 + 0)));
                                    float _8436 = _8384.y - _8370;
                                    float _8437 = _8432.w - _8419;
                                    float _8438 = _8384.x - _8369;
                                    float _8439 = _8384.w - _8371;
                                    float _8440 = _8418 * _7987;
                                    float _8446 = clamp(mad(_7864, _8400.w, _8400.z), 0.0f, 1.0f);
                                    float _8447 = _8417 * _7984;
                                    float _8455 = mad(_8439, _8446, _8371);
                                    float _8456 = _8401 * _7979;
                                    float _8461 = clamp(_8456, 0.0f, 1.0f);
                                    float _8465 = _8455 * _8461;
                                    float _8469 = _8465;
                                    float _8470 = mad(mad(_8432.x, _7985, _8447), mad(_8438, _8446, _8369), mad(mad(_8432.y, _7986, _8440), mad(_8436, _8446, _8370), mad(_8437, _7979, _8419)));
                                    float _8471 = _8351.w - _8354;
                                    float _8472 = _8469 * _8470;
                                    float _8476 = _8472;
                                    float _8481 = ((asuint(_8476) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _8476);
                                    float _8482 = (-0.0f) - _8481;
                                    float _8484 = _7816 * _8481;
                                    float _8488 = _8484;
                                    float _8492 = mad(_8471, clamp(mad(abs(mad(_8482, _7816, _7979)), _8351.y, _8351.x), 0.0f, 1.0f), _8354);
                                    float _8493 = _8492 * _8488;
                                    float _8497 = _8493;
                                    uint _8498 = asuint(_8497);
                                    _8508 = asuint((((_8333 | _8498) & 2147483647u) == 0u) ? asfloat(_8333 & _8498) : max(asfloat(_8333), _8497));
                                }
                                uint _11671;
                                if (!(0.0f < _7983))
                                {
                                    _11671 = _8508;
                                }
                                else
                                {
                                    uint _8513 = min((_129 + 2384u), 2147483584u) >> 2u;
                                    float4 _8526 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_8513 << 2u)));
                                    float _8529 = _8526.z;
                                    uint _8533 = min((_129 + 3312u), 2147483584u) >> 2u;
                                    float4 _8543 = asfloat(uint4(heap_raw(_130).Load<uint>(_8533 * 4 + 0), heap_raw(_130).Load<uint>((_8533 + 1u) * 4 + 0), _792, heap_raw(_130).Load<uint>((_8533 + 3u) * 4 + 0)));
                                    float _8544 = _8543.x;
                                    float _8545 = _8543.y;
                                    float _8546 = _8543.w;
                                    uint _8549 = min((_129 + 3328u), 2147483584u) >> 2u;
                                    float4 _8559 = asfloat(uint4(heap_raw(_130).Load<uint>(_8549 * 4 + 0), heap_raw(_130).Load<uint>((_8549 + 1u) * 4 + 0), _792, heap_raw(_130).Load<uint>((_8549 + 3u) * 4 + 0)));
                                    uint _8565 = min((_129 + 3344u), 2147483584u) >> 2u;
                                    float4 _8575 = asfloat(uint4(heap_raw(_130).Load<uint>(_8565 * 4 + 0), _792, heap_raw(_130).Load<uint>((_8565 + 2u) * 4 + 0), heap_raw(_130).Load<uint>((_8565 + 3u) * 4 + 0)));
                                    float _8576 = _8575.x;
                                    uint _8581 = min((_129 + 3360u), 2147483584u) >> 2u;
                                    float4 _8591 = asfloat(uint4(heap_raw(_130).Load<uint>(_8581 * 4 + 0), heap_raw(_130).Load<uint>((_8581 + 1u) * 4 + 0), _792, heap_raw(_130).Load<uint>((_8581 + 3u) * 4 + 0)));
                                    float _8592 = _8591.x;
                                    float _8593 = _8591.y;
                                    float _8594 = _8591.w;
                                    uint _8597 = min((_129 + 3376u), 2147483584u) >> 2u;
                                    float4 _8607 = asfloat(uint4(heap_raw(_130).Load<uint>(_8597 * 4 + 0), heap_raw(_130).Load<uint>((_8597 + 1u) * 4 + 0), _792, heap_raw(_130).Load<uint>((_8597 + 3u) * 4 + 0)));
                                    float _8611 = _8526.w - _8529;
                                    float _8612 = _8559.y - _8545;
                                    float _8613 = _8607.w - _8594;
                                    float _8614 = _8559.x - _8544;
                                    float _8615 = _8559.w - _8546;
                                    float _8616 = _8593 * _7987;
                                    float _8622 = clamp(mad(_7864, _8575.w, _8575.z), 0.0f, 1.0f);
                                    float _8623 = _8592 * _7984;
                                    float _8632 = mad(_8615, _8622, _8546);
                                    float _8633 = _8576 * _7983;
                                    float _8638 = clamp(_8633, 0.0f, 1.0f);
                                    float _8641 = _8632 * _8638;
                                    float _8645 = _8641;
                                    float _8646 = mad(mad(_8607.x, _7985, _8623), mad(_8614, _8622, _8544), mad(mad(_8607.y, _7986, _8616), mad(_8612, _8622, _8545), mad(_8613, _7983, _8594)));
                                    float _8647 = _8645 * _8646;
                                    float _8651 = _8647;
                                    float _8656 = ((asuint(_8651) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _8651);
                                    float _8657 = (-0.0f) - _8656;
                                    float _8659 = _7823 * _8656;
                                    float _8663 = _8659;
                                    float _8667 = mad(_8611, clamp(mad(abs(mad(_8657, _7823, _7983)), _8526.y, _8526.x), 0.0f, 1.0f), _8529);
                                    float _8668 = _8667 * _8663;
                                    float _8672 = _8668;
                                    uint _8673 = asuint(_8672);
                                    _11671 = asuint((((_8508 | _8673) & 2147483647u) == 0u) ? asfloat(_8508 & _8673) : max(asfloat(_8508), _8672));
                                }
                                _8683 = _11671;
                            }
                            float _8685 = clamp(asfloat(_8683), 0.0f, 1.0f);
                            uint _8688 = min((_129 + 944u), 2147483584u) >> 2u;
                            float3 _8698 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load3(_8688 << 2u)));
                            float _8699 = _8698.x;
                            float _8700 = _8698.y;
                            float _8701 = _8698.z;
                            float _8702 = _8699 * _8685;
                            float _8708 = _8700 * _8685;
                            float _8713 = _8701 * _8685;
                            _8718 = asuint(_8713);
                            _8719 = asuint(_8708);
                            _8720 = asuint(_8702);
                        }
                        float _8722 = _7846 - asfloat(_7834);
                        float _8723 = (-1.44269502162933349609375f) * _8722;
                        float _8724 = asfloat(_8720);
                        float _8725 = _8723 * _8724;
                        float _8730 = asfloat(_8719);
                        float _8731 = _8723 * _8730;
                        float _8735 = asfloat(_8718);
                        float _8736 = _8723 * _8735;
                        float _8740 = exp2(_8725);
                        float _8741 = exp2(_8731);
                        float _8742 = exp2(_8736);
                        float _8743 = asfloat(_7832);
                        float _8744 = _8740 * _8743;
                        float _8748 = _8744;
                        _7833 = asuint(_8748);
                        float _8749 = asfloat(_7830);
                        float _8750 = _8741 * _8749;
                        float _8754 = _8750;
                        _7831 = asuint(_8754);
                        float _8756 = asfloat(_7828);
                        float _8757 = _8742 * _8756;
                        float _8761 = _8757;
                        _7829 = asuint(_8761);
                        if ((0.0f == _8761) || ((0.0f == _8754) || (0.0f == _8748)))
                        {
                            _11544 = false;
                            _11546 = false;
                            break;
                        }
                        _7827 = _7826 + 1u;
                        if (int(_7827) >= int(_7777))
                        {
                            _11544 = true;
                            _11546 = false;
                            break;
                        }
                        else
                        {
                            uint _7825 = _7824 + 1u;
                            if (_7825 < 4096u)
                            {
                                _7824 = _7825;
                                _7826 = _7827;
                                _7828 = _7829;
                                _7830 = _7831;
                                _7832 = _7833;
                                _7834 = _7835;
                                continue;
                            }
                            else
                            {
                                _11544 = _11751;
                                _11546 = true;
                                break;
                            }
                        }
                    }
                    if (_11546)
                    {
                        _11534 = false;
                        _11554 = _792;
                        _11556 = _792;
                        _11558 = _792;
                        _11560 = _792;
                        _11562 = _792;
                        _11564 = _792;
                        _11566 = _792;
                        _11568 = _792;
                        _11570 = _792;
                        _11572 = _792;
                        _11574 = _792;
                        _11576 = _792;
                        _11578 = _792;
                        _11580 = _792;
                        _11582 = _792;
                        _11584 = _792;
                        _11586 = _792;
                        _11588 = _792;
                        _11590 = _792;
                        _11592 = _792;
                        _11594 = _792;
                        _11596 = _792;
                        _11598 = _792;
                        break;
                    }
                    uint _11668;
                    uint _11669;
                    uint _11670;
                    if (_11544)
                    {
                        _11668 = _7829;
                        _11669 = _7831;
                        _11670 = _7833;
                    }
                    else
                    {
                        _11668 = _7829;
                        _11669 = _7831;
                        _11670 = _7833;
                    }
                    _8768 = _11668;
                    _8769 = _11669;
                    _8770 = _11670;
                }
                else
                {
                    _8768 = 1065353216u;
                    _8769 = 1065353216u;
                    _8770 = 1065353216u;
                }
                float _8771 = (-0.100000001490116119384765625f) + _5396;
                float _8774 = (-0.00999999977648258209228515625f) + asfloat(_8770);
                float _8777 = (-0.00999999977648258209228515625f) + asfloat(_8769);
                float _8779 = (-0.00999999977648258209228515625f) + asfloat(_8768);
                float _8780 = _8771 + (_5407);
                float _8781 = 1.01010096073150634765625f * _8774;
                float _8783 = clamp(_8781, 0.0f, 1.0f);
                float _8784 = (-0.0f) - _8774;
                float _8785 = _8784 * 1.01010096073150634765625f;
                float _8786 = _8785 + 1.0f;
                float _8788 = 1.01010096073150634765625f * _8779;
                float _8789 = clamp(_8788, 0.0f, 1.0f);
                float _8790 = (-0.0f) - _8779;
                float _8791 = _8790 * 1.01010096073150634765625f;
                float _8792 = _8791 + 1.0f;
                float _8794 = 1.01010096073150634765625f * _8777;
                float _8795 = clamp(_8794, 0.0f, 1.0f);
                float _8796 = (-0.0f) - _8777;
                float _8797 = _8796 * 1.01010096073150634765625f;
                float _8798 = _8797 + 1.0f;
                float _8800 = 1.111111164093017578125f * _8780;
                float _8802 = clamp(_8800, 0.0f, 1.0f);
                float _8812 = (((_4844 | _4843) & 2147483647u) == 0u) ? asfloat(_4844 & _4843) : max(asfloat(_4844), asfloat(_4843));
                uint _8814 = asuint(_8812);
                float _8820 = (((_8814 | _4842) & 2147483647u) == 0u) ? asfloat(_8814 & _4842) : max(_8812, asfloat(_4842));
                float _8821 = mad(0.5f, clamp(_8792, 0.0f, 1.0f), _8789);
                float _8822 = mad(0.5f, clamp(_8786, 0.0f, 1.0f), _8783);
                float _8823 = mad(0.5f, clamp(_8798, 0.0f, 1.0f), _8795);
                float _8824 = asfloat(_6871);
                float _8825 = _8802 * _8824;
                uint _8834 = min((_129 + 2080u), 2147483584u) >> 2u;
                float3 _8844 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load3(_8834 << 2u)));
                uint _8851 = min((_129 + 2096u), 2147483584u) >> 2u;
                float3 _8861 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load3(_8851 << 2u)));
                float _8865 = _8822 * _7703;
                float _8869 = _8823 * _7713;
                float _8873 = _8821 * _7718;
                float _8877 = asfloat(_6872);
                float _8879 = _8802 * _8877;
                float _8883 = asfloat(_6873);
                float _8884 = _8802 * _8883;
                float _8889 = abs(_7100.w);
                float _8890 = mad(_8889, mad(_8802, _8824, -1.0f), 1.0f);
                float _8891 = mad(_8889, mad(_8802, _8877, -1.0f), 1.0f);
                float _8892 = _7292 * _8783;
                float _8896 = _8892;
                float _8897 = _7288 * _8795;
                float _8901 = _8897;
                float _8902 = mad(_8889, mad(_8802, _8883, -1.0f), 1.0f);
                float _8903 = _8890 * _8783;
                float _8907 = (-0.0f) - _8890;
                float _8909 = _8891 * _8795;
                float _8913 = (-0.0f) - _8891;
                float _8915 = _7284 * _8789;
                float _8919 = _8915;
                float _8920 = _8902 * _8789;
                float _8927 = clamp(mad(_8820, _8844.x, _8861.x), 0.0f, 1.0f);
                float _8930 = (-0.0f) - _8902;
                float _8934 = clamp(mad(_8820, _8844.z, _8861.z), 0.0f, 1.0f);
                float _8935 = _8927 * _1558;
                float _8941 = asfloat(_7487);
                float _8942 = _8934 * _8941;
                float _8947 = mad(0.3183098733425140380859375f, clamp(mad(_8820, _8844.y, _8861.y), 0.0f, 1.0f), _8935);
                float _8948 = _8947 + (_7616);
                float _8949 = _8947 + (_7632);
                float _8950 = _8947 + (_7636);
                float _8951 = _8896 * _8948;
                float _8956 = _8901 * _8949;
                float _8961 = _8919 * _8950;
                float _8966 = asfloat(_7486);
                float _8967 = _8934 * _8966;
                float _8971 = asfloat(_7485);
                float _8972 = _8934 * _8971;
                _8985 = asuint(mad(_8972, mad(0.75f, mad(_8930, _8789, 1.0f), _8920), mad(_8961, _8884, _8873)));
                _8986 = asuint(mad(_8967, mad(0.75f, mad(_8913, _8795, 1.0f), _8909), mad(_8956, _8879, _8869)));
                _8987 = asuint(mad(_8942, mad(0.75f, mad(_8907, _8783, 1.0f), _8903), mad(_8951, _8825, _8865)));
            }
            else
            {
                _8985 = 0u;
                _8986 = 0u;
                _8987 = 0u;
            }
            uint _8991 = min((_129 + 2176u), 2147483584u) >> 2u;
            float3 _9001 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load3(_8991 << 2u)));
            uint _9018 = min((_129 + 2224u), 2147483584u) >> 2u;
            float4 _9031 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_9018 << 2u)));
            uint _9039 = min((_129 + 2240u), 2147483584u) >> 2u;
            float4 _9052 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_9039 << 2u)));
            float _9055 = _9052.z;
            float _9057 = 1.0f / asfloat(uint3(_792, _792, heap_raw(_130).Load<uint>(((min((_129 + 2208u), 2147483584u) >> 2u) + 2u) * 4 + 0))).z;
            uint _9063 = min((_129 + 2256u), 2147483584u) >> 2u;
            float4 _9076 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_9063 << 2u)));
            float _9079 = _9076.z;
            float _9080 = _9076.w;
            float _9081 = _1696 * _9057;
            float _9087 = 1.0f + log2(_9081);
            float _9088 = _7517.w + _9087;
            float4 _9108 = heap_tex2d(min(_ht_708__106_2112, NULL_SLOT)).SampleLevel(_73, float2(mad(_9031.z, _1695, _9031.x), mad(_9031.w, _1694, _9031.y)), ((asuint(_9088) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _9088));
            uint _9116 = min((_129 + 2192u), 2147483584u) >> 2u;
            float4 _9127 = asfloat(uint4(_792, heap_raw(_130).Load<uint>((_9116 + 1u) * 4 + 0), heap_raw(_130).Load<uint>((_9116 + 2u) * 4 + 0), heap_raw(_130).Load<uint>((_9116 + 3u) * 4 + 0)));
            float _9130 = _9127.w;
            float _9131 = _3783 * _3783;
            uint _9135 = min((_129 + 2880u), 2147483584u) >> 2u;
            float4 _9146 = asfloat(uint4(_792, heap_raw(_130).Load<uint>((_9135 + 1u) * 4 + 0), heap_raw(_130).Load<uint>((_9135 + 2u) * 4 + 0), heap_raw(_130).Load<uint>((_9135 + 3u) * 4 + 0)));
            float _9152 = _9052.w - _9055;
            float _9155 = 1.0f - mad(_9127.z, _1696, _9127.y);
            float _9159 = log2(clamp(_9155, 0.0f, 1.0f));
            float _9160 = mad(_9152, clamp(mad(sqrt(mad(_3791, _3791, mad(_3784, _3784, _9131))), _9052.x, _9052.y), 0.0f, 1.0f), _9055);
            float _9161 = _9130 * _9159;
            float _9166 = exp2(_9161);
            float _9167 = mad(_9001.x, _9108.x, _9146.y);
            float _9168 = mad(_9001.y, _9108.y, _9146.z);
            float _9169 = mad(_9001.z, _9108.z, _9146.w);
            float _9170 = _9166 * _9167;
            float _9174 = _9170;
            float _9175 = _9166 * _9168;
            float _9178 = _9175;
            float _9179 = _9166 * _9169;
            float _9182 = _9179;
            float _9183 = _9174 * _9160;
            float _9187 = _9183;
            float _9188 = _9178 * _9160;
            float _9191 = _9188;
            float _9192 = _9182 * _9160;
            float _9195 = _9192;
            uint _9216;
            if (_9079 == (-1.0f))
            {
                _9216 = 1065353216u;
            }
            else
            {
                float _9196 = _1694 - _9076.y;
                float _9197 = _1695 - _9076.x;
                float _9198 = 1.0f - _9080;
                float _9199 = _9196 * _9196;
                float _9202 = 1.0f / _9198;
                float _9203 = (-0.0f) - _9080;
                float _9204 = mad(_9079, sqrt(mad(_9197, _9197, _9199)), _9203);
                float _9205 = _9204 * _9202;
                float _9210 = clamp(_9205, 0.0f, 1.0f);
                float _9211 = (-2.0f) * _9210;
                float _9212 = _9211 + 3.0f;
                float _9213 = _9210 * _9210;
                _9216 = asuint(mad(_9213, _9212, 9.9999997473787516355514526367188e-05f));
            }
            float _9217 = asfloat(_9216);
            float _9218 = _9191 * _9217;
            float _9222 = _9218;
            float _9224 = _7430 + (_7733);
            float _9225 = (-0.25f) + _5412;
            float _9227 = _9187 * _9217;
            float _9230 = _9227;
            float _9231 = _9195 * _9217;
            float _9234 = _9231;
            float _9235 = _7425 + (_7719);
            float _9236 = _2159 * _6887;
            float _9239 = _9236;
            float _9240 = asfloat(_5395 ? _4874 : 1065353216u);
            float _9242 = _9222 * _7409;
            float _9246 = 1.33333337306976318359375f * _9225;
            float _9248 = clamp(_9246, 0.0f, 1.0f);
            float _9249 = _7420 + (_7729);
            float _9252 = _2155 * _7278;
            float _9255 = _9252;
            float _9256 = _2135 * _7277;
            float _9259 = _9256;
            float _9260 = _9230 * _7409;
            float _9264 = _9234 * _7409;
            uint _9269 = 1224u + _288;
            float _9277 = asfloat(heap_raw(_278).Load<uint>((min(((_9269 < _288) ? 1224u : _9269), 2147483584u) >> 2u) * 4 + 0));
            float _9279 = _9239 * _9248;
            float _9283 = _9279;
            float _9285 = asfloat(_8986);
            float _9286 = asfloat(_4843);
            float _9287 = _9285 * _9286;
            float _9292 = asfloat(_8987);
            float _9293 = asfloat(_4844);
            float _9294 = _9292 * _9293;
            float _9300 = _9255 * _9248;
            float _9303 = _9300;
            float _9305 = asfloat(_8985);
            float _9306 = asfloat(_4842);
            float _9307 = _9305 * _9306;
            float _9313 = _9259 * _9248;
            float _9316 = _9313;
            float _9318 = asfloat(_4841);
            float _9319 = _9293 + _9318;
            float _9320 = asfloat(_4840);
            float _9321 = _9286 + _9320;
            float _9322 = asfloat(_4839);
            float _9323 = _9306 + _9322;
            float _9330 = _9319 + _7488;
            uint _9331 = asuint(_9330);
            float _9332 = _9321 + _7489;
            uint _9333 = asuint(_9332);
            float _9334 = min(_9283, 0.0f);
            bool _9342 = (asuint(_9277) & 2147483647u) > 2139095040u;
            float _9347 = asfloat((((asuint(_9283) & 2147483647u) > 2139095040u) || _9342) ? asuint(min(_9334, _9277)) : asuint(max(_9334, min(max(_9283, 0.0f), _9277))));
            float _9348 = min(_9303, 0.0f);
            float _9359 = asfloat((((asuint(_9303) & 2147483647u) > 2139095040u) || _9342) ? asuint(min(_9348, _9277)) : asuint(max(_9348, min(max(_9303, 0.0f), _9277))));
            float _9360 = min(_9316, 0.0f);
            float _9371 = asfloat((((asuint(_9316) & 2147483647u) > 2139095040u) || _9342) ? asuint(min(_9360, _9277)) : asuint(max(_9360, min(max(_9316, 0.0f), _9277))));
            float _9374 = _9347 * _7409;
            float _9378 = _1684 + _1663;
            _1619 = asuint(_9378);
            float _9379 = _9359 * _7409;
            float _9384 = _9371 * _7409;
            float _9388 = _9323 + _7490;
            uint _9389 = asuint(_9388);
            float _9390 = asfloat(_1174);
            float _9393 = mad(_9379, _9240, mad(mad(mad(_9240, _9230, _7645), _7409, _9235), _7488, mad(mad(_9260, _9240, _7436), _9318, _9294)));
            float _9394 = mad(_9374, _9240, mad(mad(mad(_9240, _9222, _7672), _7409, _9249), _7489, mad(mad(_9242, _9240, _7431), _9320, _9287)));
            float _9395 = mad(_9384, _9240, mad(mad(mad(_9240, _9234, _7724), _7409, _9224), _7490, mad(mad(_9264, _9240, _7440), _9322, _9307)));
            float _9402 = (((_9331 | _9333) & 2147483647u) == 0u) ? asfloat(_9331 & _9333) : max(_9330, _9332);
            uint _9404 = asuint(_9402);
            float _9410 = (((_9404 | _9389) & 2147483647u) == 0u) ? asfloat(_9404 & _9389) : max(_9402, _9388);
            uint _9411 = asuint(_9410);
            float _9412 = asfloat(_5179);
            float _9421 = (((897988541u | _5179) & 2147483647u) == 0u) ? asfloat(897988541u & _5179) : max(9.9999999747524270787835121154785e-07f, _9412);
            float _9422 = asfloat(_5178);
            float _9429 = (((897988541u | _5178) & 2147483647u) == 0u) ? asfloat(897988541u & _5178) : max(9.9999999747524270787835121154785e-07f, _9422);
            float _9430 = asfloat(_5180);
            float _9437 = (((897988541u | _5180) & 2147483647u) == 0u) ? asfloat(897988541u & _5180) : max(9.9999999747524270787835121154785e-07f, _9430);
            if ((_9390 < _9378) ? (!(_1663 < _9390)) : true)
            {
                _1635 = _1634;
                _1637 = _1636;
                _1639 = _1638;
                _1641 = _1640;
                _1653 = _1652;
                _1655 = _1654;
                _1657 = _1656;
            }
            else
            {
                float _9440 = _9390 - _1663;
                float _9441 = 1.0f / _9421;
                float _9442 = (-1.44269502162933349609375f) * _9440;
                float _9443 = 1.0f / _9437;
                float _9444 = _9442 * _9412;
                float _9449 = _9442 * _9422;
                float _9453 = _9442 * _9430;
                float _9457 = 1.0f / _9429;
                float _9458 = exp2(_9444);
                float _9459 = exp2(_9449);
                float _9460 = exp2(_9453);
                float _9461 = 1.0f - _9458;
                float _9462 = 1.0f - _9459;
                float _9463 = _9461 * _9393;
                float _9467 = _9463;
                float _9468 = asfloat(_1642);
                float _9469 = _9458 * _9468;
                float _9475 = 1.0f - _9460;
                float _9476 = _9462 * _9394;
                float _9480 = _9476;
                float _9481 = _9467 * _9441;
                float _9486 = _9475 * _9395;
                float _9490 = _9486;
                float _9491 = _9480 * _9457;
                float _9496 = asfloat(_1647);
                float _9497 = _9460 * _9496;
                float _9506 = _9490 * _9443;
                float _9511 = asfloat(_1645);
                float _9512 = _9459 * _9511;
                _1635 = 1u;
                _1637 = asuint(mad(_9506, _9496, asfloat(_1616)));
                _1639 = asuint(mad(_9491, _9511, asfloat(_1614)));
                _1641 = asuint(mad(_9481, _9468, asfloat(_1612)));
                _1653 = asuint(_9497);
                _1655 = asuint(_9469);
                _1657 = asuint(_9512);
            }
            float _9524 = (-1.44269502162933349609375f) * _1684;
            float _9525 = asfloat(_3424);
            float _9526 = 1.0f / _9525;
            bool _9527 = 0.0f < _9525;
            float _9528 = asfloat(_1632);
            float _9529 = _1663 - _9528;
            float _9530 = _9524 * _9412;
            float _9535 = _9524 * _9430;
            float _9539 = _9524 * _9422;
            float _9543 = 1.0f / _9421;
            float _9544 = asfloat(_3426);
            float _9545 = _9544 * _9526;
            float _9551 = asfloat(_3423);
            float _9552 = _9551 * _9526;
            float _9557 = exp2(_9530);
            float _9558 = exp2(_9539);
            float _9560 = asfloat(_1606) + 1.0f;
            _1607 = asuint(_9560);
            float _9561 = exp2(_9535);
            float _9562 = 1.0f - _9557;
            float _9563 = 1.0f / _9437;
            float _9564 = _9562 * _9393;
            float _9568 = _9564;
            float _9569 = 1.0f - _9558;
            float _9570 = asfloat(_3425);
            float _9571 = _9570 * _9526;
            float _9576 = 1.0f - _9561;
            float _9577 = 1.0f / _9429;
            float _9578 = _9569 * _9394;
            float _9582 = _9578;
            float _9583 = _9568 * _9543;
            float _9587 = _9583;
            uint _9588 = asuint(_9587);
            float _9589 = _9576 * _9395;
            float _9593 = _9589;
            float _9594 = 1.0f / _1191;
            float _9595 = asfloat(_1642);
            _1613 = asuint(mad(_9587, _9595, asfloat(_1612)));
            float _9598 = _9557 * _9595;
            float _9602 = _9598;
            _1644 = asuint(_9602);
            float _9603 = _9593 * _9563;
            float _9607 = _9603;
            uint _9608 = asuint(_9607);
            float _9609 = _9582 * _9577;
            float _9613 = _9609;
            uint _9614 = asuint(_9613);
            float _9617 = asfloat(_1647);
            _1617 = asuint(mad(_9607, _9617, asfloat(_1616)));
            float _9626 = (((_9588 | _9614) & 2147483647u) == 0u) ? asfloat(_9588 & _9614) : max(_9587, _9613);
            uint _9628 = asuint(_9626);
            float _9634 = (((_9628 | _9608) & 2147483647u) == 0u) ? asfloat(_9628 & _9608) : max(_9626, _9607);
            uint _9635 = asuint(_9634);
            float _9636 = asfloat(_1645);
            _1615 = asuint(mad(_9613, _9636, asfloat(_1614)));
            float _9639 = _9602 * _9602;
            float _9640 = _9561 * _9617;
            float _9644 = _9640;
            _1648 = asuint(_9644);
            float _9654 = (((730643660u | _9635) & 2147483647u) == 0u) ? asfloat(730643660u & _9635) : max(9.9999999600419720025001879548654e-13f, _9634);
            float _9655 = _9378 * _9594;
            float _9660 = clamp(_9655, 0.0f, 1.0f);
            float _9661 = _9639 * _9639;
            float _9662 = _9558 * _9636;
            float _9666 = _9662;
            _1646 = asuint(_9666);
            _1627 = asuint(mad(_9654, _1663, asfloat(_1626)));
            float _9670 = _9654 + asfloat(_1620);
            _1621 = asuint(_9670);
            _1629 = asuint(mad(asfloat(_9527 ? asuint(_9545) : 0u), _9654, asfloat(_1628)));
            _1625 = asuint(mad(asfloat(_9527 ? asuint(_9571) : 0u), _9654, asfloat(_1624)));
            _1623 = asuint(mad(asfloat(_9527 ? asuint(_9552) : 0u), _9654, asfloat(_1622)));
            _1633 = asuint(mad(_9661, _9529, _9528));
            float _9682 = _9654 + asfloat(_1630);
            _1631 = asuint(_9682);
            uint _9924;
            if (1.0f > _9660)
            {
                float _9684 = _1328 + (-1.0f);
                uint _9688 = min((_129 + 2464u), 2147483584u) >> 2u;
                float4 _9701 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_9688 << 2u)));
                float _9702 = _9701.x;
                float _9703 = _9701.y;
                float _9705 = _9701.w;
                uint _9709 = min((_129 + 2480u), 2147483584u) >> 2u;
                float4 _9722 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load4(_9709 << 2u)));
                float _9729 = _9722.w;
                float3 _9738 = asfloat(uint3(_792, _792, heap_raw(_130).Load<uint>(((min((_129 + 2496u), 2147483584u) >> 2u) + 2u) * 4 + 0)));
                float _9739 = _9738.z;
                float _9748 = float(asuint(_9722.y));
                float _9749 = float(asuint(_9722.x));
                float _9750 = float(asuint(_9722.z));
                float _9751 = log2(mad(_9701.z, _9378, 1.0f));
                float _9752 = (-1.0f) + _9748;
                float _9754 = _9748 * _515;
                float _9758 = (-1.0f) + _9749;
                float _9760 = _9749 * _532;
                float _9764 = (-1.0f) + _9750;
                float _9766 = floor(_9754);
                float _9768 = floor(_9760);
                float _9770 = _9705 * _9751;
                float _9774 = _9770;
                uint _9776 = asuint(_9752) | asuint(_9766);
                float _9781 = _1327 + (-1.0f);
                uint _9783 = asuint(_9758) | asuint(_9768);
                float _9788 = _9750 * _9774;
                float _9813 = floor(_9788);
                float _9815 = asfloat(_1658);
                float _9816 = 1.0f - _9815;
                uint _9820 = asuint(_9764) | asuint(_9813);
                float _9831 = (((_1644 | _1646) & 2147483647u) == 0u) ? asfloat(_1644 & _1646) : max(_9602, _9666);
                uint _9833 = asuint(_9831);
                uint _9840 = uint(int(((_9820 & 2147483647u) == 0u) ? asfloat(_9820) : min(_9764, _9813)));
                float _9841 = 1.0f - ((((_9833 | _1648) & 2147483647u) == 0u) ? asfloat(_9833 & _1648) : max(_9831, _9644));
                float _9858 = float(int(_9840));
                float _9859 = _9702 * _9378;
                float _9863 = _9739 * _9858;
                float _9867 = _9863;
                float _9869 = _9729 * _9867;
                float _9875 = (-1.0f) + exp2(_9859);
                float _9876 = _9703 * _9875;
                float _9882 = (-1.0f) + exp2(_9869);
                float _9883 = mad(clamp(_9876, 0.0f, 1.0f), mad(mad(_9660, _9781, 1.0f), _1326, -0.100000001490116119384765625f), 0.100000001490116119384765625f);
                float _9885 = (-0.0f) - asfloat(heap_raw(_130).Load<uint>((min((_129 + 2512u), 2147483584u) >> 2u) * 4 + 0));
                float _9886 = mad(_9882, _9885, _9378);
                float _9892 = (-0.0f) - clamp(_9816, 0.0f, 1.0f);
                float _9894 = clamp(mad(_9892, _9660, heap_tex3d(min(_ht_708__106_1120, NULL_SLOT)).SampleLevel(_68, float3(_532, _515, _9774), 0.0f).x), 0.0f, 1.0f);
                float _9895 = mad(0.100000001490116119384765625f, _9841, 1.0f);
                float _9896 = mad(_9684, _9894, 1.0f);
                float _9897 = _9815 - _9894;
                float _9904 = heap_tex3d(min(_ht_708__106_1696, NULL_SLOT)).Load(int4(uint3(uint(int(((_9783 & 2147483647u) == 0u) ? asfloat(_9783) : min(_9758, _9768))), uint(int(((_9776 & 2147483647u) == 0u) ? asfloat(_9776) : min(_9752, _9766))), _9840), 0u)).x - (((asuint(_9886) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _9886));
                float _9905 = _9896 * _9883;
                float _9909 = _9905;
                float _9911 = _9895 * _9904;
                float _9915 = _9911;
                uint _9918 = asuint(_9909) | asuint(_9915);
                _1659 = asuint(((asuint(_9897) & 2147483647u) == 0u) ? 0.0f : max(0.0f, _9897));
                _9924 = asuint(((_9918 & 2147483647u) == 0u) ? asfloat(_9918) : min(_9909, _9915));
            }
            else
            {
                _1659 = _1658;
                _9924 = _1685;
            }
            _1662 = asuint((((1036831949u | _9924) & 2147483647u) == 0u) ? asfloat(1036831949u & _9924) : max(0.100000001490116119384765625f, asfloat(_9924)));
            if (_602)
            {
                uint _9933 = 576u + _752;
                uint _9942 = 592u + _752;
                uint _9951 = 596u + _752;
                float _9959 = asfloat(heap_raw(_742).Load<uint>((min(((_9951 < _752) ? 596u : _9951), 2147483584u) >> 2u) * 4 + 0));
                float _9960 = 1.0f / asfloat(heap_raw(_742).Load<uint>((min(((_9933 < _752) ? 576u : _9933), 2147483584u) >> 2u) * 4 + 0));
                float _9961 = 68.0f * asfloat(heap_raw(_742).Load<uint>((min(((_9942 < _752) ? 592u : _9942), 2147483584u) >> 2u) * 4 + 0));
                float _9963 = asfloat(_1649);
                float _9964 = _9963 * _9960;
                float _9970 = _9378 * _9960;
                float _9976 = log2(mad(clamp(_9964, 0.0f, 1.0f), _9959, 1.0f));
                float _9977 = log2(mad(clamp(_9970, 0.0f, 1.0f), _9959, 1.0f));
                float _9978 = _9961 * _9976;
                float _9983 = _9961 * _9977;
                uint _9987 = uint(int(_9978));
                uint _9988 = uint(int(_9983));
                if (int(_9987) < int(_9988))
                {
                    uint _9990 = _1613 & 2147483647u;
                    float _9996 = asfloat(((_9990 == 2143289344u) || (_9990 == 2139095040u)) ? 0u : _1613);
                    uint _9997 = _1615 & 2147483647u;
                    float _10002 = asfloat(((_9997 == 2143289344u) || (_9997 == 2139095040u)) ? 0u : _1615);
                    uint _10003 = _1617 & 2147483647u;
                    float _10008 = asfloat(((_10003 == 2143289344u) || (_10003 == 2139095040u)) ? 0u : _1617);
                    uint _10009 = _1644 & 2147483647u;
                    float _10014 = asfloat(((_10009 == 2143289344u) || (_10009 == 2139095040u)) ? 0u : _1644);
                    uint _10015 = _1646 & 2147483647u;
                    float _10020 = asfloat(((_10015 == 2143289344u) || (_10015 == 2139095040u)) ? 0u : _1646);
                    uint _10021 = _1648 & 2147483647u;
                    float _10026 = asfloat(((_10021 == 2143289344u) || (_10021 == 2139095040u)) ? 0u : _1648);
                    bool _11548;
                    uint _10027 = 0u;
                    uint _10029 = _9987;
                    uint _10030;
                    bool _10061;
                    for (;;)
                    {
                        heap_rwt3d(min(_ht_708__105_384, NULL_SLOT))[uint3(_432, _433, _10029)] = float4(_9996, _10002, _10008, 0.0f);
                        heap_rwt3d(min(_ht_708__105_352, NULL_SLOT))[uint3(_432, _433, _10029)] = float4(_10014, _10020, _10026, 1.0f);
                        _10030 = 1u + _10029;
                        _10061 = _10030 == _9988;
                        if (_10061)
                        {
                            _11548 = false;
                            break;
                        }
                        else
                        {
                            uint _10028 = _10027 + 1u;
                            if (_10028 < 4096u)
                            {
                                _10027 = _10028;
                                _10029 = _10030;
                                continue;
                            }
                            else
                            {
                                _11548 = true;
                                break;
                            }
                        }
                    }
                    if (_11548)
                    {
                        _11534 = false;
                        _11554 = _1607;
                        _11556 = _792;
                        _11558 = _1613;
                        _11560 = _1615;
                        _11562 = _1617;
                        _11564 = _1619;
                        _11566 = _1621;
                        _11568 = _1623;
                        _11570 = _1625;
                        _11572 = _1627;
                        _11574 = _1629;
                        _11576 = _1631;
                        _11578 = _1633;
                        _11580 = _1635;
                        _11582 = _1637;
                        _11584 = _1639;
                        _11586 = _1641;
                        _11588 = _1644;
                        _11590 = _1646;
                        _11592 = _1648;
                        _11594 = _1653;
                        _11596 = _1655;
                        _11598 = _1657;
                        break;
                    }
                }
            }
            _1609 = _1608 + 1u;
            float _10076 = asfloat(_1651);
            _1611 = (_9378 > _1122) ? _1610 : asuint((((_1610 | _9411) & 2147483647u) == 0u) ? asfloat(_1610 & _9411) : max(asfloat(_1610), _9410));
            if ((int(_1609) > int(9999u)) ? false : (((0.0f < _10076) || (0.0f > _10076)) ? false : ((_9378 > _1103) ? false : ((_1190 >= _9644) ? ((_1190 >= _9666) ? (!(_1190 >= _9602)) : true) : true))))
            {
                uint _1605 = _1604 + 1u;
                if (_1605 < 4096u)
                {
                    _1604 = _1605;
                    _1606 = _1607;
                    _1608 = _1609;
                    _1610 = _1611;
                    _1612 = _1613;
                    _1614 = _1615;
                    _1616 = _1617;
                    _1618 = _1619;
                    _1620 = _1621;
                    _1622 = _1623;
                    _1624 = _1625;
                    _1626 = _1627;
                    _1628 = _1629;
                    _1630 = _1631;
                    _1632 = _1633;
                    _1634 = _1635;
                    _1636 = _1637;
                    _1638 = _1639;
                    _1640 = _1641;
                    _1642 = _1644;
                    _1645 = _1646;
                    _1647 = _1648;
                    _1649 = _1619;
                    _1650 = _1651;
                    _1652 = _1653;
                    _1654 = _1655;
                    _1656 = _1657;
                    _1658 = _1659;
                    _1660 = _1662;
                    continue;
                }
                else
                {
                    _11534 = false;
                    _11554 = _1607;
                    _11556 = _1611;
                    _11558 = _1613;
                    _11560 = _1615;
                    _11562 = _1617;
                    _11564 = _1619;
                    _11566 = _1621;
                    _11568 = _1623;
                    _11570 = _1625;
                    _11572 = _1627;
                    _11574 = _1629;
                    _11576 = _1631;
                    _11578 = _1633;
                    _11580 = _1635;
                    _11582 = _1637;
                    _11584 = _1639;
                    _11586 = _1641;
                    _11588 = _1644;
                    _11590 = _1646;
                    _11592 = _1648;
                    _11594 = _1653;
                    _11596 = _1655;
                    _11598 = _1657;
                    break;
                }
            }
            else
            {
                _11534 = true;
                _11554 = _1607;
                _11556 = _1611;
                _11558 = _1613;
                _11560 = _1615;
                _11562 = _1617;
                _11564 = _1619;
                _11566 = _1621;
                _11568 = _1623;
                _11570 = _1625;
                _11572 = _1627;
                _11574 = _1629;
                _11576 = _1631;
                _11578 = _1633;
                _11580 = _1635;
                _11582 = _1637;
                _11584 = _1639;
                _11586 = _1641;
                _11588 = _1644;
                _11590 = _1646;
                _11592 = _1648;
                _11594 = _1653;
                _11596 = _1655;
                _11598 = _1657;
                break;
            }
        }
        uint _11643;
        uint _11644;
        uint _11645;
        uint _11646;
        uint _11647;
        uint _11648;
        uint _11649;
        uint _11650;
        uint _11651;
        uint _11652;
        uint _11653;
        uint _11654;
        uint _11655;
        uint _11656;
        uint _11657;
        uint _11658;
        uint _11659;
        uint _11660;
        uint _11661;
        uint _11662;
        uint _11663;
        uint _11664;
        uint _11665;
        uint _11666;
        uint _11667;
        bool _11749;
        if (_11534)
        {
            _11643 = _11556;
            _11644 = _11558;
            _11645 = _11560;
            _11646 = _11562;
            _11647 = _11566;
            _11648 = _11568;
            _11649 = _11570;
            _11650 = _11572;
            _11651 = _11574;
            _11652 = _11576;
            _11653 = _11578;
            _11654 = _11580;
            _11655 = _11582;
            _11656 = _11584;
            _11657 = _11586;
            _11658 = _11588;
            _11659 = _11590;
            _11660 = _11592;
            _11661 = _1651;
            _11662 = _11594;
            _11663 = _11596;
            _11664 = _11598;
            _11665 = _11564;
            _11666 = _11554;
            _11667 = _11564;
            _11749 = true;
        }
        else
        {
            _11643 = _792;
            _11644 = _792;
            _11645 = _792;
            _11646 = _792;
            _11647 = _792;
            _11648 = _792;
            _11649 = _792;
            _11650 = _792;
            _11651 = _792;
            _11652 = _792;
            _11653 = _792;
            _11654 = _792;
            _11655 = _792;
            _11656 = _792;
            _11657 = _792;
            _11658 = _792;
            _11659 = _792;
            _11660 = _792;
            _11661 = _792;
            _11662 = _792;
            _11663 = _792;
            _11664 = _792;
            _11665 = _792;
            _11666 = _792;
            _11667 = _792;
            _11749 = false;
        }
        _10090 = _11643;
        _10091 = _11644;
        _10092 = _11645;
        _10093 = _11646;
        _10094 = _11647;
        _10095 = _11648;
        _10096 = _11649;
        _10097 = _11650;
        _10098 = _11651;
        _10099 = _11652;
        _10100 = _11653;
        _10101 = _11654;
        _10102 = _11655;
        _10103 = _11656;
        _10104 = _11657;
        _10105 = _11658;
        _10106 = _11659;
        _10107 = _11660;
        _10108 = _11661;
        _10109 = _11662;
        _10110 = _11663;
        _10111 = _11664;
        _10112 = _11665;
        _10113 = _11666;
        _10114 = _11667;
        _11532 = _11749;
    }
    if (_11532)
    {
        bool _11550;
        if (_602)
        {
            uint _10115 = 576u + _752;
            uint _10123 = 592u + _752;
            uint _10131 = 596u + _752;
            float _10138 = asfloat(heap_raw(_742).Load<uint>((min(((_10131 < _752) ? 596u : _10131), 2147483584u) >> 2u) * 4 + 0));
            float _10139 = 1.0f / asfloat(heap_raw(_742).Load<uint>((min(((_10115 < _752) ? 576u : _10115), 2147483584u) >> 2u) * 4 + 0));
            float _10140 = asfloat(_10114);
            float _10141 = _10140 * _10139;
            float _10148 = 68.0f * asfloat(heap_raw(_742).Load<uint>((min(((_10123 < _752) ? 592u : _10123), 2147483584u) >> 2u) * 4 + 0));
            float _10149 = log2(mad(clamp(_10141, 0.0f, 1.0f), _10138, 1.0f));
            float _10150 = _10148 * _10149;
            uint _10155 = uint(int(_10150));
            bool _11753;
            if (int(68u) > int(_10155))
            {
                float _10157 = _1103 * _10139;
                float _10163 = log2(mad(clamp(_10157, 0.0f, 1.0f), _10138, 1.0f));
                float _10164 = _10148 * _10163;
                uint _10168 = uint(int(_10164));
                uint _10169 = _10091 & 2147483647u;
                float _10174 = asfloat(((_10169 == 2143289344u) || (_10169 == 2139095040u)) ? 0u : _10091);
                uint _10175 = _10092 & 2147483647u;
                float _10180 = asfloat(((_10175 == 2143289344u) || (_10175 == 2139095040u)) ? 0u : _10092);
                uint _10181 = _10093 & 2147483647u;
                float _10186 = asfloat(((_10181 == 2143289344u) || (_10181 == 2139095040u)) ? 0u : _10093);
                uint _10187 = _10105 & 2147483647u;
                float _10192 = asfloat(((_10187 == 2143289344u) || (_10187 == 2139095040u)) ? 0u : _10105);
                uint _10193 = _10106 & 2147483647u;
                float _10198 = asfloat(((_10193 == 2143289344u) || (_10193 == 2139095040u)) ? 0u : _10106);
                uint _10199 = _10107 & 2147483647u;
                float _10204 = asfloat(((_10199 == 2143289344u) || (_10199 == 2139095040u)) ? 0u : _10107);
                bool _11552;
                uint _10205 = 0u;
                uint _10207 = _10155;
                uint _10208;
                bool _10245;
                uint _ht_5209__105_384 = asuint(asfloat(table_lists.Load<uint>((min((((_105 + 384u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
                uint _ht_5209__105_352 = asuint(asfloat(table_lists.Load<uint>((min((((_105 + 352u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
                for (;;)
                {
                    uint _10210 = (int(_10207) > int(_10168)) ? 0u : 1065353216u;
                    heap_rwt3d(min(_ht_5209__105_384, NULL_SLOT))[uint3(_432, _433, _10207)] = float4(_10174, _10180, _10186, 0.0f);
                    uint _10225 = _10210 & 2147483647u;
                    heap_rwt3d(min(_ht_5209__105_352, NULL_SLOT))[uint3(_432, _433, _10207)] = float4(_10192, _10198, _10204, asfloat(((_10225 == 2143289344u) || (_10225 == 2139095040u)) ? 0u : _10210));
                    _10208 = 1u + _10207;
                    _10245 = 68u == _10208;
                    if (_10245)
                    {
                        _11552 = true;
                        break;
                    }
                    else
                    {
                        uint _10206 = _10205 + 1u;
                        if (_10206 < 4096u)
                        {
                            _10205 = _10206;
                            _10207 = _10208;
                            continue;
                        }
                        else
                        {
                            _11552 = false;
                            break;
                        }
                    }
                }
                bool _11752;
                if (_11552)
                {
                    _11752 = true;
                }
                else
                {
                    _11752 = false;
                }
                _11753 = _11752;
            }
            else
            {
                _11753 = true;
            }
            _11550 = _11753;
        }
        else
        {
            _11550 = true;
        }
        if (_11550)
        {
            float _10247 = 1.0f - _1190;
            float _10249 = asfloat(_10106) - _1190;
            float _10251 = asfloat(_10107) - _1190;
            float _10253 = asfloat(_10110) - _1190;
            float _10255 = asfloat(_10111) - _1190;
            float _10256 = 1.0f / _10247;
            uint _10257 = asuint(_10256);
            uint _10258 = 56u + _208;
            uint _10268 = (_10257 >> 23u) & 255u;
            bool _10272 = _10268 == 255u;
            bool _10273 = (_10257 & 8388607u) == 0u;
            uint _10278 = _10272 ? 9u : ((_10268 == 0u) ? (_10273 ? 6u : 7u) : 8u);
            float _10291 = asfloat(_10105) - _1190;
            float _10293 = asfloat(_10109) - _1190;
            float _10296 = asfloat((((516u >> (((!_10273) && _10272) ? uint((_10257 & 4194304u) != 0u) : (((_10257 >> 31u) != 0u) ? (11u - _10278) : _10278))) & 1u) != 0u) ? (_10257 & 2147483647u) : _10257);
            float _10297 = _10296 * _10255;
            float _10304 = _10296 * _10291;
            float _10308 = clamp(_10304, 0.0f, 1.0f);
            float _10310 = _10296 * _10251;
            float _10314 = clamp(_10310, 0.0f, 1.0f);
            float _10316 = _10296 * _10249;
            float _10320 = clamp(_10316, 0.0f, 1.0f);
            float _10322 = _10296 * _10253;
            float _10328 = _10296 * _10293;
            float _10334 = asfloat(_10112);
            uint _10513;
            uint _10514;
            uint _10515;
            uint _10516;
            uint _10517;
            uint _10518;
            uint _10519;
            uint _10520;
            uint _10521;
            if ((asfloat(heap_raw(_197).Load<uint>((min(((_10258 < _208) ? 56u : _10258), 2147483584u) >> 2u) * 4 + 0)) < _10334) ? (!(0.0f < asfloat(_10108))) : true)
            {
                _10513 = asuint(_10314);
                _10514 = asuint(_10320);
                _10515 = _10091;
                _10516 = _10092;
                _10517 = _10093;
                _10518 = _10094;
                _10519 = _10097;
                _10520 = _10100;
                _10521 = asuint(_10308);
            }
            else
            {
                uint _10340 = 1772u + _288;
                uint _10349 = 1776u + _288;
                uint _10358 = 1760u + _288;
                uint _10367 = 1764u + _288;
                float4 _10392 = heap_tex2d(min(asuint(asfloat(table_lists.Load<uint>((min((((_106 + 608u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0))), NULL_SLOT)).SampleLevel(_68, float2(mad(asfloat(heap_raw(_278).Load<uint>((min(((_10358 < _288) ? 1760u : _10358), 2147483584u) >> 2u) * 4 + 0)), mad(_10334, _603, _808), asfloat(heap_raw(_278).Load<uint>((min(((_10340 < _288) ? 1772u : _10340), 2147483584u) >> 2u) * 4 + 0))), mad(asfloat(heap_raw(_278).Load<uint>((min(((_10367 < _288) ? 1764u : _10367), 2147483584u) >> 2u) * 4 + 0)), mad(_10334, _604, _826), asfloat(heap_raw(_278).Load<uint>((min(((_10349 < _288) ? 1776u : _10349), 2147483584u) >> 2u) * 4 + 0)))), 0.0f);
                float _10394 = _10392.x;
                float _10395 = _10392.y;
                float _10396 = _10392.z;
                uint _10399 = min((_129 + 2576u), 2147483584u) >> 2u;
                float2 _10406 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load2(_10399 << 2u)));
                uint _10417 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 192u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
                bool _10419 = (_10417 >> 31u) != 0u;
                uint _10422 = min((_10419 ? HEAP_VIEW_SLOT : _10417), NULL_SLOT);
                uint _10432 = _10419 ? (_10417 << 4u) : asuint(asfloat(view_shifts.Load<uint>((min((min(_10417, 2097151u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
                uint _10433 = 8u + _10432;
                float _10440 = asfloat(heap_raw(_10422).Load<uint>((min(((_10433 < _10432) ? 8u : _10433), 2147483584u) >> 2u) * 4 + 0));
                float _10442 = clamp(mad(_10334, _10406.x, _10406.y), 0.0f, 1.0f);
                uint _10443 = asuint(_10442);
                float _10451 = (((1028443341u | _10443) & 2147483647u) == 0u) ? asfloat(1028443341u & _10443) : max(0.0500000007450580596923828125f, _10442);
                float _10452 = _10440 * _10394;
                float _10456 = _10452;
                uint _10457 = asuint(_10456);
                float _10458 = _10440 * _10395;
                float _10461 = _10458;
                uint _10462 = asuint(_10461);
                float _10463 = _10440 * _10396;
                float _10466 = _10463;
                uint _10467 = asuint(_10466);
                float _10468 = _10456 * _10308;
                float _10473 = _10461 * _10320;
                float _10478 = _10466 * _10314;
                float _10489 = (((_10457 | _10462) & 2147483647u) == 0u) ? asfloat(_10457 & _10462) : max(_10456, _10461);
                uint _10491 = asuint(_10489);
                float _10497 = (((_10491 | _10467) & 2147483647u) == 0u) ? asfloat(_10491 & _10467) : max(_10489, _10466);
                float _10511 = _10497 + asfloat(_10094);
                _10513 = 0u;
                _10514 = 0u;
                _10515 = asuint(mad(_10468, _10451, asfloat(_10091)));
                _10516 = asuint(mad(_10473, _10451, asfloat(_10092)));
                _10517 = asuint(mad(_10478, _10451, asfloat(_10093)));
                _10518 = asuint(_10511);
                _10519 = asuint(mad(_10497, _10334, asfloat(_10097)));
                _10520 = _10112;
                _10521 = 0u;
            }
            float _10524 = _807 + _807;
            bool _10525 = (0u != _10101) || (0u == _1175);
            float _10530 = asfloat(_10520);
            uint _10532 = _10520 | _417;
            uint _10584;
            uint _10585;
            uint _10586;
            if (_10524 > _416)
            {
                uint _10545 = min((_129 + 2576u), 2147483584u) >> 2u;
                float2 _10552 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load2(_10545 << 2u)));
                float _10556 = clamp(mad(_416, _10552.x, _10552.y), 0.0f, 1.0f);
                uint _10557 = asuint(_10556);
                float _10564 = (((1028443341u | _10557) & 2147483647u) == 0u) ? asfloat(1028443341u & _10557) : max(0.0500000007450580596923828125f, _10556);
                float _10565 = asfloat(_10521);
                float _10566 = _10564 * _10565;
                float _10572 = asfloat(_10514);
                float _10573 = _10564 * _10572;
                float _10578 = asfloat(_10513);
                float _10579 = _10564 * _10578;
                _10584 = asuint(_10579);
                _10585 = asuint(_10573);
                _10586 = asuint(_10566);
            }
            else
            {
                _10584 = _10513;
                _10585 = _10514;
                _10586 = _10521;
            }
            float _10587 = asfloat(_10518);
            float _10588 = 1.0f / _10587;
            bool _10589 = 0.0f < _10587;
            float _10590 = asfloat(_10099);
            float _10591 = 1.0f / _10590;
            bool _10592 = 0.0f < _10590;
            float _10601 = asfloat(_10519);
            float _10602 = _10601 * _10588;
            float _10608 = asfloat(_10098);
            float _10609 = _10608 * _10591;
            uint _10615 = _10589 ? asuint(_10602) : _10519;
            float _10618 = asfloat(_10096);
            float _10619 = _10618 * _10591;
            float _10624 = asfloat(_10095);
            float _10625 = _10624 * _10591;
            float _10631 = 0.5f - _532;
            uint _10635 = min((_129 + 2576u), 2147483584u) >> 2u;
            float2 _10642 = asfloat(WaveReadLaneFirst(heap_raw(_130).Load2(_10635 << 2u)));
            uint _10648 = min((_707 + 416u), 2147483584u) >> 2u;
            float4 _10658 = asfloat(uint4(heap_raw(_708).Load<uint>(_10648 * 4 + 0), heap_raw(_708).Load<uint>((_10648 + 1u) * 4 + 0), _792, heap_raw(_708).Load<uint>((_10648 + 3u) * 4 + 0)));
            float _10659 = _10658.x;
            float _10660 = _10658.y;
            float _10661 = _10658.w;
            uint _10664 = min((_707 + 432u), 2147483584u) >> 2u;
            float4 _10674 = asfloat(uint4(heap_raw(_708).Load<uint>(_10664 * 4 + 0), heap_raw(_708).Load<uint>((_10664 + 1u) * 4 + 0), _792, heap_raw(_708).Load<uint>((_10664 + 3u) * 4 + 0)));
            uint _10680 = min((_707 + 448u), 2147483584u) >> 2u;
            float4 _10690 = asfloat(uint4(heap_raw(_708).Load<uint>(_10680 * 4 + 0), heap_raw(_708).Load<uint>((_10680 + 1u) * 4 + 0), _792, heap_raw(_708).Load<uint>((_10680 + 3u) * 4 + 0)));
            uint _10697 = min((_707 + 464u), 2147483584u) >> 2u;
            float4 _10707 = asfloat(uint4(heap_raw(_708).Load<uint>(_10697 * 4 + 0), heap_raw(_708).Load<uint>((_10697 + 1u) * 4 + 0), _792, heap_raw(_708).Load<uint>((_10697 + 3u) * 4 + 0)));
            float _10713 = asfloat((_10589 || (0.0f > _10587)) ? _10615 : ((_10530 > _1176) ? asuint(((_10532 & 2147483647u) == 0u) ? asfloat(_10532) : min(_10530, _416)) : _417));
            uint _10725 = asuint(asfloat(table_lists.Load<uint>((min((((_106 + 192u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
            bool _10727 = (_10725 >> 31u) != 0u;
            uint _10730 = min((_10727 ? HEAP_VIEW_SLOT : _10725), NULL_SLOT);
            uint _10740 = _10727 ? (_10725 << 4u) : asuint(asfloat(view_shifts.Load<uint>((min((min(_10725, 2097151u) << 2u), 2147483584u) >> 2u) * 4 + 0)));
            uint _10741 = 4u + _10740;
            float _10748 = asfloat(heap_raw(_10730).Load<uint>((min(((_10741 < _10740) ? 4u : _10741), 2147483584u) >> 2u) * 4 + 0));
            float _10749 = 0.5f - _515;
            float _10751 = mad(_10713, _603, _808) + asfloat(_10592 ? asuint(_10609) : 0u);
            float _10753 = mad(_10713, _604, _826) + asfloat(_10592 ? asuint(_10619) : 0u);
            float _10754 = 1.0f / ((((1065353216u | _10113) & 2147483647u) == 0u) ? asfloat(1065353216u & _10113) : max(1.0f, asfloat(_10113)));
            float _10756 = mad(_10713, _605, _828) + asfloat(_10592 ? asuint(_10625) : 0u);
            float _10757 = _725 + _10751;
            float _10758 = _726 + _10753;
            float _10759 = _727 + _10756;
            float _10762 = clamp(mad(asfloat(_1174), _10642.x, _10642.y), 0.0f, 1.0f);
            uint _10763 = asuint(_10762);
            float _10764 = _10587 * _10754;
            uint _10769 = asuint(_10764);
            float _10770 = _10661 * _10757;
            float _10775 = _10659 * _10757;
            float _10779 = _10660 * _10757;
            float _10789 = (((1028443341u | _10763) & 2147483647u) == 0u) ? asfloat(1028443341u & _10763) : max(0.0500000007450580596923828125f, _10762);
            float _10793 = asfloat(_10515);
            float _10794 = _10748 * _10793;
            float _10798 = _10794;
            uint _10799 = asuint(_10798);
            float _10800 = asfloat(_10525 ? asuint(clamp(_10322, 0.0f, 1.0f)) : _10521);
            float _10801 = _10789 * _10800;
            uint _10806 = asuint(_10801);
            float _10810 = asfloat(_10525 ? asuint(clamp(_10328, 0.0f, 1.0f)) : _10513);
            float _10811 = _10789 * _10810;
            uint _10815 = asuint(_10811);
            float _10816 = asfloat(_10525 ? asuint(clamp(_10297, 0.0f, 1.0f)) : _10514);
            float _10817 = _10789 * _10816;
            uint _10821 = asuint(_10817);
            float _10822 = _10707.w + mad(_10690.w, _10759, mad(_10674.w, _10758, _10770));
            float _10823 = _10707.x + mad(_10690.x, _10759, mad(_10674.x, _10758, _10775));
            float _10824 = _10707.y + mad(_10690.y, _10759, mad(_10674.y, _10758, _10779));
            float _10825 = asfloat(_10516);
            float _10826 = _10748 * _10825;
            float _10829 = _10826;
            uint _10830 = asuint(_10829);
            float _10831 = asfloat(_10517);
            float _10832 = _10748 * _10831;
            float _10835 = _10832;
            uint _10836 = asuint(_10835);
            float _10837 = 1.0f / _10822;
            float _10838 = asfloat(_10525 ? _10104 : _10515);
            float _10839 = _10748 * _10838;
            uint _10843 = asuint(_10839);
            float _10844 = asfloat(_10525 ? _10103 : _10516);
            float _10845 = _10748 * _10844;
            uint _10849 = asuint(_10845);
            float _10850 = asfloat(_10525 ? _10102 : _10517);
            float _10851 = _10748 * _10850;
            uint _10855 = asuint(_10851);
            uint _10856 = _10799 & 2147483647u;
            uint _10862 = _10830 & 2147483647u;
            uint _10868 = _10836 & 2147483647u;
            heap_rwt2d(min(asuint(asfloat(table_lists.Load<uint>((min((((_105 + 512u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0))), NULL_SLOT))[uint2(_397, _396)] = float4(asfloat(((_10856 == 2143289344u) || (_10856 == 2139095040u)) ? 0u : _10799), asfloat(((_10862 == 2143289344u) || (_10862 == 2139095040u)) ? 0u : _10830), asfloat(((_10868 == 2143289344u) || (_10868 == 2139095040u)) ? 0u : _10836), 0.0f);
            float _10889 = 0.7153999805450439453125f * _10829;
            uint _10891 = _10843 & 2147483647u;
            uint _10897 = _10849 & 2147483647u;
            uint _10903 = _10855 & 2147483647u;
            heap_rwt2d(min(asuint(asfloat(table_lists.Load<uint>((min((((_105 + 448u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0))), NULL_SLOT))[uint2(_397, _396)] = float4(asfloat(((_10891 == 2143289344u) || (_10891 == 2139095040u)) ? 0u : _10843), asfloat(((_10897 == 2143289344u) || (_10897 == 2139095040u)) ? 0u : _10849), asfloat(((_10903 == 2143289344u) || (_10903 == 2139095040u)) ? 0u : _10855), 0.0f);
            uint _10924 = _10586 & 2147483647u;
            uint _10931 = _10585 & 2147483647u;
            uint _10938 = _10584 & 2147483647u;
            heap_rwt2d(min(asuint(asfloat(table_lists.Load<uint>((min((((_105 + 320u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0))), NULL_SLOT))[uint2(_397, _396)] = float4(asfloat(((_10924 == 2143289344u) || (_10924 == 2139095040u)) ? 0u : _10586), asfloat(((_10931 == 2143289344u) || (_10931 == 2139095040u)) ? 0u : _10585), asfloat(((_10938 == 2143289344u) || (_10938 == 2139095040u)) ? 0u : _10584), 0.0f);
            float _10959 = _10823 * _10837;
            float _10964 = _10824 * _10837;
            uint _10968 = _10806 & 2147483647u;
            uint _10974 = _10821 & 2147483647u;
            uint _10980 = _10815 & 2147483647u;
            heap_rwt2d(min(asuint(asfloat(table_lists.Load<uint>((min((((_105 + 288u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0))), NULL_SLOT))[uint2(_397, _396)] = float4(asfloat(((_10968 == 2143289344u) || (_10968 == 2139095040u)) ? 0u : _10806), asfloat(((_10974 == 2143289344u) || (_10974 == 2139095040u)) ? 0u : _10821), asfloat(((_10980 == 2143289344u) || (_10980 == 2139095040u)) ? 0u : _10815), 0.0f);
            uint _11010 = asuint((((897988541u | _10090) & 2147483647u) == 0u) ? asfloat(897988541u & _10090) : max(9.9999999747524270787835121154785e-07f, asfloat(_10090)));
            uint _11012 = asuint(mad(0.5f, _10959, _10631));
            uint _11014 = asuint(mad(-0.5f, _10964, _10749));
            float _11023 = (((_10586 | _10585) & 2147483647u) == 0u) ? asfloat(_10586 & _10585) : max(asfloat(_10586), asfloat(_10585));
            uint _11025 = asuint(_11023);
            uint _11032 = _11012 & 2147483647u;
            uint _11038 = _11014 & 2147483647u;
            uint _11044 = _10615 & 2147483647u;
            uint _11050 = _10769 & 2147483647u;
            heap_rwt2d(min(asuint(asfloat(table_lists.Load<uint>((min((((_105 + 480u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0))), NULL_SLOT))[uint2(_397, _396)] = float4(asfloat(((_11032 == 2143289344u) || (_11032 == 2139095040u)) ? 0u : _11012), asfloat(((_11038 == 2143289344u) || (_11038 == 2139095040u)) ? 0u : _11014), asfloat(((_11044 == 2143289344u) || (_11044 == 2139095040u)) ? 0u : _10615), asfloat(((_11050 == 2143289344u) || (_11050 == 2139095040u)) ? 0u : _10769));
            uint _11079 = min(asuint(asfloat(table_lists.Load<uint>((min((((_105 + 576u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0))), NULL_SLOT);
            float4 _11083 = heap_rwt2d(_11079)[uint2(_397, _396)];
            uint _11086 = asuint(_11083.y);
            uint _11088 = asuint(_11083.z);
            uint _11090 = asuint(_11083.w);
            uint _11091 = _11010 & 2147483647u;
            uint _11097 = _11086 & 2147483647u;
            uint _11103 = _11088 & 2147483647u;
            uint _11109 = _11090 & 2147483647u;
            heap_rwt2d(_11079)[uint2(_397, _396)] = float4(asfloat(((_11091 == 2143289344u) || (_11091 == 2139095040u)) ? 0u : _11010), asfloat(((_11097 == 2143289344u) || (_11097 == 2139095040u)) ? 0u : _11086), asfloat(((_11103 == 2143289344u) || (_11103 == 2139095040u)) ? 0u : _11088), asfloat(((_11109 == 2143289344u) || (_11109 == 2139095040u)) ? 0u : _11090)).x;
            uint _11126 = min(asuint(asfloat(table_lists.Load<uint>((min((((_105 + 416u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0))), NULL_SLOT);
            float4 _11129 = heap_rwt2d(_11126)[uint2(_397, _396)];
            uint _11133 = asuint(_11129.y);
            uint _11135 = asuint(_11129.z);
            uint _11137 = asuint(_11129.w);
            uint _11139 = asuint(mad(_11129.x, (((_11025 | _10584) & 2147483647u) == 0u) ? asfloat(_11025 & _10584) : max(_11023, asfloat(_10584)), mad(0.07209999859333038330078125f, _10835, mad(0.2125000059604644775390625f, _10798, _10889))));
            uint _11140 = _11139 & 2147483647u;
            uint _11146 = _11133 & 2147483647u;
            uint _11152 = _11135 & 2147483647u;
            uint _11158 = _11137 & 2147483647u;
            heap_rwt2d(_11126)[uint2(_397, _396)] = float4(asfloat(((_11140 == 2143289344u) || (_11140 == 2139095040u)) ? 0u : _11139), asfloat(((_11146 == 2143289344u) || (_11146 == 2139095040u)) ? 0u : _11133), asfloat(((_11152 == 2143289344u) || (_11152 == 2139095040u)) ? 0u : _11135), asfloat(((_11158 == 2143289344u) || (_11158 == 2139095040u)) ? 0u : _11137)).x;
            heap_rwt2d(min(asuint(asfloat(table_lists.Load<uint>((min((((_105 + 544u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0))), NULL_SLOT))[uint2(_397, _396)] = 0.0f.xxxx;
            return;
        }
    }
}

[numthreads(8, 4, 1)]
void main(SPIRV_Cross_Input stage_input)
{
    gl_WorkGroupID = stage_input.gl_WorkGroupID;
    gl_LocalInvocationID = stage_input.gl_LocalInvocationID;
    comp_main();
}
