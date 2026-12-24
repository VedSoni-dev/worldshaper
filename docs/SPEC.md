# WORLDSHAPER spec (wins over docs/design/* wherever they differ)
Order of authority: BRIEF > this file > crates/ws-types source > DECISIONS > design docs. Design docs hold the detail; read the one for your system in full.
The stub APIs in each crate's `lib.rs` are the contracts between agents. Keep their signatures. Need a change to a contract or ws-types? Prefer an additive method in your own crate; otherwise write the request in your report, do not edit another owner's file.

## Rulings on design conflicts
1. **Properties**: only the 63 of `Prop` (properties.md section 2). Other docs' names map: Hardness/Endurance->Hard or Mass, Bite->tool Hard, Eff/Edge->Sharp, Guard->Armor, Vitality->Alive, Might->Strength, Aggression->Aggressive, Fear->Fearful, Pack->Social, Trust/Tameness->Tameable, Nourish->Edible, Luminous/Light->Glow, Weight/Heavy->Mass, Float->Levity, Charge->Charged, Fragile->Brittle, Holy->Sacred, Rot->Decay, Moist->Wet, Rarity->Value, Resonant/Arcane->Magic, Stable/Null/Focus->a tag (`stable`, `null`). Tool class, station, role, shape are fields on BlockDef, not props.
2. **References are `Sym` keys everywhere** (rules, laws, saves). `BlockId` exists only in voxel storage and the registry. No id remapping needed on import except runtime block ids (`creations: Vec<(u16, Creation)>`). Use `sym!("wolf")` in code.
3. **Tools**: dig formula, tiers and recipes from progression.md; stats through `ws_create::tool_stats` (bite=Hard, speed=Sharp, endurance=Mass, guard=Armor of the material).
4. **Inventory**: 9 hotbar + 36 bag + 4 armour slots (`HOTBAR`, `BAG`, `ARMOR_AT`). List crafting, no grid.
5. **Time**: a day is `settings.ticks_per_day()`; tick 0 of the day = sunrise, half = sunset. `SkyState::time` 0..1 from sunrise.
6. **First law**: whispers <60 s and omens per divergence.md. In Classic the first law is held until the first sunset (the Turning, first-ten-minutes.md 6.2: bell, ripple from the cause centroid) and then always lands, scaled by change speed. After that the divergence.md governor paces everything: **one shared pacing counter in LawState** for divergence, belief, magic and Director laws. Player-made truths and rituals count too but are never refused.
7. **Law ownership**: ws-law owns laws, templates, history, dials, caps. Mind, magic and Director only send `Op::ProposeLaw`; the sim calls `LawState::enact`. Belief law templates are ordinary `content/laws` files with `FeedSrc::Belief(predicate)`. A single-channel deed -> divergence. History, two channels, species, feuds, disasters -> Director.
8. **Light** is sim state, updated inside the tick under `LIGHT_NODES_PER_TICK`; each column arrives with its own light and the sim stitches borders. Meshes bake light, so light changes remesh.
9. **Columns**: the sim blocks (does not tick) when a column in `R_BLOCK` is missing. Headless runs generate synchronously.
10. **Regions** are 128 m squares (`RegionId`) for ledger, strain, budgets of the Director. Rule budgets are per section.
11. **Peaceful** keeps predators; they never target the player. Death: bag goes to a cairn that never despawns, hotbar and armour stay.
12. **Names**: village = Wrenfold. Director default = Storyteller. Player = "you".
13. **Threads**: performance.md section 3 (main, sim, 2 hot + N cold workers, io/save, AI, audio).
14. **Sim content of saves**: `SimParts`. Every crate serialises its own state to postcard and validates on load.
15. **AI providers** (`AppSettings::ai_provider`, `ai_model`). The game is complete without any. `Local`: Ollama at 127.0.0.1:11434, default the largest installed qwen that fits, JSON-schema output. `Claude` / `ChatGpt`: the player's own signed-in agent over ACP (Agent Client Protocol, JSON-RPC on stdio), a child process we start; only when the player picks it, because it uses their subscription. `ApiKey`: GAME_AI_KEY, then Keychain service `worldshaper`, model `claude-haiku-5-5`. `Agent`: any program that speaks ACP on stdio, picked from a detected list or typed as a command (`ai_target`). `Server`: any OpenAI-compatible chat endpoint (LM Studio, llama.cpp, vLLM, a hosted one), URL in `ai_target`, optional key in the Keychain. `Auto`: Local if running, else ApiKey, else built-in. Every provider gives the same validated `AiReply`. ACP agents get no tools: no fs or terminal capability, every permission request refused, empty temp cwd. Creating never waits: the built-in result forms first and the AI version replaces it if it arrives before the forming ends, or as a later refinement.
16. Sway (magic) is the only magic resource; fusion instability costs nothing else.

