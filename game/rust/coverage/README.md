# TypeScript scenario migration

Run these commands from `game/` with Node 25 and the project's installed
TypeScript parser. The isolated collector uses Node's network permissions.
The server inventory reads local catalog data and the browser's deck selectors
to expand the requests for each practice edition without starting a server.

```sh
node --test rust/coverage/inventory.test.mjs
node rust/coverage/collect.mjs --mapped
node rust/coverage/report.mjs --verify-maps
node rust/coverage/report.mjs --verify-maps --by-suite
node rust/coverage/report.mjs --list tests/engine/auditProgramEffects.test.ts:10
node rust/coverage/report.mjs --check tests/engine/cardPool.test.ts
```

The parity check collects the executable reference scenarios and checks
the entire test tree. It discovers registrations from the reference sources
before reading any mapping. Removing a mapping, adding an unreviewed case
or leaving a generated assertion unresolved fails the check. Use
`node rust/coverage/report.mjs --observed --check --verify-maps --by-suite`
to see the remaining work across all suites.

A native mapping identifies the behavior verified by a Rust test. A migration
entry also explains an intentional difference, such as using current rules
after restoring an interrupted game. Browser-only checks retain their own
test runner. Verify execution separately using a fresh log from the relevant
native test lanes, including the database and frozen recovery tests.

Add `--cargo-log /path/to/test.log` to the report to require
one passing result per referenced test from a standard, uncolored Cargo test
log. Preserve Cargo's `Running` headers when combining logs. The report
follows Rust module declarations, including inline modules and `#[path]`,
and checks each result against its full test name and test binary. Logs
from standalone binaries can omit the header when the full test name is
unique across the workspace. An ignored workspace result for a database
or browser asset test still requires one passing run in its separate lane.
The report checks source declarations independently and never runs Rust.

When a reference assertion never executes, preserve its zero hit count.
For the reviewed Mirrormorph guard, the Rust test checks the forbidden install
on every action in all four deals. The review pins the loop, assertion and
source digests and requires an explicit change for each deal. Other unresolved
loops still need observations.

Use `--check` to require complete coverage in scope. Without a path selector
this is the entire `tests/**/*.test.ts` tree, including frontend tests.
A green `--verify-maps` alone does **not** indicate migration is complete.
`--list` prints assertion-level links and gaps. `--json` includes the exact
registration, title, parameter set, TS assertion line and column, hit count
when observed, and all mapped Rust functions or the reviewed reason. A
scenario with no identified assertion remains a separate review item. Counts
are a navigation aid. They include each parameterized assertion separately.

`--by-suite` groups the selected scenarios by authored test registration.
Complete sites have a reviewed mapping or disposition for every inventoried
variant. Partial sites still have pending work. Untouched sites have no
reviewed checks. The pending columns count distinct assertion source locations
(including shared helpers), expanded checks and separate placeholders for
scenarios without assertions. Unresolved entries are a subset of those checks
and placeholders. Repeated loops can exercise many behaviors at one location.
The inventory can change as additional suites are observed. Grouping leaves
the individual mappings and the strict check unchanged.

## Generated scenarios

```sh
node rust/coverage/collect.mjs --mapped
node rust/coverage/report.mjs --observed --json > rust/target/test-coverage/observed.json
```

The default report parses source without loading test modules. The optional
collector runs up to four isolated test processes at once. Changes to the planner or observation
worker invalidate the cached traces. Recollect affected suites before
reviewing the mappings.

The static inventory expands literal arrays, tuples, simple expressions
and numeric loops. For frozen continuations it reads the reviewed
`tests/recovery/cases.json` manifest.
The sample index identifies both the owner check and the continuation check.
It never opens saved positions.

The collector accepts the database-free suites and specific files listed in
`inventory.mjs`. Server tests that require sockets or databases stay in the
static inventory. For those tests `server.mjs` identifies explicit inputs
and ordered actions, including the distinct opening sequences for the two
puzzle seats. `serverBatches.mjs` expands variadic reward actions in script
order and retains the source expressions for malformed deck organization
records, including those built by mapping over invalid names. The command
sampling matrix reads the reference command and archive registries. Each
span from the fixed multibyte error burst has a separate case. A traversal
over data-dependent results requires the native test to check the entire
sequence. Its length is unknown at inventory time.

