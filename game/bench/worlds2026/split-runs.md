# Can the Runner win across two servers?

An agenda in a remote can give the Runner a certain steal and leave a smaller HQ to sample. Even when neither server holds enough points to win alone, the Runner may have time and money to visit both. The reverse can also be true. If making the Runner contest one server uses up the turn, the Corp can threaten a score while leaving another server open.

## How people played

The [December 9 Hard Skirmish sample](steal-risks.md) predates these changes. People won 40 of 56 games against the Corp and 30 of 46 against the Runner. Human concessions count as AI wins. These 102 games came from just 24 people.

* On 148 of 680 Runner turns, people ran more than one type of server. On 120 they succeeded on more than one. Counting all remotes as one type understates how often the Runner changed targets.
* On 57 turns they tried both HQ and R&D. They reached both on 48 and stole from both on five. Of the 40 winning turns, 12 had successful runs on multiple server types and two had steals from multiple types.
* Across all turns, 407 of 454 HQ and R&D runs succeeded. On 127 of those runs the Runner stole at least one agenda. This is a measure of the runs people chose to make. It excludes runs the ice deterred.
* On 405 turns the Corp finished with an agenda in HQ, no installed agenda and no score that turn. On 183 of those it had at least ten credits. Some waits were warranted. A better measure of pressure would distinguish a threat that forces a costly response from a remote the Runner can ignore or take cheaply.

At the final Corp action menu with clicks remaining, considering two servers raised the estimated risk of a winning steal in 11 of 56 games. In one of the two HQ and R&D finishes it rose from 13% to 36%. In the other, repeated HQ runs alone still looked more dangerous. These are estimates of what an opponent could do, without a model of which route a person would choose.

## The five reversals

The [previous comparison](central-losses.md) replaced the human with a fixed Hard Runner at the first differing Corp decision. Five continuations that the earlier Corp won became losses. Only one ended in steals from two servers. Returning to the same 14 positions, the Corp won 8 with the earlier policy, 5 with the central-server changes and 8 with this revision. It kept the two wins gained last time.

The last two columns count wins out of 32 variations per position, in order from the earlier Corp (`bd6ac90f`) to the previous Corp (`9542ca7b`) to this revision.

| Decision | Revised result on original deal | Keep R&D order | Shuffle R&D |
| --- | --- | ---: | ---: |
| Let Them Dream at 2–0 | Win | 6 → 12 → 24 | 12 → 13 → 14 |
| Let Them Dream at 6–6 | Loss | 12 → 3 → 9 | 0 → 0 → 10 |
| LEO and the second run | Win | 30 → 0 → 30 | 19 → 18 → 23 |
| Arruaceiras Crew and Karunā | Win | 5 → 0 → 5 | 8 → 5 → 10 |
| Sprint on turn one | Loss | 29 → 29 → 29 | 29 → 29 → 27 |

* At 2–0 the Corp searched R&D and buried a card there while leaving Send a Message exposed in HQ. The revised Corp puts the three points in HQ on the bottom when it cannot score them soon. Much of the gain depends on the initial order.
* At 6–6 the earlier Corp found Hybrid Release on its next draw. The previous Corp searched R&D, buried Longevity Serum and shuffled away that draw. The revised Corp fetches Hybrid Release and installs it behind ice the same turn. The Runner still finds Longevity Serum on R&D in the original continuation.
* LEO buried a spare agenda, then waited until turn 13 to try scoring. Simulchip could refresh Propeller to pass Brân once. Sacrificing a different bioroid to stop that run leaves Brân in the way on the retry. The revised Corp scores Méliès City Luxury Line on turn 10 and wins on turn 16.
* With four agendas in HQ, the Corp installed Karunā while the Runner was tagged. Leech and Arruaceiras Crew could remove the ice for good. Charging the removal just once makes trashing the Crew preferable. The previous line lost to steals from Archives and R&D on turn 20. The revised line wins by flatline, though the Corp still loses most variations.
* Sprint kept Off the Books over a spare Sprint. The Corp scored on turn three but the Runner found eight points in open R&D by then. Another shuffle changed which cards were exposed. There was little evidence to reverse the decision to keep the scoring target.

We restored the Corp's observations and started the substitute Runner (`bd6ac90f`) with empty memory. For variation i from 1 to 32, advance the engine random index by 10,000 × i and use policy salt `reversal-i`. In the second set also shuffle the remaining R&D with that stream before continuing. None of the five positions had a remembered top card. These tests vary luck from five selected positions. They cannot estimate how often a new policy reaches those positions or wins against people.