## Tick order (ws-sim)
commands -> player physics -> creatures/villager bodies -> rule engine (events, timers, active cells, random ticks) -> water/fire/falling -> light -> inventory/crafting -> mind.step -> magic.step -> law.step -> director.step -> apply Ops in order -> spawn/despawn -> publish.

## Visual target
"Gouache diorama" (renderer.md 1). UI per ui.md 2. If it looks like Minecraft or like a default dashboard, it is wrong.

## Content rules
- Files: `crates/ws-content/content/<folder>/<yourname>.ron`, each one RON list of the matching struct in ws-types (`things.rs`, `law.rs`). All fields optional unless you need them. `scripts/cargo-lock.sh test --release -p ws-content` must pass: it checks every cross reference.
- Example block: `(key: "meadow_turf", name: "Meadow turf", tags: ["soil","grass","natural"], props: {Solid: 100, Hard: 10, Opaque: 100, Alive: 40, Spread: 30, Fertile: 30}, tool: Dig, look: (base: 0x7E9A5B, accent: 0x5F7F49, pattern: Moss, contrast: 40), sound: "step_grass", forms: [(Withered, "loam")])`
- Rule: `(on: Touched(by: (kinds: 14)), when: [(c: Light(cmp: Le, v: 6))], do: [Damage(who: Other, amount: 2, kind: Pierce)], chance: 2500, cooldown: 20)`; `kinds` bits: 1 block, 2 creature, 4 villager, 8 player, 16 item, 32 spell, 14 living.
- Thing: `(kind: Item, key: "stick")`.
- Tags in use. Blocks: soil stone sand wood trunk leaf plant crop sapling flower ore metal glass light built liquid ice fungus crystal cloth station natural grass magic. Items: fuel food raw meat wood fiber metal tool weapon seed dye reagent treasure feather hide. Creatures: grazer predator prey livestock fish bird insect dark deep giant undead spirit mount.

## Canonical keys (base set; add freely, never rename)
**Blocks**: meadow_turf loam peat clay sand gravel stone deepstone rootstone chalk snow ice water emberflow quicksilt mud silt; paleleaf_log paleleaf_leaves paleleaf_sapling pine_log pine_leaves pine_sapling willow_log willow_leaves willow_sapling elder_log elder_leaves elder_sapling; plank brick stonework thatch clearpane saltglass; char_seam russet_ore wen_ore salt_crystal lumen harrow_ore keening_shard chert; tall_grass reed fern moss mushroom glowcap bramble daisy bluebell poppy lily kelp; hullgrain_crop knobroot_crop duskberry_bush gourd_crop; torch lantern bench hearth kiln forge loom resonator crate bedroll door ladder fence stairs slab; bell shrine altar cairn waystone boundary_stone standing_stone scarecrow hive glasstone ash rubble tilled_soil path wool cobweb.
**Items**: stick cord fiber knapped_chert char russet wen bellmetal harrow keening resin feather hide wool_tuft bone fang salt_pinch lumen_dust gloam_dust egg raw_meat cooked_meat raw_fish cooked_fish bread hullgrain knobroot duskberry gourd honeycomb stew hullgrain_seed knobroot_seed gourd_seed pick axe spade sickle hoe blade spear maul bow arrow sling shield helm vest leggings boots bucket water_bucket striker essence focus_stone history_book.
**Creatures**: woolback fenhen longear branchdeer tusker driftfish shorepincher hum_bee wolf cragcat bogmaw gloamer burrowjaw lanternmoth stonehusk skyray.
**Biomes**: home_valley paleleaf_wood pinehold fen dry_steppe saltflat highcrag snowfell shore open_sea lumen_grotto keening_hollows. **Trees**: paleleaf pine willow elder.
**Sounds** (synthesised by ws-audio, unknown keys fall back by prefix): step_grass step_soil step_stone step_wood step_sand step_snow step_water dig_* break_* place_* hit hurt eat splash bell howl bird chirp hum shiver ripple forming_start forming_end law toast page click hover deny open close cast miscast thunder rain wind fire explode craft pickup levelup voice_low voice_mid voice_high growl squeak flap.
**Fx**: dust leaves splash steam spark flame smoke petals glow_motes heal poison frost shock crumble hearts anger tears stars confetti fizzle ripple blood_none.
**Law aspects**: activity temperament trust diet habitat mobility growth population social nature stability belief economy speech style daynight light fire lightning deep roads items names magic sleep death decay.
**Predicates** (belief): is_god is_sacred is_cursed is_lucky is_friend is_enemy is_dangerous is_safe is_food is_poison is_valuable is_forbidden is_wise causes stole killed lied helped owns loves.

## Definition of working
Your crate compiles without warnings, clippy clean, has tests for its design doc's checks that apply, and does its job through the stub API. Report measured numbers only.