The collector runs one file per process with an empty environment except
for the current commit ID for server fixtures. Node permissions restrict reads to public test inputs
and implementation files, writes to the generated observation folder, and
network, workers and child processes disabled. Run only trusted repository
tests. Observations record registered names, assertion locations and loop
ordinals with recognized public card IDs or format keys where available.
For a helper advancing a generator until `step.done`, each decision step is
listed under the assertion's `steps` in JSON and included in `hits`. The
enclosing trial still identifies the review, preserving parameters on
assertions reached through a decision callback.
Assertion arguments, runtime objects and board contents are never recorded.
Files in `rust/target/test-coverage/` are disposable. Successful observations
are checked against source hashes and never replace the reviewed links.

Use `--observed` to require observations for every selected file the collector
can run in isolation. Otherwise
the report includes observations for mapped, isolated suites where available.
Unknown dynamic expressions remain explicit gaps. Browser interaction and
server tests that need their own harness stay on their normal verification
paths. Review browser-only scenarios individually as frontend work. A source
assertion that is unreachable in every observed case stays visible for
review, including failure sentinels that are expected to stay silent.

The [browser controls map](maps/browser-controls.json) retains 23 TypeScript
tests of shortcuts, movement gestures, links and table controls. The
[Heist draft map](maps/heist-drafts.json) distinguishes client collection
updates from native account validation. A browser test that exercises
backend rules still needs corresponding native assertions.

## Recording a review

For match-driver examples, see `rules/src/test_support/board.rs` and
`rules/src/test_support/rig.rs`. The native test supplies reviewed starting
pieces, decisions and expected outcomes. The driver resolves each decision
from the acting seat's menu, submits it on the live position and a reopened
copy, and compares both seat views, private state and next actions. Cargo
runs these cases independently of the collector.

Frozen decisions have a separate [native recovery harness](../live/tests/recovery/isolated.rs).
It loads the physical copies and context for supported scenarios, opens a
native frame, answers the restored question and checks the resulting state
and follow-up offers against the reference. Run it with
`cargo test --locked -p trace7-live --features checkpoint --test recovery frozen::`
from `game/rust`. The reference manifest contains seven complete histories,
431 cold match forks, 974 isolated decisions and 427 synchronous settlements.
Use the per-case report for current mapping and native execution status.

Some archived answers identify a card in a hidden zone by its handle.
For example, case 1277 selects a card lost from the grip. The
[recovery adapter](../live/tests/recovery/isolated.rs) first checks that
the acting seat and the AI receive its print without a handle or position.
It then uses the internal target to check the exact archived answer.