## How the Corp chooses

The [forecast](../../ai/corp/splitRuns.ts) compares both orders of each pair of servers with the existing full-turn attacks on HQ and R&D. It combines the distributions of stealable points, sharing clicks, money, break discounts, access counters and rez money. Repeated HQ breaches can find the same card again. R&D normally exposes the same top card, but Conduit can widen the breach. Baker can approach a central through Archives once.

Before installing, the Corp moves the specific copy to the remote in a hypothetical board, removes it from HQ and budgets for advancement. It compares the best winning attack before and after the move. An immediate winning score takes priority. With time left in the game, it can reject a one-turn exposure that raises the estimated risk by 20 percentage points. It can also spend two clicks defending a remote and installing the last winning agenda from HQ. With a full, flooded hand, enough money and a spare click to use the draw, it can look for a defense or a scoring tool.

A broader attempt to open remotes sooner produced 24 more early scores in 1,188 development deals but recovered 19 wins and lost 20. We kept the more selective rule. On the recorded human branches the full revision changes 17 of 5,129 Corp menus in nine games. Later menus in one game can repeat the same opportunity.

Disabling just the two-server estimate changes four menus on those branches. For example, with the Runner on four points, the Corp could install Kingmaking or Let Them Dream. Both score two. A stolen Kingmaking leaves the Runner needing only one point, with two winning targets among five cards left in HQ. A stolen Dream leaves only Kingmaking worth enough on one access. The forecast prefers Dream and estimates 54% risk after the install versus 78% for Kingmaking. This is a relative choice between two dangerous plays.

## Fresh matched deals

The reference Corp and fixed Hard Runner are from `9542ca7b`. We used the [same pair selection and sampling rules](central-losses.md#fresh-matched-deals) with new seeds `split-replays/i/j` and `split-public/i/j`. Each row compares the same deals before and after the full revision. Split finishes are point losses where the Runner chose to steal on two or more different servers during the winning turn. They overlap the columns for the location of the last steal.

| Deals | Corp wins | HQ losses | R&D losses | Remote losses | Split finishes | First score by turn 5 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1,584 on replay pairings | 876 → 888 | 230 → 243 | 340 → 323 | 101 → 90 | 47 → 48 | 913 → 917 |
| 5,045 on presets and Worlds lists | 2,572 → 2,592 | 895 → 889 | 1,067 → 1,048 | 343 → 337 | 203 → 204 | 2,329 → 2,334 |
| 6,629 combined | 3,448 → 3,480 | 1,125 → 1,132 | 1,407 → 1,371 | 444 → 427 | 250 → 252 | 3,242 → 3,251 |

Both pilots took the same actions for over 4,000 decisions on `split-public/1/951`, reaching another theft of Oracle Thinktank on turn 163. We excluded this unfinished pair. We checked the remaining seed sets and found no duplicates or other omissions.

The Corp recovered 178 wins and lost 146. The gain from 52.01% to 52.50% has an approximate paired 95% interval of −0.05 to +1.01 percentage points. The Corp won 17 more games on points and 15 more by flatline. Archives losses fell by three. **Exhaustion losses rose from 104 to 121.** Early scoring barely changed.

On the same 1,584 replay-pairing deals we also switched off just the split estimate. Switching it back on changed decisions in 136 games, recovering 25 wins and losing 21. Remote losses fell by 11, HQ losses rose by 11 and split finishes rose from 45 to 48. The paired interval for the win-rate difference is −0.59 to +1.09 percentage points. The tests demonstrate choices the Corp can now reason about. Neither comparison establishes fewer split losses or a win-rate gain against people.

## Remaining strategy gaps

The Corp uses both starting lists and its own observations. Only the evaluator can restore the hidden board. The two-server calculation uses the visible rig and approximates costs. It doesn't plan a third target, combine unseen events or change its route in response to the first steal. Paid steals on each server are conservatively limited to one prize. The single-central forecast can consider one additional card from the opposing list. The estimate for the most dangerous plan is uncalibrated.

The next comparison should price **two consecutive scoring attempts against waiting**. Track how much a contest actually costs the Runner, what it leaves them able to attack, and whether the Corp can fund another score before R&D runs out. Against people who enter most centrals they try, buying an extra turn is valuable only if the Corp can use it.
