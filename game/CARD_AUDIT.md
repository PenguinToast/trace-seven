# Engine and card interaction audit

November 25, 2026 · Current rules fingerprint `2-94f99941cbe6f006`

We reviewed all 613 canonical cards in the [bundled catalog](data/cards.json), including flip sides, against their definitions and shared engine behavior. The rules baseline is [Comprehensive Rules 26.03](../library/rules/comprehensive-rules-v26.03.txt) and the [NetrunnerDB rulings](../library/raw/netrunnerdb-rulings.json) in the November 16 snapshot. The build links 859 gameplay ruling records to passing named tests. The other five records concern etiquette, illustrations or flavor text. One test can cover several records. A reference does not establish that every variant in a ruling was tested.

## After the engine refactor

All 985 tracked effects run in the deterministic suites. Bankhar’s replacement subroutine now has its own handler on the card. The original 247 omission checks still pass and the effect-to-test index is unchanged. Four new tests cover Hush removing and restoring Rime’s special rez permission, Hákarl reacting to a subtype gained from Pelangi, declining Bellona in Archives without triggering Audrey or Loup, and Wage Workers counting the same action even if its label changes.

To compare versions, point `REFERENCE_GAME` at a trusted local copy of the old game directory. The sampler loads that engine and checks the initial position, every recorded input, the pending rule choices and all three views after every move. It stops a game at the first discrepancy and reports the seed. See [test results](CHECKS.md) for the comparison with `f235f93`.

```sh
export REFERENCE_GAME=/absolute/path/to/previous/game
node --experimental-strip-types fuzz.ts 500 1
WINDOWS=1 MANUAL=1 node --experimental-strip-types fuzz.ts 200 4001
BOT=1 node --experimental-strip-types fuzz.ts 300 5251
unset REFERENCE_GAME
```

## Outcome verification before the refactor

These results use rules fingerprint `2-638031e38550b055`.

The first audit left 247 effects that had run only in randomized games. We added 140 deterministic cases with assertions about choices, targets, costs, destinations and the resulting game state. The [effect-to-test index](bench/effect-outcomes.csv) gives the test file and case name for each effect. Files live in [tests/engine](tests/engine). Some effects run in several cases.

| Previously sampled effects | Targeted | Tested | Assertion failed when effect was omitted |
| --- | ---: | ---: | ---: |
| Corp agendas, assets, upgrades and operations | 91 | 91 | 91 |
| Runner programs, hardware, resources and events | 80 | 80 | 80 |
| Ice and identities | 76 | 76 | 76 |
| **Total** | **247** | **247** | **247** |

The [omission check](tests/audit/sensitivity.mjs) starts with passing tests, then suppresses each target handler in isolation and reruns the files that exercised it. Each omission must produce an assertion failure. Two effects initially escaped detection because Backstitching and Info Bounty can each identify the same mark. They now have independent tests as well as a shared-mark test.

| Issue found | Corrected behavior |
| --- | --- |
| Slap Vandal and Hush | Removing the broken subroutine doesn't give the program a second activation in the same encounter. |
| The Back | A recoverable card must have a trash symbol in an ability cost. A reference to that symbol in the effect is insufficient. |
| F2P and Lethe | When a console returns to the grip, the Runner must free any excess memory. |
| Descent | When it returns to HQ, hosted cards are trashed by the game. |
| Expendable ice and Angelique | Revealing the card as a cost can earn Hyoubu's first reveal credit. |
| Epiphany Analytica | A theft or qualifying trash while the identity is blank still uses the first occurrence of the turn. |
| Lamplighter | The agenda's original server determines which ice is trashed, including when Détente steals from HQ outside a run. |

All 984 recorded handlers now execute in the deterministic suites. Only the 247 new targets received the individual omission check. That check establishes sensitivity to a missing effect. Incorrect amounts, other branches, choices and combinations can still escape detection. The measurement excludes the 42 passive or shared-logic cards described below.

The full suite passed 960 tests. Repeating the three match configurations below completed 6,250 games, 1,730,792 decisions and 312 reversed-menu replays with no detected failures.

```sh
node --experimental-strip-types tests/audit/run.mjs --outcomes > /tmp/effect-outcomes.csv
node --experimental-strip-types tests/audit/run.mjs --omit-each > /tmp/effect-outcomes.csv
```

Both commands read the original CSV as a fixed checklist and fail on missing targets. The second also checks the assertions by omission. Keep the baseline CSV intact when updating the index.

## Initial audit findings

The rest of this report preserves the baseline from rules fingerprint `2-b88729111f895044`.