One batch of 167 positions includes 121 isolated decisions, five cold
trigger prompts and 41 encounter forks. They exercise 585 moves, including
private choices and the exact copies selected after a restore. Another 53
positions cover 33 ICE instructions, 15 scoring branches and five damage
prevention cases across 123 answers. Another 35 isolated decisions and 21
cold match forks cover 158 actions, including interruptions on access and
triggered choices at the start of a turn. A further 52 [synchronous
settlements](../live/tests/recovery/synchronous.rs) check the result after
resuming an interrupted effect or a committed payment. The [paid
continuations](maps/frozen-paid.json) cover eight more positions and
18 answers. [Movement after paid runs](maps/frozen-movement.json) covers
seven positions across 14 branches and 52 inputs. It keeps the recorded
answers and receipts and checks today's offers, including pumps that
expire at an open movement window. [Semantic choices](maps/frozen-semantic.json)
add 14 cold forks and 26 isolated decisions covering 128 inputs, plus seven
settlements where the source has already left play. The harness compares
the meaning of each answer even if the order of its menu has changed.
[Interrupted abilities](maps/frozen-interrupts.json) and [rez
payments](maps/frozen-rez.json) add 14 more positions across 29 answers.
These check the exact cards offered and paid, including selected agendas.
The [printed instruction cases](maps/frozen-staged.json) exercise 303
inputs on 122 positions. Case 424 resumes PT Untaian's pending advancement
payment in the shared Corp turn-end window. Its recorded choices, cost and
outcomes still come from the original position. [Inline rules](maps/frozen-yielding.json) yield
46 first questions. [Reactions](maps/frozen-responses.json) and [temporary
modifiers](maps/frozen-designations.json) cover another 46 positions. These
tests resume a physical source at a reviewed instruction boundary after
earlier costs and draws. They check payments and targets, the resulting piles
and resources, and the visibility facts recorded for each case. To verify these fixtures
against the original receipts, run
`node --experimental-strip-types rust/live/tests/recovery/isolated.mjs --check`
from `game/`. The Rust tests themselves run without Node.
A further 17 [branch and encounter cases](maps/frozen-physical.json)
identify moved cards by their original physical copy even after a change
of public handle. [Run settlements](maps/frozen-running.json) add 15 inline
effects. Two [card-only receipts](maps/frozen-card-only.json) check the
post-forfeit rez price and an explicit zero power purchase.
[Prior choices](maps/frozen-nested.json) route 20 saved positions to an
inner question without changing their starting board. Fourteen
[interrupted settlements](maps/frozen-accepted.json) check the remaining
instructions after a prior choice or draw. In particular, a trashed source
must stay in the discard pile and produce no second trash event.
Thirteen [end-the-run cases](maps/frozen-stops.json) check the stop reason,
server and ice ahead, including the alternative of paying to continue.
Twenty-two [contests](maps/frozen-contests.json) resume after both bids
have been paid, using the original bids and link to resolve the printed
consequence. Eight [operations and events](maps/frozen-closing.json)
verify which play leaves the resolving area when its nested answer settles.
Another 19 [trigger subjects](maps/frozen-subjects.json) distinguish the
source from the affected copy, including a swap of two identical ice.
Six [run effects](maps/frozen-run-facts.json) check additional facts such
as prevented encounters, recurring credits, predictions and gained rows.
Another 33 [committed costs and targets](maps/frozen-obligations.json)
exercise paid amounts and remaining quotas. The driver binds the stored
selection or count to the interrupted instruction and checks its result
after restore, including the original target and any follow-up menu.
The [successive choices](maps/frozen-successive.json) cover 21 positions
with a previous physical selection, a declaration, or a second choice.
They check lasting restrictions, designated servers and the actual pairing
of defenders after a swap. [Six more payments](maps/frozen-calculated.json)
cover remaining installments after a tag payment, trash, or damage.
Another 59 [inline instructions](maps/frozen-suffixes.json) resume after
a completed cost, damage, or another interrupt. The fixture converts
the unexecuted suffix of the original rule to native queue entries.
These cases check settlement of that queue after saving and reopening.
A pending primitive by itself does not test the original trigger or cost.
For changing quantities the adapter reads live counters, captured targets,
and printed rates before comparing to the independently recorded outcome.
Another 33 [run interruptions](maps/frozen-in-run.json) return to their
parent after the answer. The tests cover 16 cold forks and 17 isolated
decisions, including which player receives the next access or paid window.
The 18 [outer tasks](maps/frozen-suspended.json) restore an interrupted
play or turn, including pending simultaneous reactions, a mandatory draw
and a score interrupting a start window. Case 43 resumes the private
Méliès U campus assignment in the joint Corp turn-end window without
replaying earlier instructions. The adapter preserves the last
remote number even if all remotes have gone. For synthetic partial boards
the archived inventory replaces a neutral opening to avoid repeated setup
triggers. The frame's pool, then its historical metadata default, pins card
membership while new choices use current rules.
Twelve [pinned choices](maps/frozen-pinned.json) check full naming
menus and the selected names, turn-specific designations, a fixed
server and the exact physical card moved within R&D after access.
The 17 [score area cases](maps/frozen-scored.json) cover forfeits,
swaps and interrupted abilities on both sides. Some isolated setups place
cards directly in a score area before a win check. After checking the
original digest, the converter verifies the point value of the actual
cards against the reference score, including non-agendas worth points.
The 23 [nested plays and installs](maps/frozen-unwinding.json) bind
the interrupted play to its original physical copy, even when another
card owns the question. They check each destination, the next menu
and whether the correct event or operation left the resolving area.

The 55 [interrupted effects](maps/frozen-effects.json) exercise the unpaid
or unresolved remainder after a selection, cost or reaction. Run endings
check the server, remaining ice and cause, including the exact public copy
when available. Native settlement cleans up an empty remote before the
next prompt. Reclaim now requires an eligible install, so its original
optional menu is checked before comparing all mandatory choices.

The 25 [interrupted questions](maps/frozen-replies.json) resume the
parent access, breach, opening or turn after the reply. Direct accesses
keep their original zone and physical target. A vanishing remote is never
re-created on the live board. The tests check private identity faces and
carry paid amounts and spent counters across the save boundary.

Five [activation cases](maps/frozen-activations.json) compare paid and
combined movement menus and distinguish pump and break on a single
physical copy by their ability and credit terms.

Ten [paid selections](maps/frozen-charges.json) recover the quota
from a consumed ability or an earlier answer. The ICE tests translate
each original menu entry into its server and installation position.

