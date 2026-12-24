"""Loot tables: content/loot/world.ron. A crate rolls the table named like its structure, else the table named like one of the structure's
tags (last tag first). `<structure>_relic` is given whole, once, to the structure's chief crate (ws-gen structures.rs).
Entry: `key [min-max] [wN] [:material]`; `@key` is a spell page. Default count 1, weight 10. Kinds are looked up in content."""
import glob, os, re

T = {}
def t(key, lo, hi, entries): T[key] = (lo, hi, entries)

# ------------------------------------------------------------ by tag (fallbacks, modest)
t('find', 1, 2, "cord w20; map_shard w15; bread w20; arrow 2-5 w15; lumen_dust w10; russet w10; poultice w10")
t('built', 1, 2, "cord w20; cloth w15; bread w20; hullgrain 2-4 w20; stick 2-4 w15; fiber 2-4 w15")
t('camp', 2, 4, "travel_cake 1-2 w30; jerky 1-3 w30; cord 1-3 w25; arrow 4-8 w20; hide 1-2 w20; striker; snare_loop 1-2; map_shard w8; trail_mix 1-2 w15; knapped_chert 1-2 w15; game_call w4; poultice")
t('home', 2, 3, "bread 1-2 w30; cloth 1-2 w20; cord 1-2 w20; bowl w15; hullgrain_seed 2-4 w20; knobroot_seed 2-4 w20; kettle_tea; honeycomb; dye_blue w6; map_shard w5; reed_pipe w4; stew; wool_tuft 2-4 w15")
t('house', 2, 4, "barm_loaf 1-2 w25; cloth 1-3 w20; dyed_cloth w8; small_mead 1-2 w12; tangle_jam w12; rimekale_seed 1-3; cinderpod_seed 1-3; saltwort_seed 1-3; stormradish_seed 1-3; kettleleaf_cutting w8; flaxseed 2-4; map_shard w8; bowl 1-2 w15; herd_horn w3")
t('village', 2, 3, "cloth 1-2 w20; cord 1-3 w20; bowl 1-2 w20; hullgrain_seed 2-5 w20; char 2-4 w15; map_shard w12; dyed_cloth w8; fawngold w3; history_book w2")
t('ruin', 1, 3, "bone 1-2 w25; cord w20; map_shard w12; russet 1-2 w12; cloth w15; arrow 2-5 w15; knapped_chert w15; lantern_core w5; fang w8; history_book w2")
t('tower', 2, 4, "arrow 4-10 w25; map_shard w15; bellmetal w6; russet 1-3 w15; travel_cake 1-2 w20; signal_mirror w5; hand_lantern w5; longbow w3; chart w2; whistling_arrow 2-4 w8")
t('wreck', 2, 4, "cord 2-4 w25; cloth 1-3 w20; salt_pinch 2-5 w20; russet 1-3 w15; map_shard w15; pearl w6; smoked_fish 1-3 w20; chart w3; fishing_rod w6; harpoon w4; bellmetal 1-2 w8; dyed_cloth 1-2")
t('tomb', 2, 3, "bone 1-3 w25; fawngold w8; amber w12; agate w12; pearl w6; dyed_cloth; bellmetal 1-2; grave_salt 1-2; incense_censer w2; map_shard w8; lumen_dust 1-3 w15; @keep w3; @hearthbind w3")
t('dungeon', 2, 4, "lumen_dust 2-4 w25; harrow_nugget 1-2 w12; bellmetal 1-2 w15; wen 1-2 w15; amber; agate; map_shard w12; keening w3; essence w5; focus_stone w3; poultice 1-2 w12; mendwort_salve w6; @truthlight w3; @stonefast w3; @moles_blessing w3")
t('mill', 2, 3, "hullgrain 3-8 w30; bread 1-3 w20; rush_flour 2-4 w15; cord 1-3 w20; flaxseed 2-4; wen_spring w6; bellows w4; russet 1-2 w12; barm w8; hullgrain_seed 3-6 w15")
t('work', 2, 3, "char 2-5 w25; cord 1-3 w20; russet 1-2 w15; cloth 1-2 w15; salt_pinch 2-5 w15; resin 1-2; bellows w4; kiln_apron w4; bread 1-2 w15; wen w8")
t('garden', 2, 4, "moonmarrow_seed w6; candlesquash_seed 1-2; cinderpod_seed 1-2; rimekale_seed 1-2; stormradish_seed 1-2; kettleleaf_cutting; palecomb_spawn w8; saltwort_seed w8; bone_meal 1-3 w20; compost 1-3 w20; watering_gourd w6; honeycomb 1-2 w12; gourd_seed 2-3 w12; @quickroot w3; @greenward w3; @compost_word w3")
t('sacred', 1, 3, "honeycomb w15; kindness_mote w6; salt_blessing w8; lumen_dust 1-2 w15; daisy_wreath; incense_censer w2; spirit_bottle w5; amber w8; poultice 1-2 w12; @saints_day w3; @truce_ground w3; @borrowed_halo w2")
t('magic', 2, 3, "lumen_dust 2-4 w25; gloam_dust 1-3 w15; essence; focus_stone w6; keening w4; skip_shard w3; spirit_infusion w6; blink_tonic w6; history_book w3; @trade_places w4; @loft w4; @remake w2; @borrowed_glow w4; @argument_with_the_sky w3")
t('market', 0, 2, "dyed_cloth 1-2 w15; salt_pinch 3-6 w20; dye_red w8; dye_blue w8; dye_yellow w8; trail_mix 1-2 w15; sun_grapes 1-3 w15; kettle_tea w12; tangle_jam w12; cloth 2-3 w15; bowl 1-2 w12; pearl w3; map_shard w8; fawngold w3; honeycomb 1-2 w12")
t('machine', 2, 3, "wen_spring 1-3 w25; wen 1-2 w20; russet 1-3 w20; cord 1-3 w15; spark_prod w6; wind_key w6; charged_jar w4; storm_jar w3; drawstone w6; bellmetal w8; @thrown_spark w3; @earthing_word w3")
t('bones', 1, 2, "bone 2-5 w30; fang 1-2 w15; claw; tusk w6; amber w8; bone_meal 1-3 w15; map_shard w8; shell w8")
t('mine', 2, 3, "char 3-6 w25; russet 2-4 w20; wen 1-3 w15; harrow_nugget 1-2 w8; pick w6 :russet; prospect_hammer w4; miners_cap w5; miners_hotpot; rockwax 1-2; sluice_pan w4; lantern_core w5")
t('bridge', 1, 2, "map_shard w20; cord w20; travel_cake w20; fishing_rod w8; wen; fish_bait 2-4 w15; reed_pipe w5")
t('field', 1, 2, "hullgrain 3-6 w30; hullgrain_seed 3-6 w25; straw_decoy; sickle w5 :russet")
t('shore', 2, 3, "smoked_fish 1-3 w25; pearl; shell_grit 2-4 w20; fish_bait 2-5 w20; fishing_rod w8; cork_vest w4; salt_pinch 2-4 w15; cord 1-3 w15; fin_wraps w3; tide_roll 1-2 w12")
t('bath', 1, 3, "mendwort_salve w15; kettle_tea 1-2 w20; cloth 1-3 w25; pearl w5; dye_white; moss_slippers w6; brookmint_tea w12; honeycomb w12")
t('inn', 2, 4, "small_mead 1-3 w25; stew w20; bread 1-2 w20; barm_loaf w15; tangle_cordial w12; map_shard w15; chart w3; reed_pipe w6; travel_cake 1-3 w20; hunters_pot w8; @tall_tale w3; @round_of_soup w3")