| Rule or interaction | Example checked |
| --- | --- |
| First occurrence in a turn | Buffer Drive installed after the first qualifying trash must wait until next turn. Two Drives can rescue different cards from the same batch. Cyberdex Sandbox can't collect a second purge bonus by entering play late. |
| Credit and damage costs | Running Hot leaves the grip before payment. Spending Mystic Maemi's credit and taking core damage can trigger The Twinning and Steelskin Scarring together. The Runner chooses their order before the event becomes active. |
| Attribution and order | Zwicky sees credits when an operation or agenda grants them, even when the payment and later effects leave the Corp's balance unchanged. Tranquility Home Grid's income during an operation doesn't count. Nuvem looks at R&D after the operation goes to Archives. |
| Simultaneous effects and choices | Colossus chooses both trash targets before either leaves play. Key Performance Indicators draws and shuffles as one mode. Ásmund selects two distinct titles before hosting either. |
| Counters and lasting effects | Cookbook and a virus's install ability work in either order. Brasília and Thunderbolt stack. Talut's bonus survives losing the resource. Arissana's delayed trash cannot follow a program through reinstallation. |
| Changing or suppressing ice | Hush can remove extra subroutines mid-encounter. A pending break keeps its original targets. Anvil, Unsmiling Tsarevna and Gold Farmer distinguish printed subroutines from added ones. |
| Moving and replacing cards | Yagi swaps ice without moving the Runner. Into the Depths counts the replacement when passed. Swaps also handle hosted cards and install reactions. |
| Suppression and prohibitions | Light the Fire! suppresses root abilities on rez, access and trash. Perfect Recall can stop Whistleblower. Charm Offensive cannot select a protected Kessleroid or prevent the Corp replacing it later. |
| Unusual win conditions and rare plays | Tests exercise Jeitinho's alternate win, Afterimage bypassing Lethe, Sericulture's scoring restriction and Chain Reaction against Hostile Architecture. |

Regressions are grouped by [ice and identities](tests/engine/iceIdentityAudit.test.ts), [Runner installations](tests/engine/runnerCardsAudit.test.ts), [Corp installations and agendas](tests/engine/corpCardsAudit.test.ts), [events and operations](tests/engine/actionCardsAudit.test.ts) and [cross-card interactions](tests/engine/rareInteractions.test.ts). Two checks derive expected outcomes directly from printed text for 86 simple subroutine slots and 25 icebreakers facing three ice types. Other tests exercise specific timing windows, targets and amounts.

## Initial effect coverage

The [per-card CSV](bench/card-effects.csv) lists set, type, card ID and handler. A 1 means the effect started executing in the named source. Offering an action, constructing a generator or drawing a card alone does not count.

| Card type | Cards reviewed | Cards without tracked handlers | Tracked handlers | Entered in tests | Entered only in sampled games |
| --- | ---: | ---: | ---: | ---: | ---: |
| Agenda | 59 | 5 | 85 | 53 | 32 |
| Asset | 60 | 1 | 83 | 51 | 32 |
| Event | 63 | 0 | 110 | 96 | 14 |
| Hardware | 52 | 3 | 83 | 67 | 16 |
| Ice | 93 | 0 | 251 | 188 | 63 |
| Identity | 50 | 5 | 67 | 54 | 13 |
| Operation | 65 | 2 | 70 | 54 | 16 |
| Program | 79 | 21 | 93 | 73 | 20 |
| Resource | 57 | 2 | 96 | 66 | 30 |
| Upgrade | 35 | 3 | 46 | 35 | 11 |
| **Total** | **613** | **42** | **984** | **737** | **247** |

The original combined runs reached all 984 tracked handlers. For 94 cards, all tracked handlers ran only in the sampler. The rows with `test=0` defined the follow-up checklist above.

The 42 cards with a blank handler use passive rules, shared breaker logic or deck restrictions. The recorder also omits static modifiers and legality predicates on cards with other tracked effects. Some of these have independent tests, including Hackerspace's host discount, K2CP Turbine, scoring requirements and the icebreakers above.

Entry can end in a declined choice or a condition that does nothing. Menu options from the same ability provider share one entry, as do dynamically generated subroutines. A test can enter an effect incidentally. These numbers measure execution of registered effects. They cannot establish how many combinations behave correctly.

## Randomized matches and replay

| Configuration | First seed | Games | Decisions | Replays | Failures |
| --- | ---: | ---: | ---: | ---: | ---: |
| Smart timing, sampled legal moves | 552201 | 4,000 | 737,777 | 200 | 0 |
| Always stop, manual payments | 761501 | 1,250 | 730,198 | 62 | 0 |
| Hard AI on both sides | 401001 | 1,000 | 259,170 | 50 | 0 |

All three runs observed the 611 Open-eligible cards. The two starter-only identities fall outside the sampler. Only the first row contributes to the CSV. The sampler checks hand visibility, priority, nonnegative credit pools, finite values, Runner hosts and progress. Every twentieth seed replays recorded decisions with each menu reversed and compares the final frame.

Seed 555531 exposed a crash when a blocked Runner trash left a marker on Kessleroid. A later Corp install tried to pay for ice that should have been removed. The engine now keeps attribution on the trash instruction. Both the reduced test and the original game pass.

## Repeat the checks

Run from `game/`. The recorder loads only in the audit subprocesses. Omit the game count and seed for a report from the engine, ruling and puzzle tests alone.

```sh
npm run check
npm test
npm run build
node --experimental-strip-types tests/audit/run.mjs 4000 552201 > /tmp/card-effects.csv
MANUAL=1 WINDOWS=1 node --experimental-strip-types fuzz.ts 1250 761501
BOT=1 node --experimental-strip-types fuzz.ts 1000 401001
node --experimental-strip-types fuzz.ts 1 555531
```

A change to rules or legal menus can change the sampled line for a given seed. Preserve a reduced scenario for each failure. The highest remaining risk is interaction among multiple nested reactions, especially when effects change source activity, zone or legal targets. Random matches cannot judge the intended outcome of every such sequence.
