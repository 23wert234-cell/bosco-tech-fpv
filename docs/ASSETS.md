# Asset register

Baseline 3679b9b. Unclear means no commercial clearance. Removal from this tree does not remove copies from public Git history or old releases. Review redistribution separately, including derived screenshots, school identity and the map data embedded in builds and server collision fixtures.

## Legacy sources

* TRYP FPV: `assets/orig/` contained UE containers and audio (ea6bd3d, 066daaf, 037da12), including unused unpanned impacts. `assets/ui/` held unused binary UE exports renamed in 00a8e2b. README extraction notes and f3d0172 document the battery, corners, direction mask, door, material and race/UI assets; see 9ccb26d for ground. Variants aa1c8fe and e0b34ed do not confer rights to the source samples. Unverified files are treated as third party.
* `src/tuning.rs` optionally reads extracted floats (external TRYP_TUNING table, not shipped); `src/main.rs` uses battery offset 633, SimpleLine medal thresholds, wind preset direction/strength, DT_RatesProfiless names and values, QuarryMaster ordering and prop pitch calibration. See the DA_, DT_ and MetaSound comments and README tuning notes. No flight or scoring changes.
* Existing surface credits: ambientCG, CC0 1.0, commit 69ac167; each material links to its asset page below. Alarm synthesis and Piper voice sources: tools/alarm_sounds.py and README (e223766, b032ea2); Norman public-domain readings, Joe CC0 data/base. No external audio recordings added. See [PLACES](PLACES.md) for attribution, adaptations and database terms.

## Files

