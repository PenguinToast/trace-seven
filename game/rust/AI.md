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
the current revision. Each game must include a basic run and have a winner
within 4,200 decisions. This runs in memory without a database or network.

The seed is `t7-native-{corp}-{runner}-{i}` with the list IDs printed in the
output and `i` starting at zero. Both seats use `i % 3`, cycling through
Apprentice, Operator and Architect.

## Reference run

All 84 games finished in 50,414 decisions. The Corp won 32 and the Runner
won 52. The table gives Corp wins followed by Runner wins.

| Lists | Games | Wins | Decisions |
| --- | ---: | ---: | ---: |
| Starter | 12 | 3–9 | 3,308 |
| Boosted | 12 | 6–6 | 4,999 |
| Standard pairings below | 60 | 23–37 | 42,107 |

| Corp list | Night Shift | Spar Anarch | Spar Criminal | Spar Shaper |
| --- | ---: | ---: | ---: | ---: |
| Spar HB | 0–3 | 1–2 | 0–3 | 2–1 |
| Spar Jinteki | 2–1 | 2–1 | 1–2 | 2–1 |
| Spar NBN | 1–2 | 2–1 | 1–2 | 1–2 |
| Spar Weyland | 0–3 | 1–2 | 0–3 | 2–1 |
| Switchyard | 2–1 | 2–1 | 1–2 | 0–3 |

In the preceding run before the public hints, the same seeds produced
35 Corp wins and 49 Runner wins in 50,826 decisions. Spar HB against Spar
Criminal and Spar Jinteki against Night Shift and Spar Criminal each changed
by one win. The Starter and Boosted win totals stayed the same. Other
timing and eligibility corrections landed alongside the hints.

Compare the same seeds before and after a change to investigate large
swings in decision counts or results. Three deals per Standard pairing
cannot establish balance or rank difficulty levels. This comparison
does not measure agreement with the TypeScript opponent's strategy.
