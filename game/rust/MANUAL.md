# Independent rules engine

From `game/` run the following checks. The JavaScript driver compares
synthetic positions against the existing TypeScript engine. It does not
supply any choices, labels or card data to a running native server.

```sh
cargo test --manifest-path rust/Cargo.toml --locked -p trace7-rules -p trace7-cards
cargo test --manifest-path rust/Cargo.toml --locked -p trace7-live --features checkpoint
node --experimental-strip-types rust/rules/check.mjs
node --experimental-strip-types rust/rules/sweep.mjs
node --experimental-strip-types rust/cards/reboot.mjs
```

To compare the whole registry, published setups, Heist deals and both
seats while building the server, run
`CARGO_BUILD_JOBS=2 node rust/checkParity.mjs` from `game/`.
The command builds the drivers and native server together so Cargo
uses the same dependency features for all four targets. It reports each
comparison even when a previous one fails. It uses the local Cargo
cache and needs the dependencies downloaded first.

[The catalog comparison](rules/sweep.mjs) asks the compiled Rust registry
for every supported print. It compares both seats in prepared positions
and after a matching play, score, ability or run where available. The
variants include an empty and occupied rig, varied decks, alternate
ability modes, counters on installed cards, accesses and firing ice.
Pass a card type or print ID to narrow the comparison.

The 2,494-print comparison exercised 22,376 seat views in these fixtures
and found 17 prints with differences. A separate 162 scripted scenarios
matched 2,896 views. Each comparison covers
the choices actually reached. Check new branches and card interactions
explicitly before treating a rule as complete.

Reboot shares a definition only when the TypeScript registry shares it
and it has no edition-dependent rules. [The registry check](cards/reboot.mjs)
checks the reviewed mappings. Change edition-specific text with its
[Reboot card](cards/src/reboot.rs), keeping the print’s stats and identity.
Trace stakes live on the originating card or printed subroutine. The
[contest](rules/src/trace.rs) handles the two bids, link, affordability,
ties and the interruption of a firing sequence.

## Which code runs

The native server links `trace7-live`, `trace7-rules`, `trace7-cards`
and `trace7-catalog` directly. A deal never depends on the training harness.
The TypeScript comparison runs a separate process. It compares both
projections after each choice including actor menus, resource balances,
opaque handles, conditional prompts and localized messages. Signatures,
history and the outer transcript are checked at the server boundary.

* Use [coverage.mjs](coverage.mjs) to enumerate definitions and compare
  both private deals, the random stream index and initial server placements.
* Use [check.mjs](rules/check.mjs) to compare a specific sequence or
  [authored position](rules/src/puzzle/position.rs). This driver accepts
  test choices by ordinal, so changes in order also require review.
* To exercise alternative manual actions over 250 deals and restore
  periodically, run `TRACE7_CHOICE_DEALS=125 cargo test --manifest-path rust/Cargo.toml --locked -p trace7-live --features checkpoint --test choices`.

## Adding a card

