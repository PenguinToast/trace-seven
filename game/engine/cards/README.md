# Adding a card

Use the canonical ID, type and set from the [catalog](../../data/cards.json). A card has one definition. Reprints use the canonical entry.

| Cycle | Sets | Cards |
| --- | --- | ---: |
| [Ashes](ashes/index.ts) | Downfall, Uprising and its booster | 130 |
| [System Gateway](system_gateway/index.ts) | System Gateway | 77 |
| [Borealis](borealis/index.ts) | Midnight Sun, Parhelion | 128 |
| [Liberation](liberation/index.ts) | The Automata Initiative, Rebellion Without Rehearsal | 130 |
| [Elevation](elevation/index.ts) | Elevation | 82 |
| [Vantage Point](vantage_point/index.ts) | Vantage Point | 66 |

1. Add the catalog entry, art and ruling records for a new design. Find its cycle and open the file named for its type, such as [Liberation programs](liberation/program.ts).
2. Add one entry keyed by the card ID. Keep card-specific rules and Smart timing hints together. Reuse [shared effects](shared) when several cards resolve the same way.
3. For a new set, add its ID to the cycle's `sets` array. For a new cycle, create its type files and `index.ts` and register it once in the [registry](../../registry.ts). Startup rejects duplicate IDs, overlapping sets and misplaced definitions. The build also checks for missing programs.
4. Test the card in a real interaction. Run `npm run check`, `npm test` and `npm run build` from `game/`. Add ruling references to the cases that actually exercise them.

## Active card abilities

The [game entry point](../../engine.ts) loads the packs through [registry.ts](../../registry.ts). Core mechanics read installed definitions and [shared indexes](../ruleIndex.ts). Keep print IDs, printed wording and exceptions in the card modules. Pack assembly installs those indexes once, after the last Heist definition. Resolve a printed reference when it is needed. Never capture the registry in a module-level lookup before assembly. The core must load without importing a pack.

A player can move to another server at any decision. Register a choice and its answer together with [`ask`](../effects.ts). The offer builder may read the game and project legal options. It must be safe to call repeatedly. Only the answer may mutate the game. Return a final action with `return yield* action`.

The board groups competing actions and single-effect questions automatically. Basic actions use the engine's price fields. For compound abilities or choices, return [`describe(label, { effect, cost, detail })`](../actionTerms.ts) from the offer builder. Use localized messages and the same quantities and conditions as payment and resolution. Shared ability builders include the clicks they spend. Show a fixed total only when the price is known. Keep anything the seat cannot see out of the offer.

The full command label still serves other controls and recordings. Keep the choice value stable. A simple choice can use its existing localized label alone. Keep ordered instructions together if reversing the order changes the outcome. The menu never extracts costs or effects from wording or punctuation.

When an ability can be interrupted and still has work of its own, give its print one `cardRule`. Describe what has actually happened in the game. For example, [Hansei Review](system_gateway/operation.ts) can stop when the Corp gains credits. After any reactions, the Corp must trash a card from HQ.

```ts
const hanseiReviewRule = cardRule('hansei_review', function* ({ g, p }: CardContext): Flow {
  return yield* hanseiTrash({ g, p })
}, { owns: child => child.event === 'agendaOpCredit' })
```

Call `hanseiReviewRule.resolve({ g, p }, gain(10)(g, p))` when the operation takes effect. The credits are already on the board when a reaction interrupts. Only the trash choice remains after the reaction finishes.

