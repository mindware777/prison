# PRISON — Story Bible (v0.2, draft)

> Status: draft for discussion. Setting: a fictional American state prison. All names, places and companies are
> original. The current 7-scene demo becomes Act I unchanged in structure.

## Pitch

Cal Brennan, a fire protection engineer framed for a warehouse fire that killed twelve people, learns that the
"transfer" scheduled for him in 21 days is a death sentence arranged by the prison's chief of security. By day he
moves freely through Harrow Ridge: the mess hall, the laundry, the shop, the yard, the chapel, building trust and
debts with crews, guards and old-timers. At 9 PM every night he is locked in his cell, and that is where the escape
gets built. There are many ways out; who he trusted and what he chose decide how it ends.

## Setting

- **Harrow Ridge State Penitentiary**: a 1950s state prison in a forested river valley, partly modernized. About
  1,800 inmates. The player lives in **Cell Block 9**, the old general-population block.
- **Coldwater Supermax**: the "transfer" destination. The transfer order has no matching paperwork at Coldwater.
- **Halvorsen Construction**: the contractor that built the warehouse that burned. Its fixer pays Harrow Ridge's
  chief of security to make sure Cal never testifies.

## Files

| File | Contents |
|---|---|
| [01_daily_cycle.md](01_daily_cycle.md) | The day schedule, the 9 PM lock-in, night actions in the cell, patrols |
| [02_main_story.md](02_main_story.md) | Acts I–III, key events, endings |
| [03_escapes.md](03_escapes.md) | Eight escape routes: prep, window, failure cost |
| [04_factions.md](04_factions.md) | Crews, staff lines, relationship map, reputation and stats |
| [characters/](characters/README.md) | One file per named character: personality, behavior, speech, secrets, system prompt, visual brief |

## Names in the game

The demo (scenes 1–7) uses these names in `lang/en.lang` and `lang/ko.lang`, under the text keys
`speaker.walter`, `speaker.moran`, `speaker.lenny` and `speaker.jarrell` (scene keys follow, e.g. `s2.walter.*`).
Unnamed guards draw American surnames from `surname.*`.

Voice clips that said the earlier names aloud are set aside in `assets/voice/en/stale/` until they are generated
again: `s2.walter.who1`, `s2.walter.eat`, `s3.walter.moran`, `s3.moran.owe`, `s3.walter.joined`,
`s5.think.walter` (filed under their old keys).

## Decisions (as implemented)

1. **Deadline**: fixed. The transfer notice comes on the morning of day 3; the van comes 21 days later (day 24).
   Captain Orr moves it up once, by up to 5 days, when Cal's threat reaches 75.
2. **The informant**: always Lenny Kowalski. Two of three clues (Moran, Choate by the fence, Eli's visitor logs)
   unlock the confrontation.
3. **Character prompts**: a writers' guide. Dialogue in the game is scripted (`lang/*.lang`, `c.*` keys).
4. **Fire motif**: yes. The fire-alarm route can start a real fire; putting it out costs the window, leaving it
   changes the ending's epilogue.

## In the game

The campaign is `src/campaign/` (free roam on the prison clock, nights in the cell, the story director, the eight
routes, endings, a save every morning). Title menu: **New game** plays the prologue (the demo's seven scenes) and
carries its choices into day 2; **New game (skip prologue)** starts on day 2; **Continue** loads the last morning.

Keys: WASD/mouse, Shift run, E interact, F or left click punch, right click or Q block, J (or Tab) journal, hold T
to let time pass, Esc pause.

The prison is one walkable world. Cell Block 9, the main corridor, the mess hall, the laundry and the yard are the
game's own (`src/level.rs`, `src/areas.rs`). Past the crash gate is the Blender-built compound
(`tools/building/compound.py`, `tools/blender/prison.py`): the rest of the corridor, the workshop, the infirmary,
the chapel, the library, the visiting room and the control center. It exports its colliders and lockable doorways
to `assets/custom/prison/colliders.txt`. Doorways open and lock on the timetable. At barred gates, E buzzes Cal
through. The staff stand in their rooms, and E on them opens that room's menu. Everyone wears the hero's body
(orange shorts for inmates, navy for staff and guards).

Fights: bodies have health. A knockout lasts about 25 s, and E searches a man who is out cold. Guards come running a
few seconds into a fight. If they get Cal and he threw the first punch, it's a day in the hole; otherwise they
escort him away. If he stays 22 m clear of them for 8 s, he loses them (heat goes up). If Cal is knocked out, he
comes to in the infirmary two hours later, robbed. Content starts fights with `Cmd::Fight` (the shower attack,
Pike's test).

Debugging: `PRISON_CAMPAIGN=1` starts the campaign; `PRISON_CAMPAIGN_AT="5,21:10"` picks the day and time;
`PRISON_CAMPAIGN_SET="notice,trust.walter=3,item.chisel=1"` sets flags and numbers; `PRISON_CAMPAIGN_POS="x,z,yaw"`
starts Cal there (e.g. `-26.2,191,3.14` in the chapel); `PRISON_FIGHT=2` sends two men at him; `PRISON_RATE` sets the clock
speed (game seconds per real second, default 20); `PRISON_JOURNAL=1` opens the journal.
