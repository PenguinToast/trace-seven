# Independent rules engine

From `game/`, run the checks for the affected rules. The JavaScript
driver picks from the acting seat’s public offers. Rust deals, authorizes
and resolves each move. Authored scenarios check specific consequences
independently of the checks for a faithful restore.

```sh
cargo test --manifest-path rust/Cargo.toml --locked -p trace7-rules -p trace7-cards
cargo test --manifest-path rust/Cargo.toml --locked -p trace7-live --features checkpoint
node --experimental-strip-types rust/rules/check.mjs
node --experimental-strip-types rust/rules/timing.mjs
node --experimental-strip-types rust/rules/sweep.mjs
```

To compare the whole registry, published setups, Heist deals and both
seats while building the server, run
`CARGO_BUILD_JOBS=2 node rust/checkParity.mjs` from `game/`.
The command uses the server's test executable for independent traces and
the ordinary native binaries for coverage. It reports each comparison even
when a previous one fails. It uses the local Cargo cache and needs the
dependencies downloaded first.

The scripts load content, the client codecs and selection checks. A
dependency check also covers the separate puzzle and Heist socket tests.
Importing the former match engine or card registry through a helper fails
the check. The build still runs the separate named ruling tests that
produce the public ruling index.

[The paid window comparison](rules/timing.mjs) observes the order of
priority, passes, stops and combined decisions in the live scheduler. It checks both seats' structured labels,
available actions and private prompts. Every window must stop and pass for
both seats. Both active players must combine a response with a click, and
the Runner must combine movement with a conditional choice. The test fails
if an applicable case goes unobserved. Each script repeats its moves through
authenticated frames and compares the next opportunity for both players.

