# Asset register

Baseline 3679b9b. Unclear means no commercial clearance. Removal from this tree does not remove copies from public Git history or old releases. Review redistribution separately, including derived screenshots, school identity and the map data embedded in builds and server collision fixtures.

## Legacy sources

* TRYP FPV: `assets/orig/` contained UE containers and audio (ea6bd3d, 066daaf, 037da12), including unused unpanned impacts. `assets/ui/` held unused binary UE exports renamed in 00a8e2b. README extraction notes and f3d0172 document the battery, corners, direction mask, door, material and race/UI assets; see 9ccb26d for ground. Impact variants (aa1c8fe) inherited the recording rights. The old `ui_click_b/c` were project synths per e0b34ed; the base click and swap had unclear provenance. The old short gate blip appears synthesized per README, with resampled variants in b6de1ec; absent a verifiable source for that base all were replaced. Unused race rank/score samples were removed alongside the replaced countdown, race and medal sounds. Unverified files are treated as third party.
* `src/tuning.rs` optionally reads extracted floats (external TRYP_TUNING table, not shipped); `src/main.rs` uses battery offset 633, SimpleLine medal thresholds, wind preset direction/strength, DT_RatesProfiless names and values, QuarryMaster ordering and gate_band_rgb palette (issue 77). See MEDAL_T, MEDAL_N, WIND_DIR_DEG, WIND_PRESET_MULT, RATE_PROFILE_NAMES, RATE_PROFILE_MULT and the DA_ and DT_ comments and README tuning notes. No flight or scoring changes.
* Existing surface credits: ambientCG (Lennart Demes), CC0 1.0, commit 69ac167; each material links to its asset page below. Alarm synthesis and Piper voice sources: tools/alarm_sounds.py and README (e223766, b032ea2); Norman public-domain readings, Joe CC0 data/base. No external audio recordings added. See [PLACES](PLACES.md) for attribution, adaptations and database terms.

## Replacement

Removed UE binaries, unused icons, masks, textures and sounds. The menu and direction markers were already drawn in code. Replaced all active legacy WAVs with original procedural PCM and all active legacy PNGs with generated materials and signs. See tools/own_audio.py and tools/own_materials.py. The generated ground uses Gravel041 for gravel and grass, Concrete036 for concrete and snow, and Rock030 for rock and cliffs, with project-generated periodic detail. Their individual pages linked below confirm CC0 for commercial use. Old names in history and README describe earlier builds. The last map and gate data of TRYP FPV went with Alizol; of its list of maps `data/worlds.json` still keeps the order.

## Files