Use the [same organization as TypeScript](../engine/cards/README.md#modern-cycles).
Find the card's cycle and open the file for its type. Keep its eligibility,
timing hints, modes, effects and custom functions in that file. For example,
these designs illustrate where to find access and scoring behavior.

| Card | Where to change it |
| --- | --- |
| Ontological Dependence | [Borealis agendas](cards/src/borealis/agenda.rs) calculate the advancement requirement from the Runner’s core damage. |
| Thule | [Borealis identities](cards/src/borealis/identity.rs) offer the Runner a choice after a steal, including the price and the consequence of declining. |
| Cerebral Overwriter | [Ashes assets](cards/src/ashes/asset.rs) decide when to offer payment and how much core damage to deal. |
| Bellona and Project Vacheron | [Ashes agendas](cards/src/ashes/agenda.rs) specify a steal price, score payouts, the value of counters and the consequence of the final countdown. |
| Nightmare Archive | [Borealis assets](cards/src/borealis/asset.rs) define both branches and their inspection text. |

1. The [catalog](catalog/src/lib.rs) supplies printed data and stable IDs.
   Register one definition per design. The [registry](cards/src/registry.rs)
   checks the cycle, type, unique ID and unambiguous modes and continuations.
   Catalog entries without a definition remain nameable where legal and
   cannot enter play. Historical editions currently share a directory.
2. Use [shared constructors](cards/src/shared.rs) for recurring mechanics.
   In the ordered trigger list, use `on` for a fixed instruction and `when`
   for a card function. A [decision](cards/src/behavior.rs) describes what
   the player sees, who answers and what each branch costs. Only the chosen
   branch can mutate the game, through `Actions`. For example,
   [Complete Image](cards/src/ashes/operation.rs) checks the result of its
   own damage. Nested effects resolve before the next naming prompt.
3. The [rules adapter](rules/src/behavior.rs) validates the printed owner
   and responding seat independently. It checks current prices when listing
   and resolving choices, including available run credits. The queue saves
   physical sources, subjects and events. A restored choice locates its
   callback by source and event. Changing an offer's semantics may require a
   new checkpoint capability. Do not reuse an event for two callbacks on
   the same design. The [turn-start queue](rules/src/triggers.rs) keeps each
   physical source pending until its turn. Choosing one source can suspend
   the others. Only the deciding player sees the previous order and which
   payouts changed. An old suggestion never authorizes a new move.
4. Declare the [activation](cards/src/ability.rs), price, mode, requirements
   and public quote together. The [rules](rules/src/eligibility.rs) recheck
   availability. The [menu](rules/src/view/abilities.rs) and
   [disabled hints](server/src/native/matches/hints/abilities.rs) use the
   same quote. For multi-pick rewards use the [shared menu](cards/src/modes.rs).
   Its saved selection mask supports eight options. Keep bot strategy on
   [public hints](cards/src/ai.rs).
5. Exercise both seats against TypeScript, including the declined branch,
   interruptions and restoration. Preserve the order of the public options.
   Add tests for the interaction, including hidden information where applicable.

## Keeping the rules reusable

| Decision | Where it belongs |
| --- | --- |
| An effect needs the exact copy that caused the event | Use `on_subject` to bind its ID at trigger time. [A Teia](cards/src/liberation/identity.rs) declares its target, price and scoring restriction. The [installer](rules/src/corp_extra/orders.rs) resumes after replacement choices. |
| Timing changes with counters or available targets | A [reaction](cards/src/reactions.rs) separates matching the event, availability at resolution, the displayed terms and safe automatic ordering. [Smart timing](rules/src/triggers/ordering.rs) checks all active observers and the combined draw count. Manual timing preserves the player's choice. |
| A public turn-start question can be answered while passing | Declare the question on the trigger in the card definition. The [turn-start rules](rules/src/start.rs) offer it only for a single eligible source in Smart timing. |
| A once-per-turn indicator is needed | Declare the label and the usage fact on the card using [turn limits](cards/src/limits.rs). The board projects them only for active copies. |
| Strength depends on the position | Put the calculation and any custom label on the card. [Strength](rules/src/run/strength.rs) supplies public facts on demand and uses the same calculation for break costs and both seat views. |
| A mandatory payment interrupts an effect | [Payments](rules/src/pay.rs) capture eligible accounts and the unspent balance. On resumption a mandatory cost debits once, while a voluntary cost resumes its checked command. |
| An unrezzed card could change the approach to ice | The card declares its timing in its cycle. [Priority](rules/src/priority.rs) checks eligible defenses against the public format and identity, never the print in a hidden slot. |
| A row is gained during an encounter | [Ice](cards/src/ice.rs) describes printed, continuous and encounter rows. [Starlit Knight](cards/src/liberation/ice.rs) counts tags on encounter. The saved number of rows stays fixed when one of them gives another tag. |
| A subroutine depends on damage | Inspect the report for that hit. [Diviner](cards/src/system_gateway/ice.rs) checks the first trashed card even if a later effect moved it. |

Some older search, install and run continuations still combine several
operations. When touching one, keep its printed conditions and follow-ups
in the cycle module. Share the operations for transferring counters, paying
and moving cards. Never infer a card's identity from a price, the exact
sequence of its effects or its translated label. Test interrupted decisions
after restore. Retired prototype prompt variants have no place in the rules.

The [start window](rules/src/start.rs) gives each player a chance to act
before the turn begins. A pass leaves the upcoming question unanswered.
An early selection passes priority and records a private intent. Both
players must pass before that selection can resolve. The game checks the
source, event, instruction and legal options again. A paid intervention
cancels the intent. No credits or target changes take effect on the preview.

A [kept pass](rules/src/turn_pass.rs) applies to a particular player and
turn owner. It records which opportunities the player agreed to skip.
A new opportunity, increased exposure or an intervening action requires
another decision. The other player cannot see these preferences.

## Server boundary

For simultaneous triggers, the [server](server/src/native/matches/plan.rs)
checks every signed key against one menu, seat, branch and revision.
`orderKeys` supplies a permutation of the whole menu. `pickKeys` can collect
fixed turn-start income from a subset. Other grouped picks and ambiguous
repetitions of one physical source are unsupported.

The [rules](rules/src/triggers/schedule.rs) bind the remaining order to
physical copies and their current installation. A nested choice pauses a
full order. The next step rechecks the live sources before applying it.
Only the deciding player can inspect or cancel a visible queue. A fixed
income request stops at a new question. Both paths publish a single revision.
The [replay](server/src/native/matches/playback.rs) uses the actor's prior
board for references, so removing a card during resolution cannot substitute
another copy. Signed keys stay out of recordings.

[ManualMatch](live/src/manual.rs) owns one game, its current menu and
decision generation. The [server](server/src/native/matches/board.rs)
binds each signed choice to the match, branch, seat, step and typed terms.
An invalid transition must leave the original game intact. The
[checkpoint tests](live/src/manual/save/step/tests.rs) cover corruption,
new optional and required fields, substitution and forks after mulligans.
Signed frames contain game state and historical facts. [The timeline
test](server/src/native/matches/timeline/tests.rs) compares the original
seat and spectator projections, menus, decisions and localized captions
to random reads across checkpoints and on both sides of a rewind.
An off-board target comes from the command and its parent position.
The [activity tests](rules/src/activity.rs) distinguish drawing from other
deck changes and paying costs from losing credits.

Use the [socket and restart checks](README.md#native-checkpoint-format)
for server or persistence changes. The [benchmark](PERFORMANCE.md) compares
the same sequence of decisions across two clients. A matching prefix
does not establish full card or scenario parity.
