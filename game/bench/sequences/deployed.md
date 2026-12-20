# Does the fixed opponent change the result?

The main comparison keeps the Corp and engine fixed to measure the Runner's change. In Hard Skirmish both bots use the updated card estimates, and the engine tells them when a run restricts spending, access or steals and when a strength modifier expires.

We replayed the 240 shuffles selected for the one-run comparison with **the full Runner in both arms**. Each used the same registered lists, seat views and seeded variation. We compared the fixed Corp and engine (`e54f24719`) with both updated (`4cc86b8b4`).

| Panel | Pairs | Games showing a new signal | Different action sequences | Different winners |
| --- | ---: | ---: | ---: | ---: |
| NetrunnerDB | 120 | 12 | 2 | 0 |
| Reboot | 120 | 26 | 0 | 0 |

In 238 games, every action, selected score and run itinerary matched. The two exceptions were the only decks with Reverb, whose rez cost falls for each other unrezzed ice. The Corp now takes that discount into account. In each case, updating only the Corp reproduced the entire updated decision record. Updating only the engine reproduced the original decision record.

- In `multirun-v1-02a6d389b86c79628bc2`, the Corp installed Vertigo on HQ after installing Reverb on R&D. Previously it took a credit. It won one turn earlier with eight points instead of seven.
- In `multirun-v1-542eec9cb6fe8baf04ba`, the Corp selected Reverb instead of Scatter Field on turn 10. The recorded final totals and turn were unchanged.

These results support using a fixed opponent on this subset. They do not establish equivalence on other shuffles. Expiring strength appeared in 32 games. Only three games showed a steal restriction, two a spending restriction and one an access restriction.

## Browser check

On eight tactical fixtures and a complete Reboot game, Chromium loaded the AI module served on port 4310 and matched Node's output exactly. Chromium also agreed with Bun on all 363 actions and all 44 run itineraries. Twenty-three plans called for two or three visits. One heuristic score and one point estimate differed from Bun's by about 10⁻¹⁵. Neither difference affected the choice.

The AI module download grew by 18,379 bytes with gzip level 9 or 16,883 bytes with Brotli quality 6, measured with Node's zlib module.

## Reproduce the paired games

From the repository root, summarize [the archived pairs](parity.jsonl.gz) or replay them using the [shared deal manifest](deals.jsonl.gz). Use Bun 1.4.4 and a checkout containing both game revisions.

```sh
game/with-bun bun game/bench/sequences/parity.mjs

p=$(mktemp -d)
mkdir "$p/stock" "$p/new"
git archive e54f24719:game '*.ts' '*.mjs' '*.json' | tar -xf - -C "$p/stock"
git archive 4cc86b8b4:game '*.ts' '*.mjs' '*.json' | tar -xf - -C "$p/new"
game/with-bun bun --smol game/bench/sequences/parity.mjs "$p/stock" "$p/new"
```

Append one seed to the last command to replay a single pair. The script verifies end conditions, turns, points, stack size, tags, decision count and a SHA-256 digest of the two seats' chosen action keys, scores, run itineraries and associated sequences. It counts the new signals on each acting seat's view. For differing actions it checks the first difference and replays the two changes separately.