t('leaf', 1, 2, "map_shard 1-2 w20; lumen_dust 1-3 w20; history_book w6; chart w5; essence w8; focus_stone w4; amber")
t('final', 1, 1, "history_book w10; chart w10; map_shard 2-3 w10")
t('clue', 1, 2, "map_shard w30; cloth w15; cord w15; honeycomb; lumen_dust; history_book w3")
t('arena', 1, 3, "poultice 1-2 w20; mendwort_salve w12; arrow 4-8 w15; travel_cake 1-2 w15; salt_pinch 2-4 w15; lumen_flash 1-2 w8; map_shard")
# ------------------------------------------------------------ Wrenfold (modest: these belong to somebody)
t('wren_longhouse_cellar', 2, 3, "knobroot 3-6 w30; gourd 1-3 w20; small_mead 1-2 w12; honeycomb w12; salt_pinch 2-4 w15; jerky 1-3 w15; hullgrain 3-6 w25; tangle_jam w8")
t('wren_bakery', 2, 3, "bread 2-4 w40; hullgrain 3-6 w25; barm 1-2 w15; barm_loaf w12; seed_crackers 1-2 w12; honeycomb w8; rush_flour 1-3")
t('wren_barn', 2, 3, "hullgrain 4-8 w30; hullgrain_seed 3-6 w25; knobroot_seed 2-4 w15; gourd_seed 1-3 w15; cord 2-4 w20; sickle w4 :russet; hoe w3 :russet; wool_tuft 3-6 w20; curry_comb w4")
t('wren_forge', 2, 3, "char 3-6 w30; russet 1-3 w25; wen 1-2; bellows w4; knapped_chert 1-3 w15; bellmetal w4; resin 1-2")
t('wren_stall', 2, 3, "salt_pinch 2-4 w25; dyed_cloth w12; honeycomb w15; cord 1-3 w20; cloth 1-2 w20; duskberry 3-6 w20; dye_red w6; dye_blue w6")
t('magician_hut', 2, 3, "lumen_dust 2-4 w25; gloam_dust 1-2 w15; essence w8; focus_stone w3; history_book w3; kettle_tea w12; @lantern_thought w4; @featherfall w4; @undo_knot w4")

