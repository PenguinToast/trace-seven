# What did planning past the first access buy?

In [62 main decisions](forks.md), Updated continued nine runs that Control abandoned. Seven of those turns yielded accesses at both servers. **None changed the number of steals.** Each version stole eight agendas across those nine turns. Updated eventually won five games and Control seven.

We scanned the [manifest](deals.jsonl.gz) in order for a changed first action with more or fewer steals. Neither existed in the main panels. Among 99 supplementary decisions, 20 first actions differed, none gained a steal and one lost a steal.

## Main panel · one extra steal after the same first action

`access-v1-4c05a33b784a3f05bfe9`, turn 20. Both policies continue through Archives. At decision 320 the Runner leads 4–3 with three clicks, 21 credits, an exhausted Overmind and Self-modifying Code. The remote holds an unknown card with three advancements behind Wall of Thorns. Running there, running R&D and drawing are legal.

<details>
<summary>Compare the remaining clicks</summary>

Updated forecasts an R&D access, income and a remote access. It spends six credits to fetch and install another Overmind and eight to break Fire Wall. It sees Nebula, takes two credits from Armitage Codebusting, then spends five credits and two counters to break Wall of Thorns. It steals High-Risk Investment and wins 7–3.

Control draws twice, installs Daily Casts and wins 7–3 the following turn. The forecast brought the win forward. The replay leaves open whether the R&D detour was necessary.

</details>

## Crossed decks · a missed steal

`access-cross-v1-280dc6c6d736d678307c`, turn 16, decision 323. The Runner leads 6–0 with one click, 11 credits and three cards. It can continue on R&D or jack out. The top of R&D and all five HQ cards are unknown. Marker on HQ can give Pup an end-the-run subroutine.

<details>
<summary>Could the Runner afford both accesses?</summary>

Updated continues, spends five credits on R&D and sees Green Level Clearance. On HQ it spends the remaining six before Marker and stops at Pup. It later flatlines. Control jacks out, breaks Marker, pays Pup and steals Philotic Entanglement for the win.

In a diagnostic chosen in hindsight, we let R&D’s innermost Inazuma fire. There was no next ice there. Saving two credits let Updated break Marker. Damage from Pup and Hokusai Grid left it at HQ with no cards or money. It accessed Neural EMP and flatlined the next turn. Finishing both runs was possible, but did not reproduce Control’s random HQ draw or preserve its reserves.

To repeat this diagnostic, insert the following before `const changed = forked` in a copy of [fork.mjs](fork.mjs).

```js
if (arm === 'updated' && d === 331) {
  const resolve = v.actions.find(a => a.label === 'Resolve remaining subroutines')
  assert(resolve)
  args[0] = { ...v, actions: [resolve] }
}
```

</details>

See the [replay instructions](forks.md) or inspect either turn with `python3 -B bench/access-pairs/fork_report.py --seed SEED` from `game/`. Control skips search branches through uncertain accesses and first-success reveals. Both pilots replan through turn end.