Path | Status | Evidence and use
---|---|---
`assets/alarms/a_10.wav` | own synthesis + Joe (CC0 data/base) | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_20.wav` | own synthesis + Joe (CC0 data/base) | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_30.wav` | own synthesis + Joe (CC0 data/base) | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_40.wav` | own synthesis + Joe (CC0 data/base) | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_50.wav` | own synthesis + Joe (CC0 data/base) | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_ap_off.wav` | own synthesis | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_bank_angle.wav` | own synthesis + Joe (CC0 data/base) | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_chime.wav` | own synthesis | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_crc.wav` | own synthesis | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_dont_sink.wav` | own synthesis + Joe (CC0 data/base) | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_pull_up.wav` | own synthesis + Joe (CC0 data/base) | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_retard.wav` | own synthesis + Joe (CC0 data/base) | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_sink_rate.wav` | own synthesis + Joe (CC0 data/base) | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_stall.wav` | own synthesis + Joe (CC0 data/base) | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_terrain.wav` | own synthesis + Joe (CC0 data/base) | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_10.wav` | own synthesis + Norman (public domain) | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_20.wav` | own synthesis + Norman (public domain) | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_30.wav` | own synthesis + Norman (public domain) | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_40.wav` | own synthesis + Norman (public domain) | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_50.wav` | own synthesis + Norman (public domain) | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_ap_off.wav` | own synthesis | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_bank_angle.wav` | own synthesis + Norman (public domain) | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_bell.wav` | own synthesis | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_caution.wav` | own synthesis | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_clacker.wav` | own synthesis | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_dont_sink.wav` | own synthesis + Norman (public domain) | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_pull_up.wav` | own synthesis + Norman (public domain) | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_shaker.wav` | own synthesis | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_sink_rate.wav` | own synthesis + Norman (public domain) | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_terrain.wav` | own synthesis + Norman (public domain) | alarms.rs; tools/alarm_sounds.py
`assets/audio/arm_dn.wav` | own | main.rs; tools/own_audio.py
`assets/audio/arm_up.wav` | own | main.rs; tools/own_audio.py
`assets/audio/challenge_lose.wav` | own | main.rs; tools/own_audio.py
`assets/audio/challenge_start.wav` | own | main.rs; tools/own_audio.py
`assets/audio/challenge_win.wav` | own | main.rs; tools/own_audio.py
`assets/audio/dirt_C.wav` | own | main.rs; tools/own_audio.py
`assets/audio/dirt_L40.wav` | own | main.rs; tools/own_audio.py
`assets/audio/dirt_L80.wav` | own | main.rs; tools/own_audio.py
`assets/audio/dirt_R40.wav` | own | main.rs; tools/own_audio.py
`assets/audio/dirt_R80.wav` | own | main.rs; tools/own_audio.py
`assets/audio/gate_best.wav` | own | main.rs; tools/own_audio.py
`assets/audio/gate_blip.wav` | own | main.rs; tools/own_audio.py
`assets/audio/gate_blip_s2.wav` | own | main.rs; tools/own_audio.py
`assets/audio/gate_blip_s4.wav` | own | main.rs; tools/own_audio.py
`assets/audio/gate_chime.wav` | own | main.rs; tools/own_audio.py
`assets/audio/glass_C.wav` | own | main.rs; tools/own_audio.py
`assets/audio/glass_L40.wav` | own | main.rs; tools/own_audio.py
`assets/audio/glass_L80.wav` | own | main.rs; tools/own_audio.py
`assets/audio/glass_R40.wav` | own | main.rs; tools/own_audio.py
`assets/audio/glass_R80.wav` | own | main.rs; tools/own_audio.py
`assets/audio/medal.wav` | own | main.rs; tools/own_audio.py
`assets/audio/metal_C.wav` | own | main.rs; tools/own_audio.py
`assets/audio/metal_L40.wav` | own | main.rs; tools/own_audio.py
`assets/audio/metal_L80.wav` | own | main.rs; tools/own_audio.py
`assets/audio/metal_R40.wav` | own | main.rs; tools/own_audio.py
`assets/audio/metal_R80.wav` | own | main.rs; tools/own_audio.py
`assets/audio/motor.wav` | own | main.rs; tools/quad_audio.py
`assets/audio/motor_big.wav` | own | main.rs; tools/quad_audio.py
`assets/audio/music_menu.wav` | own | main.rs; tools/own_audio.py
`assets/audio/race_Fail_03.wav` | own | main.rs; tools/own_audio.py
`assets/audio/race_Finish.wav` | own | main.rs; tools/own_audio.py
`assets/audio/race_Start_Go_3.wav` | own | main.rs; tools/own_audio.py
`assets/audio/race_Start_Ready_3.wav` | own | main.rs; tools/own_audio.py
`assets/audio/rotor.wav` | own | main.rs; tools/quad_audio.py
`assets/audio/rotor_big.wav` | own | main.rs; tools/quad_audio.py
`assets/audio/stop.wav` | own | main.rs; tools/own_audio.py
`assets/audio/ui_click.wav` | own | main.rs; tools/own_audio.py
`assets/audio/ui_click_b.wav` | own | main.rs; tools/own_audio.py
`assets/audio/ui_click_c.wav` | own | main.rs; tools/own_audio.py
`assets/audio/ui_ratchet01.wav` | own | main.rs; tools/own_audio.py
`assets/audio/wind_110toEnd.wav` | own | main.rs; tools/own_audio.py
`assets/audio/wind_30to50.wav` | own | main.rs; tools/own_audio.py
`assets/audio/wind_50to70.wav` | own | main.rs; tools/own_audio.py
`assets/audio/wind_5to30.wav` | own | main.rs; tools/own_audio.py
`assets/audio/wind_70to110.wav` | own | main.rs; tools/own_audio.py
`assets/big_gate.png` | own | main.rs; tools/own_materials.py
`assets/cliff_wall.png` | own + CC0 1.0 | main.rs; tools/own_materials.py (ambientCG surfaces below)
`assets/end_gate.png` | own | main.rs; tools/own_materials.py
`assets/ground_alizol.png` | own + CC0 1.0 | main.rs; tools/own_materials.py (ambientCG surfaces below)
`assets/ground_alpine.png` | own + CC0 1.0 | main.rs; tools/own_materials.py (ambientCG surfaces below)
`assets/ground_cement.png` | own + CC0 1.0 | main.rs; tools/own_materials.py (ambientCG surfaces below)
`assets/logo.svg` | own | launcher and website; 1c90c85
`assets/look/asphalt_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/asphalt_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/blocks_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/blocks_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/brick_c.jpg` | CC0 1.0, from assets/scan/red_brick_03.jpg | look.rs; tools/look_brick.py; https://polyhaven.com/a/red_brick_03
`assets/look/brick_n.jpg` | CC0 1.0, from assets/scan/red_brick_03.jpg | look.rs; tools/look_brick.py; https://polyhaven.com/a/red_brick_03
`assets/look/catalogue.jpg` | own | edit.rs; pictures of the game's own objects, made with `TRYP_MAP=cards:<file.png>`
`assets/look/concrete_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/concrete_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/crust_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_snow.py; list with authors in docs/LOOK.md
`assets/look/crust_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_snow.py; list with authors in docs/LOOK.md
`assets/look/dirt_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/dirt_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/env.jpg` | own render of our Quarry Valley | look.rs; tools/look_env.py
`assets/look/grass_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/grass_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/gravel_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/gravel_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/grit_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/grit_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/groom_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_snow.py; list with authors in docs/LOOK.md
`assets/look/groom_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_snow.py; list with authors in docs/LOOK.md
`assets/look/low/asphalt_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/low/asphalt_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/low/blocks_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/low/blocks_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/low/brick_c.jpg` | CC0 1.0, from assets/scan/red_brick_03.jpg | look.rs; tools/look_brick.py; https://polyhaven.com/a/red_brick_03
`assets/look/low/brick_n.jpg` | CC0 1.0, from assets/scan/red_brick_03.jpg | look.rs; tools/look_brick.py; https://polyhaven.com/a/red_brick_03
`assets/look/low/concrete_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/low/concrete_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/low/crust_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_snow.py; list with authors in docs/LOOK.md
`assets/look/low/crust_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_snow.py; list with authors in docs/LOOK.md
`assets/look/low/dirt_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/low/dirt_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/low/grass_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/low/grass_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/low/gravel_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/low/gravel_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/low/grit_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/low/grit_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/low/groom_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_snow.py; list with authors in docs/LOOK.md
`assets/look/low/groom_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_snow.py; list with authors in docs/LOOK.md
`assets/look/low/metal_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/low/metal_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/low/mud_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/low/mud_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/low/plants_a.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/low/plants_alp_a.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/low/plants_alp_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/low/plants_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/low/plaster_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/low/plaster_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/low/props_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/low/props_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/low/rock_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/low/rock_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/low/sand_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/low/sand_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/low/sheet_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/low/sheet_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/low/shingle_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/low/shingle_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/low/slate_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_grey.py, from assets/look/tiles_c.jpg; list with authors in docs/LOOK.md
`assets/look/low/snow_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_snow.py; list with authors in docs/LOOK.md
`assets/look/low/snow_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_snow.py; list with authors in docs/LOOK.md
`assets/look/low/stone_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/low/stone_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/low/straw_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_straw.py; list with authors in docs/LOOK.md
`assets/look/low/straw_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_straw.py; list with authors in docs/LOOK.md
`assets/look/low/stucco_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/low/stucco_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/low/tiles_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/low/tiles_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/low/wood_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/low/wood_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/metal_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/metal_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/mud_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/mud_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/plants_a.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/plants_alp_a.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/plants_alp_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/plants_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/plaster_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/plaster_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/props.dat` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/props_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/props_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/rock_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/rock_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/sand_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/sand_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/sheet_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/sheet_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_assets.py; list with authors in docs/LOOK.md
`assets/look/shingle_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/shingle_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/slate_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_grey.py, from assets/look/tiles_c.jpg; list with authors in docs/LOOK.md
`assets/look/snow_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_snow.py; list with authors in docs/LOOK.md
`assets/look/snow_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_snow.py; list with authors in docs/LOOK.md
`assets/look/stone_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/stone_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/straw_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_straw.py; list with authors in docs/LOOK.md
`assets/look/straw_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_straw.py; list with authors in docs/LOOK.md
`assets/look/stucco_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/stucco_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/tiles_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/tiles_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/wood_c.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/look/wood_n.jpg` | CC0 1.0 scans of Poly Haven | look.rs; tools/look_more.py; list with authors in docs/LOOK.md
`assets/maps/castle_ruin.bosco` | own | store.rs; example game, made by src/editor/examples.rs
`assets/maps/container_yard.bosco` | own | store.rs; example game, made by src/editor/examples.rs
`assets/models/cinelifter10.baf` | own | airframe.rs; tools/cad/multirotors.py
`assets/models/cinelifter10_lo.baf` | own | airframe.rs; tools/cad/multirotors.py
`assets/models/cinewhoop25.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/cinewhoop25_lo.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/cinewhoop35.baf` | own | airframe.rs; tools/cad/multirotors.py
`assets/models/cinewhoop35_lo.baf` | own | airframe.rs; tools/cad/multirotors.py
`assets/models/explorer_glider.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/explorer_glider_far.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/flying_wing.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/flying_wing_far.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/freestyle4.baf` | own | airframe.rs; tools/cad/multirotors.py
`assets/models/freestyle4_lo.baf` | own | airframe.rs; tools/cad/multirotors.py
`assets/models/freestyle5.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/freestyle5_lo.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/longrange6.baf` | own | airframe.rs; tools/cad/multirotors.py
`assets/models/longrange6_lo.baf` | own | airframe.rs; tools/cad/multirotors.py
`assets/models/longrange7.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/longrange7_lo.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/longrange8.baf` | own | airframe.rs; tools/cad/multirotors.py
`assets/models/longrange8_lo.baf` | own | airframe.rs; tools/cad/multirotors.py
`assets/models/micro3.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/micro3_lo.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/pylon_racer.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/pylon_racer_far.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/toothpick2.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/toothpick2_lo.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/trainer.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/trainer_far.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/tryp5.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/tryp5_lo.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/twin_bush.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/twin_bush_far.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/ultra3.baf` | own | airframe.rs; tools/cad/multirotors.py
`assets/models/ultra35.baf` | own | airframe.rs; tools/cad/multirotors.py
`assets/models/ultra35_lo.baf` | own | airframe.rs; tools/cad/multirotors.py
`assets/models/ultra3_lo.baf` | own | airframe.rs; tools/cad/multirotors.py
`assets/models/ultra4.baf` | own | airframe.rs; tools/cad/multirotors.py
`assets/models/ultra4_lo.baf` | own | airframe.rs; tools/cad/multirotors.py
`assets/models/ultra5.baf` | own | airframe.rs; tools/cad/multirotors.py
`assets/models/ultra5_lo.baf` | own | airframe.rs; tools/cad/multirotors.py
`assets/models/whoop65.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/whoop65_lo.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/whoop75.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/whoop75_lo.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/whoop85.baf` | own | airframe.rs; tools/cad/multirotors.py
`assets/models/whoop85_lo.baf` | own | airframe.rs; tools/cad/multirotors.py
`assets/models/xclass.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/xclass_lo.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/previews/AlpineTarn.jpg` | own render; underlying rights: swisstopo open government data | maps.rs; tools/render_maps.sh
`assets/previews/BlockWorld.jpg` | own render; project block world | maps.rs; tools/render_maps.sh
`assets/previews/CampusTurf.jpg` | own render of the campus map; rights as `assets/previews/CollegeCampus.jpg` | maps.rs; tools/render_maps.sh
`assets/previews/CollegeCampus.jpg` | own render; check school permission and survey credits | maps.rs; tools/render_maps.sh
`assets/previews/CoveTown.jpg` | own render; underlying rights: IGN, Licence Ouverte Etalab 2.0 | maps.rs; tools/render_maps.sh
`assets/previews/DirtPark.jpg` | own render of own arena | maps.rs; tools/render_maps.sh
`assets/previews/DriftYard.jpg` | own render of own arena | maps.rs; tools/render_maps.sh
`assets/previews/DryKiln.jpg` | own render; underlying rights: USGS, public domain | maps.rs; tools/render_maps.sh
`assets/previews/Etretat.jpg` | own render; underlying rights depend on map | maps.rs; tools/render_maps.sh
`assets/previews/Fjordland.jpg` | own render; underlying rights: Kartverket, CC BY 4.0 | maps.rs; tools/render_maps.sh
`assets/previews/FrostDam.jpg` | own render; underlying rights: swisstopo open government data | maps.rs; tools/render_maps.sh
`assets/previews/GoatPasture.jpg` | own render of own arena | maps.rs; tools/render_maps.sh
`assets/previews/KarstTown.jpg` | own render; underlying rights: USGS, public domain | maps.rs; tools/render_maps.sh
`assets/previews/Landwasser.jpg` | own render; underlying rights depend on map | maps.rs; tools/render_maps.sh
`assets/previews/OderPowerhouse.jpg` | own render of map from survey data (dl-de/by-2-0, ODbL 1.0, Copernicus) | maps.rs; tools/render_maps.sh
`assets/previews/OldForge.jpg` | own render; underlying rights: IGN, Licence Ouverte Etalab 2.0 | maps.rs; tools/render_maps.sh
`assets/previews/PalosVerdes.jpg` | own render of map from public domain survey data | maps.rs; tools/render_maps.sh
`assets/previews/ParisSeine.jpg` | own render; underlying rights depend on map | maps.rs; tools/render_maps.sh
`assets/previews/Petra.jpg` | own render; underlying rights depend on map | maps.rs; tools/render_maps.sh
`assets/previews/DryDock.jpg` | own render; underlying rights: USGS, public domain | maps.rs; tools/render_maps.sh
`assets/previews/PrairieRanch.jpg` | own render; underlying rights: USGS, public domain | maps.rs; tools/render_maps.sh
`assets/previews/QuarryWorks.jpg` | own render; underlying rights: swisstopo open data | maps.rs; tools/render_maps.sh
`assets/previews/RedLode.jpg` | own render; underlying rights: USGS, public domain | maps.rs; tools/render_maps.sh
`assets/previews/RidgeShell.jpg` | own render; underlying rights: USGS, public domain | maps.rs; tools/render_maps.sh
`assets/previews/RudersdorfWorks.jpg` | own render; underlying rights depend on map | maps.rs; tools/render_maps.sh
`assets/previews/SantaMonica.jpg` | own render of map from public domain survey data | maps.rs; tools/render_maps.sh
`assets/previews/TheCage.jpg` | own render of own arena | maps.rs; tools/render_maps.sh
`assets/previews/ValleyStadium.jpg` | own render; underlying rights: swisstopo open government data | maps.rs; tools/render_maps.sh
`assets/previews/WadiTemple.jpg` | own render; underlying rights: USGS, public domain | maps.rs; tools/render_maps.sh
`assets/previews/WindyMeadow.jpg` | own render of own arena; sky and soil of the old Fjordland | maps.rs; tools/render_maps.sh
`assets/scan/age.jpg` | own work | light.rs; tools/age_pack.py
`assets/scan/asphalt_04.jpg` | free licence: CC0 1.0 | light.rs; https://polyhaven.com/a/asphalt_04; authors in docs/LIGHT.md
`assets/scan/bark_brown_02.jpg` | free licence: CC0 1.0 | light.rs; https://polyhaven.com/a/bark_brown_02; authors in docs/LIGHT.md
`assets/scan/clay_roof_tiles_02.jpg` | free licence: CC0 1.0 | light.rs; https://polyhaven.com/a/clay_roof_tiles_02; authors in docs/LIGHT.md
`assets/scan/coast_sand_01.jpg` | free licence: CC0 1.0 | light.rs; https://polyhaven.com/a/coast_sand_01; authors in docs/LIGHT.md
`assets/scan/concrete_floor_02.jpg` | free licence: CC0 1.0 | light.rs; https://polyhaven.com/a/concrete_floor_02; authors in docs/LIGHT.md
`assets/scan/corrugated_iron_02.jpg` | free licence: CC0 1.0 | light.rs; https://polyhaven.com/a/corrugated_iron_02; authors in docs/LIGHT.md
`assets/scan/forrest_ground_01.jpg` | free licence: CC0 1.0 | light.rs; https://polyhaven.com/a/forrest_ground_01; authors in docs/LIGHT.md
`assets/scan/gravel_ground_01.jpg` | free licence: CC0 1.0 | light.rs; https://polyhaven.com/a/gravel_ground_01; authors in docs/LIGHT.md
`assets/scan/leafy_grass.jpg` | free licence: CC0 1.0 | light.rs; https://polyhaven.com/a/leafy_grass; authors in docs/LIGHT.md
`assets/scan/leaves.jpg` | free licence: CC0 1.0 | light.rs; https://polyhaven.com/a/tree_small_02 https://polyhaven.com/a/island_tree_01; authors in docs/LIGHT.md
`assets/scan/painted_plaster_wall.jpg` | free licence: CC0 1.0 | light.rs; https://polyhaven.com/a/painted_plaster_wall; authors in docs/LIGHT.md
`assets/scan/red_brick_03.jpg` | free licence: CC0 1.0 | light.rs; https://polyhaven.com/a/red_brick_03; authors in docs/LIGHT.md
`assets/scan/rock_face_03.jpg` | free licence: CC0 1.0 | light.rs; https://polyhaven.com/a/rock_face_03; authors in docs/LIGHT.md
`assets/scan/weathered_brown_planks.jpg` | free licence: CC0 1.0 | light.rs; https://polyhaven.com/a/weathered_brown_planks; authors in docs/LIGHT.md
`assets/surface/brick.jpg` | free licence: CC0 1.0 | facade.rs; https://ambientcg.com/view?id=Bricks097
`assets/surface/concrete.jpg` | free licence: CC0 1.0 | facade.rs; https://ambientcg.com/view?id=Concrete036
`assets/surface/gravel.jpg` | free licence: CC0 1.0 | facade.rs; https://ambientcg.com/view?id=Gravel041
`assets/surface/planks.jpg` | free licence: CC0 1.0 | facade.rs; https://ambientcg.com/view?id=Planks023A
`assets/surface/plaster.jpg` | free licence: CC0 1.0 | facade.rs; https://ambientcg.com/view?id=Plaster007
`assets/surface/rock.jpg` | free licence: CC0 1.0 | facade.rs; https://ambientcg.com/view?id=Rock030
`assets/surface/steel.jpg` | free licence: CC0 1.0 | facade.rs; https://ambientcg.com/view?id=CorrugatedSteel005
`assets/surface/stone.jpg` | free licence: CC0 1.0 | facade.rs; https://ambientcg.com/view?id=Bricks112B
`data/places/AlpineTarn.hgt` | free licence: swisstopo open government data | places/; tools/look_land.py; PLACES.md
`data/places/AlpineTarn.jpg` | free licence: swisstopo open government data | places/; tools/look_land.py; PLACES.md
`data/places/AlpineTarn.json` | free licence: swisstopo open government data | places/; tools/look_land.py; PLACES.md
`data/places/AlpineTarn.sky` | own, worked out from the map | places/; tools/look_light.py
`data/places/AlpineTarn_far.hgt` | free licence: Copernicus DEM | places/; tools/look_land.py; PLACES.md
`data/places/AlpineTarn_land.hgt` | free licence: swisstopo open government data | places/; tools/look_land.py; PLACES.md
`data/places/AlpineTarn_land.jpg` | free licence: swisstopo open government data | places/; tools/look_land.py; PLACES.md
`data/places/AlpineTarn_light.jpg` | own, worked out from the map | places/; tools/look_light.py
`data/places/AlpineTarn_wide.hgt` | free licence: swisstopo open government data | places/; tools/look_land.py; PLACES.md
`data/places/AlpineTarn_wide.jpg` | free licence: swisstopo open government data | places/; tools/look_land.py; PLACES.md
`data/places/CollegeCampus.hgt` | free licence: USGS public domain / project artwork | places.rs scenery; PLACES.md
`data/places/CollegeCampus.json` | free licence: ODbL 1.0 + local surveys | places.rs scenery; PLACES.md
`data/places/CollegeCampus_emblem.png` | unclear: school permission, verify commercial scope | places.rs scenery; PLACES.md
`data/places/CollegeCampus_far.hgt` | unclear: check USGS vs Copernicus DEM for far field | places.rs scenery; PLACES.md
`data/places/CollegeCampus_near.hgt` | free licence: USGS public domain / project artwork | places.rs scenery; PLACES.md
`data/places/CollegeCampus_signs.png` | own artwork, DejaVu Sans and Serif lettering | places.rs scenery; PLACES.md
`data/places/CoveTown.hgt` | free licence: IGN, Licence Ouverte Etalab 2.0 | places/; tools/look_land.py; PLACES.md
`data/places/CoveTown.jpg` | free licence: IGN, Licence Ouverte Etalab 2.0 | places/; tools/look_land.py; PLACES.md
`data/places/CoveTown.json` | free licence: IGN, Licence Ouverte Etalab 2.0 | places/; tools/look_land.py; PLACES.md
`data/places/CoveTown.sky` | own, worked out from the map | places/; tools/look_light.py
`data/places/CoveTown_far.hgt` | free licence: Copernicus DEM | places/; tools/look_land.py; PLACES.md
`data/places/CoveTown_land.hgt` | free licence: IGN, Licence Ouverte Etalab 2.0 | places/; tools/look_land.py; PLACES.md
`data/places/CoveTown_land.jpg` | free licence: IGN, Licence Ouverte Etalab 2.0 | places/; tools/look_land.py; PLACES.md
`data/places/CoveTown_light.jpg` | own, worked out from the map | places/; tools/look_light.py
`data/places/CoveTown_use.hgt` | free licence: IGN, Licence Ouverte Etalab 2.0 | places/; tools/look_land.py; PLACES.md
`data/places/CoveTown_wide.hgt` | free licence: IGN, Licence Ouverte Etalab 2.0 | places/; tools/look_land.py; PLACES.md
`data/places/CoveTown_wide.jpg` | free licence: IGN, Licence Ouverte Etalab 2.0 | places/; tools/look_land.py; PLACES.md
`data/places/DryKiln.hgt` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/DryKiln.jpg` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/DryKiln.json` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/DryKiln.sky` | own, worked out from the map | places/; tools/look_light.py
`data/places/DryKiln_far.hgt` | free licence: Copernicus DEM | places/; tools/look_land.py; PLACES.md
`data/places/DryKiln_land.hgt` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/DryKiln_land.jpg` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/DryKiln_light.jpg` | own, worked out from the map | places/; tools/look_light.py
`data/places/DryKiln_wide.hgt` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/DryKiln_wide.jpg` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/Etretat.hgt` | free licence: Etalab 2.0 | places.rs scenery; PLACES.md
`data/places/Etretat.json` | free licence: ODbL 1.0 + local surveys | places.rs scenery; PLACES.md
`data/places/Etretat_far.hgt` | free licence: Copernicus DEM | places.rs scenery; PLACES.md
`data/places/Fjordland.hgt` | free licence: Kartverket, CC BY 4.0 | places/; tools/look_fjord.py; PLACES.md
`data/places/Fjordland.jpg` | free licence: Kartverket, CC BY 4.0 (shape of the land; colours own) | places/; tools/look_fjord.py; PLACES.md
`data/places/Fjordland.json` | free licence: Kartverket, CC BY 4.0 | places/; tools/look_fjord.py; PLACES.md
`data/places/Fjordland.sky` | own, worked out from the map | places/; tools/look_light.py
`data/places/Fjordland_far.hgt` | free licence: Copernicus DEM | places/; tools/look_fjord.py; PLACES.md
`data/places/Fjordland_land.hgt` | free licence: Kartverket, CC BY 4.0 | places/; tools/look_fjord.py; PLACES.md
`data/places/Fjordland_land.jpg` | free licence: Kartverket, CC BY 4.0 (shape of the land; colours own) | places/; tools/look_fjord.py; PLACES.md
`data/places/Fjordland_light.jpg` | own, worked out from the map | places/; tools/look_light.py
`data/places/Fjordland_wide.hgt` | free licence: Kartverket, CC BY 4.0 | places/; tools/look_fjord.py; PLACES.md
`data/places/Fjordland_wide.jpg` | free licence: Kartverket, CC BY 4.0 (shape of the land; colours own) | places/; tools/look_fjord.py; PLACES.md
`data/places/FrostDam.hgt` | free licence: swisstopo open government data | places/; tools/look_land.py; PLACES.md
`data/places/FrostDam.jpg` | free licence: swisstopo open government data | places/; tools/look_land.py; PLACES.md
`data/places/FrostDam.json` | free licence: swisstopo open government data | places/; tools/look_land.py; PLACES.md
`data/places/FrostDam.sky` | own, worked out from the map | places/; tools/look_light.py
`data/places/FrostDam_far.hgt` | free licence: Copernicus DEM | places/; tools/look_land.py; PLACES.md
`data/places/FrostDam_land.hgt` | free licence: swisstopo open government data | places/; tools/look_land.py; PLACES.md
`data/places/FrostDam_land.jpg` | free licence: swisstopo open government data | places/; tools/look_land.py; PLACES.md
`data/places/FrostDam_light.jpg` | own, worked out from the map | places/; tools/look_light.py
`data/places/FrostDam_wide.hgt` | free licence: swisstopo open government data | places/; tools/look_land.py; PLACES.md
`data/places/FrostDam_wide.jpg` | free licence: swisstopo open government data | places/; tools/look_land.py; PLACES.md
`data/places/KarstTown.hgt` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/KarstTown.jpg` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/KarstTown.json` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/KarstTown.sky` | own, worked out from the map | places/; tools/look_light.py
`data/places/KarstTown_far.hgt` | free licence: Copernicus DEM | places/; tools/look_land.py; PLACES.md
`data/places/KarstTown_land.hgt` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/KarstTown_land.jpg` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/KarstTown_light.jpg` | own, worked out from the map | places/; tools/look_light.py
`data/places/KarstTown_wide.hgt` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/KarstTown_wide.jpg` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/Landwasser.hgt` | free licence: swisstopo open data | places.rs scenery; PLACES.md
`data/places/Landwasser.json` | free licence: ODbL 1.0 + local surveys | places.rs scenery; PLACES.md
`data/places/Landwasser_far.hgt` | free licence: Copernicus DEM | places.rs scenery; PLACES.md
`data/places/OderPowerhouse.hgt` | free licence: dl-de/by-2-0 | places.rs scenery; PLACES.md
`data/places/OderPowerhouse.json` | free licence: ODbL 1.0 + dl-de/by-2-0 | places.rs scenery; PLACES.md
`data/places/OderPowerhouse_bare.hgt` | free licence: dl-de/by-2-0 | places.rs scenery; PLACES.md
`data/places/OderPowerhouse_far.hgt` | free licence: dl-de/by-2-0 + Copernicus DEM | places.rs scenery; PLACES.md
`data/places/OldForge.hgt` | free licence: IGN, Licence Ouverte Etalab 2.0 | places/; tools/look_land.py; PLACES.md
`data/places/OldForge.jpg` | free licence: IGN, Licence Ouverte Etalab 2.0 | places/; tools/look_land.py; PLACES.md
`data/places/OldForge.json` | free licence: IGN, Licence Ouverte Etalab 2.0 | places/; tools/look_land.py; PLACES.md
`data/places/OldForge.sky` | own, worked out from the map | places/; tools/look_light.py
`data/places/OldForge_far.hgt` | free licence: Copernicus DEM | places/; tools/look_land.py; PLACES.md
`data/places/OldForge_land.hgt` | free licence: IGN, Licence Ouverte Etalab 2.0 | places/; tools/look_land.py; PLACES.md
`data/places/OldForge_land.jpg` | free licence: IGN, Licence Ouverte Etalab 2.0 | places/; tools/look_land.py; PLACES.md
`data/places/OldForge_light.jpg` | own, worked out from the map | places/; tools/look_light.py
`data/places/OldForge_wide.hgt` | free licence: IGN, Licence Ouverte Etalab 2.0 | places/; tools/look_land.py; PLACES.md
`data/places/OldForge_wide.jpg` | free licence: IGN, Licence Ouverte Etalab 2.0 | places/; tools/look_land.py; PLACES.md
`data/places/PalosVerdes.hgt` | public domain: USGS 3DEP | places.rs scenery; PLACES.md
`data/places/PalosVerdes.json` | public domain: USGS 3DEP lidar, NAIP, Census TIGER/Line, own analysis | places.rs scenery; PLACES.md
`data/places/PalosVerdes_far.hgt` | public domain: USGS 3DEP | places.rs scenery; PLACES.md
`data/places/PalosVerdes_far.png` | public domain: NAIP and USGS 3DEP, colours reduced | places.rs scenery; PLACES.md
`data/places/PalosVerdes_ground.png` | public domain: NAIP and USGS 3DEP lidar, own analysis (classes with soft edges, no photograph) | places.rs scenery; PLACES.md
`data/places/ParisSeine.hgt` | free licence: Etalab 2.0 | places.rs scenery; PLACES.md
`data/places/ParisSeine.json` | free licence: ODbL 1.0 + local surveys | places.rs scenery; PLACES.md
`data/places/ParisSeine_far.hgt` | free licence: Etalab 2.0 | places.rs scenery; PLACES.md
`data/places/ParisSeine_far.png` | free licence: Etalab 2.0 + ODbL 1.0 (IGN water, OSM vegetation; tools/places_data.py) | places.rs scenery; PLACES.md
`data/places/Petra.hgt` | free licence: Copernicus DEM | places.rs scenery; PLACES.md
`data/places/Petra.json` | free licence: ODbL 1.0 + local surveys | places.rs scenery; PLACES.md
`data/places/Petra_far.hgt` | free licence: Copernicus DEM | places.rs scenery; PLACES.md
`data/places/DryDock.hgt` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/PrairieRanch.hgt` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/DryDock.jpg` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/PrairieRanch.jpg` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/DryDock.json` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/PrairieRanch.json` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/DryDock.sky` | own, worked out from the map | places/; tools/look_light.py
`data/places/PrairieRanch.sky` | own, worked out from the map | places/; tools/look_light.py
`data/places/DryDock_far.hgt` | free licence: Copernicus DEM | places/; tools/look_land.py; PLACES.md
`data/places/PrairieRanch_far.hgt` | free licence: Copernicus DEM | places/; tools/look_land.py; PLACES.md
`data/places/DryDock_land.hgt` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/PrairieRanch_land.hgt` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/DryDock_land.jpg` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/PrairieRanch_land.jpg` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/DryDock_light.jpg` | own, worked out from the map | places/; tools/look_light.py
`data/places/PrairieRanch_light.jpg` | own, worked out from the map | places/; tools/look_light.py
`data/places/DryDock_wide.hgt` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/PrairieRanch_wide.hgt` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/DryDock_wide.jpg` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/PrairieRanch_wide.jpg` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/Quarry_look.hgt` | free licence: swisstopo open data | places/quarry.rs; tools/look_data.py; PLACES.md
`data/places/Quarry_look.jpg` | free licence: swisstopo open data | places/quarry.rs; tools/look_data.py; PLACES.md
`data/places/Quarry_look.json` | free licence: swisstopo open data | places/quarry.rs; tools/look_data.py; PLACES.md
`data/places/Quarry_look.sky` | own, worked out from the map | places/quarry.rs; tools/look_light.py
`data/places/Quarry_look_far.hgt` | free licence: Copernicus DEM | places/quarry.rs; tools/look_data.py; PLACES.md
`data/places/Quarry_look_land.hgt` | free licence: swisstopo open data | places/quarry.rs; tools/look_data.py; PLACES.md
`data/places/Quarry_look_land.jpg` | free licence: swisstopo open data | places/quarry.rs; tools/look_data.py; PLACES.md
`data/places/Quarry_look_light.jpg` | own, worked out from the map | places/quarry.rs; tools/look_light.py
`data/places/Quarry_look_wide.hgt` | free licence: swisstopo open data | places/quarry.rs; tools/look_data.py; PLACES.md
`data/places/Quarry_look_wide.jpg` | free licence: swisstopo open data | places/quarry.rs; tools/look_data.py; PLACES.md
`data/places/RedLode.hgt` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/RedLode.jpg` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/RedLode.json` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/RedLode.sky` | own, worked out from the map | places/; tools/look_light.py
`data/places/RedLode_far.hgt` | free licence: Copernicus DEM | places/; tools/look_land.py; PLACES.md
`data/places/RedLode_land.hgt` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/RedLode_land.jpg` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/RedLode_light.jpg` | own, worked out from the map | places/; tools/look_light.py
`data/places/RedLode_wide.hgt` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/RedLode_wide.jpg` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/RidgeShell.hgt` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/RidgeShell.jpg` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/RidgeShell.json` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/RidgeShell.sky` | own, worked out from the map | places/; tools/look_light.py
`data/places/RidgeShell_far.hgt` | free licence: Copernicus DEM | places/; tools/look_land.py; PLACES.md
`data/places/RidgeShell_land.hgt` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/RidgeShell_land.jpg` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/RidgeShell_light.jpg` | own, worked out from the map | places/; tools/look_light.py
`data/places/RidgeShell_wide.hgt` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/RidgeShell_wide.jpg` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/RudersdorfWorks.hgt` | free licence: dl-de/by-2-0 | places.rs scenery; PLACES.md
`data/places/RudersdorfWorks.json` | free licence: ODbL 1.0 + local surveys | places.rs scenery; PLACES.md
`data/places/RudersdorfWorks_bare.hgt` | free licence: dl-de/by-2-0 | places.rs scenery; PLACES.md
`data/places/RudersdorfWorks_far.hgt` | free licence: dl-de/by-2-0 | places.rs scenery; PLACES.md
`data/places/SantaMonica.hgt` | public domain: USGS 3DEP | places.rs scenery; PLACES.md
`data/places/SantaMonica.json` | public domain: USGS 3DEP lidar, NAIP, Census TIGER/Line, own analysis | places.rs scenery; PLACES.md
`data/places/SantaMonica_far.hgt` | public domain: USGS 3DEP | places.rs scenery; PLACES.md
`data/places/SantaMonica_far.png` | public domain: NAIP and USGS 3DEP, colours reduced | places.rs scenery; PLACES.md
`data/places/SantaMonica_ground.png` | public domain: NAIP and USGS 3DEP lidar, own analysis (four classes, no photograph) | places.rs scenery; PLACES.md
`data/places/ValleyStadium.hgt` | free licence: swisstopo open government data | places/; tools/look_land.py; PLACES.md
`data/places/ValleyStadium.jpg` | free licence: swisstopo open government data | places/; tools/look_land.py; PLACES.md
`data/places/ValleyStadium.json` | free licence: swisstopo open government data | places/; tools/look_land.py; PLACES.md
`data/places/ValleyStadium.sky` | own, worked out from the map | places/; tools/look_light.py
`data/places/ValleyStadium_far.hgt` | free licence: Copernicus DEM | places/; tools/look_land.py; PLACES.md
`data/places/ValleyStadium_land.hgt` | free licence: swisstopo open government data | places/; tools/look_land.py; PLACES.md
`data/places/ValleyStadium_land.jpg` | free licence: swisstopo open government data | places/; tools/look_land.py; PLACES.md
`data/places/ValleyStadium_light.jpg` | own, worked out from the map | places/; tools/look_light.py
`data/places/ValleyStadium_wide.hgt` | free licence: swisstopo open government data | places/; tools/look_land.py; PLACES.md
`data/places/ValleyStadium_wide.jpg` | free licence: swisstopo open government data | places/; tools/look_land.py; PLACES.md
`data/places/WadiTemple.hgt` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/WadiTemple.jpg` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/WadiTemple.json` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/WadiTemple.sky` | own, worked out from the map | places/; tools/look_light.py
`data/places/WadiTemple_far.hgt` | free licence: Copernicus DEM | places/; tools/look_land.py; PLACES.md
`data/places/WadiTemple_land.hgt` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/WadiTemple_land.jpg` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/WadiTemple_light.jpg` | own, worked out from the map | places/; tools/look_light.py
`data/places/WadiTemple_wide.hgt` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/places/WadiTemple_wide.jpg` | free licence: USGS, public domain | places/; tools/look_land.py; PLACES.md
`data/worlds.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: world catalogue; README map extraction notes
`data/worlds_old.json` | own (empty list) | main.rs / map loaders: legacy index migration; README map extraction notes
