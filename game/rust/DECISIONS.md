# Who can choose a move

The rules own the legal transitions. A caller needs the right seat, a current
offer and a valid plan for that offer. Rendering a button grants no authority.
Paths below are relative to this directory. Server paths beginning with
`matches/` refer to [server/src/native/matches](server/src/native/matches).

## From rules to an acting seat

- [Game::legal_actions](rules/src/turns.rs) enumerates the current priority
  boundary. `Game::actions` also offers shortcuts such as answering an upcoming
  question early. Compare legal actions when testing timing independence.
  Interactive menus can differ. [Automation](rules/src/priority/automation.rs)
  chooses among offers, and `matches/timing.rs` filters what Smart displays
  after signing. A hold exposes the complete interactive menu.
- [ManualMatch::observation](live/src/manual.rs) passes the acting seat's menu
  to [Game::observe](rules/src/observation/board.rs). The latter rejects the
  wrong seat and finished positions. Its caller supplies the trusted menu.
  [Observed offers](rules/src/observation/offers.rs) expose prices, targets,
  roles and effects within the seat's knowledge. An index selects a row in
  that same menu only.
- `matches/bot.rs` gives [AI policy](ai/src/lib.rs) an observation, seat
  memory and authorized context. Only Hard practice can supply the opposing
  registered list. Scripted moves also update policy memory. The executor
  retains the full position. `matches/lessons/cues.rs` matches observed
  offers and associates visible instructions with their original signed keys.

## Who specifies the consequence

Check ownership by following a selection through payment, any interrupt
and the last effect. Searching the rules for a card name misses instruction
variants that encode an entire card under a generic name.

* A [batch plan](cards/src/batches.rs) supplies the prompt, pricing and
  follow-up instructions for a card. The [executor](rules/src/corp_extra/batches.rs)
  validates the group, moves physical copies and reports what happened.
  A follow-up can use the selected order, pre-move facts and the number
  actually moved. Losing a hosted card does not inflate that number.
  During an interrupt the engine stores the remaining instructions and
  their cause. The card callback never receives a mutable game.
* An [ability](cards/src/ability.rs) that spends a turn limit after a
  selection declares when to mark it. The legal menu still consults the
  same limit before offering the ability. Generic counter placement has
  no reason to spend a turn limit.
* [Order instructions](cards/src/orders.rs) supply placement terms to the
  interactive question and the private reminder for an automatic choice.
  Public counter events retain their own cause. No reminder grants
  visibility to another seat.

For an ordinary new combination of these mechanics, change the definition
and its scenarios. Add an engine primitive when a missing operation needs
access to private state or a new interruption boundary. Verify both paths
through a restored position.

## Authorizing live moves

[Decision scope and offer terms](rules/src/terms/offer.rs) separate the
current question from each action's source, mode, targets, effects and costs.
`matches/board/keys.rs` binds the scope to the match, branch, head and seat,
then authenticates each offer independently. Reordering buttons leaves the key
usable. Authorization requires exactly one matching tag. `matches/plan.rs`
checks all submitted keys and validates the requested group or payment.
Archives shortcuts also bind the quoted cards and replacement tools.
`matches/timing/approach.rs` hashes typed offers to check whether a pass
still applies across windows. `plan/queued.rs`, `plan/respond.rs` and
`timing/preparation.rs` under `matches/` reuse that offer digest. Preparation
builds browser rows alongside its typed options. It checks the submitted
key against those options and resolves the play against the live menu.

## Portable puzzles

In `matches/puzzles/solution/`, `author.rs` reconstructs the supplied position
and script prefix. Its keys detect stale editor requests. The author may see
the supplied deck order. The editor and solver use `menu.rs` and
`menu/record.rs` to match portable steps against the acting observation and
current engine terms. `bundle.rs`, `bundle/archives.rs` and `payment.rs` resolve
submitted handles and allocations there. The old button decoder in
`author/encode.rs` is compiled only for tests.

Portable scripts can address slots, ranked picks and subroutine positions in
the reconstructed puzzle. These selectors carry no persistent physical copy
identity across edits. Revalidate a changed position, especially if two
copies of the same print can trade places. New question addresses use
semantic roles in `matches/puzzles/moments.rs`. For old scripts referencing
a prompt template, `matches/puzzles/solution/legacy.rs` can still read the
actor's `promptMessage.key` to locate that question. That adapter also inserts
an implicit install omitted by older scripts. The answer must still resolve
against the current menu.

## Historical display

Ordinary replay folds authenticated parent deltas. `matches/timeline/storage.rs`
retains the chosen command, actor, committed pass masking, activity and
branch-local seek data. Playback reads the recorded states without applying
the commands. Resume builds current offers and checks pending payment consent.
Puzzle demonstrations execute a script against today's rules.

[The actor’s offer classifier](rules/src/observation/offers.rs) identifies
the recorded command on its parent position. A missing label or a misleading
button role cannot turn a private choice into a public move. The actor's
caption and group details in `matches/playback/` still use the parent seat
display.
`matches/perspective.rs` combines seat projections with audience-specific
rules. These displays can change with the renderer. The recorded journal
and historical visibility supply event attribution, and undo checks the
typed command and disclosure boundary. [Legacy archive projection](archive/src/project.rs)
reads the older recording's board and audience data.

## Regression checks

- [checkEngineDeps.mjs](checkEngineDeps.mjs) rejects runtime `serde_json`
  paths through the rules crate in standalone and server dependency graphs.
  Server wire adapters remain outside that check.
- [Timing differentials](rules/src/priority/differential.rs) compare both
  seats' toggles and paired games. [Observation tests](rules/src/observation/tests.rs)
  check hidden ice, accesses and private costs.
- `matches/board/keys/tests.rs` covers reordered, repriced, duplicate,
  wrong-seat and forked offers. `matches/timing/menus.rs` checks shortcuts
  and consent across restore.
- `matches/puzzles/solution/author/tests/typed.rs` changes the client display
  for discard, payment and Archives recordings. The test in
  `matches/puzzles/moments.rs` isolates the legacy key fallback.
- `matches/transcript/tests/transactions/history/recording/playback/roundtrip.rs`
  exercises four perspectives, parent deltas, forks and corruption against
  PostgreSQL. `matches/playback/detail/tests.rs` checks private HQ references
  and reordered payment parts.
