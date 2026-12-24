# UI art direction v2 (replaces ui.md section 2; layouts, data and behaviour stay)
The user's verdict on v1: "looks like AI". Rounded dark glass panels, amber pill buttons, icon chips: generic. Out.

## One idea
**The interface is made of things from the valley.** No panels, only objects someone in Wrenfold made: paper, ink, leather, canvas, wood, stone, wax, thread. Lit by the same warm light from the upper left as the world, painted in the same gouache style as the blocks. If you can't say who made it and out of what, redesign it.
Taste rules: one system; real thing over decoration; every mark has a job; no ornament frames, no scrollwork, no fake-medieval kitsch, no parchment-brown everything; no glow, gradients-for-show, or drop-shadow stacks; text always crisp, high contrast and quick to read. Restraint: one strong object per screen, generous empty space on it.

## Materials (all generated in the shader from noise, no bitmaps)
| Material | Look | Used for |
|---|---|---|
| Paper | warm off-white 0xEFE6D2, visible fibre, soft deckle edge, slight waviness, a faint fold | book pages, letters, speech, recipe cards, toasts |
| Leather | dark oxblood/umber, pores, worn lighter at the corners, waxed-thread stitches | book cover, belt, straps |
| Canvas | heavy undyed cloth, weave, seams, stitched pockets | pack |
| Wood | planed paleleaf plank, grain, tool marks, pegs | bench, signposts, sliders' rails |
| Stone | the altar's slate, chipped edges, chiselled lettering | fusion, spells |
| Wax, thread, brass | seals, ribbons, map pins, buckles | locks, bookmarks, toggles |
| Ink | soft uneven stroke with pooling at the ends; pencil for uncertain things | all lines, icons, sketches, progress |

## Type
Embed OFL fonts (with licence files) so Mac and Windows match: an old-print serif with real character for titles and laws (for example IM Fell English), a very readable book serif for running text (Alegreya or similar static cuts), one natural handwriting for people's words and notes (not a cute one; test at 16 px). No system sans anywhere in the game except the "Plain" accessibility style. Numbers readable, no monospace.

## Screens
- **World History**: a thick open book lying at a slight angle: leather boards showing round the edges, page block thickness growing on the left as history grows, gutter shadow, ribbon markers for Timeline / Laws / Forming / Your deeds. Laws are inked in, each with a small procedural ink drawing of its subject. Forming ones are pencil and get darker as they near. The margin holds handwritten notes ("34 trees. I counted.") by a dry-humoured, unnamed chronicler. **Lock** = press a wax seal on the entry. **Revert** = strike the line through in red ink; the ink soaks in, the world answers. A believed-but-wrong cause is a villager's scribble in another hand. Pages turn.
- **Speech**: scraps of cut paper held up in the world beside the speaker, never app bubbles. Shape carries feeling: calm = plain torn strip; anger = sharp-torn, heavy ink, shakes once; fear = small, wavering line; sorrow = damp, ink runs; joy = bouncing baseline; awe/faith = deep blue paper, gold ink; magic = letters slightly out of order that settle; children = crayon. Words write themselves in time with the babble voice. Far away you see only scribble that resolves into words as you approach. Overheard gossip is smaller with a dotted edge. The tail is a thin torn sliver toward the mouth.
- **Talk**: camera eases in on the villager; the world stays visible. Their words on paper beside their head; yours is a strip you write on by hand at the bottom, suggestions are loose slips. What they believe shows as a small ink drawing of the claim (a moon, a wolf) that fills in with ink the more they believe. Trust = how close they stand and their face, plus one plain line. No meters.
- **Pack**: an opened canvas roll with stitched pockets; you, drawn as a paper doll in 3D beside it. **Hotbar**: a leather belt with nine loops, the chosen one's strap lifts. Health = a stitched red cord that unravels; food = a loaf that is bitten away; sway = a candle; breath = bubbles in a jar. They hide when full.
- **Craft**: the workbench top seen from above, recipes as pinned cards with ink drawings; unknown ones are blank card backs. **Fuse**: two hollows in a stone with the things in them and a crack of light between that shows instability. **Describe**: an empty page and a quill; understood words turn from grey to ink, and a drawing of the thing sketches itself as you type. **Spells**: carved stones set in a ring.
- **Map**: drawn on hide by the same chronicler, only where you have been, with your own names and pins.
- **Toasts**: a law settling = a page corner flips in with a wax thud. Whispers = one handwritten line, no box.
- **Home**: a carved wooden signpost standing in the live 3D scene; each board is a choice, the board you point at swings. Play is the biggest board, freshly painted. New World = a traveller's journal with a page per topic; presets are tied bundles of notes. My Worlds = framed small paintings leaning on a shelf, each the world's thumbnail with a handwritten name. Settings = the same journal, plain and quick.
- **Death** = the page goes dark at the edges and the chronicler writes one line. **Pause** = you close your eyes halfway: soft vignette and three hanging boards.
- Controls: slider = bead on a cord; toggle = a wooden peg; choice = stamped word with an ink ring; button = a stamped paper tag or board that presses in; text field = ruled line; scroll = ribbon.

## Rules that stay
Fast (HUD 0 allocations, each screen < 0.5 ms), keyboard focus always visible (hand-drawn ink ring), scale / contrast / reduce motion honoured, and a **Plain style** switch in Accessibility that keeps v1.
Judge every screenshot against: would a player screenshot this and send it to a friend? Could it belong to another game? If yes to the second, it is not done.