# ------------------------------------------------------------ finds with a story of their own
t('caravan_last_stop', 2, 4, "salt_pinch 4-8 w30; dyed_cloth 1-3 w20; cloth 2-4 w20; trail_mix 1-3 w15; sun_grapes 2-4 w15; dye_yellow 1-2; pearl w5; fawngold w5; map_shard 1-2 w15; chart w4; drover_whip w3; saddle w3")
t('beekeeper_cottage', 2, 3, "honeycomb 2-5 w40; small_mead 1-3 w20; bee_smoker w8; bee_jar 1-2 w12; daisy_wreath w8; honeycomb 1-2 w10; tamers_biscuit 1-2; @good_with_animals w4")
t('inland_ark', 2, 4, "travel_cake 2-4 w25; jerky 2-4 w25; potted_meat 1-2 w15; seed_crackers 2-4 w15; hullgrain_seed 3-6 w15; moonmarrow_seed w6; cork_vest w8; reed_coracle w4; map_shard w12; cord 2-4 w15; @rainmaking w4; @the_long_wet w2")
t('lighthouse', 2, 3, "lumen_dust 2-4 w25; lantern_core w12; hand_lantern w8; signal_mirror w8; smoked_fish 1-3 w20; chart w5; map_shard 1-2 w15; cord 1-3 w15; @watchmans_lamp w5; @second_noon w2")
t('star_observatory', 2, 3, "lumen_dust 2-4 w25; chart w8; map_shard 1-2 w20; burning_glass w8; starmetal w4; focus_stone w6; history_book w4; starwort_tisane w10; @night_shift w4; @owl_hours w4; @daylight_debt w2")
t('storm_lectern', 2, 3, "charged_jar w12; storm_jar w10; wen 1-3 w20; drawstone w10; lumen_dust 1-3 w15; thunder_cordial w8; storm_helm w3; @argument_with_the_sky w5; @thrown_spark w5; @earthing_word w5; @the_skys_last_word w1")
t('deep_wreck', 3, 5, "harrow_nugget 2-4 w25; harrow w8; pearl 1-2 w15; fawngold 1-2; chart w6; map_shard 1-2 w15; dyed_cloth 1-3 w12; bellmetal 1-3 w15; gill_draught w6; ballast_belt w4; rillsilver 1-2 w8")
t('clay_legion_pit', 2, 3, "agate 1-2 w20; amber w15; fawngold w8; mason_chisel w10; map_shard w15; bone 1-3 w15; history_book w5; road_rammer w6; @stonefast w4; @crumble w4")
t('fallen_colossus', 2, 3, "bread 1-2 w20; knobroot 2-4 w20; mason_chisel w8; agate w12; lumen_dust 1-2 w15; map_shard w12; kettle_tea w12; history_book w4; @tall_tale w4")
t('giant_ribs', 2, 3, "bone 3-6 w30; fang 1-2 w15; jerky 1-3 w20; amber w10; bone_meal 2-4 w15; singing_sliver w3; map_shard w12; tusk w6")
t('sea_giant_bones', 2, 3, "bone 2-5 w25; pearl w15; shell 1-2 w15; wyrm_scale w3; ray_barb w6; map_shard w12; gill_draught w5; ink_sac 1-2 w12")
t('abandoned_hamlet', 2, 4, "fawngold 1-2 w12; dyed_cloth 1-2 w15; bellmetal w10; history_book w5; map_shard 1-2 w15; hullgrain_seed 3-6 w20; cloth 1-3 w20; amber; last_breath_locket w1")
t('chalk_chapel', 2, 3, "honeycomb w15; incense_censer w4; salt_blessing 1-2 w12; kindness_mote w8; fawngold w6; dyed_cloth w10; crier_bell w5; history_book w5; @saints_day w5; @truce_ground w4; @hush_hall w4; @borrowed_halo w3")
t('herbalist_hut', 2, 4, "mendwort_salve 1-2 w20; poultice 1-3 w25; drowse_tea w12; bitter_draught w12; kettle_tea 1-2 w15; dried_kettleleaf 1-3 w15; kettleleaf_cutting w10; shade_elixir w5; ironbark_decoction w5; fen_mask w4; @mend_flesh w4; @sickroom w3")
t('coral_garden', 2, 3, "pearl 1-3 w30; shell_grit 2-4 w15; pearl_focus w3; gill_draught w8; fin_wraps w6; shell 1-2 w15; ink_sac w10; fish_gig w5")
t('smoker_field', 2, 4, "vent_nodule 2-5 w30; brimstone 1-3 w15; gill_draught 1-2 w12; ballast_belt w6; pearl w8; murksteel w4; chart w5; hand_lantern w8")
t('careful_camp', 2, 4, "jaw_trap 1-2 w15; snare_loop 2-4 w20; tripwire_chime w10; caltrops 2-4 w12; hide 2-4 w20; rime_pelt w5; jerky 2-4 w20; game_call w8; poison_bait 1-2 w8; fang 1-3 w12; guard_collar w3")
t('ice_larder', 2, 4, "potted_meat 1-3 w25; smoked_fish 2-4 w25; rimekraut 1-2 w15; pickled_stormradish 1-2 w15; rime_broth w10; rimekale_seed 2-4 w12; tallow 2-4 w15; small_mead 1-3 w12; snowshoes w5; hoar_dust 1-2 w8; @early_winter w3; @skaters_road w3")
t('loft_quarry', 2, 3, "loftmetal 1-2 w15; loft_plume w4; char 2-5 w20; pick w8 :russet; miners_cap w8; featherfall_draught w10; rockwax 1-2 w12; ballast_belt w6; @kite_bones w4; @ballast w4; @loft w4")
t('ward_circle', 2, 3, "wardsalt_pinch 3-6 w30; grave_salt 1-3 w15; salt_blessing 1-2 w12; keening_chime w4; gloam_nail w6; ward_broth w10; lumen_flash 1-2 w10; bog_candle w5; @threshold w5; @dread w3")
t('launch_tower', 2, 3, "wen_spring 2-4 w25; springheel_jelly 1-2 w15; spring_greaves w5; featherfall_draught 1-2 w15; wind_key w8; fawngold w6; chart w5; map_shard w12; @featherfall w5; @hares_wager w4")
t('storm_mill', 2, 3, "charged_jar 1-2 w15; storm_jar w10; wen_spring 1-3 w20; spark_prod w10; wen 1-3 w15; drawstone w8; thunder_sheet w1; storm_pike w3; @thrown_spark w5; @storm_fence w4")

