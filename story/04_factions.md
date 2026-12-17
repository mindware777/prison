# Factions and Relationships

Crews are defined by turf and trade, not by race.

## Crews

| Crew | Boss | Turf / trade | Character |
|---|---|---|---|
| **Quarry Boys** | Raymond "Deacon" Holt | Kitchen, delivery trucks, tobacco and phone smuggling | Old-school outfit from a quarry town. Money and face. Pays off Captain Orr |
| **Red Hand** | Jesse Pike | Yard, weight pile, pills | Young and violent. Wants the Quarry Boys' place |
| **The Shop** | Earl "Hammer" Gunderson | Machine shop and laundry, tool making | Craftsmen. Act neutral, sell to both sides. Owe the Quarry Boys |
| Old-timers | Walter "Pops" Greer | Information | Nobody's side, everybody's respect |

## Staff

| Line | People | Stance |
|---|---|---|
| Administration | Warden Margaret Whitfield | Career first. Covers incidents for the numbers; not in on Halvorsen |
| Crooked | Captain Douglas Orr, Officer Brandon Choate | Orr is paid by Halvorsen; Choate does his errands to cover a gambling debt |
| Straight | Officer Frank Jarrell | By the book, suspicious of Cal, despises dirty cops but won't move without proof |
| Civilian | Nurse Hannah Ruiz, Chaplain Isaiah Booker | Ruiz keeps records of "accidents"; Booker runs the chapel, a neutral ground |

## Relationship map

```
              kickbacks                    war
Capt. Douglas Orr ◀──── Quarry Boys ◀═══════════▶ Red Hand
   │  ▲                    │ debt                    ▲
   │  └─ Off. Choate        ▼                         │ "accident" contract (Act II)
   │     (gambling debt)  The Shop ── Lenny Kowalski (owes Moran; the informant)
   │
   │ answers to          Walter Greer ── neutral, respected by all
   ▼                          │
Warden Whitfield         Cal Brennan ── Eli Navarro (next cell, night talks)
   ▲                          │
   └─ Off. Jarrell        Megan Brennan (outside; visitation)
      (straight)              │
                     Gil Strand (Halvorsen's fixer) ──pays──▶ Orr
```

## Stats

- **Crew reputation** (Quarry Boys / Red Hand / The Shop): −100..100. Helping one costs standing with its rival.
- **Personal trust** (Walter, Jarrell, Eli, Ruiz, Choate, Lenny): the demo's single `trust` extended per person.
- **Suspicion**: the demo's `suspicion`, the guards' shared memory. High = more rounds, more searches, easier trips
  to the hole.
- **Threat**: how dangerous Captain Orr thinks Cal is. Digging into the truth raises it, which brings attacks and an
  earlier transfer date.
