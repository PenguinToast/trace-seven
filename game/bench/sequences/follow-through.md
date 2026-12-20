# Do planned runs reach the intended server?

The longer search reached its intended server in **17 of 19** turns, up from 11. It produced two extra steals there but gave up two steals elsewhere. It changed three game results, winning two and losing one. **Getting through the ice was a clearer gain than winning the game.**

Each cell shows One → Full. The two arms chose different actions in all 19 cases. Each forecast named one final server.

| Outcome | NetrunnerDB (9) | Reboot (10) | Combined (19) |
| --- | ---: | ---: | ---: |
| At least two runs | 5 → 8 | 7 → 10 | 12 → 18 |
| Attempted the intended server | 6 → 9 | 7 → 10 | 13 → 19 |
| Successful run there | 5 → 7 | 6 → 10 | 11 → 17 |
| Accessed a card there | 5 → 7 | 6 → 10 | 11 → 17 |
| Stole there | 3 → 3 | 3 → 5 | 6 → 8 |
| Stole anywhere | 5 → 3 | 3 → 5 | 8 → 8 |
| Total agendas stolen | 5 → 3 | 5 → 7 | 10 → 10 |
| Total points gained | 10 → 7 | 10 → 14 | 20 → 21 |
| Eventual wins | 2 → 2 | 6 → 7 | 8 → 9 |

Full started by jacking out in 13 cases. In seven of those, One succeeded at **both** the current server and the intended one. It accessed cards at both in six of the seven. The longer search can still give up an access it could afford.

## Two decisions

**Can the Corp pay for both defenses?** On turn 15 of `multirun-proof-v1-reboot-precon-21-reboot-precon-13-2`, the Runner leads 6–5 with four clicks and one credit. The Corp has three credits. HQ and the remote each have an unknown outer ice in front of Enigma. The remote holds an unidentified card. The Runner can attack there immediately or gain a credit for Account Siphon.

<details>
<summary>Compare the two orders</summary>

Full gains a credit, plays Account Siphon on HQ, takes six credits and two tags, then attacks the remote. The Corp has no money left. The Runner steals AstroScript Pilot Program and wins 8–5. One goes to the remote first. The Corp rezzes Wraparound and stops the run. One accesses HQ afterward and the Runner loses 6–7.

</details>

**Is a bigger breach worth leaving this server?** On turn 20 of `multirun-proof-v1-bonus-gandiva-bonus-bagbiter-0`, the Runner trails 2–4 with 11 credits and three clicks left. The Runner can access a known Project Genesis with two power counters, or jack out and play Legwork against Monarch and Mastiff on HQ.

<details>
<summary>Compare the two targets</summary>

Full jacks out, breaks both ice on HQ and accesses four ice cards. The Runner loses 2–8 on turn 24. One trashes Project Genesis, takes three credits and the Runner wins 8–4 on turn 22. The comparison changes the rest of the turn, so it cannot attribute the win solely to trashing the asset.

</details>

## Same position, two versions of the turn

The shorter-search comparison reserved 120 public NetrunnerDB deals and 120 Reboot deals. After freezing the two Runners, we selected the first recommendation in each game that called for at least two visits and changed the ordinary pilot's action. We included every such position regardless of outcome.

- **Full** continues with the released Hard Runner.
- **One** limits the search to one visit from the selected decision through the end of that Runner turn. It can still take several runs by choosing them separately. Full resumes for the rest of the game.

The Runner view, legal menu and both pilots' histories are the same up to the fork. The stock engine, Hard Corp, registered counts and seeded policy rolls stay fixed. The initial Full replay matched every recorded Runner action key and the final game summary. Neither the alternatives nor the choice of decision uses the Corp's concealed cards.

A goal is any final server named in the forecast's contingent branches. Count events from the decision until the turn or game ends. An ongoing run counts toward attempts in both versions. Success, accessing a card and stealing one are separate engine receipts. For example, Crisium Grid can suppress success without preventing an access. Point gain is the signed change in Runner score. Only **eventual wins** extend beyond that turn.

This is a small, selected group of positions. It measures the effect of replacing part of a turn after Full has already chosen a plan. The [paired results](results.csv.gz) compare the pilots over entire games, including games with no changed recommendation.

## Reproduce

The [cases](follow-through.jsonl.gz) contain the Runner's menu and board at the switch, predicted route, both turn traces and final outcomes. The trace starts at the beginning of the turn. The value of `t.d` locates the switch. Corp prompts have only the receipts visible from the Runner's seat. `primary` is Full and `switchTurn` is One.

Use Bun 1.4.4. Run from `game/`. Summarize the archived turn receipts with the first command. The second verifies each eligible game's first changed recommendation, identical view and memory at the switch, both traces and final outcomes.

```sh
bun bench/sequences/follow-through.mjs
bun bench/sequences/follow-through.mjs "$BASE" "$FULL" "$ONE"
```

Supply paths to the `game/` directories at `e54f24719` for BASE and `4cc86b8b4` for FULL. ONE uses a separate copy of FULL with `const maxVisits = 1` in `ai/runner/runSequence.ts`. Append a seed to replay one pair or `--all` to also check the remaining reserved deals for omitted recommendations. The [deck manifest](deals.jsonl.gz) supplies the original seeds and registered lists.
