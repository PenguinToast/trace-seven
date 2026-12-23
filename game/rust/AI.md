# Native solo opponent

The [server](server/src/native/matches/bot.rs) passes the [Rust policy](ai/src/lib.rs)
a typed [seat observation](rules/src/observation.rs), its own registered
cards, difficulty, practice context and the previous memory. Fixed Hard
Skirmish also authorizes the public counts in the opposing list. The policy
never receives hidden hands, future draws, deck order, or the random seed.
For practice actions and psi bids, the server supplies a deterministic
private sample independent of game randomness.

The policy observes the public decision and scores the legal offers.
Its result includes a proposed next memory. The server plans without
holding a database row lock, rechecks the head and revision, and records
the proposed memory with the move. A retry, abandoned plan or abandoned
branch cannot update another decision's memory. Rewinding restores the
last observation and intentions on the selected branch.

A card declares [public hints](cards/src/ai.rs) alongside its rules.
A payout depends on the chosen ability mode and counters on the exact
copy. A restricted trash credit cannot fund an ordinary action. Strategy
weights and difficulty settings belong to the policy.

For a possible install or an unknown piece of ice, both planners use the
card's [protection bonus](cards/src/ice.rs) and the public destination.
The Runner samples candidate prints from the remaining public distribution.
A face-up ice uses its observed strength, including active effects. A
hypothetical ice may still differ when its strength depends on other cards
or counters.

The [Runner planner](ai/src/runner/planning/sequence.rs) checks whether
earlier visits can fund a winning run. It prices the actual order of
payments, saves enough cards for damage and counts temporary credits only
until that run ends. A successful-run reward can pay access costs but
cannot fund the encounter before it. After each decision the planner
rechecks the public defenses and remaining budget.

## Independent decisions

From `game/rust/` compare the same typed offers and seat-visible inputs
against the TypeScript planner. Both engines must reach the same board
before comparing a decision. The ordinary comparison stops at the first
disagreement in each deal. With `--teacher-force`, the reference action
advances both games and the native policy remembers that action. The
second mode can measure later decisions even when an opening choice differs.
Use both reports before claiming policy equivalence.

```sh
cargo build --locked -p trace7-ai --example compare_policy
node --experimental-strip-types ai/comparison.mjs 8 160
node --experimental-strip-types ai/comparison.mjs 2 80 --teacher-force
node --experimental-strip-types ai/comparison.mjs 8 160 --teacher-force
```

### Comparison during the port

The two-seed run matched all 875 decisions across both seats, two deck
pairs and three difficulties. With eight seeds the policies agreed on
6,164 of 6,170 decisions before stopping each game at its first disagreement.
All six disagreements came from Hard Runner, three on each deck pair.
Hard Runner matched 1,093 of 1,099 choices. Of the 90 games that stayed in
agreement, 47 finished and 43 reached the 160-step cap.

Following the reference choices for all 96 games gave 6,377 matching
decisions out of 6,387. Hard Runner matched 1,306 of 1,316, including
678 of 682 with Starter and 628 of 634 with Boosted. Hard Corp matched
all 964 decisions. Easy and Medium Runner matched all 2,354 decisions.
Forty-eight games finished and 48 reached the cap.

The compared boards, menus and observed memory fields agreed throughout
these runs. The comparison covers nine Runner memory fields at every
difficulty and additional card knowledge on Hard. It excludes private
intentions, including [plans for later visits](ai/src/runner/closing/visits.rs).
Native self-play checks completion separately. A finished game can still
contain different choices.

## Checks

From `game/rust`, run the scenarios after changing choices or card hints.
They cover closing paid windows, declining optional actions, completing games
at all three difficulties and explaining unavailable abilities.

```sh
cargo test --locked --offline -p trace7-ai
cargo test --locked --offline -p trace7-server -- \
  native::matches::bot::tests native::matches::hints::tests
```

Use the longer comparison when a change could alter deck matchups, run
frequency or the ability to finish a game.

```sh
cargo test --locked --offline -p trace7-server -- \
  native::matches::bot::tests::compare_library_decks --ignored --exact --nocapture
```

The comparison loads both lists through the room deck resolver. Each deal
starts with `ManualMatch::from_decks`. Both bots choose from their respective
`observation` menus and every decision goes through `ManualMatch::apply` at
the current revision. Each game must include a run and have a winner within
4,200 decisions. Count runs when the engine reports a run start, including
runs from events and abilities. Count basic run actions separately. The
comparison runs in memory without a database or network.

The seed is `t7-native-{corp}-{runner}-{i}` with the list IDs printed in the
output and `i` starting at zero. Both seats use `i % 3`, cycling through
Apprentice, Operator and Architect.

The migration run covered 27 pairings and 99 games. All 99 finished, with
56 Corp wins and 43 Runner wins. The bots made 61,262 decisions and started
1,222 runs, including 752 basic runs. These results exercise native play
through the final decision. For action agreement against the TypeScript
policy, use the paired comparison above.
