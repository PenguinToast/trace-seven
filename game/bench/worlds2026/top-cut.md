# The value of an occupied remote at Worlds 2026

A single card behind ice can be worth an advancement on every Flood the Market and another choice of two credits or two cards on every Fully Operational. It can do that without ever being rezzed. This gives both players a reason to count servers, including ones whose contents seem unimportant.

## Four games, both sides of the table

These are selected sequences from Null Signal Games’ edited broadcasts. The board and broadcast commentary establish the plays. The [bracket](https://tournaments.nullsignal.games/tournaments/5132/bracket) and [registrations](cut.json) identify the lists. Explanations of what the players could be playing around are inferences unless attributed to a player.

* [Round 6, 1:30–3:30](https://www.youtube.com/watch?v=R1Jd7gyei5w&t=90s). [Crunchums](https://tournaments.nullsignal.games/tournaments/5132/players/60436/view_decks) sees Humanoid Resources in HQ but can't pay to trash it. After [Janktivist](https://tournaments.nullsignal.games/tournaments/5132/players/60331/view_decks) installs, Pinhole Threading reaches the remote from a central and removes Humanoid. Mystic Maemi can pay for the event and Fencer Fueno for the trash. The HQ sighting is evidence, never proof of which card was installed. [Later](https://www.youtube.com/watch?v=R1Jd7gyei5w&t=1350s), a direct check finds the winning Méliès. Pinhole couldn't have stolen it.
* [Round 7, 4:00–5:00](https://www.youtube.com/watch?v=S-PhIB5-x3E&t=240s). [Whiteblade111](https://tournaments.nullsignal.games/tournaments/5132/players/60459/view_decks) finds Cupellation with Muse and plays Pinhole. The commentators identify Wage Workers as the target. Hosting it costs one instead of four and can set up two additional HQ accesses. The list has one Cupellation, three Muse and two Deep Dive. A run through a central still counts as a success for Deep Dive even when it replaces the breach. [At 13:15–15:53](https://www.youtube.com/watch?v=S-PhIB5-x3E&t=795s), Crunchums scores two Méliès in one turn, returns Flood with Precision Design and reinstalls assets with The Powers That Be. Synchrocyclotron discounts only the first double. Each Méliès refunds a click.
* [Grand finals, first game, 18:00–19:36](https://www.youtube.com/watch?v=foftCRJJDT8&t=1080s). Against [AugustusCaesar](https://tournaments.nullsignal.games/tournaments/5132/players/60410/view_decks), Crunchums rebuilds after losing Humanoid. Three installs earn a click from Wage Workers. Fully Operational now resolves six choices. Building first pays for the turn that follows.
* [Grand finals, second game, 45:00–46:00](https://www.youtube.com/watch?v=foftCRJJDT8&t=2700s). With the seats reversed, Crunchums pressures Spin Doctor, then uses Pinhole to take out Cohort Guidance Program. Augustus has three Cohorts and three Regenesis. Cohort can put an agenda in Archives on an earlier turn or turn a different card faceup for an advancement. Removing it disrupts both preparations. Two Measured Responses in the list also make the grip and credits left after a successful run matter.

Janktivist and Crunchums registered the same 44 cards. Only six are agendas, all worth three points, and half cost a click to steal. The list has three Fully Operational, two Flood, two Humanoid and three Drafter. [Crunchums’s deck notes](https://netrunnerdb.com/en/decklist/99046) explain the tradeoff. Forcing a rez spends combo money and checking the server can find a staged agenda. But Drafter can return Fully Operational or reinstall Humanoid. Crunchums also notes that Janktivist won their earlier meetings. The round-six result alone doesn't establish that picking off assets wins the matchup.

## Decisions in Trace Seven

* [The Corp](../../ai/corp/strategy.ts) counts an affordable third-install refund before collecting income. Even an extra copy of a unique asset can occupy an empty defended remote facedown. When funded but missing a scoring piece, the Corp allows extra draws from Fully Operational. It prefers a click-refunding first agenda and checks whether recovering an operation can score another one immediately. The calculation includes the full click cost of the second double and the free operation after Humanoid’s installs.
* [The Runner](../../ai/runner/denial.ts) gives extra weight to emptying a defended remote while an opposing payoff remains possible. One card removed from a root containing two does not empty it. A dangerous Drafter can cancel the extra incentive to run directly.
* [Pinhole](../../ai/runner/pinhole.ts) compares routes and removable targets separately. It can enter through empty HQ or a previously breached server. It budgets for the event, ice and removal, including companion credits and hosting on Cupellation. It checks again at the actual choice. Known agendas give no reward. For a blind check against the remote plan, it weights affordable assets and upgrades by remaining copies and discounts the chance of an agenda.

These are decision rules for fixed Hard Skirmish. They use the registered counts, seat view and remembered observations. No player name, hidden card location, video or fitted model enters the decision. A shared correction to the Flood cost estimate also excludes a suppressed Synchrocyclotron or one the agenda would overwrite.

The [scoring](../../tests/ai/remotePayoffs.test.ts), [direct run](../../tests/ai/remoteDenial.test.ts) and [Pinhole](../../tests/ai/pinhole.test.ts) tests vary costs, breakers, Archives and hidden titles. They exercise legal menus in constructed positions. They don't reconstruct unseen hands or the tournament shuffle.

## Paired games

Compare each revised seat with Hard at `9f650f69`, keeping its opponent fixed on that version. Each pair starts with the same lists, shuffle and policy sampling seed. Later draws can diverge. The top cut has 14 distinct Corp and 15 Runner lists, with 30 fresh deals per pairing. The two combo lists are Crunchums’s and Peter M’s Precision Design. The other published Swiss lists get one deal per pairing.

| Field | Seat changed | Deals | Previous wins | Revised wins | Gained / lost | Change in percentage points (paired 95% interval) |
|---|---|---:|---:|---:|---:|---:|
| All cut | Corp | 6,300 | 3,315 | 3,388 | 135 / 62 | +1.16 (+0.72 to +1.59) |
| All cut | Runner | 6,300 | 2,985 | 3,043 | 209 / 151 | +0.92 (+0.33 to +1.51) |
| Combo subset | Corp | 900 | 505 | 578 | 135 / 62 | +8.11 (+5.10 to +11.12) |
| Combo subset | Runner | 900 | 395 | 440 | 148 / 103 | +5.00 (+1.56 to +8.44) |
| Swiss | Corp | 3,074 | 1,609 | 1,627 | 27 / 9 | +0.59 (+0.20 to +0.97) |
| Swiss | Runner | 3,074 | 1,465 | 1,490 | 67 / 42 | +0.81 (+0.15 to +1.48) |

In the 900 combo deals the Corp scored at least twice in one turn in **60 games before and 140 after**. R&D exhaustion losses fell from 45 to 27. Meanwhile, against the old Corp, the revised Runner won 20 more games by points and 25 more by exhausting R&D. Outside the two lists the Corp took exactly the same actions, and the Runner gained 13 wins in 5,400 deals (+0.24 points, interval −0.14 to +0.62).

**Both policies improved against the revised opponent too.** On the same 900 deals, changing the Runner against the new Corp took Runner wins from 322 to 358. Changing the Corp against the new Runner took Corp wins from 460 to 542. The Corp gained more, so playing both new pilots gives a larger Corp share than playing both old pilots.

**Pinhole's separate contribution is uncertain.** We repeated the combo matchups against the old Corp, disabling only the new Pinhole route, funding and target choices. With those choices enabled, use rose from 1 to 447 of 900 cut games and the Runner chose to trash or host 640 cards through Pinhole. Wins rose from 428 to 440 (+1.33 points, interval −1.28 to +3.95). Against the three Swiss combo lists (`nrdb98872`, `nrdb98939`, `nrdb99116`), wins fell from 97 to 91 of 174 (−3.45 points, interval −9.19 to +2.29). The change makes the tactic available. Neither sample settles how often to spend the event.

### Two simulated turns worth replaying

* `finals-review-holdout/nrdb99046/nrdb98898/4`, Corp turn 15. Both versions start at zero points with 21 credits. Both score a Méliès and recover Flood. The Powers That Be offers an install. The previous Corp chooses Send a Message, stops at six, and later exhausts R&D. Choosing a second Méliès gives the new Corp another click. With Nanomanagement and Wage Workers it can play Flood a third time and score Send a Message for nine.
* `finals-review-holdout/nrdb99046/worlds26-02-runner/12`, Corp turn 8. At six points with ten credits, two clicks and Flood in hand, the old Corp takes more money from Fully Operational and eventually loses by points. The new Corp draws two, finds Send a Message and wins that turn. It knows what is missing from HQ, never the order of the next two cards.

### Reproduce

From `game/`, use the earlier policy with the current engine. The first pilot in a pair controls the Corp. The optional Corp review reports the maximum number of score actions in one turn as `review.mostScoresInTurn`. For both combo decks we also checked that count against actual additions to the Corp score area in every game.

```sh
work=$(mktemp -d)
git -C .. archive 9f650f69 game ':!game/public' | tar -xf - -C "$work"
export BASELINE="$work/game/ai.ts" WORLDS_2026=1 CORP_REVIEW=1
unset AI_SALT
SPLIT=train ./with-bun bun league.ts evaluate finals-review-holdout 30 \
  baseline,baseline new,baseline baseline,new > "$work/cut.jsonl"
SPLIT=train CORP=nrdb99046,worlds26-11-corp ./with-bun bun league.ts evaluate finals-review-holdout 30 \
  new,new > "$work/both.jsonl"
SPLIT=test ./with-bun bun league.ts evaluate finals-review-swiss 1 \
  baseline,baseline new,baseline baseline,new > "$work/swiss.jsonl"
SPLIT=train CORP=nrdb99046 RUNNER=nrdb98898 SHARDS=5 SHARD=4 \
  TRACE=finals-review-holdout/nrdb99046/nrdb98898/4 \
  ./with-bun bun league.ts evaluate finals-review-holdout 5 baseline,baseline new,baseline
```

The intervals use the standard error of paired win differences over deals. The field includes similar decks, and earlier work used these lists. These results measure play against the other bot on fresh seeds. They don't estimate a win rate against people. The pilots still use short searches. In particular, the Runner prices a possible Drafter using the initial budget at each layer and can overestimate what remains. Its blind Pinhole estimate doesn't track the chance that a particular card seen in HQ subsequently moved into a particular remote.
