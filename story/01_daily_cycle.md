# Daily Cycle

Free roam by day, like an open-world game. The difference: **the clock is the law**. Every inmate, guard and crew
runs on the timetable (`src/sim/schedule.rs`), and so does the player.

## Schedule

| Time | Event | Player |
|---|---|---|
| 06:00 | Wake-up, count | Cell door opens |
| 06:30–07:30 | Breakfast (odd blocks first) | Mess hall: rumors, trades, beefs |
| 07:30–11:30 | Work detail (laundry, kitchen, shop) | Assigned job. Skipping raises suspicion |
| 11:30–12:30 | Lunch | |
| 12:30–14:30 | Yard | Crew turf, scouting, deals |
| 14:30–16:30 | Work detail | |
| 16:30–20:30 | Free time: showers, library, chapel, visitation, infirmary | Most main missions happen here |
| 20:30 | Evening count announcement | |
| 20:55 | "Five minutes to lockdown." Guards start sweeping the tiers | |
| **21:00** | **Lock-in** | Cell doors lock |
| 21:00–06:00 | Night | **Cell actions** (below) |

## The 9 PM rule

- At 21:00 the player must be in their own cell. Anyone outside is hunted down and escorted back: big suspicion
  hit, and a chance of **1–3 days in the hole** (solitary). Days in the hole are skipped, and the cell is tossed:
  hidden items can be lost.
- Being chased at 21:00, or already high suspicion, means the hole for sure.

## Night: cell actions

At night the cell is the whole stage. Each action costs game time; guard rounds pass at fixed times.

| Action | Time | Effect / risk |
|---|---|---|
| **Sleep** | → next day 06:00 | Skip straight to morning. Hours slept set tomorrow's stamina (under 6 h = fatigued) |
| **Dig** | 1 h steps | Tunnel progress ↑, makes noise and debris. Caught on a round = game over for that route |
| Hide the work | 15 min | Cover the hole (poster, bunk), bag the debris (dump it tomorrow in the yard or laundry) |
| Craft | 30–60 min | From parts gathered by day (spoon → chisel, wire → bug, etc.) |
| Study (library book) | 1 h | Skills ↑: electrical, plumbing, medicine, law |
| Knock / vent talk | 15 min | Night-only talks with the neighbor (Eli Navarro) |
| Write a letter | 30 min | Contact outside (Megan). Mail is read: careful wording |
| Make a dummy | 30 min | A bundle in the bunk, so a round doesn't spot an empty bed at once |

- **Rounds**: 22:00, 00:00, 02:00, 04:00 (more when security is raised). A flashlight sweeps each cell. Out of bed
  or a visible hole = caught. Footsteps and radio chatter give a two-minute warning.
- **Night events (random)**: surprise cell search, a note slid under the door, the neighbor's SOS, a blackout, a
  scream down the tier.
- The player can sleep right away and skip to morning. Night is optional for those who just play the days, and the
  busiest time for those building an escape.

## Systems this needs

- Force lock-in at 21:00 (escort, hole), a night action menu, the rounds, sleep → 06:00 with fatigue.
- The hole as a state that skips days.
