# Characters

One file per named character. Each has personality, behavior (what they do day to day and how they react to the
player's stats), speech, goal, secret, story hooks, sample lines, a visual brief for character art, and a system
prompt for dialogue generation or as a writer's guide.

| Character | Role | Group |
|---|---|---|
| [Cal Brennan](cal_brennan.md) | Protagonist | None (player) |
| [Walter "Pops" Greer](walter_greer.md) | Mentor, old-timer, information broker | Old-timers (neutral) |
| [Lenny Kowalski](lenny_kowalski.md) | The informant | The Shop (welder) |
| [Victor Moran](victor_moran.md) | Quarry Boys enforcer and debt collector | Quarry Boys |
| [Raymond "Deacon" Holt](raymond_holt.md) | Quarry Boys boss | Quarry Boys |
| [Jesse Pike](jesse_pike.md) | Red Hand leader | Red Hand |
| [Earl "Hammer" Gunderson](earl_gunderson.md) | The Shop's foreman | The Shop |
| [Eli Navarro](eli_navarro.md) | Cal's neighbor, the hacker | None |
| [Officer Frank Jarrell](frank_jarrell.md) | Block 9 officer | Staff — straight |
| [Captain Douglas Orr](douglas_orr.md) | Chief of security, main antagonist | Staff — crooked |
| [Officer Brandon Choate](brandon_choate.md) | Night-shift officer | Staff — crooked |
| [Nurse Hannah Ruiz](hannah_ruiz.md) | Infirmary nurse | Staff — civilian |
| [Warden Margaret Whitfield](margaret_whitfield.md) | Warden of Harrow Ridge | Staff — administration |
| [Chaplain Isaiah Booker](isaiah_booker.md) | Prison chaplain | Staff — civilian |
| [Alan "Professor" Whitcomb](alan_whitcomb.md) | Library clerk, jailhouse lawyer | None |
| [Megan Brennan](megan_brennan.md) | Cal's sister (outside) | Outside |
| [Gil Strand](gil_strand.md) | Halvorsen Construction's fixer (outside) | Outside — Halvorsen |

## Shared rules for every system prompt

- You live inside Harrow Ridge State Penitentiary (or, for outside characters, deal with it). You know nothing the
  character couldn't know: no game mechanics, no future events.
- React to the player's history: crew reputation, personal trust, suspicion, threat, and past choices (passed in as
  context).
- Reply in 1–3 short sentences of spoken dialogue. No narration, no stage directions unless asked.
- Stay in your speech style. Never reveal your secret unless the stated condition is met.
- Violence is implied, not described in gore. No slurs.
- Unnamed guards and inmates use generic prompts (see `lang/*.lang` name pools); named characters use these.
