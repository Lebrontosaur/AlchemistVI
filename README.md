# AlchemistVI v2

A Windows build for running one very big Xbox Series game on an **Intel Arc A750 8 GB**.

**Tested on one PC: Arc A750 8 GB, Ryzen 5 5600, 32 GB RAM, Windows 11, 1080p.** It might work on an A580 or A770. No promises on any other GPU.

No game files included. Bring your own copy.

## What you get

- **Full-detail textures on an 8 GB card**, at 1080p with XeSS Quality and ray-traced lighting. VRAM sits around 6.4-7 GB, just under the 7.1 GB or so that Windows lets a game use.
- **16-20 real FPS in busy streets, 20-25 in quieter areas.** With 4x frame generation, that shows as roughly 60-75 on screen. The FPS cap is this GPU, not your settings, so don't expect 60 real FPS.

## New since v1

- Beach waves no longer drop you to 7 FPS. The slow part went from 107 ms to 2 ms a frame.
- Explosions and heavy smoke run much better, and the gas station explosion no longer freezes the game in my testing.
- Aiming no longer hitches every single time, only the first time in a new area.
- No more dark crawling spots under street lights.
- People's hair no longer goes bald at medium distance.
- PS5 controller: correct button labels, adaptive triggers and haptics (haptics need USB).
- Fewer black gaps with frame generation when you turn quickly.

## How to run it

1. Download the zip from **Releases** and extract all of it.
2. Open `AlchemistVI.exe` and pick your `game_scarlett_master.exe`.
3. **Wait for the shaders to finish.** The first start is long. This is normal. Don't close it.
4. In game, **F10** opens settings and **F9** shows FPS and VRAM.

If the game dies with `0x887A0006`, run `AlchemistVI.exe tdr --delay 10` once in an Administrator terminal, then reboot.

## Best settings imo for stability and performance 

| Setting | Use | Why |
|---|---|---|
| Upscaler mode | Quality | Balanced and below look noticeably worse for 1-2 FPS |
| Frame generation | 4x, or off | 2x costs nearly as much as 4x and gives you far less |
| Global illumination | **Medium, never low** | Low makes shimmering, crawling shadows |
| Draw distance | 50% | The biggest FPS setting. 100% will wreck your FPS and VRAM |
| Sun, local and soft shadows | Low | They still look great, and higher fills your VRAM |
| Ray-traced local shadows | **Low** | Known blocky shadow bug at medium and above |
| Crowds / traffic | 25% / 40% | Fewer things to draw |
| Volumetrics, reflections, particles | Low | Expensive, and hard to notice |
| Water | Medium | Low looks bad |
| Texture streaming | Low | Saves VRAM. Use medium if textures look soft |
| Motion blur, vignette, lens flares | Off | Your taste, they cost almost nothing |

Please don't set everything to ultra on an 8 GB card and then report that it's slow.

## Known problems

- With ray tracing off, the in-game phone screen is black.
- Very fast camera turns can still show small gaps with frame generation on.
- The first aim in a new area can still hitch.

## Support

There isn't any. I made this for my own PC in my own time and I'm sharing it as it is.

## Licence

GPL-3.0-or-later, see [LICENSE](LICENSE). The full source for this release is in this repo.

This is a modified version of the open-source project larp, last changed December 2026. The original notices are kept in the source.