- Specify which direct child can interrupt each rule. A predicate checks the interruption. Use `owns` when the print must always enclose that interruption, so removing the owner also fails validation. Add a separate `allows` check when the answer depends on committed progress. A result object describes fields implied by the child. The writer checks and omits those fields and the reader restores them from the child. Keep these checks pure.
- Two pauses can have the same child and different commitments. [Predictive Planogram](system_gateway/operation.ts) records whether a draw is the last benefit or the first of two. Only the latter can award credits afterward. A draw already interrupted by The Class Act owns its established amount.
- Declare an interruptible subroutine with [`arrow`](shared/ice.ts) when its direct child has special restrictions. Use the same choice definition to offer and check the interruption. For example, [Týr](ashes/ice.ts) accepts a mandatory trash and awards credits after it finishes. A copy uses the original arrow’s restrictions and the firing ice as its source. The encounter handles the row and firing order. Use `wrapEffect` when decorating an existing effect so its restrictions and public hints stay with it.
- Keep card-specific replay text in [modeLabels.ts](modeLabels.ts) under the visible print and the relevant action kind. Reuse the message for the live offer when the wording matches. Keep these labels available if you retire the card. Playback must work without loading the rules.
- Use the [funding options](../api.ts) for the cost being paid. Keep the amount and allocations with the payment. The enclosing effect supplies the controller at debit. Run and steal fees carry their own payment terms.
- Keep the identity of an offered copy when the player chooses incrementally. For example, [funding](../payments.ts) preserves zero allocations, the current account and the remaining source order. Never use an index in a fresh list of installed cards to identify an earlier choice.
- Use a typed union for distinct abilities or commitments. Include the selected copy, installation, paid amount or other facts needed to distinguish them. Avoid a field for a helper name, next instruction or execution step.
- A child can publish a fact to its direct owner when it commits. [Humanoid Resources](elevation/asset.ts) counts successful installs before their reactions. [Mitosis](borealis/operation.ts) remembers which copies it installed. A triggered install cannot count toward its grandparent.
- For shared mechanics, use [installation](../install.ts), [funding](../payments.ts), [psi](shared/events.ts), [trace](shared/events.ts) or the appropriate existing domain. Preserve the printed ability identity when copying an effect.
- Run `node --experimental-strip-types tests/checkProgressSchema.mjs --write` from `game/` after a data shape change. Review the contract diff and decide whether existing positions need a migration. CI checks the entire registry, rejects work after an interruptible delegation and exercises [historical outcomes](../../tests/server/priorOutcomes.test.ts).
- Add a [cold recovery test](../../tests/server/printedRules.test.ts) for new interruptions. Check the outcome after answering, including declines and alternate targets. See [compatibility](../../REPLAY.md#an-update-while-someone-is-choosing) for changes to established costs or matched triggers.

An interrupted rule must survive replacing the helper that started it. For a compound subroutine, let the printed rule own the remaining work, as in [Tyr](ashes/ice.ts) and [Tributary](liberation/ice.ts). For a shared contest, put its consequences on the printed definition. Avoid registering handlers as a side effect of constructing an ability. Record a debit or installation as soon as it commits, before any reaction can open a choice. Only the direct owner receives that fact.

Keep [frozen saves and their expected results](../../REPLAY.md#compatibility-fixtures) separate. For a new interruption, freeze a complete match that accepts the answer through `Match.apply` and reaches the next action or result. Review its [coverage level](../../tests/recovery/coverage.json). Isolated choices and synchronous settlements are tracked separately. A rule change can update the expected consequences of old answers while preserving the saved facts.

## Checking interactions

Keep rules that distinguish one card from another on its definition. For example, Rime supplies `rezAsNonIce`, Bankhar supplies `replacementSub`, and Ganked supplies `revealFromRD`. For a persistent upgrade, name only the `mod` or `on` keys that survive an access trash. List any events that work from the discard pile in `discardTriggers`. The registry indexes these events at startup.

To keep a card with ongoing effects near the top of the score tray, set `scoreEffect` on the definition to the relevant seat or a predicate over public state. Agendas with counters get this priority automatically. The Runner’s pile still requires `stolenActive`. A delayed effect should remain visible until it resolves. The view carries the result to both seats and replays. The engine keeps each score area in arrival order.

If a rule needs a new timing point, implement that point in the appropriate phase and let the card opt in. Read the effective definition so suppression works. Avoid checks for specific card IDs, English rules text or button labels in the shared rules. Use a typed field on the run for a restriction or permission that expires when that run ends.

For a “first time” condition, record each qualifying occurrence at its source even while the observing card is inactive. Use [turn history](../turnHistory.ts) for shared occurrence counts. Keep a voluntary “once per turn” use separate. Test installing or rezzing a card after an earlier occurrence.

Declare one [turn limit](../turnLimits.ts) per independent ability on the definition. Name the benefit, such as `Refund`. The default reads the same per-copy use stamp as `once`. For an ordinal, pass the rule’s occurrence counter, as in `turnLimit('Extra HQ access', g => g.flags['breach:hq'])`. For an identity whose first match needs a stamp, the shared `first` helper counts matching events even while the identity is blank. Use the optional visibility predicate for a specific face, turn or audience. Check both seats and public spectators when a choice can be private. Keep target availability, affordability and the action menu separate from these markers.

Use [run limits](../runLimits.ts) for opportunities that reset on each run. The default `runLimit` reads the installed copy’s `usedThisRun` stamp. Set it after paying the cost. For the first encounter or approach, read the actual occurrence counter so passing an offer or installing late still counts. Restrict a run initiator’s effect with `isRunSource` and gate conditional abilities such as Threat 4 individually. The view only projects run markers during a real run. An encounter outside a run must not advance a first-encounter reward.

Use `gainFrom` for credits granted by an agenda or operation. Use `gain` for other pool changes, `fund` for payments and `store(card, signedAmount)` for credits on a card. Use `tag` and `removeTags` for tags. The [resource ledger](../resources.ts) keeps the resolving source across prompts and nested reactions. Supply the source explicitly when a different card causes the change. Avoid direct edits to those balances. Check both seat views when an effect can reveal a private card or yield before a cost finishes. The [game sampler](../../fuzz.ts) reconciles the changes against all four balances after each decision.

For a payout from a card into its owner’s pool, use `g.withdraw(card, amount)`. Both ledger entries then belong to the gain, even if the card leaves play immediately. When an install, rez, click, play or run loads the card, pass that action as the third argument to `g.store`. Leave it off for an independent change. Give a triggered gain its own entry even when it refunds an earlier payment.

Place counters through the shared effects when other abilities can observe the placement. Pass the actor to `trashMany` and select all simultaneous targets before moving any of them. A canceled effect must leave its target unchanged.

Use stable rule values for options that share a kind and target. [Recovery](../../REPLAY.md#adding-rule-state) tracks answers centrally, so a card can keep an earlier choice in a local variable while waiting for the next prompt. When changing a multi-step effect, test the outcome after the next answer, including any intervening reaction or payment.

For an uninterrupted choice of targets, use [selectCards](shared/selection.ts) with a verb, a purpose when relevant and a short hint about the next instruction. Set `optional` for “up to” and `distinctTitles` for one per title. Use `trashFromHand` for simultaneous hand trashes and `shuffleIntoRD` for unrestricted Corp recycling. If the card has a reveal, a filter or a delayed payment, select its targets and keep those rules in the card definition. Never group payments, intervening reactions or picks that can repeat the same target. Use `arrangeRD` for private order choices. A binary `g.yes` decision can supply `{ prompt, yes, no }` to name the alternatives while preserving its semantic answers. See [the walkthroughs](../../CHOICE_AUDIT.md).

Distinguish a printed subroutine from one added by an effect. Keep the selected subroutine objects across changes to the ice. For a lasting effect, test both removal of the source and reinstallation of the target. See the [coverage report and commands](../../CARD_AUDIT.md).

Use [swapIce](shared/ice.ts) when two installed pieces of ice exchange positions. The card chooses legal partners. The helper moves them and reports the two public slots for live play and replays. Moving one piece of ice past another is a different effect, even if the stack ends up in the same order.

## Legal plays and Smart timing

A single answer can explain a consequence. Keep a decision for bids, declaring a subroutine, an unaffordable toll or a newly revealed card. Use the `run` purpose only when the player has already chosen to run and a sole destination is safe to select. The Runner still chooses whether to pay a toll. For a single paid install, set `installQuoted` only when the player already saw the exact card and price on the host. Mandatory replacements, trashing and forfeits still show the card at stake unless the player already submitted the selection.

For text on the accessed card itself, put the matching condition in `when.access` alongside `access`. The [breach loop](../access.ts) uses the same check on known Archives cards. An installed-only ambush in the discard pile cannot fire. A purge that currently has no targets can still matter if another access would place a virus, so check for a worthwhile purge inside the effect. Put abilities watching other accesses in `on.access` or `on.beforeArchivesAccess`. Never read a facedown candidate’s identity to decide whether to offer it.

Set `recordsAccess` only if `on.access` records information for later without changing any choice during this breach. Smart can then order the last independent faceup discards automatically. Each access still runs the observer.

For public Psi effects use [psi](shared/events.ts) with short `match` and `differ` consequences. The deciding player gets the available bids. The public view gets only the stakes until both players have committed. For damage that scales with a counter, pass `{ base, bonus, reason }` to `damage`. The reported amount includes prevention. Only viewers who can see the source get the calculation.

Use [poolAfter](../payments.ts) with the actual cost and spendable amount for the payment. Leave the balance unquoted when other sources can pay. Keep the previous access and any private pick steps on the deciding seat’s view. Never use an opponent’s unrevealed cards to personalize a waiting message.

For an event or click ability that initiates a run, [runAt and runOn](shared/runs.ts) offer server drops from the same target or filter the effect uses. The preview covers the first run only. It quotes the cost of playing the card or activating the ability before checking run fees. It cannot spend credits, bypass a payment prompt, or choose a later redirect. For a card that reveals new information, makes another decision first or requires a dangerous cost, leave the play deliberate and call `run` or `g.makeRun` inside the effect. Give a server choice the `run` purpose, a visible source and a stable server ID.

Generate every legal option in `abilities`. For an ability whose timing merits special treatment, provide `smartStop({ game, source, window, option })` on its [definition](../api.ts). A false result lets Smart pass when nothing else warrants a pause. If able, Always and Pause next still offer legal plays. The [priority rules](../priority.ts) also pause for public decisions such as unresolved subroutines and unrezzed ice.

Keep pause tests pure. An opponent can see when a player stops. Avoid basing a pause on private card identities. [Buffer Drive](ashes/hardware.ts) checks whether the Runner's identity reads the stack at turn start. [Audrey v2](liberation/program.ts) uses `pumpBenefit` to highlight a useful grip trash in an already open menu. It cannot announce the contents of the grip by opening a window.

Use `smartRez` when a legal rez needs an extra stop. It is independent of `smartStop` for an active ability. The ordinary stops before the Corp turn and at the attacked root already cover most cards, even when the facedown card is an agenda. For exceptions, choose the narrowest useful window and check public conditions. [Spin Doctor](system_gateway/asset.ts) can defend Archives from another server, and [Dr. Vientiane Keeling](borealis/asset.ts) can force a discard after the Runner's last click. These extra pauses can give a timing clue. Keep tactical decisions about HQ, hidden agendas and whether to pay in the [Corp policy](../../AI.md#when-the-corp-rezzes).

A public ability with a private target can leak information even if its timing hook never looks at the target. The legal menu might already have filtered it out. Use `smartBluff(game, source, window)` for this case. Check only the public opportunity, such as an unspent agenda counter, a nonempty HQ and a slot on the attacked server. Test the same position with an eligible and an ineligible card. Only the owner should see a difference in available plays. `afterOpponent` lets a card respond when a play changes the danger after a pass.

For an unidentified defense, declare `rezBluff` on the card that could occupy the slot. The [registry](../../registry.ts) indexes these possibilities independently of either player's deck. Use `beforeApproach` for a remote root before rezzed ice and `beforeSteal` for a public agenda. For defenses against a specific ice, [encounterRez](shared/corpTiming.ts) shares one condition between the real rez and its public bluff. The bluff checks the printed price, public funding, a plausible slot and the **rezzed** ice. Never inspect the identity of a facedown candidate. An `afterDiscard` predicate is responsible for its own public slot checks.

[Approach destinations](../approach.ts) predict where a run can go before the last rez window closes. Use `approachTargets` for redirects, `breachPreview` for mandatory replacements and `followUpBreach` for a new breach after the run. Leave the normal route open for an optional replacement. Flag replacements that expose a central pile with `revealsPile` so the defending seat can act and Undo respects the information boundary. Keep predictions free of effects and hidden information.

Use `approachCost` for a Corp defense that needs cards or credits at approach, `approachToll` for a known Runner payment and `tagsBeforeAccess` for a pending tag. An `accessBonus` can return a count or a count and payment. [The credit estimate](shared/accessTiming.ts) limits extra accesses to the public pile size and considers alternative destinations separately.

When a trigger begins with a public question, use [publicQuestion](../publicQuestion.ts) as the effect. The registry infers the preceding paid window for `approachIce`, `beforeApproach`, `approachServer`, `turnStart`, `actionEnd` and `turnEnd`. For example, [chooseGridMove](shared/resources.ts) asks at turn start for The Holo Man and at turn end for Adrian Seis. Attach the effect directly and use a shared public condition such as `own`. Mark a new `when` predicate with `publicCondition` only if it uses public facts and remains valid before the event is counted. The registry indexes questions by event so one definition can contribute different questions in different windows. Unknown conditions, wrapped effects and competing triggers keep ordinary timing.

The `offer` and its guards must be pure and independent of intervening automatic changes, including recurring credit refills. Use a choice menu focused on the source, with a stable string or integer value for each answer. The optional `preview` mode can explain a cost or label the answer for waiting and cancellation notices. Use `amount` to recheck a variable quantity such as [Clearinghouse](system_gateway/asset.ts) damage. Run tolls already have `approachToll`. Keep payments, hidden information and other effects in `resolve`. Use `data(g, p, target)` for additional facts the ordinary question must retain across a restart. Preserve the existing choice ID and saved facts when migrating a card.

For a single card pick, set `publicTargets: true` only if eligibility follows from public facts. [Cayambe Grid](ashes/upgrade.ts) can advance any ice protecting its server. The ice’s identity can remain hidden. Never use this declaration when eligibility depends on a facedown card’s text, a private zone or information revealed by the effect. Keep automatic mandatory picks automatic and use the ordinary pick purpose, verb and gain to describe the effect. The board distinguishes the target from an immediate play on the same card. The engine binds the answer to the source copy, event, question ID and target copy, and checks the offer again at resolution. In combined menus, use `earlyAnswer` to distinguish every answer (including Decline) from a paid play.

Use `optionalWhen` for a payment or other condition that can become available during the window. An existing Smart stop can still offer Decline while the player adjusts resources. Use `canAsk` if there is no question at all in a particular position. An `otherwise` effect covers mandatory outcomes when `canAsk` fails or the offer is marked `unavailable`. Keep these outcomes at the actual trigger. Other triggers can use `couldReact` to rule out competition at an unrelated server. Any opposing play cancels a queued answer.

For a public sequence of printed modes like Wall to Wall, use [firstMode](shared/events.ts) with a public count. It previews the first mode and keeps the ordinary saved question for every step. An earlier effect can change the menu for the next step.

During a run, the deciding player can review the specific option that warranted a Smart pause. Check `option` when only one mode should pause, and name that mode and its cost in the label. Keep private targets and prices out of public waiting messages.

Use `onSmartPass` for temporary reminders such as declining tag removal until a new tag arrives. The engine can call this for multiple legal modes of one card. Keep it idempotent. For combinations, a card can advertise a turn-start effect or its contribution to removing ice. The shared timing helpers combine these hints.

Use `carryFromDiscard` only for modes whose post-discard decision also covers the first response of the Corp turn. The Runner must explicitly pass. Smart compares the exact copies, modes and targets with the new response menu and separately checks for changes in the public position. Check for first-use resets, new counters or other meaningful changes before opting in. An imminent turn-start effect can still need an earlier decision.

Use `responseInstall` on paid installers that can carry a declined opportunity through a quiet start and mandatory draw. For a hosted or heap install, return `{ targets, costWaived? }` using public targets and changes to the additional cost. Use `search` for a stack search or `top` for a blind install. A public stack reveal can reopen a blind install even if another pile was revealed earlier. Never predict a stop from the order of the stack. Use `installBefore` on a program when it needs to be installed before a rez or encounter and its ordinary hooks do not already convey that.

Declare `installCostResets` on a discount that can change across the turn boundary even when the same targets are still legal. Use `carryFromStart` for an opportunity like False Lead that can already be urgent before a two-click turn begins. Smart compares the offer again at the first response window. Use `rezBluff.purge` for a possible hidden purge and `fundsRez` when an ability can supply its cost before priority passes. Bluff checks can use public slots, funding and format. Keep private cards and the identity of an unknown root out of those checks.

Put the reason to act on the relevant card. A virus payoff declares `purgeBefore`. A card that needs a charge declares `chargeBefore`. A Corp asset can flag `threatensTurnStartDamage` and a damaging operation can declare a `damageThreat` using public thresholds. The [Runner helpers](shared/runnerTiming.ts) check printed costs across the pool without searching HQ. A source of emergency credits returns the number of uses needed from `emergencyGain`, or zero if the shortfall cannot be covered. This lets a changed threshold reopen the relevant response without repeating an unrelated install.

The public room format or an identity exclusive to the fixed teaching lists can rule out a specialty bluff. Never consult either player's private list. A Corp pass just before a rezzed ice covers an unchanged offer on approach. Declare an approach trigger’s public scope using `couldReact` so a matching trigger invalidates the pass. Keep ability previews pure. [Approach shortcuts](../approachPass.ts) compare semantic choices and prices at the intended ice or server. The Runner can keep a pass through a plain Corp pass between ice. Encode distinct targets and modes in the choice identity so a changed offer gets a fresh decision.

### Simultaneous abilities

Opt an optional ability into `declineRest` only when declining it has no side effects. Specify its `timing` and optionally a short localized `hint` for the order picker. `encounter` and `beforeArchivesAccess` can offer one skip for multiple copies at the current ice or faceup discard. `beforeArchivesAccess` and `access` can also skip hosting on the remaining known discards in the current breach. The engine retains the original choices and checks eligibility again after each effect. Declining a title never spends its ability limit. Mark a hosting access action with `pickPurpose: 'host'` so the picker can distinguish a temporary host from one that stays installed.

Both seats share the [source comparison](../interchangeable.ts). Smart timing can resolve the first ability directly when every pending source is interchangeable and all match the same event and target. Recheck eligibility between copies. Preserve explicit turn orders and separate choices when positions, limits, counters, linked effects or hidden information can matter. Only the deciding player sees the groups.

For these direct confirmations, `declineRest` replaces the ordinary decline with one that covers all remaining copies in this window. Keep every way to use the ability and preserve the original answer indices for card rules. Older pending menus keep their per-copy decline. This also supports `runStart`, `score`, `steal` and `turnEnd`. If one copy is the subject of the trigger, it stays distinct unless the card declares `sameOnSelf: true`. For example, [Salvo Testing](liberation/agenda.ts) offers the same damage when the Corp scores it or another agenda. Never opt in a trigger that marks itself used or has another effect before asking, such as Sisyphus Protocol. An encounter or Archives order picker can still offer a shared decline when using each copy would have different consequences.

`when` decides whether an ability matches an occurrence. To simplify ordering without changing that rule, wrap the effect in `orderAs(hint, effect)`. The hint may be a constant or a pure function of the current game, source and target. Leave it undefined unless a suitable guarantee holds. The [resolver](../reactions.ts) rechecks after each effect, including nested windows and removals. It executes the chosen ability normally.

| Hint | Required guarantee |
| --- | --- |
| `inert` | No meaningful effect throughout this window, even if an unknown ability resolves first. Safe to take out of any ordering question. |
| `unavailable` | Optional and unusable now. Keep it pending while other effects resolve. Use `optionalWhen(ready, effect)` to share eligibility between ordering and execution. Use a different hint for a mandatory effect whose controller could deliberately resolve it early to avoid its consequence. |
| `dormant` | Does nothing now. Even a credit or a counter could enable it. Only pair with other currently inactive effects. |
| `noTargets` | Inactive now and remains so alongside fixed effects, Archives recovery, identifying the mark, assignments or simple grid moves. Check only public information. |
| `fixed` | A mandatory, independent change. No choice, nested response, random result, win, change of zone, or dependency on the other payouts, counters, marks or Runner draws. |
| `{ income: n }` | Same guarantees as `fixed`. The only changes are gaining exactly n pool credits and optionally removing them from this source. A positive quote in a turn-start order prompt can join the player's Collect action. Never quote a payment that draws, trashes a card or could do damage. |
| `optionalCorpDraw` | An optional single draw with no other consequences. Smart resolves fixed effects first and keeps each draw decision separate if there are no draw observers. |
| `corpDraw` | A mandatory single Corp draw. Pair with fixed effects and other single draws when R&D has enough cards and no draw observer can intervene. |
| `revealRD` | Reveals the top card of R&D without moving it. Keep a separate order choice alongside a draw. |
| `recover` | May return a card from Archives to HQ. Safe after fixed effects and public no-target checks. |
| `soloChoice` | A decision that can safely follow fixed effects. The player still makes that decision. |
| `assignment` | Choose a target or make a plan without learning new information, opening a nested response or affecting another assignment or grid move. Fixed effects and no-target checks resolve first. |
| `moveGrid` | Move an upgrade without opening a nested reaction. Uses the assignment rules, but multiple moves need an order if a destination could disappear. |
| `mark` | Identifies the shared mark. Pair with additional mark effects, fixed effects or no-target checks. |
| `runnerDraw` | Mandatory Runner draw of a fixed number. Only pair with fixed effects or other such draws if no draw ability can intervene. |
| `finalPayout` | Mandatory last payment that trashes its source and may grant clicks or draw. Pair only with fixed effects or other such payouts. Use `campaignOrder` for income that cannot trigger a self-trash ability. It checks hosted cards, observers and the number of cards left in R&D. |

Use `g.observes(event, target?)` to check for nested responses without evaluating their conditions prematurely. A card's optional `couldReact` predicate may return false when that card cannot possibly react to the upcoming event, even after another ability in this group. For instance, The Class Act cannot intervene in a Corp draw or after the Runner's first draw this turn. Only `when` decides whether a trigger actually matches. Avoid probing hidden identities, simulating a generator or consuming randomness to predict the outcome. Test at least one state where the order matters and check the resulting board.

For interrupts that apply to the first imminent effect, count the attempt even if another interrupt prevents it. Once Lucky Charm prevents the run from ending, Shred cannot ask the Corp to trash HQ cards for the same stop or apply to a later stop. See [Comprehensive Rules 9.9.4c and 9.9.5a](https://rules.nullsignal.games/).

Use `orderText[event]` for a short explanation of a difficult choice, especially a cost or a missing target. A function can read the current state visible to the deciding seat. Without a note, the table uses printed text or a known no-effect warning. The choice and saved order are independent of all display text. Use `prevented` only to report prevention by a public card. Damage prevention already records the amount in the engine. See the [walkthroughs](../../REACTION_AUDIT.md).

Manual timing offers the full menu. Automatic choices use the same private semantic identities as manual play. An order already chosen stays in effect when a new build changes the hints. If the offer changes across builds, the server refreshes its keys.

## Choices that survive a restart

The engine uses private [action identities](../choices.ts) to verify a rebuilt offer. Each option must have the same meaning after a menu reorder, a wording change or the removal of an unrelated mode. Current saves preserve the decision reached, including any committed choices.

- Use `pick` for a card copy and `choosePrints` for named or revealed cards. Keep private copy IDs out of public labels and views. Pass `fromTop` for a known deck segment so positions stay selectable. An unordered deck pick represents a search followed by a shuffle. Set `declineLabel` when skipping the current pick leads to another search step.
- The chooser combines matching offers marked `pickByTitle`. Keep each physical option and its original key in the engine. [Grouping](../groupPick.ts) leaves simultaneous selections separate unless the effect limits them to one per title. Check both moving one copy and leaving the others behind.
- For `choose`, supply a value and a structured label, such as `{ value: 'draw', ...labeled(msg('Draw a card')) }`. Use a stable rule value such as `'remove-tag'`, a server ID or the amount paid. A plain string is suitable for a domain value such as an ice subtype.
- Use `targetServer` for a server selection that doesn't start a run. Expose a public `mode` for a different action such as staying on the current server, or for a numeric spend the player and AI can see.
- Use the [click helper](shared/click.ts) for a simple one-click activation. Set `additionalCost: true` if the card also trashes itself or spends a counter. The board offers direct activation only for a sole, simple action.
- For `yes`, give `repeatDuringBreak` a stable effect key only if declining one response can safely decline the same response on later payments in that automatic break. See [Shackleton Grid](vantage_point/upgrade.ts). A different target or payment can change the decision.
- Give multiple abilities distinct modes with `abilityMode`, as in [No Free Lunch](borealis/resource.ts). For generated options use the private `[choiceValue]` field. A subroutine's position on a piece of ice identifies it even when earlier subroutines disappear from the menu.
- Never derive a rule value from the displayed text or the position in the current menu. Avoid reusing a mode for a different effect. Duplicate identities fail explicitly.

See the [card choice tests](../../tests/engine/choices.test.ts) and [restart tests](../../tests/server/recording.test.ts). The [random deck sampler](../../fuzz.ts) compares every twentieth game against cold recovery from its saved positions. Use `CHECK_CONTINUATIONS=1` to check every game.

## Board feedback and AI choices

Draws, private observations, reveals and random outcomes close the instant rewind window. Call `g.disclose()` before the next prompt when an effect exposes a secret another way, such as flipping a hidden identity or resolving secret bids. Reserve `g.logSelection` for repeating a known answer to its owner. [Test the decision that reveals the information and the first ordinary play after it](../../tests/engine/rewind.test.ts).

Use `g.revealCards` to reveal an installed card. Use `g.installRevealed` only if an effect publicly identifies the exact copy it installs. A reveal followed by a private choice from HQ still calls `g.install`. The current installation remembers what the Runner saw. A hidden server card can supply `Face.seenId` for reading the print, while its live `id` and private game values stay hidden. Never use the remembered print to make a card active or offer an action.

Use the engine's existing operations for changes such as draws, damage and trashing. Pass the source to `g.damage` so the hit and any flatline have the same attribution. The [transcript](../transcript.ts) captures the source's visibility and the original cards lost. A later reaction may move those cards again.

For an ongoing choice, use `Definition.choice` to read the same marks and flags as the rule. Return the card, server or named value and a short description of its effect. Set `secret` for private declarations such as Méliès U’s campus. Use [runChoice or turnChoice](../persistentChoices.ts) for effects that can outlive their source. A card link belongs to that installation and ends if it leaves play. [Choice links](../../ui/table/choiceLinks.ts) resolve location and art from the viewer’s current board. Check both seats, the public spectator and the full-information replay.

Credit effects should use the engine’s gain helpers. The [credit ledger](../../TRIGGER_FEEDBACK.md) supplies the log and payout cue, including gains that exactly offset a payment.

For credits loaded by an install, rez, play or click cost, pass that action to `g.store`. Use `'run'` when loading a card before it initiates a run and `'runStart'` for a deposit triggered by the start of a run. See [Side Hustle](elevation/resource.ts). Use `g.withdraw` to move held credits into the pool. When a rule trashes the card as a cost and pays out afterward, the trash clears the balance and the gain has its own entry.

Use `g.spendClicks` for a voluntary cost and `g.changeClicks` for an effect that gives or takes clicks. Use `yield* g.fund(side, amount, { clicks, reason })` for a combined cost. The log records the completed payment once, before the next payment trigger. Set `purpose` and `target` when credit restrictions depend on them. Never copy private prompts or card names into public text. Check the log at each interrupt, especially when a hidden card will become public later.

When an ability's outcome already reports its credit cost, pass `receipt: 'included'` to `g.fund`. In the resolving rule, keep the reference returned by the public `g.log`, `g.logBoard` or `g.report` call for that outcome and pass it to `g.claimPayment(entry)`. See [Afterimage](ashes/program.ts) and the [bypass helper](shared/runs.ts). A private announcement cannot supply a public reference. A payment already published before a pause stays on that earlier step. The engine handles standard plays, installs, rezzes, bids and breaks itself. Check the exact parent in a rules test and run the [match log audit](../../CHECKS.md#match-log-ownership-checks).

For a new effect that needs a board cue, use `g.report(event, text, audience)`. The [event](../../types.ts) and its log entry share a position in each viewer's history. Specify the audience for a private entry. Use `g.log` for prose alone. Keep feedback separate from rule triggers and saved inputs.

Use [priced](../pieces.ts) when offering a credit price, including `null` for X. Keep the actual payment in the effect. Supply a pick purpose, access intent or ability mode when the UI or AI needs to distinguish otherwise similar options. Static ability modes are visible in the deciding player's menu. Keep secret rule values in `[choiceValue]`. The [lesson selectors](../../story/lessonSteps.ts) use these menu fields to find the intended play.

Use `pick` details to identify a selection such as removing an advancement counter or choosing where to place it. A quoted install already has the install purpose. For `choose`, supplying the optional public purpose exposes each rule value as a mode to the deciding seat. Only opt in when all values are safe to show. For private identities, leave the purpose unset and supply a safe `mode` or `subEffect` separately if needed. [Zato City Grid](borealis/upgrade.ts) keeps the subroutine identity private.

The [shared ice effects](shared/ice.ts) carry their public consequences into bot and hint estimates. For a custom subroutine, use [risk](../encounterData.ts) to describe a possible consequence if it matters to a break decision. For a variable list, reuse its effects in `previewSubs` for planning before rez. Never evaluate hidden conditions to improve a preview. See the [AI guide](../../AI.md#where-decisions-are-made) for the boundary between rules and strategic estimates.

## Public estimates for bots and hints

Declare reusable card facts on `Definition.ai` beside the relevant ability. The registry exports the same JSON data to local play, browser hints and offline simulations. Keep it serializable. Use shared constants for quantities used by both a rule and its estimate. Callbacks with access to the full game belong to rules resolution and must never be called to answer a hidden-information question for a seat.

For a psi game, pair the printed `psi` rule with an `ai.psi` description of what changes on different bids. The [bid planner](../../ai/psi.ts) understands ending the run, limiting access to the source, repeating the ice, forcing another encounter and replacing net damage with core damage. A copied ability uses the original effect with the current source. The sealed menu quotes both sides’ available credits before payment. Keep the first choice private until both players commit.

For immediate income and draw, share the gross amounts through `refill`. Include `loseClick` if resolution spends another click when one remains. The planner subtracts the price and the event itself, so omit those costs from the hint. For damage enabled by a successful run, use `successDamage` to share the threat threshold, damage and prevention price with the rule. The Runner estimates a response using its own grip, credits and the opponent's remaining copies.

For recurring clicks bought with core damage, share both amounts through `extraClicks`. Use `firstProgramDiscount` for each copy's savings and `batchPrograms` for storing several programs with a single click and installing one per turn. Both read the first public turn limit. Keep `hostedState` accurate so the AI can distinguish installed tools from cards held for later. Use `hostDrawLimit` for a card that draws as it stores cards and can return them to the stack.

For an R&D search based on matching positive install costs, share the rule's cap with `matchCostLimit` and expose each selectable printed cost as a numeric mode. The estimate counts faceup installed cards, including hosted programs. Search depth controls how many cards the Runner inspects. The ability still grants a single access.

Use `drawRemainingClicks` when drawing one card per remaining click. For click-free income, `powerIncome` shares the initial counter count and payout with the install and paid effects. A discard-install identity supplies the same eligible types to `discardInstall` and its selection filter. The AI still checks affordability, memory and safety. `avoidSuccessTag` shares the price of refusing a tag after a successful run. The Runner combines that price with `tagDamage` on the remaining operations to assess a possible follow-up.

Access hints describe the destination, bonus, counter cap and conditions such as starting the run or reaching an uniced server. Discount hints describe strength reduction or free subroutines, the cost in counters, timing and targeting restrictions. A tool without a counter is spent once. Other fields describe delayed income and points on theft. The shared AI evaluates these facts using public faces and its own seat's knowledge, compares alternatives and prices limited resources across the route. Keep judgments about when to spend a resource in the policy. A hint cannot grant an action or override the engine's legal choices.

`runTag` describes a tag delivered on rez or when passing without a decoder break. Printed subroutines still use the ordinary ice effects. Mark an asset with `spendTagToStopOtherServer` if it can spend a tag to end a run elsewhere. The Corp can budget for the rez. The Hard Runner accounts for a visible stop on a route that gives another tag on each attempt.

For Corp plans, `repeatClick` gives the occurrence of an action that refunds a click. Share that number with the trigger. Use `optionalStartDraw` for a single, optional draw before the mandatory draw, only if declining that choice loses no other benefit. Leave it off offers that grant credits as part of the same choice.

For an installed run ability that replaces a central breach with R&D, share the same route between `ai.alternateAccess` and `breachPreview`. Set `from` to the server whose ice the Runner encounters and `breach` to the destination. Share `clicks` and any `tags` with the activation, plus `bonus` and any `threat` threshold with the access rule. Both pilots price the approach separately from the agendas at risk. Two different run abilities are alternatives.

Use `ai.stealCost` for printed requirements paid before a steal, including a winning steal. Share the credit or click count with the payment rule. Set `trashProgram` if the Runner must give up an installed program. Use `stealDamage` for damage triggered after the steal. The Runner can then evaluate an exposed agenda and the remaining copies in the registered list with the same payment check.

For a start draw immediately after arranging R&D, use `optionalStartDraw: 'afterOrder'`. The next draw offer from the same source can reuse the ordered prints. Mark a standalone fixed draw with `optionalDraw` and its count. For a choice of amounts, use the `draw` purpose and expose the number as `mode`, retaining the original choice values for replays. Set `drawForAgenda` to the maximum eligible points for a bonus score from HQ. Use `installFromTop` for an identity that spends a power counter to install from R&D and `bonusOutsideHQ` for an accelerator that benefits from that route. The scoring search still checks the install click, available counters and credits.

For an ordered look at R&D, set `rdTop` to `look`, `order` or `trashOne` and preserve the original `deckPosition` on filtered choices. Hard retains positions only while its seat can track them. Never mark a shuffle search as an ordered look. Use `clickBreach` for a direct breach, `predictRDType` for a reward based on the top card, and `findBreaker` for a search that can install a breaker after a successful run.

Share printed costs and amounts with the rules implementation. In particular, pair `scoreDamage` with `scoreTrashInstalled` if the score needs a sacrifice. Use `eachSteal` for costs or damage after each steal and `stealCost` for costs paid even on a winning steal. Mark timing restrictions and draw effects with `firstAction`, `clickDraw`, `firstSuccessDraw`, `possibleDraw` or `drawsOnIncome`. The [turn planner](../../AI.md#revealed-cards-and-planning-the-turn) uses these to preserve time-sensitive plays and move a planned draw to an earlier click.

Use `optionalStartFilter` for an optional look that keeps some cards and trashes the rest before the mandatory draw. Share the look count with the effect. For an asset removed without a click to recycle facedown cards and advance once per agenda, share its selection limit through `recycleAdvance`. Use `protectedRemotePayoff` for operations that scale with occupied, iced remotes. Distinguish income from advancement so the Corp can choose when to complete a server. Set `tagDamage.spendsTag` if an operation removes one tag as a cost. Two operations can otherwise count the same tag.

Use `advancedInstall` for an operation that installs a card with counters. Share the counter count and any new-remote limit with the effect. The Archives route may seed its target by trashing from HQ. The HQ route creates separate remotes and records a turn choice for each card that cannot score or rez this turn. Put `outsideHQBonus` on an agenda whose optional reveal grants credits and counters on install from another zone. The planner checks the source even when the card started the action in HQ. Legal installs, costs and score restrictions still come from the engine.

For operations added directly to the Corp score area, use `scoreAsAgenda` for the points gained on play.

Use `recycleArchives` for an asset that removes itself to shuffle cards from Archives into R&D. Share `count` and the compulsory `drawOnRez` with the effect. Use `trashThenRecycle` for the number of cards a scoring effect can shuffle back after trashing from HQ. Use `recycleAdvance` for the number of facedown agendas an asset can convert to advancement counters. Keeping these effects distinct lets the pilot decide which cards can still contribute to a score after a discard.

Use `iceRezModifier` for a signed change from a visible rig card, run source or active upgrade on this server. Set `subtype` when the modifier applies to only one ice type. Mark a purge on the attacked ice's first rez with `purgeOnRez`. `bypassIce` gives the maximum strength for a power counter and the threat threshold for removal.

Describe virus counters with `virus`. Use `growth` for counters added at Runner turn start, `cashPerCounter` for a click to cash out, `derezAt` for a host derez threshold, `weakensIce` for one strength lost per counter, and `drawCost` for a turn-start draw paid from the rig. Breakers and multiaccess already use `discount` and `access`. Keep the timing rules in `purgeBefore` on the card.

Use `onPurge` for a reaction even when the board has no counters. The first purge can pay `firstGain`, `trashHQ` gives the number of random cards lost from HQ, and `trashBypass` marks a bypass program that trashes itself. Use `clearVirusTarget` for an operation that can remove counters from one card. Give the target picker the `purge` purpose and leave full purge reactions out of the effect.

Mark unconditional ice trash immunity with `untrashable` alongside the rules modifier. Both pilots use it when pricing visible ice removal.

Use `discount.gripPump` for strength gained per card trashed from the grip, as on Audrey v2. The planner budgets those cards alongside the tool’s counters. Use `heapSwapDiscount` for the install discount on a program trade from the heap, as on Simulchip. An event that rewards successful runs on all three centrals can declare `allCentrals` as `'access'` (Deep Dive) or `'trash'` (Chain Reaction). The policy decides whether the remaining runs and the event fit this turn.

For an event that starts a multiaccess run, set `access.when` to `'source'` and specify the target central if fixed. Use `coreDamage`, `discountPerIce` and `requiresUntagged` inside that hint to describe the price or restriction. These facts help the Runner plan the run and the Corp judge whether a registered or previously seen event is plausible. A damage operation that needs a tag can declare `tagDamage: { max }` for a fixed hit or `tagDamage: { max, perTag: true }` for one damage per tag up to the cap. Share the numeric constants with the rule.

Use `stackSearchCost` for a program that trashes itself to search the stack and install a program. The policy adds installation cost and accounts for freed memory. Describe damage on access with `accessDamage` including base damage, activation cost and any installation, advancement or core damage conditions. Use `stealDamage` for damage after theft, including increases per copy scored by the Corp. Keep these facts independent of hidden card locations. The policy checks the registered counts, visible copies, funding and victory conditions.

Use `scoreDamage` for a hit on scoring and `stealDamage` for a hit on stealing. Count the opposing score area with `perRunnerCopy` and `perCorpCopy`, respectively. For an asset that fires on the first score or steal, share `firstAgendaDamage.base` and `maxPower` with the effect. For a terminal operation with a threat 3 bonus, set `ai.optional.kind` to `terminalTags`. Share the base count, extra count and fee with the rule. Mark only the bonus question. The base tags have already resolved when it opens.

Use `ambush` for a paid access trigger. Share its cost and damage with `accessDamage` when the Runner also forecasts the trap. Declare any extra tags, prevention by losing clicks, net damage protection from power counters or damage per advancement. Use `sharedIncome` for an optional payout to both seats after the first gain. Keep prompt text out of the policy.

Use `tagTarget` when a tag payoff requires a particular kind of target. `playsTagged` identifies a Runner plan that benefits from tags. `clearTag` describes an installed one-tag clear, either a charged turn-start option or a single use with net click and credit changes. For example, spending one click to gain two leaves a net gain of one.

For a paid yes/no offer, describe the cost or benefit in `Definition.ai.optional` and mark the exact question with `g.yes(side, message, p, 'optional')` where `p` is the source. Use `optionalRun` and the `'run'` purpose for an optional run. Alarm Clock uses both hints on separate questions. When an extra access cannot reach another card, the breach can signal `'accessLimit'` from public counts and limits. Keep costs shared with the rules where possible. Never infer the choice from the localized prompt or a target’s identity.

For companion upkeep, share the cost, hosted credit threshold and start-of-turn gain through `optional` with kind `'upkeep'`. Keep click-paid self-tags distinct because the Runner can usually clear them. Use `drawOnGripTrash` for a card that draws when damage trashes it from the grip and `extraBasicDraw` for the first basic draw bonus on an installed card.

For an agenda that deals damage when scored against a tagged Runner, add `onScore: true` to `tagDamage`. The Runner checks whether a known or plausible installation could score in three basic clicks, including money needed to advance it. Use `advancement: 'grip'` when the requirement equals the Runner’s hand size and `advancement: 'discountPerTag'` when every tag reduces the printed requirement by one. Keep the rule in the card’s own `requirement` function.
