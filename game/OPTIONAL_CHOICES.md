# Optional choices in Hard self-play

December 7, 2026 · [Matched results and reproduction](CHECKS-archive.md#optional-choices--december-7-2026)

These comparisons describe the policies and fixed deals tested on December 7. For current behavior and evaluation commands, see [AI.md](AI.md).

## Repeated encounters during a breach

In `contest-sequel-mix/spar-hb/spar-criminal-steelskin_scarring/0`, Ganked! started an encounter with Ansel 1.0. Ansel reinstalled Ganked! in the breached server. The Runner kept opting into the new root card even after Ansel prevented stealing and trashing for the rest of the run. With no installed Runner cards left to trash, the same decisions repeated until the evaluator stopped at 4,000 steps.

The [install prompt](engine/install.ts) now uses the same access-limit signal as an exhausted multiaccess offer once a public effect prevents stealing and trashing. The Runner can decline without knowing the installed card’s identity. Rotary also skips paying a tag for an extra access under the lock. Ordinary access choices and the options offered to human players stay available. The original game finished in 373 decisions with the prompt change alone.

## Central defense and Moon Pool

[Matched results](CHECKS-archive.md#central-defense-and-moon-pool--december-7-2026) · [Scoring policy](ai/corp/tempo.ts) · [Recycling choices](ai/corp/recyclePlan.ts)

We replayed the previous draw comparison (`33b9b024` → `c98a3f16`). Of 240 new losses through R&D, 120 were previously wins. Of 201 avoided R&D losses, 121 became wins. The rest changed where a loss ended. Only 34 of those 120 lost wins involved scoring on the last Corp turn. R&D already had ice in 115 and at least two layers in 82. In 25 the last run used Eru Ayase-Pessoa, which reaches R&D through Archives.

In 57 of the 120 we could force one last-turn ice install on R&D or a credit that raised its estimated cost to break. We changed the first such decision and let both pilots finish. It saved 15 games, including five of 19 with a score that turn and just one of 12 against the Eru route. These deals were selected for losses, so the experiment measures possible rescues and says nothing about wins that blanket defense would give up.

Of the 187 games where the first changed filter kept Moon Pool, ten turned wins into losses despite scoring more agendas. Nine had been flatlines. All ten ran at least five rounds longer. Five ended on remotes, two in HQ, one on R&D and two by exhaustion. Reversing just that first filter recovered eight, seven by flatline. In the larger set of 26 trades between Phật Gioan Baotixita and Moon Pool, keeping Phật instead gained six games and lost three.

* In `optional-audit/nrdb92328/adv-anarch/2`, the Corp had 20 credits on turn seven. Keeping Moon Pool scored False Lead immediately but the Runner later won on a remote. Keeping Phật instead led to a three-damage flatline.
* In `optional-audit/nrdb92328/spar-shaper/1`, scoring False Lead with Moon Pool helped produce a flatline. Forcing Phật instead lost on R&D. This is why the filter still looks for a usable scoring line.

## R&D filtering, ordering and draws

[Matched results and reproduction](CHECKS-archive.md#rd-decisions--december-7-2026) · [Decision policy](ai/corp/research.ts)

The biggest miss was a card the Corp could already see. On the first 9,918 deals, AU Co. kept two agendas 724 times in 5,933 filters. All 58 agenda discards came from all-agenda menus. The old ranking protected every agenda even when the other choice enabled a score and Archives was covered.

* On turn two of `optional-mix/bench-kakurenbo-nrdb92328/docklands/0`, AU Co. had four credits and saw False Lead, Moon Pool and Semak-samun. It trashed Moon Pool, took two basic draws and played Oppo Research. Keeping Moon Pool let the new Corp install and score False Lead that turn. The loss became a win.
* Across 411 deals where the first changed filter saved a card that the Corp played that turn, it gained 84 games and lost 67. In the 187 deals where it saved Moon Pool at the first difference, it scored 65 more agendas over the games but traded 31 wins for 32 losses. The extra scoring came with eight fewer flatlines. A faster score alone is a poor proxy for winning.
* In 218 deals where the first change sent an agenda to Archives instead of a non-agenda, the Corp gained 42 wins and lost 31. It lost 12 fewer games through HQ and 11 more through Archives. A rescue can get spent or lost later. The final policy checks active capacity, existing commitments and ice before making that trade, with an exception for a known immediate win.

Federal Fundraising exposed the cost of filtering for HQ alone. In the first revision an agenda would be on top immediately after the planned draws on 1,725 of 4,724 offers, up from 676 of 4,869. The final policy left one on top on 561 of 4,879 offers. This counts the known order after one or two draws, before later installs, shuffles or draws. It measures exposure at that point, not a successful access. In the 599 deals where ordering or drawing with Federal was the first observed change, the Corp gained 69 games and lost 58. R&D still accounted for 15 additional losses in that subset.

Kingmaking took three cards on 425 of 427 offers, including 189 of 190 with a one-pointer in HQ. With the new policy it took three on 23 of 188 offers with a one-pointer already held. It still digs past a full hand when the missing point could win the game. The Corp gained 20 games and lost 14 when Kingmaking was the first observed change.

These groups use the first differing recorded R&D or draw decision on a matched deal. Later play can diverge, groups can overlap and the number of prompts reached changes. The offline audit could inspect the resulting top card. The live pilot gets only legal menus, its own card counts, public state and the registered lists. It cannot see the unseen order or the Runner’s grip.

## Corp payments after the first audit

[Matched results and reproduction](CHECKS-archive.md#paid-traps-and-extra-tags--december-7-2026)

The most frequent paid prompts hid two different choices. In the original 9,918 games, 603 of 604 threat bonus payments were Oppo Research. The other was Active Policing. The 1,002 asset payments were Byte, Cerebral Overwriter and Behold! Sixteen more offers came from two upgrades.

### What if the Corp had kept the credits?

Each replay used the original pilots. In the second run, the evaluator changed the **first** payment among those six cards to no, then let both pilots play normally. Each deal appears once. The 1,383 games below include only games reaching an offer. Later decisions, draws and prompts can change.

| First offer | Games | Corp wins paying | Corp wins declining | Flatlines paying / declining |
| --- | ---: | ---: | ---: | ---: |
| Oppo Research | 504 | 308 | 307 | 66 / 48 |
| Byte | 421 | 197 | 155 | 114 / 63 |
| Cerebral Overwriter | 414 | 199 | 180 | 57 / 32 |
| Behold! | 36 | 22 | 25 | 1 / 2 |
| Mr. Hendrik | 6 | 4 | 3 | 1 / 0 |
| Angelique Garza Correa | 2 | 1 | 1 | 0 / 0 |

Paying for Oppo won 57 games that declining lost. Declining won 56 that paying lost. In 247 of the 504 pairs, both lines reached the next Corp action phase with at least one tag. A fixed damage operation often needed no additional tags. The extra tags could still matter for a per-tag hit, a cheaper score or a turn spent clearing.

- In `optional-audit/adv-weyland/spar-criminal-steelskin_scarring/1`, the Corp had five credits and the Runner had two tags and no credits. The Runner took the same four actions either way and removed one tag. Buying the bonus left the Corp playing Trust Operation and taking two basic credits. Keeping the five let it use Spin Doctor and install Tree Line after Trust Operation. The revised Corp saved the money and won.
- In `optional-audit/nrdb92328/spar-criminal/0`, Kikai had 13 credits and no damage operation in HQ. Passing let the Runner use Telework Contract and clear both tags. Paying left four tags and eight Corp credits. The next draw supplied Mindscaping, which hit a two-card grip for three. The pilot could count remaining copies but could not know that draw.

### What changed across the original 9,918 deals?

| Offer | Previously paid | Now paid | Now declined |
| --- | ---: | ---: | ---: |
| Oppo Research | 603 | 351 | 252 |
| Behold! | 44 | 26 | 21 |
| Byte | 437 | 431 | 8 |
| Cerebral Overwriter | 521 | 509 | 13 |
| Mr. Hendrik | 14 | 14 | 0 |
| Angelique Garza Correa | 2 | 2 | 0 |
| Nonequivalent Exchange, shared income | 83 | 78 | 5 |

The new paths reach different numbers of prompts. Corp generic yes decisions fell from 21,519 of 32,154 to 19,727 of 32,041. Of those remaining, 5,933 were AU Co. spending power to filter R&D and 5,601 were Federal Fundraising offering to arrange R&D. The filter already checks deck size and HQ room. Federal Fundraising asks separately about drawing. One generic credit payment remained, Active Policing. This audit does not cover cards absent from the sample or decisions made by selecting a target or mode.

## Original two-seat audit

The old pilots chose the generic affirmative score in 74,596 of 89,744 yes/no decisions. The new pilots used it in 64,968 of 90,750 decisions. The paths diverge after a changed move, so the number of prompts changes too. Each comparison uses the same deals on both sides.

| Sample | Deals | Runner generic yes before → after | Corp generic yes before → after |
| --- | ---: | ---: | ---: |
| Original lists | 3,306 | 17,933 → 14,925 | 6,904 → 6,940 |
| Both lists changed | 6,612 | 35,188 → 28,524 | 14,571 → 14,579 |

## What mattered

- Carpe Diem pays out before the run decision. On changed lists the Runner took 1,552 runs and skipped 527. When that was the first changed answer, 48 losses became wins and 22 wins became losses.
- Rotary asked for a tag 551 times in the original baseline, including 149 times with no clicks left. The revised Runner accepted 345 of 610 offers on the original lists. With both lists changed it accepted 491 of 941. The decision accounts for whether another card is reachable, the cost of clearing, the Runner’s tag strategy and the Corp’s known payoffs.
- The Runner let Mystic Maemi go 49 times on changed lists. When that upkeep was the first changed answer the Runner gained 11 games and lost two. Paying a random grip card can put a surviving hand in damage range.
- Lightning Laboratory spent its counter without a rez target and could derez its own active ice. With changed lists it now accepted 33 offers and declined 174. Only seven outcomes flipped when it was the first difference. The Corp gained four games and lost three.
- Bypass results varied. When Curupira was the first difference on changed lists the Runner gained eight games and lost three. Afterimage lost four without a gain. A normal break quote can miss the value of passing ice before it fires an encounter ability. The sample is too small to conclude that every bypass card improved.

First differences identify where the lines separated. Later choices and random draws can also change the result. These are offline Hard games, with neither a human opponent nor a representative tournament field.

## Generic acceptances before the Corp payment changes

The tables cover every observed combination of deciding seat and prompt template that still selected the fallback in the two revised samples. The counts include prompts that passed a prior veto, such as optional Corp draws and Clearinghouse. A generic yes flags a decision for review. Free income and an extra access are often desirable. The follow-up above covers the paid traps and extra tags. Installing a fetched card, losing clicks and paying run tolls remain candidates for review.

These keys are the engine’s English message templates. Numbered slots stand for amounts, titles or other variable text. Grouping by template can combine several cards. The displayed focus may be the target. No policy reads this text. Cards absent from these games and choices made with a mode, target or pass instead of a boolean are outside this count.

### Runner

| Prompt | Original lists | Both lists changed |
| --- | ---: | ---: |
| Use Zahya to gain {0}? Once per turn. | 4,899 | 10,243 |
| Access 1 additional card this breach? | 2,240 | 4,196 |
| Draw 1 card and sabotage 2? | 2,076 | 3,590 |
| Add a virus counter to Conduit? Each counter adds 1 access when you use Conduit to run R&D. | 1,472 | 2,375 |
| Install {0} now? | 1,409 | 2,432 |
| Reveal {0} and add it to your grip? | 821 | 1,665 |
| Place 1 virus on {0}? | 443 | 583 |
| Draw 2 cards for trashing Steelskin Scarring? | 298 | 516 |
| Spend 1 click and 2 credits to avoid 1 core damage? | 246 | 473 |
| Host the top stack card on Bling? | 227 | 453 |
| Remove {0} power counter to draw {1}? | 196 | 315 |
| Gain 2₡ for trashing Strike Fund? | 188 | 294 |
| Pay {0} for an extra access? | 142 | 161 |
| Privately look at the top 2 cards of your stack? | 0 | 246 |
| Pay {0} to run {1}? | 51 | 154 |
| Spend 1 power counter to sabotage 1? | 58 | 134 |
| Access an additional R&D card? | 58 | 98 |
| Remove Capybara from the game to derez {0}? | 49 | 67 |
| Search your stack for a {0} resource before revealing from your grip? | 0 | 114 |
| Prevent 4 meat damage? You have {0} in grip. | 26 | 58 |
| Host a random HQ card faceup on Détente? | 0 | 56 |
| Charge {0}? | 14 | 40 |
| Spend 2 virus counters to draw 2? The Corp can stop the draw by trashing the top card of R&D. | 0 | 47 |
| Host {0} instead of accessing it? | 0 | 34 |
| Composite prompt (joined messages) | 0 | 29 |
| Install {0}? | 0 | 28 |
| Prevent the encounter ability on {0}? {1} | 9 | 18 |
| Draw {0} card? | 0 | 19 |
| Gain 1 click from Pichação? | 3 | 15 |
| Shuffle Direct Access into the stack? | 0 | 18 |
| Pay 1 and trash Cupellation to access 2 more cards? | 0 | 13 |
| Lose all remaining clicks to prevent 1 core damage? | 0 | 12 |
| Spend 2 power counters to sabotage 3? | 0 | 6 |
| Spend a click to deny the Corp an extra click? | 0 | 6 |
| Trash to name an agenda? | 0 | 6 |
| Gain 2 credits? | 0 | 5 |
| Score Jeitinho as an assassination agenda? | 0 | 2 |
| Trash Amelia Earhart to drain 10 credits? | 0 | 2 |
| Spend {0} power counter to reorder the top {1} cards instead of breaching R&D? | 0 | 1 |

### Corp

| Prompt | Original lists | Both lists changed |
| --- | ---: | ---: |
| Spend 2 power to look at the top 3 cards of R&D? | 2,099 | 3,822 |
| Look at and arrange the top 3 of R&D? | 2,071 | 3,591 |
| Draw a card? | 540 | 1,142 |
| Reveal for 2 credits? | 502 | 884 |
| Draw {0} before your mandatory draw? | 442 | 779 |
| Pay {0} to trigger {1}? | 321 | 681 |
| Install {0} faceup? | 240 | 491 |
| Draw {0} cards? | 161 | 507 |
| Draw {0} card? | 155 | 506 |
| Pay {0} credits to {1}? | 226 | 378 |
| Reveal Stoke the Embers? | 120 | 157 |
| Do 1 core damage? | 36 | 219 |
| Purge virus counters? | 0 | 157 |
| Make Tributary the first ice the Runner approaches on {0}? | 0 | 155 |
| Put {0} on the bottom of R&D? | 0 | 105 |
| Gain 2 credits? | 0 | 100 |
| Prevent {0} to gain {1}₡ and add {2} power counter? | 0 | 97 |
| Trash Gaslight to search for an operation? | 0 | 90 |
| Add Descent to HQ? | 0 | 89 |
| Search R&D for a non-agenda? | 24 | 63 |
| Give both players {0} credits? | 0 | 83 |
| Trash to do {0} net damage? | 0 | 73 |
| Reveal the grip and trash {0} card? | 0 | 65 |
| Search R&D for ice? | 0 | 54 |
| Recover a card? | 0 | 50 |
| Trash the top card of R&D to stop the Runner drawing 2? | 0 | 47 |
| Give the Runner 2 credits to limit them to breaking 1 printed subroutine per encounter this run? | 0 | 37 |
| Trash to gain {0} and drain {1}? | 0 | 26 |
| Trash Mitra Aman for 3 credits and a possible swap? | 0 | 19 |
| Remove an advancement to gain 4 and draw 1? | 0 | 17 |
| Rez {0} for free? | 0 | 15 |
| Pay 2₡ to do 1 core damage? {0} | 0 | 14 |
| Search R&D to install and rez a card? | 0 | 13 |
| Send the Runner back outside this server? They can jack out or approach again. | 0 | 8 |
| Trash Clearinghouse to do {0} meat damage? | 0 | 8 |
| {0} ({1} skips repeats during this break.) | 2 | 5 |
| Search R&D for ice to install and rez? | 0 | 6 |
| Remove 1 tag to place 1 advancement counter on {0}? | 0 | 4 |
| Spend 1 agenda counter to {0}? | 0 | 4 |
| Host 1 bad publicity, gain 3 and draw 1? | 0 | 3 |
| Purge virus counters? Mavirus does 1 net damage either way. | 0 | 3 |
| Trash {0} to resolve #{1} now? | 0 | 3 |
| Do {0} meat damage? | 1 | 1 |
| Pay 2₡ to do 2 meat damage? | 0 | 2 |
| Remove 1 bad publicity? | 0 | 2 |
| Remove an advancement to do 1 meat damage? | 0 | 1 |
| Score {0}? | 0 | 1 |
| The root is empty. Shred costs you no HQ cards. Let the run end? | 0 | 1 |
| Threat 3 · {0}? | 0 | 1 |
