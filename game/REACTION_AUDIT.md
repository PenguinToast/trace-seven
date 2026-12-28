# Following triggers and prevention

November 29, 2026 · [Check results](CHECKS-archive.md#chained-abilities-prevention-and-nine-lessons--november-29-2026)

We set up card combinations in the engine and took actions at two animated Chromium tables, one per seat. These walkthroughs cover selected interactions. Random games, outcome tests and the full [card audit](CARD_AUDIT.md) cover different ground.

## Choosing which ability resolves next

### Who owns borrowed text

DJ Fenris gains the hosted identity’s text. Resolve its abilities on DJ Fenris. For example, Liza’s first successful central run draws two cards and gives the Runner one tag. If Desperado also triggers, the two sources in the order are Desperado and DJ Fenris. The identity stays hosted. Blanking the resource prevents a new trigger. It cannot erase a consequence already bound to a particular installation, such as removing a program installed through Kabonesa Wu at the end of the turn.

The rules use [the same text lookup](rust/rules/src/current.rs) for this grant and the agenda copied by Media Blitz. The physical owner keeps its own type, counters, usage and public handle. [The grant tests](rust/rules/src/test_support/board/rig_rulings/resources/grants.rs) cover ordering, suppression, payment and reopening.

### Resolving a group

The timing heading identifies the shared event. Read the outcome beside each card, hover for its art, or select the art or info button for the full rules. Select the row to resolve it. With quick play on, a card with a single **Resolve** action also works directly on the board. An optional ability can still ask whether to pay its cost.

A short highlight follows the current source into the decision panel and card picker. **During** identifies an enclosing effect. **Pending** names a single source. When there are several, expand the count for a list of titles and copy counts. Later effects can invalidate a pending ability. Only the seat that saw the order menu sees this reminder. Waiting players can see a public source. The match log names the card responsible for a nested draw. Only the drawing player sees which copies entered their hand.

Outside the numbered turn-start list, copies with the same explanation share a heading. Different outcomes get separate entries. **Collect** totals eligible credit payouts and shows the card names. The numbered list includes each individual payout with its location, amount and any balance left on the card. In a grouped list, **Pick one** opens those payouts. Collecting pays these sources before the other effects, which can change their outcomes. Each award still resolves separately. The action records the chosen copies and stops at any unrelated prompt.

At turn start, select an ability’s text to resolve it next or **Use shown order** to resolve the whole list from top to bottom. Drag a number to reorder. With two entries, tap a number to switch them. With more, tap a number and then its destination. On a focused number, use Up, Down, Home or End. **Repeat last order** is available when both the sequence and the abilities are unchanged. Otherwise the list flags changes and puts new entries at the end. Always check conditional effects such as Bladderwort. Its description reflects the current credit pool and earlier payouts can change it.

The engine remembers the actual sequence from the first ordering prompt, including manual picks, collected payouts and automatic resolutions. Each seat has separate histories for the Corp and Runner turns of this match. The save records semantic action identities. Replaying the active branch restores both the suggestion and an unfinished queue. Repeating never supplies a target, payment or yes/no answer. **Stop order** at a prompt keeps that question open, discards unsubmitted picks and returns the remaining abilities to the usual timing policy. Removing a queued source or changing which abilities can be used also drops the plan. For example, after La Costa Grid places the first advancement on Charlotte Caçador, you can decide where Charlotte belongs in the remaining order.

Without a plan, Smart timing reevaluates the remaining abilities after each resolution. Known independent choices go straight to their targets. An unknown combination can still prompt. This preserves control where order could change what a player learns, pays or can do. **Stop at all windows** keeps manual ordering. See the [trigger scheduler](rust/rules/src/triggers/schedule.rs) for the guarantees behind each shortcut.

Interchangeable copies in the Runner's rig, the Corp's score area or the same server root can resolve without an order prompt. If declining one would just repeat the question, a single decline covers the group. On the Corp side this covers Lightning Laboratory at run start, Salvo Testing on a score, Divested Trust after a steal and the four end-of-turn agendas that spend agenda counters. Sisyphus Protocol still records each use separately. Two Cyberdex Sandbox payouts still allow a Zwicky draw between them. Ice positions and different remotes remain distinct, even when both copies are rezzed.

## Positions played

| Position | Outcome checked |
| --- | --- |
| Longevity Serum and Precision Design | With empty Archives, go straight to Longevity Serum. Trash Seamless Launch and Hedge Fund from HQ, shuffle one into R&D and recover the other. The Runner sees the resolving ability without seeing the private picks. |
| Nico Campaign and Bladderwort | At 3 credits, resolving Bladderwort first deals damage. At 4 credits, both payouts can resolve without an order menu. |
| Three successive Corp turns | Put CSR and Bladderwort before the payouts. Repeat with a different draw choice. Review a replacement asset and Nico’s last payout. Stop the queue, take Nico first and check that Bladderwort deals no damage. |
| Hoshiko, Rezeki and The Class Act | Order Hoshiko first. Stop from the nested card picker, put Cleaver on the bottom, then gain Rezeki’s credit. |
| Sixteen remotes | Resolve Bladderwort at 3 credits. Take a single Nico payout from Server 6. Collect 15 credits from seven other payouts. Choose the Clearinghouse with 3 advancements, inspect pending cards, then trash it. Resolve Nico’s final installment and accept two of three optional CSR draws. Finish with 25 credits, three cards in HQ and one in the grip. |
| The Nihilist and Fermenter | One counter is short of the cost. Fermenter adds the second automatically. Spend both, then let the Corp decide whether to stop the draw. |
| Joy Ride, Zenit Chip and The Class Act | The order sets the size of the first draw. Put Unity on the bottom, keep Cleaver and finish both draws. Neither the offer nor the hidden copies leak to the Corp. |
| Shred, Lucky Charm and two Palisades | Spend the Charm first and the second ice stops the run. Try Shred first, have the Corp decline to trash from HQ and keep the Charm for the inner barrier. |
| Urtica Cipher, AirbladeX and Prāna Condenser | With 2 advancements, 4 net damage is incoming. Prevention switches seats, lowers the remaining amount and updates flatline risk. Checked both partial and full prevention. |
| ZATO City Grid, Palisade, AirbladeX and Lucky Charm | Interrupting ZATO leaves the ice and its ordinary subroutine intact. Prevent the subsequent stop and jack out. |
| Trebuchet, Buffer Drive and two Flip Switches | Trash Buffer Drive, choose which Switch to pay with, reduce the base to zero and tie the trace. The Corp still gets to bid. |

Additional walkthroughs covered paying to avoid Measured Response, losing clicks instead of taking core damage with Mr. Hendrik, and saving selected programs from Game Over. Engine tests cover the alternative orders, nested transactions, moving upgrades out of a remote, exhausting R&D, and Threat 4 abilities on Jaguarundi and Starlit Knight.

Under [NSG Comprehensive Rules 9.9.4–5](https://rules.nullsignal.games/), preventing the first imminent stop still uses up Shred's opportunity. Interrupts that no longer apply cannot charge the Corp or consume another tool. The reminder on the run reflects that first stop. Zero damage means no hit or damage reaction.

## Repeat the walkthroughs

From `game/` in an isolated checkout, follow the [Chromium setup](CHECKS.md#responsive-ui-checks). The first three scripts use the [native driver](rust/rules/driver.mjs), which builds the Rust server test binary offline. The guided lessons use the [test server](tests/server/testServer.ts) with a disposable PostgreSQL schema.

```sh
npm run build
cargo build --locked --release --manifest-path rust/Cargo.toml -p trace7-server --bin trace7-server
node --experimental-strip-types tests/audit/orderSequences.mjs
node --experimental-strip-types tests/audit/reactionSequences.mjs
node --experimental-strip-types tests/audit/preventionSequences.mjs
env -u DATABASE_URL -u TEST_DATABASE_URL ./postgres run node --experimental-strip-types tests/audit/lessonSequences.mjs
```

The last script follows highlighted board controls through all nine guided lessons. It stops when each objective is met or independent play starts. Set `SHOTS` to an output directory to review the initial three lessons step by step.
