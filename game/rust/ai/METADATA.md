# Reviewing the public card metadata

Run from `game/rust` with Node 24. Rebuild after changing cards or rules.
These commands read the playable catalog, the browser hint estimates and
the compiled Rust declarations. They require no game, deck or replay.

```sh
cargo build --locked -p trace7-ai --example metadata
node --experimental-strip-types ai/metadata.mjs
node --experimental-strip-types ai/metadata.mjs --format standard --side corp --kind operation --json
node --experimental-strip-types ai/metadata.mjs --flag play-callback
node --experimental-strip-types ai/metadata.mjs --card exclusive_party
```

Set `TRACE7_METADATA` to the path of the compiled example if you use a
different Cargo target directory or a release build. Use matching versions
of the binary and source tree.

## Reading the counts

The default table covers the enumerable prints in the [catalog](../../catalog.ts),
the legal cards in each named format and the latest Reboot pool. Historical
formats accept the same pinned IDs as deck registrations. Repeat `--format`
to compare several. Format counts overlap. The `all` group counts each
catalog print once, including cards banned in particular formats. It excludes
replay aliases and cards available only on heists. A Reboot print can inherit
a historical rule and still have a different cost. `rules` counts distinct
definition IDs within the group.

* `hints` counts prints with a Rust strategic hint. `hintKeys` counts
  distinct hint variants, including setup, scoring and optional choices.
  `positiveProbes` counts prints matching at least one of the sampled
  card queries in [the example](examples/metadata.rs). A card can have
  both. Many others are valued through ordinary printed characteristics,
  instruction sequences, modifiers, ice or breaker rules, and live offers.
* `ts` counts prints with at least one public [browser hint estimate](../../registry.ts).
  These include timing listeners and board interactions as well as policy hints.
* `playSteps` counts instructions declared directly on play.
  `triggeredSteps` counts instructions returned without a target, excluding
  dispatch to the same event. `resolve` counts those dispatches.
  `contextual` counts remaining triggers that need more information.
  `preview` counts triggers with a public question key and overlaps those
  categories. A dispatch can carry its own typed combat or income rule.

`--json` includes counts by kind, hint and positive query under each side
and format, the print records and descriptions of the flags. `declarations`
counts prints with each top-level effect or modifier, including instructions
on paid abilities and visible branches. `--flag`
filters the records while retaining the group counts. Without `--json`,
`--flag` and `--card` print one JSON record per match.

## Turning a flag into a decision test

1. Check the precise condition, payment, target and timing in the card
   definition. The `ts-*` flags compare related estimates. A different
   estimate is a reason to inspect the rule. For instance, Infiltration
   offers a choice and Freelance Coding Contract pays according to the
   programs sold. A static credit total alone misses those decisions.
2. Follow the typed instruction through resolution, observation, planning
   and the live answer. The JSON `references` index lists source lines
   mentioning a qualified hint, effect or modifier name, or a query. A caller can read only one
   field or ignore an option at a later stage. A missing match can mean
   the query feeds a different helper. The scan cannot prove either use
   or non-use.
3. Test both sides of the relevant threshold from the acting seat. In
   [these Runner scenarios](src/runner/fixtures/actions/allocation.rs),
   Exclusive Party counts earlier copies before funding a steal. Gene
   Splicer has a free, scaling damage instruction. The same root can
   be unknown or revealed. Office Supplies uses the same two exclusive
   instructions before play and when choosing after payment.
   The score probe covers an event or operation entering a score area
   on play. Compare [planning three runs](src/runner/fixtures/actions/runs.rs)
   with [using the remaining click after a score](src/corp/tests/score_again.rs).
   The latter scenarios also exercise a Corp payout that changes the
   Runner's next turn. Multi-step plans can rely on the smaller amount.
   The `install_order` probe checks for a typed instruction before an
   install, such as a search that prevents scoring for the rest of the turn.
4. Use the [paired decision audit](../AI.md#review-tactical-decisions) for
   actual offers and outcomes. Compare [play and install counts](../AI.md#comparing-complete-games-against-the-archived-typescript-chooser)
   under both policies to find further omissions. Neither frequencies
   nor the rival's choices establish the best play.

The screens are deliberately incomplete. The choice probe assumes
availability, one removable tag, one Runner install and one bad
publicity. The cash-out probe supplies three
credits, power, viruses and advancement counters. A different payment,
counter balance, prior event, hidden target or reaction can change the
result. `ts-callback` checks coexistence on a print and cannot tell whether
the estimate describes that particular trigger. The tool does not execute
handlers, recursively simulate branches, or claim to measure playing
strength. Name lists identify declaration variants for navigation only.
