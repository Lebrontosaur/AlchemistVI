# Vanishing ground and flickering objects on Intel Arc

Status on 12 December 2026: **not fixed**. One part has a promising fix behind a switch, one part has no known cause.
Everything below was measured on an Arc A750 8 GB, driver 32.0.101.9175, as a Series S, ray tracing on. Nothing here was
run on Battlemage.

## What is seen

- While driving, a whole piece of road ahead is missing for a moment. In a drive with every frame saved it was gone for
  exactly two frames: the background showed through the hole, the cars stayed. It is not black, it is not drawn. The
  player sees it come back at once on getting closer, and saw it before ver17 as well.
- Objects and buildings flicker. This repeats without driving: the camera swinging left and right over two potted
  plants (marina club car park). There are two different faults in that scene:
  1. **Pieces of the pot** go missing for a frame or more, different pieces each time.
  2. **The plant** is missing steadily at some camera angles and present at others.
- Series X was reported clean, at 2-3 fps. A fault of two frames would be hard to see there, so this is no proof.

## Fault 1: pieces that flicker. Overlapping work in the culling chain

Share of frames with the pot damaged, one sweep of about 560 frames a run:

| Waits | Pot damaged, each run |
|---|---|
| ver17 default (`LARP_UAV_SYNC` off) | 0.9%, 21.6%, 9.1%, 3.8% |
| `LARP_UAV_SYNC=narrow` (ver16's default) | 1.1% |
| `LARP_UAV_SYNC=all`, `LARP_UAV_SYNC_WIDE=1` | 1.9% |
| `LARP_CULL_WAIT=chain` (new, off by default) | 0.3%, 0.0% |

`LARP_CULL_WAIT=chain` puts a full barrier before and after each dispatch of the title's culling programs
(`cullfirst::in_chain`), about 285 a frame. The frame rate stayed at about 22 fps, as with no waits; `narrow` and `all`
ran at 12-13.

Read it with care: runs of one setting vary a lot, the camera does not sweep the same angles in each, and 88-254 frames
a run could not be lined up in some of them. It needs more runs, a drive, and a check with ray tracing off before it
becomes a default. ver17 probably shows this flicker more often than ver16 did.

## Fault 2: the plant, and perhaps the road. Open

Share of frames without the plant, by where the pot stands in a 480-pixel-wide picture (the camera angle):

| Run | x 84-96 | x 96-102 | x 102-108 | x 108-145 |
|---|---|---|---|---|
| no waits (4 runs) | 100% | 87-100% | 25-53% | 0-3% |
| `LARP_CULL_WAIT=chain` (2 runs) | 100% | 97% | 44-50% | 0-2% |
| `narrow`, `all` | never turned that far | never turned that far | 0%, 8% | 0-4% |

So it follows the angle, not chance, and waits around the culling programs do not cure it. Whether the old waits do is
**not known**: those runs did not reach the angle. It looks like an object judged hidden when it is not, which would
also fit a road piece that returns when you get closer. That link is a guess.

Next steps:

1. Hold the camera still at the angle where the plant is missing, and compare `LARP_UAV_SYNC=all` there.
2. Look at what feeds the culls but is not in `in_chain`: the depth pyramid with the CPU's occlusion
   (`CS_DepthPyramidWithCpuOcclusion1-4`, `CS_InitDepthPyramidWithCpuOcclusion*`), `CS_Visibility`,
   `CS_CountVisibleMeshlets`, `CS_PackInstances`. Of the pyramid programs none was logged as made in that run.
3. Check the translation of `CS_*_BatchCull` and `CS_BatchCullMeshlets(_Prev)` for the 16-lane width of Alchemist.

## A separate find: the 45 left-out mesh shaders

They are see-through things: glass, hair, blood, see-through clothes (`AlphaPrepass`, `PedAlpha`). None draws ground.

- Why Alchemist refused them, from the D3D12 debug layer: the **pixel** shaders they are paired with use 64-bit atomics
  on typed resources, which Alchemist does not have. The mesh shaders are fine. Of 153 pipelines 109 are refused for
  that; the other 44 compile, and are left out only because the list goes by mesh shader.
- `LARP_TYPED_ATOMIC64=1` asks Intel's driver to emulate them: 109 refused becomes 0. The emulation is right for the
  unsigned maximum only, the one 64-bit operation these shaders use. With `LARP_INTEL_MESH_SKIP=0` as well, the draws
  left out fell from 23-29 a frame to 0 in one run. Whether the picture is right was not judged.
- **Do not set `LARP_INTEL_MESH_SKIP=0` on Battlemage**: a B580 lost its device in a list that drew three of them.
- About 10 indirect dispatches a frame are still left out, of four compute programs (`de63a341789daddc`,
  `e81277c8be37103b`, `e82463dae16a79ee`, `9506d52d41abfd92`).

## Switches for this work

All are off unless set: `LARP_CULL_WAIT=chain`, `LARP_TYPED_ATOMIC64=1`, and `LARP_DROP_WHO=1`, which logs each frame's
left-out draws with their shaders. `LARP_CAPTURE=<folder>` with `LARP_CAPTURE_WORLD=1` and `LARP_CAPTURE_WORLD_EVERY=1`
saves every frame, which is how the two-frame hole was found.
