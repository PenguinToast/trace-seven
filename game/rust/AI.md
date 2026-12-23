# Native solo opponent

The match controller gives `bot::choose` the acting seat's projected board and
difficulty. The bot scores the actions on that board and returns an index.
It can look up printed rules for visible cards. It has no access to the
other seat's hand, deck registration, unrezzed prints or future draws.

A card declares [public hints](cards/src/ai.rs) alongside its rules. These
describe payouts, run income and draw effects. [Scoring](server/src/native/matches/bot.rs)
uses the chosen ability mode and the counters on the selected physical copy.
A restricted credit for trashing a card cannot fund an ordinary action. Keep
strategy weights and difficulty settings in the opponent.

## Checks

From `game/rust`, run the scenarios after changing choices or card hints.
They cover closing paid windows, declining optional actions, completing games
at all three difficulties and explaining unavailable abilities.

```sh
cargo test --locked --offline -p trace7-server --features native -- \
  native::matches::bot::tests native::matches::hints::tests
```

Use the longer comparison when a change could alter deck matchups, run
frequency or the ability to finish a game.

```sh
cargo test --locked --offline -p trace7-server --features native -- \
  native::matches::bot::tests::compare_library_decks --ignored --exact --nocapture
```

The comparison loads both lists through the room deck resolver. Each deal
starts with `ManualMatch::from_decks`. Both bots choose from their respective
`acting_view` menus and every decision goes through `ManualMatch::apply` at
the current revision. Each game must include a run and have a winner within
4,200 decisions. Count runs when the engine reports a run start, including
runs from events and abilities. Count basic run actions separately. The
comparison runs in memory without a database or network.

The seed is `t7-native-{corp}-{runner}-{i}` with the list IDs printed in the
output and `i` starting at zero. Both seats use `i % 3`, cycling through
Apprentice, Operator and Architect.

## 2,494-print comparison

All 99 games finished in 61,354 decisions. Corp won 31 and Runner won 68.
The journal recorded 1,621 runs, including 1,444 basic actions. These
numbers cover the same 27 pairings as the earlier runs. They include changes
to the bot, card abilities and timing. The largest Runner margin was in
Starter, with 11 of 12 wins. This sample warrants more play testing before
using the result to tune difficulty.

## 1,095- and 1,238-print comparisons

All 99 games finished in 59,219 decisions, with 40 Corp wins and 59 Runner
wins. Comparing the same seeds against the earlier reference below, only
Spar HB versus Advanced Anarch changed. It went from 1–2 to 2–1 over three
games and from 1,892 to 1,634 decisions. The bot policy was unchanged.
These totals alone do not identify the rule that changed the decisions.

## Earlier reference run

All 99 games finished in 59,477 decisions. The Corp won 39 and the Runner
won 60. The table gives Corp wins followed by Runner wins.

| Lists | Games | Wins | Decisions |
| --- | ---: | ---: | ---: |
| Starter | 12 | 3–9 | 3,308 |
| Boosted | 12 | 6–6 | 4,999 |
| Standard pairings below | 75 | 30–45 | 51,170 |

| Corp list | Night Shift | Spar Anarch | Spar Criminal | Spar Shaper | Advanced Anarch |
| --- | ---: | ---: | ---: | ---: | ---: |
| Spar HB | 0–3 | 1–2 | 0–3 | 2–1 | 1–2 |
| Spar Jinteki | 2–1 | 2–1 | 1–2 | 2–1 | 1–2 |
| Spar NBN | 1–2 | 2–1 | 1–2 | 1–2 | 1–2 |
| Spar Weyland | 0–3 | 1–2 | 0–3 | 2–1 | 2–1 |
| Switchyard | 2–1 | 2–1 | 1–2 | 0–3 | 2–1 |

The existing 84 games kept their previous win totals, 32 Corp and 52 Runner.
They took 50,419 decisions, up from 50,414. Only the three Spar HB pairings
against the other Spar lists changed in length. Precision Design now shares
score ordering with the agenda and any eligible upgrades. The new Advanced
Anarch games took 9,058 decisions across five opponents.

Compare the same seeds before and after a change to investigate large
swings in decision counts or results. Three deals per Standard pairing
cannot establish balance or rank difficulty levels. This comparison
does not measure agreement with the TypeScript opponent's strategy.
