# TypeScript scenario migration

Run these commands from `game/`. Use Node 25 with network permissions support
for the optional isolated collector. The source inventory requires only the
project's installed TypeScript parser.

```sh
node --test rust/coverage/inventory.test.mjs
node rust/coverage/collect.mjs --mapped
node rust/coverage/report.mjs --verify-maps
node rust/coverage/report.mjs --verify-maps --by-suite
node rust/coverage/report.mjs --list tests/engine/auditProgramEffects.test.ts:10
node rust/coverage/report.mjs --check tests/engine/cardPool.test.ts
```

The parity check runs `collect --mapped` followed by `report --verify-maps`
to validate every submitted link. It also requires complete mappings for
the groups below. The [selector](inventory.mjs) reads the reference tree so
removing a mapping cannot silently drop its suite from the check.
Run `node rust/coverage/report.mjs --observed --check --required --by-suite`
to repeat it locally.

| Required group | Test registrations | Scenarios | Assertion variants |
| --- | ---: | ---: | ---: |
| Match scenarios | 1,041 | 25,023 | 71,042 |
| Deck construction, format history and Reboot | 20 | 14,707 | 19,314 |
| Engine card audits | 900 | 7,439 | 32,365 |
| Engine outcomes | 188 | 1,218 | 3,292 |
| Additional audits and card outcomes | 155 | 4,762 | 10,592 |
| Amount choices and program installs | 48 | 93 | 612 |
| Choices, timing, ordering, stats, card pools and achievements | 115 | 4,058 | 5,281 |

These groups include explicit changes to resumed gameplay and timing.
The remaining suites permit open work. A mapping records what a native
test checks. Its pass status comes from a separate native test run.

Add `--cargo-log /path/to/test.log` to the report to require
one passing result per referenced test from a standard, uncolored Cargo test
log. The report checks source declarations independently. It never runs Rust
or considers a successful TS call to an FFI binding a Rust test.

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
node rust/coverage/collect.mjs root engine matches rulings ai heist story puzzles ui tests/server/puzzleTurnHistory.test.ts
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
puzzle seats. A traversal over data-dependent results requires the native
test to check the entire sequence. Its length is unknown at inventory time.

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

Use `--observed` to require observations for every selected file. Otherwise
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
from `game/rust`. Seven complete histories and 813 partial snapshots have
native continuations. The other 1,019 partial snapshots still need coverage.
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
inputs on 122 positions. [Inline rules](maps/frozen-yielding.json) yield
46 first questions. [Reactions](maps/frozen-responses.json) and [temporary
modifiers](maps/frozen-designations.json) cover another 46 positions. These
tests resume a physical source at a reviewed instruction boundary after
earlier costs and draws. They check payments and targets, the exact board
after each answer and what the players could see. To verify these fixtures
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

Decoding an old frame alone does not qualify as a continuation test. The
test fixtures grant no additional permissions to import live games.

The independent [prior outcomes](../live/tests/recovery/prior.rs) suite
reopens native frames at all 440 decisions in four release 183 games. Its
[reference generator](../live/tests/recovery/prior.mjs) selects the original
TypeScript move once. The Rust test finds a unique semantic match on each
restored board, checks both players' totals and the actor, and requires the
original winner and win condition. The mapping claims the no-early-win and
final outcome checks only. Release-specific caption and digest assertions
remain separate. Run `node --experimental-strip-types rust/live/tests/recovery/prior.mjs`
from `game/` to reproduce the fixture from the reference.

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
* Use `"lane": "postgres"` only for isolated server tests explicitly marked
  `#[ignore = "requires checkout-local PostgreSQL"]`. Run those separately
  through `./postgres run` with `--ignored` and include the passing results
  alongside the ordinary test output when verifying a combined Cargo log.
  An ignored entry alone supplies no passing evidence.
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
