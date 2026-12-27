# Accounting for the 25 stops in the rollout replay check

This report records the [offline audit](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/rust/README.md#auditing-retained-games)
of recordings from before schema 29. A stop meant the checker could no
longer reach a recorded revision using the rules and evidence available
at the time.
The archive viewer reads historical facts directly. It never executes
the commands again. A game can have a correct public and private replay
even when current rules would change the outcome.

**Twenty of the original 25 reached the recorded outcome.** The five
exceptions are cases 8, 10 and 23 (which player trashed a card), 11
(a delayed tag) and 22 (a suppressed advancement permission). Those
outcomes require historical TypeScript mistakes. Keep the facts as
recorded and apply the corrected rule in live games.

The [full rerun](README.md#rollout-replay-results) reached 10,528 of
10,533 retained heads, including the new case below. Both historical
readers matched the reference on all 10,533. These are separate
checks. A compatible path through a compact recording does not
establish the exact choices or random stream of the original game.

The table uses local row numbers and the first affected revision. It omits
private game identifiers, handles, deal seeds and player information.
The 25 stops from the earlier inventory all reproduced with the previous
checker on the new export. The extra row is a new observation.

| Case | Revision | First difference and evidence | Resolution |
| ---: | ---: | --- | --- |
| 1 | 56 | Archives paused for an agenda whose steal was blocked. Sacrifice Zone Expansion's reaction requires an installed access. | Rust now passes the access location to the same eligibility check for ordering, Quick access and resolution. |
| 2 | 241 | Knickknack trashed Alarm Clock before the first encounter. The Runner had enough clicks for its bypass. TypeScript skipped the question, then the Runner paid to break Bran. | Keep the delayed ability and the option to decline. See the delayed-effects note below. |
| 3 | 33 | An approach also spent an advancement, trashed Charlotte Caçador and gained three Corp credits before run success. The preparation was private. | Check the installed source, location, fresh receipts and price against a legal prepared reply. |
| 4 | 35 | Arissana installed a lone, free Self-modifying Code straight from the grip. Current rules pause for review. | Recover the sole legal install only with the original hand copy, a free quote and an install event. |
| 5 | 228 | The last Penumbral Toolkit credit paid for Cupellation. Rust put the trashed cards in the wrong order. | Finish the bank's depletion and trash reactions before the self-trash, hosted card and next access. Bind continuation to the original run. |
| 6 | 163 | Muse installed Coalescence. Environmental Testing had both a nested and a suspended trigger. Rust stopped at the first matching source. | Try legal settlement to the suspended instruction as well. Check the two power on Coalescence, Testing's third counter and its subsequent payout. |
| 7 | 17 | DZMZ made Slap Vandal free for Arissana. The old install finished and Clean Getaway paid six credits in that move. | Apply the free-install check from case 4. Normal live play still offers the review. |
| 8 | 58 | The Corp trashed a rezzed Ping for Climactic Showdown. TypeScript attributed the trash to the Runner and gave Epiphany Analytica a counter. | Preserve the historical counter. Rust correctly gives none. |
| 9 | 19 | A Bloo Moose selection named its source. The acting observation omitted it and recovery rejected the heap target. | Bind the source from the typed pending instruction. The seat projection need not reveal the source. At revision 76 Hush exposed a second issue with printed subroutines. |
| 10 | 52 | Same erroneous Epiphany counter with two unrezzed copies of Ping. | The acting side determines attribution regardless of rez status. Test both visibility states. |
| 11 | 83 | Biawak trashed Hannah Wheels during her own run. The run failed. TypeScript lost the listener and charged zero tags. | Rust keeps the delayed cause and applies one tag. Retain the original zero in playback. |
| 12 | 126 | Project Yagi-Uda had a single mandatory ice to return and multiple possible replacements from HQ. | Smart resolves only the mandatory return. The Corp still chooses its replacement. |
| 13 | 105 | A prepared rez of Unsmiling Tsarevna spent four Corp credits while approaching. | Verify a fresh rez on the physical approached ice at the quoted cost and keep the subsequent question open. At revision 164 another prepared reply removed Spin Doctor. |
| 14 | 115 | The Red Room had one rezzed Lotus Haze to move. Rust paused before the destination picker. | Smart can select the only movable source. Keep the destination choice and region restrictions. |
| 15 | 187 | Passing at Mestnichestvo left Corp priority in movement. A preference change hid the next explicit pass from the checker. | Follow preference changes only while the paid window, player, run, resources and board remain unchanged. |
| 16 | 268 | Unleash fired Doomscroll outside a run. Rust offered run-only prevention during the temporary firing sequence. | Check for a real active run in both reaction and prevention eligibility. |
| 17 | 100 | The Runner ordered Mystic Maemi and Alarm Clock. Urban Art Vernissage had no trojan to return and was absent from the recorded plan. | Use the same Runner instruction identities and readiness checks in Smart filtering and order validation. Recheck deferred effects. |
| 18 | 246 | Pichação's ice host was selected before a memory review. The saved install omitted the review flag. Smart kept Physarum Entangler prematurely. | Stop on the incoming physical copy after hosting. Only the subsequent command can authorize the removal. |
| 19 | 136 | The random HQ payment for a rez took a different card under reconstructed entropy. | Use a fresh payment-source receipt, previous handle and print, exact surviving hand order and one new face-down Archives card. Consume a normal random draw. |
| 20 | 44 | Drafter installed Spin Doctor. The Corp retained movement priority across a preference change. | Apply the same boundary check as case 15. |
| 21 | 325 | After bypassing Tithe, a preference change separated movement from an explicit Runner pass and approach to Maskirovka. Rust advanced a slot too soon. | Preserve the paid pass and the following destination as two actions when the recording demonstrates both. |
| 22 | 117 | Hush was hosted on Syailendra, the only printed advancement target. Historical TypeScript let the Corp advance it because it checked the unsuppressed definition. | TypeScript fixed this in `454b6bca3`. Rust already checks live eligibility. Keep the recorded counter and test both host states. |
| 23 | 182 | Climactic Showdown targeted a rezzed Kessleroid. TypeScript used the Runner-only trash restriction and left both copies installed. | Rust correctly trashes the selected copy as the Corp. The original recording retains both. |
| 24 | 146 | Big Deal ended the Corp turn on MirrorMorph's third distinct action. Early TypeScript automatically paid a credit where today the Corp may decline. | Require an identity-linked credit receipt, a matching balance and a turn transition before taking that legal answer. |
| 25 | 212 | Two interchangeable Conduits triggered after a successful R&D run. Rust inserted an order picker before two independent yes/no decisions. | Smart can choose the first of identical public reactions. Keep both answers, distinct sources, unequal states and explicit Manual ordering. |
| Extra | 72 | Damage followed two separate grip draws with a repeated print. The checker only considered a single draw group. | Bind each drawn copy in causal order, verify the remaining deck and reject a later draw as a candidate for earlier damage. |

## Following the corrected games further

* **Case 9** reached an encounter with Mausolus hosting Hush. The engine
  executed the first two rows but applied the blanking check for new
  triggered abilities to the third. [Firing a row](rules/src/run/encounter.rs)
  now executes its selected instruction on the firing copy, including
  callbacks. This preserves the tag and keeps ordinary abilities suppressed.
  In case 22 the subroutine still fires, but the permission to advance its
  host is a separate ability that Hush disables.
* **Case 13** reached an encounter with Virtual Service Agent. The Runner
  passed and the Corp had prepared Spin Doctor. The [preparation check](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/rust/server/src/native/matches/replay_audit/recover/audit/implicit.rs)
  binds the removal to a fresh event, the source at its old site, the
  same encounter and the separate recycling question. The next command
  still has to select both physical copies of Nihilo Agent. Resolving the
  picker restores priority before firing any subroutines.

## Interpreting the evidence

* The [delayed conditional ability rules](https://rules.nullsignal.games/?r=rule_delayed_conditional_ability_specified_duration)
  (9.6.12–13) distinguish creating a lasting effect from resolving the
  later condition. Losing the source does not end an already created
  run-duration effect. That is the reason for keeping Alarm Clock and
  Hannah Wheels active for the runs they started.
* In the [TypeScript definition](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/engine/cards/ashes/resource.ts),
  Climactic Showdown used the default trash side in [Match](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/engine/match.ts).
  A direct test with the Corp as the actor reproduces the difference in
  both the Epiphany reward and Kessleroid's restriction. The [Rust regression](rules/src/test_support/board/rig_audit/targets.rs)
  checks the target copy, credited side and visibility together.
* [Implicit replies](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/rust/server/src/native/matches/replay_audit/recover/audit/implicit.rs)
  and [physical bindings](https://github.com/PenguinToast/trace-seven/blob/fc21b43f7dd4515520576bd8429675fe9530f58b/game/rust/server/src/native/matches/replay_audit/recover/audit/bindings.rs)
  are evidence for a possible legal continuation. They cannot prove which
  private preparation, ordering or seed a player used. The checker kept
  the original path, tested candidates against later positions and reported
  surviving ties. These inferences never authorize live moves.
* [Structural changes](CARD-REVIEW.md#follow-up-review) cover the rest of
  the review, including consequences of payment, interrupted effects,
  identity disclosure and shared quotes.
