# Native deck and print coverage

From `game/`, run the summary for a quick check or save the full JSON report in
the ignored build directory. Both commands run the native Rust registration
and opening code on shipped content. They need no database, server or account.

```sh
node --experimental-strip-types rust/coverage.mjs --summary --require-all
node --experimental-strip-types rust/coverage.mjs > rust/target/coverage.json
```

## Reading the report

- `catalog` counts stable print IDs including identities, historical editions,
  Reboot and scenario-only pieces. `defined` means
  [the card registry](../cards/src/registry.rs) returned a definition. `unknown`
  lists source IDs absent from the Rust catalog. Both unknown IDs and cards
  without definitions appear in `missing`. `missingIdentities` is a subset.
- `formats` uses [published pool membership and bans](../../catalog.ts)
  at each exact format pin. For the two fixed formats it takes the actual
  lists including their otherwise untagged identities. `recognized` comes
  from Rust. Each format's library and deal counts keep the presets' original
  pin. A zero denominator means there are no shipped examples in that group.
- `decks` compares TypeScript validity, Rust format validity and
  [Rust registration](../live/src/manual.rs) separately. A registration
  also requires the identity and every distinct print in the list. Read
  `error` alongside the complete missing list to identify other blockers.
- `ai` covers the [Skirmish library](../../lists.ts). `openedPairs` lists
  Corp and Runner preset IDs that actually dealt with the native engine.
  `compatiblePairs` counts the original pairings, including mixed constructed
  formats. `openingFailures` identifies compatible, registered pairs that
  failed at deal time. Difficulty and AI decision quality are separate checks.
- `story` follows all journal answers, including skipped choices, and counts
  distinct combinations of chapter, mission, player side and default lists.
  `lessons` uses each exercise's own opponent edits. `decksOpen` tests an
  ordinary deal with those lists. For admitted pairs, `openingMatched`
  checks the authored mission, pinned hands, discards, rig, server ice
  and roots. A [seeded fixture](../deal.mjs) checks the draw order and
  next random sample. Every physical copy must have a distinct handle.
  The [lesson checks](../checkLessons.mjs) separately exercise
  seat and deck selection, authored actions and instructions over sockets.
- `puzzles` counts the [shipped positions](../../puzzles/index.ts) using
  [the editor inventory](../rules/src/puzzle/position.rs), including scored and hosted
  cards. An empty missing list only establishes definition coverage. These
  positions bypass ordinary deck validation and require separate checks for
  setup, choices and solutions. Community puzzles are outside this inventory.
- `priorities` counts affected lists or setups per missing print. Each case
  contributes once regardless of copy count. `lastGap` counts cases missing
  only that print. Counts across categories overlap.

[The inventory script](../coverage.mjs) uses TypeScript content helpers at
development time. [The Rust example](../live/examples/coverage.rs) queries
the production registry and runs the admission and deal checks. A passing
deal does not establish that every interaction on the cards is implemented.
