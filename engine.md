# Match engine implementation brief

Build one headless TypeScript rules engine. The multiplayer server owns each live match. Campaign opponents, replay playback, and scripted lessons use the same rules. React and PixiJS consume a seat-specific view and submit commands. An animation can finish late or be skipped without changing the outcome.

## State and commands

Give each card instance a stable **internal** ID. Track its definition version, owner, controller, zone, position, visibility, counters, attachments, and temporary effects. Model zones with ordering and visibility policies. Store turn and phase, active seat, priority, pending choices, resolution frames, delayed triggers, resource balances, random-generator state, and terminal result in the same canonical state.

The authenticated session determines the acting seat. Accept a command only if its match, branch, expected revision, timing, referenced handles, targets, and costs are valid for that seat now. Revalidate on the server even if the UI displayed the option. Serialize commands per match. Save the decision, committed events, checkpoint changes, and command receipt atomically before publishing a view. Retrying the same command ID and payload returns its original receipt, including after reconnect. Reuse of the ID for a different payload fails.

```ts
type MatchCommand =
  | { kind: "act"; ability: AbilityHandle; targets: ViewHandle[] }
  | { kind: "choose"; prompt: PromptHandle; values: OptionHandle[] }
  | { kind: "pass"; window: WindowHandle }
  | { kind: "undo"; checkpoint: CheckpointHandle };

interface Envelope {
  match: MatchId;
  branch: BranchId;
  expectedRevision: number;
  commandId: CommandId;
  body: MatchCommand;
}
```

Persist snapshots and append-only canonical events. Pin the rules version, card registry hash, and replay schema at match creation. Use a server-owned, deterministic random source. Record resolved random outcomes in the private event stream. Use a stable ordering for simultaneously eligible effects and encode rules-driven ordering decisions as choices. Keep the clock, socket state, display timing, and locale outside the reducer. Represent expiration of any gameplay deadline as a recorded input.

## Executable card modules

Register a trusted TypeScript module per card definition or shared family. Provide hooks for available actions, triggered abilities, event replacement or prevention, continuous modifiers, and resolution. Handlers read immutable state and emit typed instructions. Use the extension API for movement, payment, counters, choices, reveals, random selection, duration, and scheduling. The engine applies instructions centrally so an expansion card inherits validation, logging, privacy, and undo.

```ts
interface AbilityProgram {
  canStart(ctx: RulesQuery, source: CardRef, actor: Seat): boolean;
  start(ctx: RulesQuery, source: CardRef, actor: Seat): Instruction[];
  resume?(ctx: RulesQuery, frame: SavedFrame, answer: Answer): Instruction[];
}

interface SavedFrame {
  definition: DefinitionKey;
  ability: AbilityKey;
  step: string;
  locals: JsonObject;
}
```

For a choice during resolution, persist its legal domain, seat, visibility, and continuation frame. Regenerate the correct seat's prompt after reconnect. Make continuations serializable, including where to resume and any targets chosen before suspension. Define what happens if a target leaves play before resolution. Keep target legality, optionality, payment, moves between zones, and “once per” use consistent across cards. Validate all parts of an atomic cost before deducting any part.

Publish a documented event order for intent, eligibility, replacement or prevention, committed change, resulting triggers, and terminal checks. Give continuous modifiers a defined ordering and lifetime, and handle ties explicitly. Remove expired subscriptions and modifiers when their conditions end. Track which replacements have applied to an event, and surface deterministic loop diagnostics. Keep card-specific branches inside the card registry. Extend the engine when a new game-wide primitive has no existing representation.

## Smooth response windows

Give each rules-defined window an identifier, eligible seats, and a clear close condition. Run forced effects and advance through consecutive preauthorized passes in one server transition. A seat may configure automatic passes at public window classes, enable a standing stop for a class, or hold at the next eligible window before submitting the action that advances play. Show active stops, provide a keyboard control, and acknowledge a new stop before promising the player it will take effect. A manual pass expires with that window.

An optional response remains available when the seat requests priority. Public waiting indicators and advancement timing must be independent of whether that seat secretly holds a playable card. Implement fast play through public window policies and explicit passes. Show the responder their private legal choices locally, and show the opponent only the public window status. Never auto-select an optional paid action.

## Hidden information and replay

Build the projection layer before networking. Use it for live state, action menus, game logs, reconnect snapshots, replay frames, spectator output, and campaign AI input. A projection takes the viewer and a specific point in match history. Reveal only facts the rules make available to that viewer by that point. Preserve remembered facts while an object is identifiable under the rules. Rotate viewer handles when a shuffle or concealed move makes a hidden object untrackable. The authoritative event stream, seed, deck order, hidden options, stable internal IDs, and the opponent's hand stay on the server.

Provide three postgame perspectives, one for each seat and one omniscient. The seat timelines must match the historical live payloads, including earlier moments before a later reveal. Serve the omniscient view through an explicitly authorized postgame route. A perspective-limited replay export must contain only its permitted events and snapshots, even if the viewer opens the file as text. Build seeking from perspective-specific snapshots plus deltas, and test it against linear playback. Include rules and registry versions in the replay header and report incompatible versions clearly.

## Undo and irreversible information

Create an undo checkpoint before each voluntary action or choice. Group its deterministic consequences and automatic passes into that decision. Classify knowledge at the event level for both seats. A first private peek, a newly exposed card, an observed random outcome, or disclosure of a previously secret choice creates a barrier. An opponent's discretionary decision also ends unilateral undo of earlier moves, so their response cannot be erased after the actor sees it. Repeated display of an already known, still-identifiable card does not create a new barrier. If a new primitive's disclosure cannot be classified, block undo across it until the classification is implemented.

Undo targets the actor's most recent reversible checkpoint in the current branch. If the intervening action sequence crosses a barrier, disable that checkpoint for both seats and explain the boundary using only facts visible to the requester. Later reversible actions still get their own checkpoints. Make a successful undo fork the canonical history from the checkpoint and increment the server revision. Restore zone order, resources, subscriptions, continuations, priority, knowledge, and random-generator position together. Invalidate handles and queued inputs from the abandoned branch. Preserve audit provenance server-side. Normal replay follows the played branch and identifies accepted undos in the timeline.

## Required behavior checks

1. Implement representative cards for a cost and optional target, a replacement effect, a temporary modifier, and a delayed trigger using only the card API. Confirm the rules core diff is empty.
2. Apply a whole match twice using the same version and recorded inputs. Verify canonical state hashes, prompts, terminal outcome, and projected timelines at every decision.
3. Disconnect while a private choice is pending. Restore that prompt for its owner, deliver only the public waiting state to the opponent, and reject a duplicate answer without charging twice.
4. Compare two matches that differ only in a secret card. The opponent receives identical visible fields, option counts, window scheduling, and logs up to the first permitted disclosure. Inspect captured socket frames and exported seat replay data.
5. Auto-pass several windows, then stop at a preselected window, act, and resume. Verify an automatic pass from a previous window cannot close the next one.
6. Undo a public, deterministic payment before an opponent decision. Verify the balance and phase restore, stale commands fail, and reconnect follows the new branch. Peek at a previously unseen card and verify the action that revealed it is locked. Take and undo a later reversible action without crossing the peek.
7. Shuffle previously revealed cards into a concealed pile. Verify that neither seat can follow forgotten positions through object IDs, choice handles, log references, art requests, or replay seeking. Verify that the authorized omniscient replay reconstructs the actual order.
