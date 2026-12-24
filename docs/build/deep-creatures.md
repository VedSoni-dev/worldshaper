# Night, cave and giant creatures

Files: `crates/ws-content/content/creatures/deep.ron` (34 species), `creatures/giants.ron` (14), `items/deep_drops.ron` (21 items).
Everything is props plus at most 8 rules. No code knows any of these keys.

## Shared vocabulary
| Idea | How a rule tests it |
|---|---|
| Placed light | `Light(cmp, v)` at the creature's own cell |
| Light in the hand | `Holding(who: Other, what: (need: [(Glow, Ge, 40 or 60)]))` in a `Sees` rule (torch 94, lantern 100, hand lantern 80, bog candle 60) |
| Noise / stillness | `Hears(min_r: 0)`: the player moving, not crouched, within their noise radius. Standing or crouching raises nothing |
| Salt | any item with `Sacred >= 10`, held (`Holding`) or dropped (`Near(kinds: 16 ...)`, `Sees(kinds: 16 ...)`): salt_pinch, grave_salt, keening chime, milestone chip |
| Music | signals `chime` (keening chime r 10, singing sliver r 8, mother geode r 16) and `bell_rung` (the bell block, r 16) |
| Water | `Adjacent(water)` every 40 ticks, `FlagSet(Wet)`, `Weather(Rain)` |
| The mark | `Hexed` on the player: set by striking a weeper, mossgrim or moonmoth, or killing a waylost. Boneherds attack the marked, duskmares will not come near. `grave_salt` used with no target lifts it |

Own signals (none chained): `night_cry` (telltale, 16 m; barrowwights and knellghasts walk to it), `bone_rattle`, `discord`, `hound_bay`, `crown_call` (barrow crown; wights and boneherds stand down and come).

## Counters at a glance
| Creature | Tell | Counter |
|---|---|---|
| barrowwight, barrowlord | cold, slow walk | salt held or dropped within 3-4 m; dawn |
| boneherd | grazing skeletons | leave them: a bone each at dawn. Hit one and all attack |
| telltale | shriek | stand still or crouch; feed it and it warns you of dark things instead |
| fellwing | wingbeats overhead | stand still; stay under cover (its strike lifts you) |
| rimeghast | frosts torches out | a striker: Flammable 90 |
| bogcandle | a light that keeps its distance | hold a bowl and get within 2 m: drops `bog_candle` |
| tidewalker | wades ashore | drop anything with Value >= 10 |
| waylost | lamp ghost | sheathe weapons, hold food within 3 m: one map shard |
| weeper | crying | hold a flower within 3 m: 2 grave salt. Never hit it |
| drywight | salt figure | water or rain |
| stormwick | spark in a storm | do not hold metal (Conductive >= 50) |
| dimwalker | boulder with eyes | light >= 5 freezes and softens it |
| hushling | cold sip when you rest | make noise, or any note |
| knellghast | rings when hit | a note makes it solid for 15 s |
| fogstrider | fog | clear weather, ground above y 125 |
| tallowman | walking candle | keep it dry; relight it with a striker |
| duskmare | night horse | crouch up, feed 10 times, keep it in a stable under light 8 by day |
| dirgecaller | sings wights up | a note silences it for 30 s |
| glyphmoth | written wings | hitting it teleports the hitter (use it on wolves) |
| wickhound | pale, eyeless | put the light away |
| gloomstalker | eyes at the edge of the torchlight | keep a flame (Glow >= 60) in hand |
| clatterbones | bone heap | crouch past; a note lays it down |
| choirling | singing | chime: they light the cave. Hit one: all hostile |
| shardling | splits when struck | a note deals 60 to every one in earshot |
| slagling | hot coal | water turns it into a glasstone drop |
| droplurk | Levity 60, lives on the ceiling | light >= 8 shows it; crouch under it |
| stonegrub, orewhisker | harmless | feed and tame: slow tunnels, ore finder (glows within 5 of ore) |
| nullmite | swarm | stow magic items; bait with dropped lumen dust |
| mirelick | blocks the tunnel | salt: shrinks a third for 2 minutes and leaves |
| delver | undead miner | put the pick away; collect the soft ore it knocks loose |
| mossgrim | green sitter | sit quietly within 4 m: 1 HP a second |
| harrowback | armoured beetle | light >= 9 (Armor 85 -> 15), or a charge |
| dousewisp | damp spirit | none needed: it puts fires out |