# ------------------------------------------------------------ dungeons: every crate, then the relic in the chief crate
t('kings_barrow', 2, 4, "fawngold 1-2 w20; bellmetal 1-3 w20; amber 1-2 w15; agate 1-2 w15; dyed_cloth 1-2 w12; grave_salt 1-2; lumen_dust 2-4 w15; pearl w8; map_shard w10; @stonefast w4; @keep w4")
t('kings_barrow_relic', 0, 0, "careful_crown; fawngold 2-3; chart")
t('twins_barrow', 1, 2, "honeycomb w20; daisy_wreath w15; amber w15; kindness_mote; lumen_dust 1-2 w15; salt_blessing")
t('twins_barrow_relic', 0, 0, "twin_wick")
t('honey_barrow', 2, 3, "honeycomb 3-6 w40; small_mead 1-3 w20; amber 1-2 w15; lumen_dust 1-2; bee_jar 1-2; dyed_cloth w8; @good_with_animals w4")
t('honey_barrow_relic', 0, 0, "queens_veil; honeycomb 4-6")
t('frost_tomb', 2, 3, "hoar_dust 2-4 w25; rime 1-2 w12; agate 1-2 w15; rime_pelt w6; lumen_dust 2-4 w20; ice_skates w6; rime_flask 1-2; @cold_word w5; @winter_mason w5; @skaters_road w4")
t('frost_tomb_relic', 0, 0, "sleepers_breath; hoarfrost_heart w1; @year_without_summer")
t('buried_clock', 2, 3, "wen_spring 2-4 w25; russet 2-4 w20; bellmetal 1-2 w15; wind_key; lumen_dust 1-3 w15; clockroot_brew w10; map_shard w10; cord 1-3; @cockcrow w4; @siesta w4")
t('buried_clock_relic', 0, 0, "stopped_watch; fawngold 1-2; @ordinary_tuesday")
t('smuggler_cellar', 2, 4, "salt_pinch 4-8 w25; dyed_cloth 1-3 w20; small_mead 1-3 w15; pearl w10; fawngold w8; map_shard 1-2 w15; chart w5; tangle_cordial w10; gloam_hood w3; @nobody_in_particular w4; @nothing_to_see w4")
t('smuggler_cellar_relic', 0, 0, "smugglers_shutter; wen 2-4; chart")
t('whisper_well', 2, 3, "lumen_dust 2-4 w25; keening w6; listening_horn w8; singing_sliver w5; gloam_dust 1-3 w15; kettle_tea w10; @ear_to_the_ground w5; @a_word_in_your_ear w4; @say_that_again w4")
t('whisper_well_relic', 0, 0, "well_voice; keening")
t('oubliette', 2, 3, "lumen_dust 2-4 w25; knapped_chert 1-3 w15; bone 1-2 w15; cellar_chips 1-2 w12; map_shard w12; bellmetal w8; @moles_blessing w5; @mouse_door w4; @small_and_quick w4")
t('oubliette_relic', 0, 0, "prisoners_spoon; map_shard 2-2")
t('counting_vault', 2, 4, "wen 2-4 w25; russet 2-5 w25; bellmetal 1-3 w15; fawngold 1-2 w12; rillsilver 1-2; agate 1-2; pearl w8; @tax_collector w4; @whats_in_the_bag w4")
t('counting_vault_relic', 0, 0, "auditors_bell; fawngold 2-4; waystone_key w1")
t('drowned_hall', 2, 3, "pearl 1-2 w20; wen 1-3 w20; bellmetal 1-2 w15; gill_draught w10; dyed_cloth w8; lumen_dust 1-3 w15; @douse w4; @dewpond w4; @otters_oath w4")
t('drowned_hall_relic', 0, 0, "tide_bell; pearl 2-3; @the_long_wet")
t('sunken_library', 0, 1, "map_shard w15; history_book w3; chart w2; lumen_dust w15; cloth w25; cord w20; fiber 1-3 w25; @truthlight w1; @tell_tale w1; @pocket_edition w1; @bright_idea w1; @clean_slate w1; @second_impression w1; @borrowed_legs w1; @thick_curtain w1")
t('sunken_library_relic', 0, 0, "unreturned_book; chart; @hush_hall; @blind_corner")
t('robbed_tomb', 2, 3, "bone 1-3 w20; cord 1-3 w15; pry_bar w3; hand_lantern w8; travel_cake 1-2 w15; fawngold w10; amber w12; map_shard w12; grave_salt 1-2; @undo_knot w4; @church_mouse w4")
t('robbed_tomb_relic', 0, 0, "burial_mask; harrow 1-2; fawngold 2-3; @hearthbind")
t('ember_crypt', 2, 4, "harrow_nugget 2-4 w25; harrow w8; char 3-6 w15; brimstone 1-3 w12; ember_draught w10; kiln_apron w6; murksteel w5; bellmetal 1-3 w15; @warm_hands w4; @kiln_glance w5; @smiths_arm w5")
t('ember_crypt_relic', 0, 0, "first_hammer; harrow 2-3; forge_heart w1; @dragon_summer")
t('cistern', 2, 3, "wen 1-3 w25; russet 1-3 w15; fishing_rod w8; smoked_fish 1-2 w15; bucket w10; cork_vest w6; gill_draught w8; @douse w4; @dry_yard w4; @dry_spell w4")
t('cistern_relic', 0, 0, "dry_cup; wen 2-4")
t('feast_hall', 2, 4, "small_mead 2-4 w25; potted_meat 1-2 w15; harvest_board w10; tangle_tart w12; bowl 2-4 w15; salt_pinch 2-4 w12; bellmetal w8; fawngold w6; hush_lyre w2; @sunday_lunch w4; @round_of_soup w4; @share_the_loaf w4; @dinner_bell w3")
t('feast_hall_relic', 0, 0, "thirty_first_cup; fawngold 1-2; @festival_feet")
t('last_gallery', 2, 4, "harrow_nugget 2-4 w25; char 3-6 w20; pick w10 :bellmetal; miners_cap w10; miners_hotpot 1-2 w12; rockwax 1-3; tremor_hammer w2; ore_compass w3; keening w6; @moles_blessing w4; @patient_quarry w3")
t('last_gallery_relic', 0, 0, "canary_lamp; harrow 1-2; map_shard 2-2")
t('mushroom_cellar', 2, 3, "palecomb_spawn 1-3 w25; loafcap_steak 1-2 w15; cellar_ragout w12; mushroom_skewer 1-3 w20; compost 2-4 w15; bone_meal 1-3 w12; moss_slippers w6; spirit_infusion w5; @compost_word w4; @quickroot w4")
t('mushroom_cellar_relic', 0, 0, "night_trowel; moonmarrow_seed 2-3; @the_green_hour")
t('singing_vault', 2, 4, "keening 1-2 w15; singing_sliver 1-2 w12; skip_shard w8; lumen_dust 3-5 w20; wellspar_focus w3; starmetal w6; murksteel w6; null_grit 1-2 w10; @hush_hall w4; @throw_your_voice w4; @seen_not_heard w4")
t('singing_vault_relic', 0, 0, "choir_fork; keening_focus w1; keening 2-2; @the_long_truce")
t('stone_labyrinth', 2, 3, "lumen_dust 2-4 w25; cord 2-4 w20; travel_cake 1-3 w15; map_shard 1-2 w20; hand_lantern w8; bellmetal 1-2 w10; waymakers w3; @blind_corner w4; @trade_places w4")
t('stone_labyrinth_relic', 0, 0, "clew; waystone_key; chart")
t('painted_tomb', 2, 3, "dye_red 1-2 w12; dye_blue 1-2 w12; dye_yellow 1-2 w12; dye_green 1-2 w12; fawngold 1-2 w15; agate 1-2 w15; amber 1-2 w12; dyed_cloth 1-2; grave_salt 1-2; @best_coat w4; @second_impression w4")
t('painted_tomb_relic', 0, 0, "tomb_brush; fawngold 2-4; barrow_crown w1")
t('lever_vault', 2, 4, "fawngold 1-3 w20; bellmetal 1-3 w20; rillsilver 1-2 w12; pearl 1-2 w12; agate 1-2 w12; harrow_nugget 1-2 w12; wen_spring 1-2; @tax_collector w4; @keep w4")
t('lever_vault_relic', 0, 0, "misers_key; fawngold 3-5; harrow 1-2")
t('ice_larder_relic', 0, 0, "ice_saw; small_mead 2-3")

