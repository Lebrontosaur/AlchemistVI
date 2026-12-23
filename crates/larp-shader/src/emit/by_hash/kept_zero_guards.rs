// The entries of `by_hash::KEPT_ZERO_GUARDS`: data only, read by the code there (which says
// what an entry means); not part of the translator's identity (`crate::sources`): each
// program's cache key takes what applies to it (`crate::emit::rules_for`).
&[
    // The lamp shadow masks. `5cf00dc3` lost 207 of its selects to `LARP_HOST_FLOAT=59`. Moving
    // dark spots under street lamps on an A750 are what this is tried for: not yet confirmed.
    0x5cf0_0dc3_9042_edaf, // CS_GenerateShadowMasks_Checkerboard_NoHair
    0x208e_39fa_fbdf_639d, // CS_GenerateShadowMasks_Checkerboard
    0x4760_8b6c_1315_2cd1, // CS_GenerateShadowMasksCheckerboard_SampleHairScreenSpace
    0xb53d_d5ba_ea7a_c7da, // CS_GenerateShadowMasks_RaytracedCheckerboard
    0x12b0_005a_30bc_18a9, // CS_GenerateShadowMasks_Raytraced
    0x0354_6d9c_50d8_2518, // CS_DilateDenoiseInfo
    0xeb9a_057a_81d1_8c42, // CS_TraceShadowRays_ScreenSpaceOnlyFullRes
    0xe6ac_855a_4cdd_b16d, // CS_TraceShadowRays_ScreenSpaceOnlyCheckerboard
    // The tiled local-light shadows.
    0x65de_113e_23fa_4fdd, // CS_ShadowRenderTiledMisc
    0x804b_342c_b4b9_d1e9, // CS_ShadowRenderTiledMiscCB
    0x466e_c41d_3f9d_24c0, // CS_ShadowRenderTiledMiscPPPC
    0x56f3_bf2d_9388_e5a7, // CS_ShadowRenderTiledMiscCBPPPC
    0x31d7_0320_7b51_549a, // CS_ShadowRenderTiledMiscAlpha
    0xfa0b_d10a_35bf_ef3c, // CS_ShadowRenderTiledMiscAlphaPPPC
    0x240c_b516_c1af_0bc3, // CS_ShadowRenderTiledMiscHair
    0x1d44_a723_bdeb_bf27, // CS_ShadowRenderTiledMiscHairAlpha
    0xb4b0_4272_3270_7598, // CS_ShadowRenderTiledMiscHairPPPC
    0xabd7_a221_0689_8c66, // CS_ShadowRenderTiledMiscHairAlphaPPPC
    // What is drawn into the lamps' shadow maps.
    0x764c_a63d_aec9_c616, // CS_BatchCullMeshlets_ParaboloidShadows
    0xe8da_e012_dd07_a9ba, // CS_BatchCullMeshlets_ParaboloidShadows_Prev
    0x87bf_9e3f_2bf2_f052, // CS_BatchCullPreSkinnedMeshlets_ParaboloidShadows
    0xc00c_13b9_1c2a_72c5, // CS_BatchCullPreSkinnedMeshlets_ParaboloidShadows_Prev
]