## Giants
All: weight 1, alone, Size 80-100, 400-600 HP. Phase meter is the giant's own `Value` prop (0 / 20 / 40, permanent +20 at 66 % and 33 % health), so each phase rule fires exactly once and leaves no counter behind.
| Giant | Where | Weakness | World effect | Reward |
|---|---|---|---|---|
| barrowlord | steppe, wood, night | salt ring; gone at dawn | fog, wights, boneherds | barrow_crown (commands the dead) |
| mistmother | fen, night | light >= 9 where she stands | fog on arrival, clear night on death | mist_veil (Stealth +70 for a minute) |
| strawking | farms, night | a scarecrow within 6 m; fire | reaps unguarded crops | straw_heart (+4 growth stages on use) |
| moonmoth | woods, night | none: peaceful. Light >= 12 lands it | sheds moon scales, awe; clouds if killed | moon_scale (low gravity 30 s) |
| thunderhoof | steppe | mud or anything Sticky >= 30 | tramples turf to loam, stampedes herds, dust | thunderhoof_horn (herding) |
| noontyrant | saltflat, day | shade (light < 12); gone at dusk | dries pools, clear sky, rain on death | tyrant_eye (Glow 100 in hand) |
| unmoored | crag, steppe | null grit (Magic < 20 grounds it) | floats animals away | loft_stone (rise for 5 s) |
| pilgrim | anywhere | a pick (+14 a hit) | awe, speed blessing; standing stone on death | milestone_chip, husk cores |
| pinefather | pinehold | fight in a clearing; fire | plants pines, calls wolves | heartwood, elder saplings |
| hollowhorn | highcrag | a bell as a decoy (15 s dazed) | bellows stone into falling gravel | echo_horn (breaks Hard <= 60 at reach) |
| snowsleeper | snowfell | stay quiet; chime = lullaby | snow when hurt | sleeper_down by sneaking, hoarfrost_heart (freezes water) |
| shardmother | keening hollows | a note cracks her shell 10 s in 15 | grows about 1 keening shard per 2 days | mother_geode (focus + chime r 16), keening |
| slagmother | emberflow depth | only soft within 2 of emberflow; water freezes her 15 s | bakes water to glasstone | forge_heart, slag_plate |
| capfather | lumen grotto | dropped salt; light the grotto (heals under light 6) | plants glowcaps | spore_heart (+20 max health, 3 at most) |

## After 100 hours
- Nothing here breeds except stonegrub, orewhisker (Breeds 20) and three rare predators (Breeds 2-3). Night spirits leave at dawn or age out in about 30 minutes.
- Every rule that makes a block or an item has a species-wide budget of 1 to 4 a minute and a nearby-count condition (moss < 3, glowcap < 6, shard < 6, sapling < 2).
- Summons are capped by a nearby count or fire once per phase; the engine's 48-per-species cap is the backstop.
- Permanent gains are bounded by the engine's drift cap of 60 per prop (spore_heart: three hearts).

## Tuning
- Rarity: `habitat.weight`. Dark things share the 8-per-cell dark table with the gloamer, so 2-6 is already common.
- A counter too easy or hard: the `dur` on the ModProp it applies, or the cooldown of the rule.
- Giant length: `hp`, then the `Heal` amounts in the "wrong place" rules.

## Known gaps and assumptions
- `tallow` and `ember_gland` are the items of `items/land_drops.ron`; if they are renamed, change two drop lines.
- Not checked in a running game. Assumed from reading ws-sim: `Hears` gives distance >= `min_r`; feeding raises `Ate` with Other = the player; a creature's own `Used` is never raised (so nothing here needs it); a signal from a held item has no entity as Other, so listeners use `Seek`/`Flee`, never `Follow`.
- If held lights do not reach the light engine, `tyrant_eye` and `bog_candle` only count through the `Holding` rules.
- Explosions (pilgrim r 4, shardmother, slagmother, capfather r 3) dig real holes. Power is 30-40, so stone at the centre only.
- The snowsleeper's `c_wake` is a per-entity counter and stays behind when it dies (one map entry per sleeper).
- No recipes use the new items: I do not own a recipe file. `null_grit` (tag `null`), `singing_sliver`, `moon_scale` and `grave_salt` are meant as fusion reagents.