def things(root):
    """key -> kind for everything a pick may name."""
    out = {}
    for folder, kind in (('blocks', 'Block'), ('items', 'Item'), ('spells', 'Spell')):
        for f in glob.glob(os.path.join(root, folder, '*.ron')):
            for k in re.findall(r'\(key: "(\w+)"', open(f).read()): out.setdefault((kind, k), True)
    return out

def ron(root):
    known = things(root); L = []; bad = []
    for key, (lo, hi, entries) in T.items():
        picks = []
        for e in entries.split(';'):
            w = e.split()
            if not w: continue
            name = w[0]; mn = mx = 1; wt = 10; mat = None
            for x in w[1:]:
                if x[0] == 'w' and x[1:].isdigit(): wt = int(x[1:])
                elif x[0] == ':': mat = x[1:]
                else: a, b = x.split('-'); mn, mx = int(a), int(b)
            if name[0] == '@': kind, name = 'Spell', name[1:]
            else: kind = 'Item' if ('Item', name) in known else 'Block'
            if (kind, name) not in known: bad.append("%s: unknown %s" % (key, name))
            if mat and ('Item', mat) not in known: bad.append("%s: unknown material %s" % (key, mat))
            picks.append('(thing: (kind: %s, key: "%s"), min: %d, max: %d, weight: %d%s)' % (kind, name, mn, mx, wt, ', material: "%s"' % mat if mat else ''))
        L.append('(key: "%s", rolls_min: %d, rolls_max: %d, picks: [\n  %s]),' % (key, lo, hi, ",\n  ".join(picks)))
    return L, bad