Eighteen [run effects](maps/frozen-runfacts.json) check paid bypasses,
additional accesses, strength boosts, granted subtypes and breaks. They
compare the event with the restored run and preserve earlier broken rows.
Eleven [prevention windows](maps/frozen-protection.json) resume damage
and tag responses, including a hosted condition, an interrupted access
and the physical discard order when paying with a card and the whole grip.
Twelve [post-payment menus](maps/frozen-menus.json) check the exact
eligible copies, prior draws and the first decision after a run starts.
The Red Herrings case passes the additional native rez window after
checking its price and identity.
Twenty [simultaneous windows](maps/frozen-simultaneous.json) retain unresolved reactions in the original
order and preserve their sources and subjects. They include the first
Corp draw batch, duplicate grip selections and the current requirement
to reveal the operation returned by Clone Suffrage Movement.

Nineteen [run decisions](maps/frozen-run-questions.json) recover the paid event or ability, redirect choice,
already sampled HQ cards, breach replacement, or pending run-end reaction.
A second run suspends the preceding run. It must never repay the event.

Twenty-two [routed choices](maps/frozen-routed.json) resume targets,
purchases, guesses and returns from nested plays. Distinct removed and
resolving piles preserve the order of copies within each. Checks include
the actual marks on painted ice and strength bonuses on multiple breakers.

Nine [disclosures and costs](maps/frozen-disclosures.json) check outstanding
removals from play, exposures and HQ reveals, and exact targets after a
cost has consumed its source. These include source zone, audience and
the grip-size bonus applied after an interruption.

Thirteen [declarations and selections](maps/frozen-declarations.json)
preserve earlier public choices, an active Current's bid restriction,
mandatory Archives targets and the order of unrecycled copies. The old
answer still addresses the same choice when current rules allow additional
card types or an explicit decline.

Nine [interrupted encounter payments](maps/frozen-paid-interactions.json)
cover a grant on a hosted card, credit and tag costs, self-trash, a split
stealth payment and a return to grip. The tests check the affected ice,
the breaker's physical copy, the original subroutine and the resulting
menu, including a current option to stop before breaking any rows.

Five [resumed encounters](maps/frozen-resumed-encounters.json) compare
the next breaker offers by copy, mode and cost after interrupted triggers,
including a settled psi game. Three [bound choices](maps/frozen-bound-choices.json)
resume from the declared card type or server after the prior target choice
or agenda payment was committed.

Nine [funding cases](maps/frozen-funding.json) reconstruct the exact
installation, activated ability, pump or access cost before its first debit.
They check each physical funding source in turn, save and restore each
split, and follow the sampled paths to the next action. The public
prevention declaration identifies the paid source and the affected ice
until movement. A legacy Afterimage movement stop now also offers its
expiring pump, consistent with the current timing rules.

Another 58 cases check [installations and Heist outcomes](maps/frozen-installations.json),
[interrupted draws](maps/frozen-nested-draw.json), [installation offers](maps/frozen-install-options.json),
[paid selections](maps/frozen-card-choice-costs.json) and [unfinished instructions](maps/frozen-partial-instructions.json).
The tests keep the selected copies and amount paid, then check ordered
triggers, the next legal menu and what each player learned. An install
that replaced the intended target leaves no card for a pending exposure.
The tests check the exact copy in Archives and the remaining branches
where the exposure decision still applies. From `game/`, run
`node --experimental-strip-types rust/live/tests/recovery/isolated.mjs --lane recovery --check`
to verify this batch against the reference receipts.

Omit `--lane recovery` to verify all generated partial snapshots. To
investigate a failed receipt, select one group with `--lane` and keep
`--check` so the reference files stay untouched.

| Group | What the restored position checks |
| --- | --- |
| [first](../live/tests/recovery/first.rs) | 98 isolated decisions about encounters, access, hosted cards, costs and shuffles |
| [second](../live/tests/recovery/second.rs) | 109 isolated decisions and two cold forks, including borrowed ice instructions, breaches and interrupted purchases |
| [early](../live/tests/recovery/early.rs) | 62 cold forks through turn boundaries, installs, trash effects and runs |
| [later](../live/tests/recovery/later.rs) | 57 cold forks through interrupted payments, encounters and nested reactions |
| [transfers](../live/tests/recovery/transfers.rs) | Eight pile, access and replacement scenarios with physical targets and legal follow-up choices |
| [s](../live/tests/recovery/synchronous.rs) | Synchronous settlements, including costs and triggers that resolve before another decision |

The [outcome check](../live/tests/recovery/distinct.mjs) rejects identical
native assertions for sibling commands whose reference receipts differ.
It compares only paths with the same prior commands. Retired Heist payouts
are checked separately for rejection after settlement. Tests distinguish
the physical copies at the checkpoint and check hidden, remembered and
faceup cards separately.

When several cards lead to the same destination menu, the assertion
checks the physical copy in the restored prompt or replacement plan.
Copied subroutines and delayed penalties also retain their targets.
A faceup Runner card whose abilities were blanked earlier in the turn
keeps that restriction while the interrupted question resolves.