Path | Status | Evidence and use
---|---|---
`assets/alarms/a_10.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_20.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_30.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_40.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_50.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_ap_off.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_bank_angle.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_chime.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_crc.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_dont_sink.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_pull_up.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_retard.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_sink_rate.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_stall.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/a_terrain.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_10.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_20.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_30.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_40.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_50.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_ap_off.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_bank_angle.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_bell.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_caution.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_clacker.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_dont_sink.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_pull_up.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_shaker.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_sink_rate.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/alarms/b_terrain.wav` | own synthesis / public domain or CC0 voice data | alarms.rs; tools/alarm_sounds.py
`assets/banner_dir.png` | from TRYP FPV | unused; legacy sources above
`assets/battery_icon.png` | from TRYP FPV | unused; legacy sources above
`assets/big_gate.png` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/cliff.png` | unclear | unused; legacy sources above
`assets/cliff_snow.png` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/cliff_wall.png` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/corner_bl.png` | from TRYP FPV | unused; legacy sources above
`assets/corner_br.png` | from TRYP FPV | unused; legacy sources above
`assets/corner_tl.png` | from TRYP FPV | unused; legacy sources above
`assets/corner_tr.png` | from TRYP FPV | unused; legacy sources above
`assets/door.png` | from TRYP FPV | unused; legacy sources above
`assets/end_gate.png` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/gate_blip.wav` | unclear | main.rs playback / rendering; legacy sources above
`assets/gate_blip_s2.wav` | unclear | main.rs playback / rendering; legacy sources above
`assets/gate_blip_s4.wav` | unclear | main.rs playback / rendering; legacy sources above
`assets/grass.png` | unclear | unused; legacy sources above
`assets/grass_snow.png` | unclear | unused; legacy sources above
`assets/ground_alizol.png` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/ground_alpine.png` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/ground_cement.png` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/ground_chinacourse.png` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/ground_desert.png` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/ground_forges.png` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/ground_ironmine.png` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/ground_luminy.png` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/ground_megabando.png` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/ground_odertwins.png` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/ground_quarry.png` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/ground_sancarlo.png` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/ground_specialbeef.png` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/ground_stadium.png` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/logo.svg` | own | launcher and website; 1c90c85
`assets/medal.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/models/cinewhoop25.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/cinewhoop25_lo.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/explorer_glider.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/explorer_glider_far.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/flying_wing.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/flying_wing_far.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/freestyle5.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/freestyle5_lo.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/longrange7.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/longrange7_lo.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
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
`assets/models/whoop65.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/whoop65_lo.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/whoop75.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/whoop75_lo.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/xclass.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/models/xclass_lo.baf` | own | airframe.rs; tools/cad, 63cad3a, 353561b, 6d3d160
`assets/orig/Impact_Dirt_F1_1.wav` | from TRYP FPV | unused; legacy sources above
`assets/orig/Impact_Dirt_F1_1_C.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/Impact_Dirt_F1_1_L40.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/Impact_Dirt_F1_1_L80.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/Impact_Dirt_F1_1_R40.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/Impact_Dirt_F1_1_R80.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/Impact_Drone_Force1_02.wav` | from TRYP FPV | unused; legacy sources above
`assets/orig/Impact_Glass_F1_3.wav` | from TRYP FPV | unused; legacy sources above
`assets/orig/Impact_Metal_F3_1.wav` | from TRYP FPV | unused; legacy sources above
`assets/orig/Impact_Metal_F3_1_C.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/Impact_Metal_F3_1_L40.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/Impact_Metal_F3_1_L80.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/Impact_Metal_F3_1_R40.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/Impact_Metal_F3_1_R80.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/TrypFPV_Damaged_CameraBreaking_Body_01.wav` | from TRYP FPV | unused; legacy sources above
`assets/orig/TrypFPV_Damaged_CameraBreaking_Transient_01.wav` | from TRYP FPV | unused; legacy sources above
`assets/orig/TrypFPV_Damaged_CameraBreaking_Transient_01_C.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/TrypFPV_Damaged_CameraBreaking_Transient_01_L40.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/TrypFPV_Damaged_CameraBreaking_Transient_01_L80.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/TrypFPV_Damaged_CameraBreaking_Transient_01_R40.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/TrypFPV_Damaged_CameraBreaking_Transient_01_R80.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/arm_dn.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/arm_up.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/challenge_lose.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/challenge_start.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/challenge_win.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/gate_best.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/gate_chime.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/mecanic_transient02.ubulk` | from TRYP FPV | unused; legacy sources above
`assets/orig/music_menu.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/prop_5p4k.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/prop_5p_4k.uasset` | from TRYP FPV | unused; legacy sources above
`assets/orig/prop_5p_4k.ubulk` | from TRYP FPV | unused; legacy sources above
`assets/orig/prop_iflight_1800rpm.uasset` | from TRYP FPV | unused; legacy sources above
`assets/orig/prop_iflight_1800rpm.ubulk` | from TRYP FPV | unused; legacy sources above
`assets/orig/prop_iflight_1800rpm.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/props_stopNgo.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/ui_ratchet01.wav` | unclear | main.rs playback / rendering; legacy sources above
`assets/orig/wind_110toEnd.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/wind_30to50.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/wind_50to70.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/wind_5to30.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/orig/wind_70to110.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/previews/Alizol.jpg` | unclear: legacy materials | maps.rs; tools/render_maps.sh
`assets/previews/AlpineRide.jpg` | unclear: legacy materials | maps.rs; tools/render_maps.sh
`assets/previews/BlockWorld.jpg` | unclear: legacy materials | maps.rs; tools/render_maps.sh
`assets/previews/CementFactory.jpg` | unclear: legacy materials | maps.rs; tools/render_maps.sh
`assets/previews/ChinaRace.jpg` | unclear: legacy materials | maps.rs; tools/render_maps.sh
`assets/previews/CollegeCampus.jpg` | unclear: legacy materials | maps.rs; tools/render_maps.sh
`assets/previews/DesertLostTemple.jpg` | unclear: legacy materials | maps.rs; tools/render_maps.sh
`assets/previews/Etretat.jpg` | unclear: legacy materials | maps.rs; tools/render_maps.sh
`assets/previews/Fjordland.jpg` | unclear: legacy materials | maps.rs; tools/render_maps.sh
`assets/previews/Forges.jpg` | unclear: legacy materials | maps.rs; tools/render_maps.sh
`assets/previews/IronMine.jpg` | unclear: legacy materials | maps.rs; tools/render_maps.sh
`assets/previews/Landwasser.jpg` | unclear: legacy materials | maps.rs; tools/render_maps.sh
`assets/previews/Luminy.jpg` | unclear: legacy materials | maps.rs; tools/render_maps.sh
`assets/previews/MegaBando.jpg` | unclear: legacy materials | maps.rs; tools/render_maps.sh
`assets/previews/OderTwins.jpg` | unclear: legacy materials | maps.rs; tools/render_maps.sh
`assets/previews/ParisSeine.jpg` | unclear: legacy materials | maps.rs; tools/render_maps.sh
`assets/previews/Petra.jpg` | unclear: legacy materials | maps.rs; tools/render_maps.sh
`assets/previews/QuarryValley.jpg` | unclear: legacy materials | maps.rs; tools/render_maps.sh
`assets/previews/RudersdorfWorks.jpg` | unclear: legacy materials | maps.rs; tools/render_maps.sh
`assets/previews/SanCarlo.jpg` | unclear: legacy materials | maps.rs; tools/render_maps.sh
`assets/previews/SpecialBeef.jpg` | unclear: legacy materials | maps.rs; tools/render_maps.sh
`assets/previews/Stadium.jpg` | unclear: legacy materials | maps.rs; tools/render_maps.sh
`assets/previews/WinterMood.jpg` | unclear: legacy materials | maps.rs; tools/render_maps.sh
`assets/race_Fail_03.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/race_Finish.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/race_NewRank.wav` | from TRYP FPV | unused; legacy sources above
`assets/race_NewScore.wav` | from TRYP FPV | unused; legacy sources above
`assets/race_Start_Go_3.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/race_Start_Ready_3.wav` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/sandstone.png` | unclear | unused; legacy sources above
`assets/snow_road.png` | from TRYP FPV | main.rs playback / rendering; legacy sources above
`assets/surface/brick.jpg` | free licence: CC0 1.0 | facade.rs; https://ambientcg.com/view?id=Bricks097
`assets/surface/concrete.jpg` | free licence: CC0 1.0 | facade.rs; https://ambientcg.com/view?id=Concrete036
`assets/surface/gravel.jpg` | free licence: CC0 1.0 | facade.rs; https://ambientcg.com/view?id=Gravel041
`assets/surface/planks.jpg` | free licence: CC0 1.0 | facade.rs; https://ambientcg.com/view?id=Planks023A
`assets/surface/plaster.jpg` | free licence: CC0 1.0 | facade.rs; https://ambientcg.com/view?id=Plaster007
`assets/surface/rock.jpg` | free licence: CC0 1.0 | facade.rs; https://ambientcg.com/view?id=Rock030
`assets/surface/steel.jpg` | free licence: CC0 1.0 | facade.rs; https://ambientcg.com/view?id=CorrugatedSteel005
`assets/surface/stone.jpg` | free licence: CC0 1.0 | facade.rs; https://ambientcg.com/view?id=Bricks112B
`assets/ui/mat_chat_bg.bin` | from TRYP FPV | unused; legacy sources above
`assets/ui/mat_power.bin` | from TRYP FPV | unused; legacy sources above
`assets/ui/tex_accel.bin` | from TRYP FPV | unused; legacy sources above
`assets/ui/tex_alt.bin` | from TRYP FPV | unused; legacy sources above
`assets/ui/tex_angle.bin` | from TRYP FPV | unused; legacy sources above
`assets/ui/tex_chat_bg.bin` | from TRYP FPV | unused; legacy sources above
`assets/ui/tex_eye.bin` | from TRYP FPV | unused; legacy sources above
`assets/ui/tex_eye_full.bin` | from TRYP FPV | unused; legacy sources above
`assets/ui/tex_power.bin` | from TRYP FPV | unused; legacy sources above
`assets/ui/tex_speed.bin` | from TRYP FPV | unused; legacy sources above
`assets/ui_click.wav` | unclear | main.rs playback / rendering; legacy sources above
`assets/ui_click_b.wav` | unclear | main.rs playback / rendering; legacy sources above
`assets/ui_click_c.wav` | unclear | main.rs playback / rendering; legacy sources above
`assets/ui_swap.wav` | unclear | unused; legacy sources above
`data/chinacourse_height.f32` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: height grid; README map extraction notes
`data/gates/Alizol.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: race transforms; README map extraction notes
`data/gates/AlpineRide.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: race transforms; README map extraction notes
`data/gates/CementFactory.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: race transforms; README map extraction notes
`data/gates/ChinaRace.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: race transforms; README map extraction notes
`data/gates/DesertLostTemple.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: race transforms; README map extraction notes
`data/gates/IronMine.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: race transforms; README map extraction notes
`data/gates/Luminy.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: race transforms; README map extraction notes
`data/gates/MegaBando.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: race transforms; README map extraction notes
`data/gates/QuarryValley.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: race transforms; README map extraction notes
`data/gates/SanCarlo.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: race transforms; README map extraction notes
`data/gates/SpecialBeef.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: race transforms; README map extraction notes
`data/gates/Stadium.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: race transforms; README map extraction notes
`data/gates/WinterMood.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: race transforms; README map extraction notes
`data/luminy_height.f32` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: height grid; README map extraction notes
`data/maps/Alizol.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/Alizol_height.f32` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/AlpineRide.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/AlpineRide_height.f32` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/CementFactory.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/CementFactory_height.f32` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/ChinaRace.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/ChinaRace_height.f32` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/DesertLostTemple.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/DesertLostTemple_height.f32` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/Forges.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/Forges_height.f32` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/IronMine.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/IronMine_height.f32` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/Luminy.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/Luminy_height.f32` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/MegaBando.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/MegaBando_height.f32` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/OderTwins.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/OderTwins_height.f32` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/QuarryValley.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/QuarryValley_height.f32` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/SanCarlo.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/SanCarlo_height.f32` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/SpecialBeef.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/SpecialBeef_height.f32` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/Stadium.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/Stadium_height.f32` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/WinterMood.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/maps/WinterMood_height.f32` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: terrain and placements; README map extraction notes
`data/places/CollegeCampus.hgt` | free licence: USGS public domain / project artwork | places.rs scenery; PLACES.md
`data/places/CollegeCampus.json` | free licence: ODbL 1.0 + local surveys | places.rs scenery; PLACES.md
`data/places/CollegeCampus_emblem.png` | unclear: school permission, verify commercial scope | places.rs scenery; PLACES.md
`data/places/CollegeCampus_far.hgt` | free licence: USGS public domain / project artwork | places.rs scenery; PLACES.md
`data/places/CollegeCampus_near.hgt` | free licence: USGS public domain / project artwork | places.rs scenery; PLACES.md
`data/places/CollegeCampus_signs.png` | free licence: USGS public domain / project artwork | places.rs scenery; PLACES.md
`data/places/Etretat.hgt` | free licence: Etalab 2.0 | places.rs scenery; PLACES.md
`data/places/Etretat.json` | free licence: ODbL 1.0 + local surveys | places.rs scenery; PLACES.md
`data/places/Etretat_far.hgt` | free licence: Copernicus DEM | places.rs scenery; PLACES.md
`data/places/Landwasser.hgt` | free licence: swisstopo open data | places.rs scenery; PLACES.md
`data/places/Landwasser.json` | free licence: ODbL 1.0 + local surveys | places.rs scenery; PLACES.md
`data/places/Landwasser_far.hgt` | free licence: Copernicus DEM | places.rs scenery; PLACES.md
`data/places/ParisSeine.hgt` | free licence: Etalab 2.0 | places.rs scenery; PLACES.md
`data/places/ParisSeine.json` | free licence: ODbL 1.0 + local surveys | places.rs scenery; PLACES.md
`data/places/ParisSeine_far.hgt` | free licence: Etalab 2.0 | places.rs scenery; PLACES.md
`data/places/ParisSeine_far.png` | free licence: Etalab 2.0 | places.rs scenery; PLACES.md
`data/places/Petra.hgt` | free licence: Copernicus DEM | places.rs scenery; PLACES.md
`data/places/Petra.json` | free licence: ODbL 1.0 + local surveys | places.rs scenery; PLACES.md
`data/places/Petra_far.hgt` | free licence: Copernicus DEM | places.rs scenery; PLACES.md
`data/places/RudersdorfWorks.hgt` | free licence: dl-de/by-2-0 | places.rs scenery; PLACES.md
`data/places/RudersdorfWorks.json` | free licence: ODbL 1.0 + local surveys | places.rs scenery; PLACES.md
`data/places/RudersdorfWorks_bare.hgt` | free licence: dl-de/by-2-0 | places.rs scenery; PLACES.md
`data/places/RudersdorfWorks_far.hgt` | free licence: dl-de/by-2-0 | places.rs scenery; PLACES.md
`data/quarry_height.f32` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: height grid; README map extraction notes
`data/worlds.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: world catalogue; README map extraction notes
`data/worlds_old.json` | from TRYP FPV (mixed with project additions) | main.rs / map loaders: legacy index migration; README map extraction notes
