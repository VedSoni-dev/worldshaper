# PEAK: story, help, feel, bosses, and mods on demand (user request)

## 1. Story: "The world is listening"
One mystery under everything, never a cutscene wall, always optional, never blocks the sandbox.
- **Premise**: you wake on the knoll with no past. The book in your pack is already half written, in your handwriting. The world does what it is told, and it stopped trusting people once. Someone shaped this valley before you, was loved for it, and then was struck out of the book in red ink: **the First Shaper**. Their laws still leak from under the world. The dry voice who keeps your history book knew them.
- **Act I (first hours) The Struck Page**: tiny wrong things: a chair set for nobody in every house, a name villagers' mouths skip over, a law nobody wrote (Founder's Oak never casts a shadow at noon), a red line that appears in your book. **Act II (5-15 h) The Nine Leaves**: nine torn pages hidden in ruins, in beasts, in people's secrets, each a law of the First Shaper, each teaching a Gift or a truth, each contradicted by someone. **Act III (20 h+) The Author**: the question is not who the villain was but what you have written. The finale is assembled from YOUR world: your worst law, your most loved villager, your strangest creature speak as witnesses. Three endings (strike your own name, share the pen, keep writing), none ends the save; each leaves permanent, visible change.
- **Clues** are physical: carvings, letters, repeated symbols, villager contradictions, odd geometry, a melody (the valley leitmotif), star positions, things that react to the book. Findable in any order, 40+ of them. The player can connect them: the **Loose Threads** spread in the book pins clue sketches with red thread; correct links reveal a line in the chronicler's hand.
- **The book** therefore holds: History (laws), Loose Threads (mystery), Errands (quests), Bestiary/Herbal (what you met, sketches fill in), Gifts. One object, ribbons for each.
- **Errands** (quests): never "kill 10". Given by people with reasons, found, overheard, or caused by your own laws. Generated from real state (needs, grudges, beliefs, laws, Director events) plus ~60 hand-written ones with choices that matter and become history. Always several ways to finish, failing is interesting, rewards are odd and useful. At most 5 open, no icons over heads, a soft ink mark on the map only if asked.

## 2. Help for beginners
- The first 5 minutes teach by doing: the chronicler writes one short line in the margin when you hesitate, exactly about what you look at ("That's wood. Hold the left button until it gives up."), and praises rarely. Every key shown as a drawn keycap that matches the player's bindings.
- A gentle first path, always optional: look around, wood, tools, light, food, meet Pip who drags you to the village, first night, first law. If the player is lost for 60 s, the world offers something: Pip shouts, a bird leads, smoke rises.
- `?` or holding H anywhere: "What can I do?" three concrete ideas from the current situation (what you hold, see, lack, have started). A recipe helper: look up any item, see how to get it, pin it, and the pack marks what is missing.
- Never repeat a hint the player has acted on. Off switch. Works with reduced reading: icons plus few words.

## 3. Feel: animation, impact, spectacle
- **Impact frames**: on heavy hits, finishers, boss breaks, big spells and law births: 1-3 frames of stark two- or three-tone ink (paper and ink, or the element's colour), speed lines, then snap back; preceded by 40-90 ms hit-stop on attacker and victim only (presentation, the sim never pauses), with camera kick and a bass thud. Style: brush and gouache, never generic anime glow. Off under reduce_flashes / reduce_motion (replaced by a soft squash and sound).
- Weapons: distinct 3-hit strings per weapon type, anticipation, smear, follow-through; brush-stroke slash arcs coloured by material; sparks, splinters, chips by surface; victims squash, recoil, stagger, ragdoll-lite tumble with box parts on death and turn into ink scraps.
- Spells: each verb has its own drawing language, each subject its material: charge-up (sigil inks itself in the air), release, travel, impact, aftermath on the terrain. Legendary spells change the sky.
- World: digging has rhythm and cracks, blocks pop in with squash, trees crack, lean and fall for real, doors swing, chests breathe out light, cooking steams, tamed animals nuzzle, villagers gesture as they talk, first-person hands do everything by hand.
- Law birth: the ripple crosses the land and everything it touches changes one after another, title written across the sky in ink.

## 4. Bosses and mobs
- 14 giants become real fights: name written in ink on arrival, own arena that changes, own music, 3 phases, 6-10 moves each with readable tells (0.5-1.2 s), punish windows, a trick to discover, a non-violent way through, and a finish you will tell people about. Plus 6 story bosses tied to the Leaves, and a **Nemesis**: the creature that killed you most, or that you wronged, grows, gets a name, remembers, and hunts you with your own tricks.
- Moves are data and usable by ANY creature, including ones players describe: `charge, slam, sweep, leap, beam, volley, burrow, summon, grab, roar, spin, trail, shockwave, blink, shield, enrage`. Every mob gets at least 2 moves and one habit; elites with a visible twist appear at night and in dungeons.

## 5. Mods on demand: the Proving Ground
"Whatever the AI makes on the spot must be quality." Nothing the player asks for, with AI or without, enters the world unproven.
1. **Understand**: words -> a promise list: checkable statements ("glows", "flies", "explodes when hit", "is made of ice", "guards me").
2. **Draft**: built-in imagination makes one instantly; a connected AI may write up to 3 richer ones, including whole packs (creature + its drop + block + spell + law) in the same data language, never code.
3. **Validate** by schema and worth (GIFTS.md).
4. **Prove** in a hidden pocket world: a small deterministic ws-sim arena on a worker thread, a few hundred to a few thousand ticks in milliseconds: does each promise really happen? Does it move, attack, spread, stop spreading, stay in budget, not crash the food web, not grief a house, not trivialise survival? A building must stand on ground, have a floor, a door you can walk through, light, headroom, a roof. A weapon must hit. A spell must do something visible.
5. **Look**: silhouette readable, colours match the words and contrast with grass and night, not a duplicate of an existing thing, right size.
6. **Repair**: each failed check has an automatic fix (add the missing rule, clamp, recolour, add a door); re-prove; with AI, send it the failed checks once for a second attempt. Best scoring draft wins.
7. **Show**: while it forms, the page shows the promises being ticked in ink one by one; what could not be kept is said plainly and funnily. Never ships silently broken.
Budget: built-in draft proven in < 60 ms on a worker, AI drafts < 400 ms total; no effect on frame or tick. Same gate for fusion results, imported creations, Director species. Every result can be tweaked in words ("bigger", "less angry", "make it follow me") and goes through the gate again; versions kept, one tap back.
