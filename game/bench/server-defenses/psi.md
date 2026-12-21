# One credit against a forced encounter

We looked for completed production bot losses with a psi game near the end. This is a close match to the report of a fatal zero bid. The feedback did not identify the match. We used the bidding seat’s recorded positions and kept player information, the private random seed and the replay out of the repository.

## What the Runner knew

On turn 16, the Runner passed Afshar on HQ with one card in grip, no clicks and no money in the pool. Cezve could pay one credit in a psi game. Two counters on Fencer Fueno could not. Konjin and Seraph were both rezzed. On a mismatch the Corp could force an encounter with Seraph. Its second subroutine would deal two net damage. The Runner could neither prevent the hit nor afford to pump its breaker and break that row.

The Corp had ten credits and could secretly bid zero, one or two. A bid of two would defeat either legal Runner bid. The Corp had bid one five times and zero once on earlier Konjin encounters. Among the five occasions when it could afford all three bids, it bid one four times.

## What happened

The Runner continued and bid zero. The Corp bid one, chose Seraph and won by flatline. The earlier forecast checked only the first subroutine and whether a breaker existed. It missed the later damage and the price of reaching the ice's strength. With a bid the Runner cannot answer, credit pricing could also favor saving money even on a fatal mismatch.

## What changed

We replayed visible events at the Runner's decision times, using the registered Corp list. We supplied the movement choices and the two legal bids because the saved replay omits the menus. The updated Runner chose to **jack out before Konjin**. Tested independently at the sealed bid, it chose **one** with the original private random sample. It bid without using the current Corp commitment. This would have avoided Seraph in the recorded contest. It would not have guaranteed winning the game.

The [engine tests](../../tests/ai/psiAccess.test.ts) check both decisions. They also test a broke Corp, a public bid limit, damage prevention, and a richer Runner who can survive by breaking one subroutine. The [bidding tests](../../tests/ai/psi.test.ts) check that a forced bid gives no evidence of preference, repeated observations count once and an opponent can still change its bid. The [funding tests](../../tests/ai/psiFunds.test.ts) check whether income arrives in time to steal.

The response to previous bids is an estimate. Only Hard Skirmish tracks that history. A new opponent, a change in incentives or even a different random sample can produce a different result. The forced-encounter estimate can miss cases where surviving requires breaking several subroutines.
