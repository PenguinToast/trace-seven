# When should the Runner finish the first run?

These synthetic development positions test winning **this turn**. Some are impossible. A sequence of ordinary game decisions provides a witness for each attainable win. For two uncertain decisions, an independent exhaustive search also measures the best outcome of each first action. The positions and nearby thresholds guided development. They overlap and give no estimate of match win rate.

| Puzzle | Branches | Attainable wins | Previous Runner | Updated Runner |
|---|---:|---:|---:|---:|
| Two NAPDs and Dirty Laundry | 15 | 7 | 4 | 7 |
| Choose the second remote after seeing R&D | 30 | 12 | 4 | 12 |
| Fetal AI and Breaking News against Personal Evolution | 27 | 10 | 5 | 10 |
| Same pair against Haarpsichord Studios | 27 | 0 | 0 | 0 |
| Same pair against Thule Subsea | 27 | 11 | 9 | 9 |
| Two Ikawah Projects, with or without Old Hollywood Grid | 18 | 10 | 5 | 10 |
| Blind R&D, safe to take | 6 | 4 | 0 | 4 |
| Blind R&D, better to jack out | 6 | 6 | 6 | 6 |

## A blind breach has two different prices

In the last two rows, both pilots have already visited a central and unlocked Replicating Perfection's remote. They have one click, four credits and two cards left. Each row tests all six orders of the three unknown R&D cards. The initial Runner view and registered card counts must be identical across orders. At every later menu, the independent solver groups orders by the Runner's observations before choosing a move. It maximizes the number of wins over equally likely orders. This prevents it from making different choices before the Runner learns anything. The Corp has no discretionary response.

| Position at movement | Best wins after continuing | Best wins after jacking out |
|---|---:|---:|
| Three points short, exposed Project Atlas | 4/6 | 2/6 |
| Two points short, exposed Fetal AI | 4/6 | 6/6 |

In the first position Priority Requisition wins immediately. NAPD Contract costs all four credits but sets up a free winning Atlas steal. Hedge Fund misses. The previous pilot jacked out and went straight to Atlas in every order, scoring two points and winning none. Even after jacking out it could have won in two orders by going back to R&D.

In the second position Shock! takes one card on access. The Runner then cannot survive Fetal AI. Trashing Shock! costs two credits and makes NAPD unaffordable even if it turns up next. The other two possible tops, Hedge Fund and NAPD, still allow a win. Both pilots jack out to guarantee the steal from the remote.

## Which resources survive?

- With two clicks and four credits, Gabriel plays Dirty Laundry on HQ. Its two-credit cost and his two-credit success reward leave exactly four for the known NAPD. The five-credit payout after the run pays for the exposed NAPD in the remote. Starting one credit poorer prevents the first steal.
- Against Replicating Perfection, the Runner needs four points. With two clicks and five credits, a free Breaking News from R&D leaves enough to steal Bellona. Paying four for NAPD leaves one credit, enough for Project Atlas. Each fixed destination wins only one of the two orders. At four credits, or three credits with an extra click to bank one, only the NAPD route can win. The updated pilot takes that chance. If it hits Breaking News instead, it takes Atlas and finishes one point short.
- Two Ikawah steals require at least four clicks and four credits. A fifth click can buy the fourth credit. If Old Hollywood Grid protects the remote, stealing the known copy from R&D first satisfies the grid.
- Personal Evolution deals damage after the first steal. Fetal AI deals two on access. Three cards suffice. Haarpsichord blocks a second steal. Against Thule, with two clicks, four credits and three or four cards, both pilots spend their last click to avoid core damage after stealing Fetal AI. Accepting one damage would preserve the click for Breaking News.

## Reproduce

From `game/`, set `STOCK` to the game directory at revision `970b84768`. The harness uses its rules and both Hard pilots. The score, small inventories and information from earlier exposures are set directly. All subsequent payments and steals use engine menus. Read the first 156 lines for the setup and moves under all three policies. The last two lines give the exhaustive search results.

```sh
./with-bun bun bench/access-pairs/challenges.mjs "$STOCK" . > challenges.jsonl
./with-bun bun test tests/ai/accessPairs.test.ts
```

The [regression tests](../../tests/ai/accessPairs.test.ts) also cover an installed Mumbad Virtual Tour. Starting with two credits, two Desperado payments fund a four-credit steal. Starting with four, the first payment makes the compulsory five-credit trash affordable. Jacking out preserves the money for the win.

Another test starts a run against an advanced agenda that would win the game for either player. After the first Ice Wall, two unseen ice copies would cost the last credit to break. A third, Enigma, would stop the run. The Runner keeps going, breaks the second Ice Wall and wins. An earlier development pilot gave up that approach for a single blind access on R&D.