Decoding an old frame alone does not qualify as a continuation test. The
test fixtures grant no additional permissions to import live games.

The [prior outcomes](../server/src/native/matches/transcript/tests/transactions/prior.rs)
tests reopen each of the 440 recorded decisions in four release 183 games.
Every cold read checks the complete player boards, observer projections,
ordered menus and causal receipts against the live frame. A separate
[reference generator](../live/tests/recovery/prior.mjs) records per-step
digests from TypeScript, including both ordered decks, physical card
positions, run state and ordered offers. For that historical comparison,
the additional out-of-encounter strength boosts and early turn preview
are excluded. The native cold-read comparison retains them.

Across these games the oracle compares 595 events and 91 separate
invocations. It resolves each parent, play, reveal and resolution link
against the fact that owns the event ID. A decision fingerprint and the
fact identify the target independently of private handles and caption
offsets. The two Archives access receipts include the full discard pile,
while the Runner’s prompt omits automatically resolved cards. The tests
also check the source and arguments of structured captions, the final
winner and the condition that ended each game.

Run `node --experimental-strip-types --test tests/server/priorOutcomes.test.ts`
from `game/` to check the original release digests, then
`node --experimental-strip-types rust/live/tests/recovery/prior.mjs` to
reproduce the independent fixture.

Each `maps/*.json` contains an array. Use one record per group of assertions
that have exactly the same reviewed Rust tests. Here is a single assertion
from the older and current Pelangi menus.

```json
{
  "ts": "tests/engine/auditProgramEffects.test.ts:10",
  "title": "Pelangi retains a pending older subtype menu and new matches can choose NEXT for one encounter",
  "params": [{"legacy": false}, {"legacy": true}],
  "assertions": [23],
  "rust": ["rules/src/run/tests/programs.rs::pelangi_uses_the_saved_pool_and_the_granted_name_expires_on_movement"]
}
```

* Copy `params` from the report, including registration parameters. Omission
  means only the empty parameter set. Use a number for a line in this TS
  file, `"23:5"` for a column, or `"tests/matches/driver.ts:43"` for an
  observed helper. Explicitly list every assertion, including helper checks.
* Use `"lane": "postgres"` only for isolated server or database tests explicitly marked
  `#[ignore = "requires checkout-local PostgreSQL"]`. Run those separately
  through `./postgres run` with `--ignored` and include the passing results
  alongside the ordinary test output when verifying a combined Cargo log.
  An ignored entry alone supplies no passing evidence.
* Use `"lane": "browser"` for the native file server tests in
  `assets/src/tests/release.rs`. They require a generated browser bundle and
  checkout media. Run `npm run build:browser` followed by `npm run test:assets`
  from `game/` and include the second command's test results. The ordinary
  Rust build and unit tests remain independent of the browser toolchain.
* For one site registering different titles with the same checks, replace
  `title` and `params` with `"variants": [{"title": "…", "params": [{"id": "…"}]}, …]`.
  List each registration explicitly. The complete group is checked before
  any assertion can receive coverage. See `maps/rig-installs.json`.
* For a large generated set covered by a single native parameterized test,
  replace `params` with `"matrix": {}` and select exactly one assertion.
  Inspect the full generated set with `--json`, then copy the reported count
  and ordered parameter digest into `matrix`. Replacing even one public
  card/format pair requires review. Never use a wildcard.
  For an observed assertion shared by many generated titles, omit `title`
  and use `"matrix": {"registrations": true}`. Its signature also binds
  each title, the assertion's source and digest, execution count and ordered
  driver steps. Review individual records with `--json` and verify the Rust
  test independently checks the same registrations and branches.
* Keep historical membership, public naming, format and existing recorded
  history. Resumed play always uses current rules and UX. For an assertion
  whose old effect or prompt has intentionally changed, supply a Rust
  regression exercising the legacy input and `"change": "…"` explaining
  both behaviors. Those checks have status `migration` rather than `native`.
* Only for genuinely inapplicable checks, replace `rust` with
  `"reason": {"kind": "frontend", "detail": "…"}` or use `incorrect` or
  `obsolete`. Explain the evidence for that exact exclusion. Keep frontend
  tests in the frontend checks.
* Run `node rust/coverage/report.mjs --pin my-file.json` after review.
  This only adds missing source digests in that map. It refuses to refresh
  changed digests automatically. Re-read changed cases before removing a
  stale digest and pinning again. Keep generated reports out of source control.

The tool checks provenance and completeness of the links. Equivalent setup,
meaningful assertions, and the correctness of intentional changes remain
review responsibilities.
