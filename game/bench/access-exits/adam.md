# Two extra credits left Adam a card short

The first lost Adam win in [confirmation manifest order](deals.jsonl.gz), including extra shuffles, was his 32nd game, `exit-v1-adam-v1-bonus-echo-bonus-adam-3`.

At decision 137 on turn 10, Adam had five credits. His directive would make him pay two to trash a rezzed Jackson Howard. The revised Runner jacked out, played Sure Gamble and returned. Both Runners trashed Jackson, installed Corroder and drew with Safety First. The revised Runner finished with five credits and two cards. The original had three credits and three cards, including Sure Gamble.

**The smaller grip gave Echo two advantages Adam could anticipate.** With five cards in HQ, its rezzed Nootropics Campaign now offered an extra draw. Adam had core damage, so Mindmap Optimization in the registered list now needed one fewer advancement. He couldn't know it was next in R&D.

Echo scored Mindmap in both games. Against the revised Runner it saved five credits and a Biotic Labor. Adam stole the second card Echo drew, Chronal Retrofitting, from HQ that turn. But Echo used two copies of Biotic Labor to score another Chronal on turn 14. It won 9–6 on turn 24. The original Runner won 9–6 on turn 27. Swapping pilots at decision 137 alone reversed both results.

Adam could have kept the detour and delayed installing Corroder. Taking a credit at decision 143 and letting Safety First draw left eight credits and three cards. Echo needed Biotic Labor and Adam won 7–6. Drawing manually left the same grip and seven credits, but Adam lost 2–8. Avoiding both thresholds was useful and affordable. It didn't guarantee a win.

## Replaying the choice

Use the [prepared game directories](README.md#reproduce) and run in `game/`.

```bash
gzip -cd bench/access-exits/deals.jsonl.gz | grep '"exit-v1-adam-v1-bonus-echo-bonus-adam-3"' > "$study/adam.jsonl"
cp bench/access-pairs/play.mjs "$study/play.mjs"
./with-bun bun "$study/play.mjs" "$FIXED" "$FINAL" "$study/adam.jsonl"
```

In the copied [match driver](../access-pairs/play.mjs), the Corp pilot is also the original Runner. To give the revised Runner the original choice, replace `const pick = pilot(...args)` with the following and rerun the last command. Reverse the two pilots in the conditional for the opposite intervention.

```js
const d = parseInt(args[0].actions[0].key, 10)
const pick = (d === 137 ? corp : pilot)(...args)
```

To test the delayed install instead, keep the revised pilot throughout. At decision 143 only, filter `args[0].actions` to kind `credit` or `draw` before calling it.