The [socket check](checkTiming.mjs) adds private timing preferences,
held windows, between-click responses, prepared actions, repeated turn
passes, early answers, interruptions and accepted rewinds. It reopens
games across process restarts in disposable PostgreSQL schemas. Build the
[release server](README.md#native-checkpoint-format), then run the check from `game/`.

```sh
env -u DATABASE_URL -u TEST_DATABASE_URL ./postgres run node --experimental-strip-types rust/checkTiming.mjs
```

Add `--debug` for a development build.

The [catalog sweep](rules/sweep.mjs) checks that the compiled registry
includes every catalog print, including replay-only cards. It opens synthetic
puzzles, inspects both players’ controls and follows a matching play, score,
ability or run where available. The variants cover empty and occupied rigs,
varied decks, alternate ability modes, counters, accesses and firing ice.
The server checks each signed offer against the legal menu and reopens
an authenticated frame before each move. Pass a card type or print ID
to focus the sweep. The full run also guards the number of distinct
prints exercised and central accesses reached.

The [transition checks](server/src/native/matches/timeline/transitions.rs)
also walk the actor's addressable slots in the live and restored decision.
Require each address to resolve to the same copy, including held children
and identity holdings. Empty the answer list on one copy and check the
instruction still has the same address. Validate the Runner's hand display
against individual disclosure grants even while the Corp decides. Inspect
the access subject separately from a child prompt. Run the extended
scripts and the catalog with `TRACE7_TRANSITIONS=1` for this comparison.
Use the unfiltered sweep to check aggregate coverage.

The [field inventory](rules/projection.mjs) classifies
board fields, authorized controls and historical receipts. Every scripted
next choice is applied after restoring an authenticated frame, including
pending choices. Check new branches and card interactions explicitly.
Run `node --experimental-strip-types rust/rules/check.mjs --extended --all-fields`
from `game/` to include live controls and history. The [causal comparison](rules/causes.mjs)
resolves references within each viewer’s stream before comparing events.
Changing a title or an opaque handle leaves the links intact. Choosing
a different parent must fail even if the two messages look the same.

The two executions have the same seed, revision and signing key. Compare
the complete wire values before decoding, including each signed action,
row ID and receipt. Next, run the browser’s live decoder. A newly broken
price can survive a restart perfectly, so save equality alone cannot verify
a rule. Check the offered price and the actual debit in independent cases.

The sweep always checks journal references. Add `--history` to report the
number of events checked across both seats. Selected outcomes have
independent checks, including the following.

* HQ reveals use temporary handles in print order, including during
  An Offer You Can’t Refuse. An access from R&D hides the physical copy.
  A card already set aside can keep its visible handle.
* Both printings of Invasion of Privacy let the Corp identify eligible
  prints, trash one of two identical events and decline the second pick.
* Priority Construction still offers a protected remote with no credits
  left after play. The Corp can keep the existing ice, install for free
  and place three advancement counters.
* Janaína, Architect and both printings of Psychokinesis retain the grant
  on a facedown install without disclosing the installed print to the Runner.
* Preemptive Action and Rebirth retain their play references after removal.
  Rebirth records the change of identity as a distinct board event.

## Persistent choices

Give each additional printed ability a permanent, unique `.identified(id)`
on its card. Preserve the primary ability's default ID of zero and reserve
retired IDs. Resolve a saved reference with `Definition::ability`. Use the
separate granted list for an attachment. Modes likewise have stable keys.
A menu may change order without changing what a player agreed to buy.

Subroutines have an instance ID for the encounter. A new grant can change
their displayed positions and two rows can have identical instructions.
Keep shortcut intent by instance. Announce targets only at the instruction,
after paying the activation and resolving payment reactions. Preserve the
announced instances through interrupts and the captured instruction for a
row already firing.

Choose a reference by what the next step is allowed to follow.

* Use a physical UID for transfers and for the copy that paid a cost.
  A recorded source retains the print and handle seen at that moment.
* Use [InstallationId](rules/src/installation.rs) for a Runner program
  that must still be in the rig, such as a pending swap or sacrifice.
  Rehosting preserves that lifetime. Leaving play ends it.
* When an offer already names the copy and also depends on its public
  handle, retain its [CardVersion](rules/src/installation.rs). A Corp
  install rotates the handle. A Runner reinstall may keep the handle
  and the turn number. The [host shortcut](rules/src/terms/target.rs),
  [trigger order](rules/src/triggers/schedule.rs) and [breaker payment](rules/src/run/interface.rs)
  check both conditions before using the offer. Keep those checks
  separate from the encounter that owns a paid break. A lost breaker
  can stop another activation while the paid instruction still resolves.

Run-long grants belong to one installation. Moving or swapping installed
ice preserves them. Leaving play retires its copied rows and added types,
even inside a suspended encounter. Keep the retired grant slots in place
because other rows use their ordinals. Reinstalling the physical copy
starts a new installation. See [run grants](rules/src/run/grants.rs).

The [zone transfer](rules/src/state.rs) retires installation effects
when a card leaves play. Apply that boundary to the current run, its
suspended parents and each forced encounter. A program reinstalled
from the heap loses its previous bonuses and any instruction to trash
that installation at run end. A swap preserves effects on both copies.
When ice returns during an inner encounter, the outer one can finish
without an ice target. Resolve its end effects without firing rows or
passing the new installation. Keep facts that already occurred, including an advanced ice encounter
that can still cause damage after the ice leaves.

A Reboot print has one rule source. The [registry test](cards/src/reboot.rs)
checks each explicit definition or [reviewed alias](cards/src/reboot/inherited.rs)
against the catalog. Keep the exact print’s stats and identity.
Trace stakes live on the originating card or printed subroutine. The
[contest](rules/src/trace.rs) handles the two bids, link, affordability,
ties and the interruption of a firing sequence.

## Check a paused decision

Start with the [isolated recovery cases](live/tests/recovery/isolated.rs).
Their reviewed outcomes check the material result of an answer. Keep a
specific expectation for the price, returned window, parent or other fact
that would expose a mistake shared by two executions of the same code.

The [branch test](live/tests/recovery/branches.rs) takes selected synthetic
positions at those pauses. In manual and Smart timing it tries every
alternative in menus of up to six, then the next reply. It samples larger
menus in a stable order by offer terms. Up to four selectable copies or
trigger sources get a separate check of valid combinations and orderings.
Every edge runs from the live position and from an authenticated save of
the same position. Compare the acting seat, private offers, next position,
receipts and terminal result. A stale revision must leave the game intact.
The off-turn seat never gets the menu.

Run the release check from `game/rust`. The second command expands to
three decisions and up to 24 individual offers per menu for local review.

```sh
export RUST_MIN_STACK=67108864
cargo test --locked -p trace7-live --features checkpoint --test recovery offered_choices_survive
cargo test --locked -p trace7-live --features checkpoint --test recovery extended_decision_search -- --ignored
```

For an offline failure, retain the exact engine revision, seed, format,
ordered deck registrations, timing settings and selected action terms
privately. Replay on that revision first. The failure path includes the
synthetic fixture key, seat, decision digest and each selected action with
its offer digest. Compare the terms at each step. A different menu index
can name the same offer. Stop at the first changed or ambiguous commitment.
Reduce a confirmed issue to an independent case here or a rules test.
Keep raw games, user data and private training inputs out of fixtures.

### Compare a private manual replay

The [local prefix check](live/tests/recovery/prefix.rs) handles seeded manual
play with manual funding and no Smart passes. In a private directory, prepare
JSON with `engine` (the source commit), `seed`, `format`, `decks` (Corp then
Runner, each with an identity print name and an ordered `copies` array of print
names) and `choices` (the original zero-based offers). Use a clean copy of
the source engine. For older versions bring only the test module and its
registration into that copy.

```sh
umask 077
export TRACE7_ENGINE_SHA=$(git rev-parse HEAD)
TRACE7_PREFIX="$private/input.json" TRACE7_CAPTURE="$private/recorded.json" \
  cargo test --locked -p trace7-live --features checkpoint --test recovery private_manual_prefix -- --ignored --nocapture
```

Capture creates a new private file through the first rejected offer and
fails if the offer failed. Keep the file private. It contains both lists,
the seed, action descriptions and fingerprints of the decisions and terms.
Run the same test on the candidate with its own `TRACE7_ENGINE_SHA`,
`TRACE7_PREFIX="$private/recorded.json"` and `TRACE7_CAPTURE` unset. That
pass accepts only a unique match on the terms and checks the final action
again after restoring the game. The release run identifies the commit for
the synthetic suite. No private file is needed in CI.

## Which code runs

The native server links `trace7-live`, `trace7-rules`, `trace7-cards`
and `trace7-catalog` directly. A deal never depends on the training harness.
The synthetic driver compares both seats after each move, including
balances, opaque handles, private prompts and localized messages.

* Use [coverage.mjs](coverage.mjs) to enumerate definitions and compare
  the composition of both decks, the preset hands and server placements.
* Use [check.mjs](rules/check.mjs) to compare a specific sequence or
  [authored position](rules/src/puzzle/position.rs). This driver accepts
  test choices by ordinal, so changes in order also require review.
* To exercise alternative manual actions over 250 deals and restore
  periodically, run `TRACE7_CHOICE_DEALS=125 cargo test --manifest-path rust/Cargo.toml --locked -p trace7-live --features checkpoint --test choices`.

## Engine and presentation

[Rules](rules/src/lib.rs) resolve typed actions and own the position, pending
work, timing, visibility and journal. A server promise about an action belongs
in the [typed terms](rules/src/terms.rs) used to offer and validate it.
Keep game decisions independent of translations, labels and JSON fields.

* [Visibility](rules/src/visibility.rs) controls what each player can see.
  The AI consumes [observations](rules/src/observation.rs) without access
  to the raw position. The [browser adapter](view/src/view/mod.rs) serializes
  visible cards, prices, warnings, missions and results into protocol messages.
* The catalog and format build scripts compile static data with Postcard.
  Heist generates typed tables. Changes to the source data rerun the loaders.
  The [dependency check](checkEngineDeps.mjs) rejects even indirect runtime
  dependencies on `serde_json` from the engine, including feature combinations
  selected by the server. Tests use the adapter to compare the same private
  state fixtures against the wire format.
* For a browser-only projection edit, run `cargo check -p trace7-view` from
  this directory. The rules and card crates stay cached. For rule changes,
  start with the relevant `cargo test -p trace7-rules --lib` filter and
  the affected differential fixtures.

### Organizing the seat view

The [view domains](../types.ts) describe one wire projection. Board and
turn state, runs, private timing, live controls, decisions, selections, game
modes, receipts, transcript and result each own their fields. Extend the
domain that computes the value and its [seat projector](view/src/view/seat.rs).
[Selections](view/src/view/selection.rs) carry distinctness, progress,
ordered prints, effect modes and warnings as typed data until encoding.
Keep the top-level encoding flat for the table client. The playback
allowlist excludes controls, so an authenticated menu never becomes part
of a downloaded replay.

One structured message supplies each localized prompt. The
[wire adapter](server/src/native/matches/wire.rs) removes paired captions
before delivery. The [client](../ui/liveMessages.ts) expands display
fallbacks at decode time. Use the typed command, price, source and targets
for selection. The [comparison](rules/projection.mjs) treats the structured
messages and the underlying gameplay data as separate assertions.
Existing authored puzzle scripts may use their original question keys
only through the legacy reader.

### Decisions and automatic play

Use `Game::legal_actions` for the choices permitted by the rules.
A [policy](rules/src/priority/automation.rs) can select an existing offer.
`Game::actions` includes private shortcuts such as answering the next
question while passing priority. Apply the same target, payment and
eligibility checks to those answers when the window closes. Pin an
accepted choice until it resolves or an intervening action cancels it.
[Paired tests](rules/src/priority/differential.rs) compare legal terms,
observations, draws, random positions, journal entries and outcomes.
An explicit Corp pass that discloses a queued Runner answer has its own
undo barrier. A pass automated within the Runner's move tells the Runner
nothing about their own answer. The [timing policy](server/src/native/matches/timing.rs)
still protects pauses and skips that could reveal a hidden Corp option.

A [declined response](rules/src/turn_pass/response.rs) covers the same
physical offers after the mandatory draw. A remembered start pass also
counts as consent when it still matches. A skipped window by itself grants
no such consent. Compare the public opportunity again when a payment,
target, discount or threat changes. Two hidden hands with the same public
facts must give the Runner the same chance to act.

Changing [window settings](live/src/manual.rs) refreshes affected shortcuts
from the same position used on reconnect. It consumes no passes, answers
or randomness. The current window retains any already committed hold.

[Preferences](server/src/native/matches/timing/preferences.rs) bind a live
toggle to its desired value before any work begins. A live request can set
an account default that already applies here. An authored step must change
the acting seat's effective setting, including when a payment checkbox and
a payment stop express the same choice. Editing the opening settings can
therefore invalidate a step. Recheck waiting actions against the new terms
and withdraw a queued click when its owner changes the response window.
Setting the same policy twice leaves the click intact.

Use the [payment and continuation inventory](PAYMENTS.md) to decide which
step owns a pause. The total on a full break is a quote.
[Break plans](rules/src/run/batch.rs)
apply each ordinary pump and break in turn. Each activation pays its own
price, records its own causal events and can suspend for funding or reactions.
On resume, finish the paid instruction in the original encounter. If its
shortcut has gone stale before announcement, use the ordinary target
choice. Check the remaining group again before the next debit.
For “break all except one”, the proposed exception follows a particular
row. If it disappears during payment, ask again when several outcomes
remain. Save and reopen at this choice, then check that the answer
announces the other rows without repeating the cost. A guard that removes
one of those announced targets leaves the exception alone.
A [reaction](cards/src/reactions.rs) may opt an inert decline into this
one plan. Smart asks the responding seat for consent and reuses that No
only for the same physical source and event. A nested encounter with the
same ice has its own plan and its own answers. Hold, manual timing and an
explicit encounter stop keep each question separate. The other seat's
preferences never authorize a decline. These shortcuts consume ordinary
answers and leave the legal actions unchanged.
A suspended command also carries a [versioned commitment](rules/src/terms/offer/payment.rs)
covering the elected command, physical copies, cost and applicable effects.
[Live recovery](server/src/native/matches/timeline/storage.rs) checks it
before accepting an allocation. Keep unrelated offers, preferences and
display order out of that commitment. Playback reads the recorded state
without validating a new payment.
Use the [account allocation](rules/src/pay.rs) for a named split, scripted
reply or one answer at a time. Check the first answer against the signed
choice. Resolve names once and walk the offered account order, retaining
zeroes. Only a genuine decision advances the choice count. Replays can
explain the paid sources without repeating any game action.
A payment split across accounts retains a single receipt and an explicit
link from each additional debit to the first. Card-defined choices own the
purpose of a compound price, so a damage buyout can explain both clicks
and credits after the decision has closed. Access payments record whether
the target was public at payment. A later move into Archives or a handle
change leaves the original audience intact. Use that same recorded audience
for the payment event, resource change and localized caption.

An [access trash](rules/src/state/trash.rs) can succeed without ever
entering Archives. Let the Corp choose the destination before moving the
card. Compare paying, declining and preventing the trash. Check credits,
draws, counters and the first-trash limit independently of pile contents.
The movement carries the actual destination for live and replay feedback.

[Decision history](server/src/native/matches/timeline.rs) gives the actor
the selected action and the opponent a generic decision. Both use
`labelMessage`. A visible consequence can supply an `eventMessage` from the
same viewer's journal. The browser renders these messages in the selected
language. [Older recordings](server/src/native/matches/legacy.rs) supply
the same fields at the archive boundary.

Run `node --experimental-strip-types rust/rules/check.mjs --all-fields --extended`
from `game/` for the broader comparison. It uses the native test executable,
opens saved decisions between steps, checks private controls and compares
all wire fields, including history. The field coverage report counts
positive examples separately from empty or absent values.

With `TRACE7_FIELD_COVERAGE=1`, the 186 scripted games matched 3,126 seat
views. They populated 61 of the 62 board fields, all 10 control fields and
all 11 history fields. The separate 384 Heist openings exercised the remaining
`heist` field on 1,728 seat views. This records field presence in the
native views. A populated example does not cover every nested variant,
redaction or authorization rule.

## Adding a card

Use the [card definitions](cards/src).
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
   availability. The [menu](view/src/view/abilities.rs) and
   [disabled hints](server/src/native/matches/hints/abilities.rs) use the
   same quote. For multi-pick rewards use the [shared menu](cards/src/modes.rs).
   Its saved selection mask supports eight options. Keep bot strategy on
   [public hints](cards/src/ai.rs).
5. Exercise both seats through the live menu, including the declined branch,
   interruptions and restoration. Preserve the order of the public options.
   Add tests for the interaction, including hidden information where applicable.

## Keeping the rules reusable

| Decision | Where it belongs |
| --- | --- |
| A host can hold both stored cards and active conditions | Set the host's [storage rules](cards/src/selection.rs) on its definition. [Glenn Station](cards/src/historical/agenda.rs) binds the actual instruction before payment. [Storage](rules/src/held.rs) excludes attached conditions and retains a private transfer's former hand handle for the owner. |
| A credit has a spending restriction or a Stealth requirement | Declare the spending rule on the card. [Accounts](rules/src/pay/accounts.rs) combine that rule with the physical bank's subtypes. The board can show an empty bank, while a payment or AI forecast must also check eligibility and the available balance for that window. |
| An effect needs the exact copy that caused the event | Use `on_subject` to bind its ID at trigger time. [A Teia](cards/src/liberation/identity.rs) declares its target, price and scoring restriction. The [installer](rules/src/corp_extra/orders.rs) resumes after replacement choices. |
| A local reaction continues after the Runner trashes its source | Declare the trigger and list its event in `persistent_events` on the [card](cards/src/liberation/upgrade.rs). The [breach](rules/src/run/breach.rs) retains a rezzed, active copy and its original server only if trashed during access. Only those events remain eligible until that run ends. A card observing its own simultaneous removal can also see the other eligible trashes in that [batch](rules/src/triggers/trash.rs), once each. |
| A swap can target hosted ice | Declare the scope, price, turn limit and prompts in the card's [exchange](cards/src/selection.rs). [Swap choices](rules/src/runner/reactions/swaps.rs) validate both destinations before offering an ice and again before spending a counter. Only rezzed ice meeting the host requirement may enter a hosted slot. |
| A stored balance changes the next effect | Read the balance in the card's callback. [Side Hustle](cards/src/elevation/resource.rs) queues a deposit, payout, trash and draw at its threshold. Each operation uses the shared resolution queue and retains the original cause. |
| The opposing player pays a cost to continue an interrupted effect | [Shred](cards/src/elevation/event.rs) chooses the payer, counts root cards and declares both answers. The [payment](rules/src/behavior.rs) binds the amount to the choice, reveals the sample together and trashes those copies. Declining prevents the original run end. |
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

An automatic pass during initiation or inward movement leaves the following
approach open. A player who actually passed, including via an authorized
plan, can skip an unchanged offer at the same rezzed ice. The [public
defense test](rules/src/priority.rs) uses the pinned pool, visible funding,
slot location and the card's `EncounterRez` condition. A hidden upgrade and
an equally placed bluff give the Corp the same opportunity to act.
Smart uses the same public information when an ability might target a
concealed card. The [owner's menu](rules/src/priority/automation.rs) can
hide a spend that has no useful target in that player's own hand. Hold
and Manual still offer the legal spend. Changing a hidden card cannot
change the priority stop observed by the other player.

A [kept pass](rules/src/turn_pass.rs) applies to a particular player and
turn owner. It records which opportunities the player agreed to skip.
A new opportunity, increased exposure or an intervening action requires
another decision. The other player cannot see these preferences.

## Server boundary

[Simultaneous draws and trashes](rules/src/state.rs) collect reactions as
each card moves. The active player resolves their group first. Each
instruction carries its target and the event that caused it. An observer
can react to its own removal and other losses in that same group. A later
group starts with the remaining active sources and any explicit run effects.
A repeated draw can name the drawn print only to the player with that hand.

When a Runner installation leaves play, drop its [waiting
reactions](rules/src/runner/reactions.rs) from the simultaneous group.
For example, if Alarm Clock starts a run and Simulchip reinstalls Trope,
the new Trope cannot take the old installation's turn-start counter.
This applies with or without a queued order. The [run](rules/src/run/events.rs)
uses the same check for success, run-end and encounter orders, including
[suspended groups](rules/src/run/forced.rs). A chosen instruction, delayed
effect, run ability or reaction from the heap has its own lifetime.

A [card](cards/src/reactions.rs) can allow one answer to decline equivalent
copies or repeated optional effects from the same group of trashes.
A single decline still leaves the next question open. The [order
check](rules/src/triggers/decline.rs) binds a group decline to the unresolved
instructions, their sources and the original window. An intervening
question, a changed price or an unrelated reaction can prevent the shortcut.
Smart timing can choose an equivalent first source. The player still
decides whether to spend.

For simultaneous triggers, the [server](server/src/native/matches/plan.rs)
checks every signed key against one menu, seat, branch and revision.
`orderKeys` supplies a permutation of the pending instructions or all the
ones currently ready to resolve. If another instruction becomes ready,
the latter order stops so the player can choose again. `pickKeys` can
collect fixed turn-start income from a subset.

The [rules](rules/src/triggers/schedule.rs) bind the remaining order to
physical copies and their current installation. A nested choice pauses a
full order. The next step rechecks the live sources before applying it.
Only the deciding player can inspect or cancel a visible queue. A fixed
income request stops at a new question. Both paths publish a single revision.
The [replay](server/src/native/matches/playback.rs) uses the actor's prior
board for references, so removing a card during resolution cannot substitute
another copy. Signed keys stay out of recordings.

The [move encoder](server/src/native/matches/playback/detail/ordinary.rs)
reads a recorded command against its parent position. A split payment
names each account, even if the client sent the accounts in another order.
An access in HQ or R&D can show the Runner the title without linking a
private hand or deck slot. Only the acting seat and an authorized omniscient
viewer receive private move details. Older recordings with a caption alone
keep that caption without guessing a target or cost.

An [authored puzzle reply](server/src/native/matches/puzzles/moments.rs)
keeps the complete command, including ordered discards or an allocation
for every unassigned account. The [plan](server/src/native/matches/plan.rs)
checks the current install minimum, program targets, subroutines and
trigger orders before advancing a script. Two lines that choose the same action with
different discards can lead to different defenses. Check each line against
the current decision before combining compatible lines. If a changed grip
invalidates a scripted discard, the opponent can choose a legal reply
without committing part of the discarded plan.

For a [bulk server install](live/src/manual/install.rs), resolve the ordered
handles against the original row. The [rules](rules/src/install_plan.rs)
validate replacements and commit the whole plan as one decision. An invalid
later selection leaves earlier targets and payment sources untouched.
Selecting the final defender can also remove an outer-layer
tax. The [installer](rules/src/corp/install.rs) prices the surviving layers
and preserves any additional server charge. An effect that ignores all
costs can waive that charge. The [recorded move](server/src/native/matches/playback/detail.rs)
uses the same pricing rule and the original selection. The journal supplies
the actual payment if an interruption changes the result.

[Corp payments](rules/src/pay/corp.rs) distinguish stored credits from
recurring credits. An installation cannot draw on an account that would
leave play with the chosen replacements, including a hosted account.
Each install debit identifies the physical copy being bought. Rotating
its public handle, installing a second copy or pausing for a reaction
cannot retarget that payment. A [paid Runner install](rules/src/runner/install.rs)
resumes with the committed price after payment reactions finish.
For split payments each reaction points to the debit that triggered it.
Spending during a separate access outside the run can empty a bank
without triggering a defense on the attacked server.

[Counter queries](rules/src/state.rs) distinguish an exhausted bank from
a card that has never held that counter. The [journal](rules/src/activity.rs)
records bad publicity credits at run initiation so spending or losing them
in the same move cannot erase the grant.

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
