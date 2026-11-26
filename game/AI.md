# Playing unfamiliar decks

Architect combines short tactical searches, estimates based on card text and deck composition, and a small learned model for the Runner. A bot knows its own starting deck and gets the legal actions and observations available to the player in that seat. A bot cannot inspect the opponent’s deck, hidden cards, seed or either deck’s shuffled order. In-progress solo rewinds restore the earlier observations.

## What changes with the deck

The Corp looks for a way to score this turn, a remote it can defend next turn, or a damage win. It checks the costs of the plan, including clicks, once-per-turn discounts and credits reserved to rez ice. Asset-heavy lists can place a short agenda among fresh, unadvanced assets in several remotes. The Corp varies the agenda’s position using its private hand order. It avoids making that bluff for a game-winning steal or after getting caught. It can also change its plan when the Runner checks several remotes, or when a better acceleration or damage line is available.

The Runner estimates break costs and tries preparatory plays before attacking. It can use manual breaker abilities, pursue repeated accesses, exploit sabotage, and budget for stealth credits, tags and damage. It remembers the individual root cards it accessed. A limited or redirected breach does not give it knowledge of the whole server.

**Apprentice** relies mainly on immediate plays. **Operator** considers a short preparation. **Architect** plans further, uses the asset bluff and incorporates the remote model. Difficulty is a policy choice. All levels use the same rules and information.

## Where decisions are made

The game calls [choose and recommend](ai.ts) with a single seat's view. The bot updates its [observations](ai/memory.ts), [ranks legal actions](ai/policy.ts), then remembers the selected action. Hints use fresh memory. Equal scores keep the original action order.

[Context](ai/context.ts) indexes the visible board, including hosted cards, and caches estimates for one decision. Candidate scoring reads memory. Only the selected action updates it. Corp scoring lines are computed once per menu when needed. [Choice handling](ai/choices.ts) orders side-specific and shared responses. Prefer engine-supplied IDs and action properties when available. Some ability choices and credit quotes still depend on menu wording.

| Decision | Implementation |
| --- | --- |
| Interpreting an unfamiliar deck | [Deck strategies](ai/decks.ts) |
| Installing ice, scoring or pursuing a damage win | [Corp actions](ai/corp/actions.ts), [scoring](ai/corp/scoring.ts), [defense](ai/corp/defense.ts), [ice placement](ai/corp/icePlacement.ts), [installs](ai/corp/install.ts), [tactics](ai/corp/tactics.ts) and [choices](ai/corp/choices.ts) |
| Developing a rig or choosing a server | [Runner actions](ai/runner/actions.ts), [rig development](ai/runner/cards.ts), [preparation](ai/runner/plans.ts), [run planning](ai/runner/runs.ts), [targets](ai/runner/targets.ts), [choices](ai/runner/choices.ts) and [remote agenda estimates](ai/remoteBelief.ts) |
| Estimating the cost of passing ice from either seat | [Shared pricing](ai/encounters.ts) and [Runner encounter tactics](ai/runner/encounter.ts) |
| Pursuing a campaign objective | [Corp](ai/corp/mission.ts) and [Runner](ai/runner/mission.ts) mission decisions |

## Checking a refactor

Point `REFERENCE_AI` at a separate trusted checkout’s `game` directory. The sampler imports that code, compares each move and the updated memory against the previous policy, and compares the hint, score and explanation. Both versions see the same legal menu. The sampler also verifies a replay with reordered menus every twentieth game.

```sh
for level in easy medium hard; do
  REFERENCE_AI=/path/to/reference/game BOT=$level node --experimental-strip-types fuzz.ts 400 5251
done
```

These random decks exercise interactions. Use the constructed matchups below to assess playing strength.

## Performance against fixed opponents

Ten Corp lists and nine Runner lists make 90 constructed pairings. The test used 40 matched deals per pair at Architect across six combinations of policies, for 21,600 games. The baseline here is the [earlier defensive policy](bench/guarded.ts), which already substantially improved on the original opponent. Each comparison below holds the opposing policy constant.

| Seat being improved | Fixed opponent | Earlier wins | Current wins | Change |
| --- | --- | ---: | ---: | ---: |
| Corp | Previous Runner | 2,176 | 2,283 | +3.0 percentage points |
| Runner | Previous Corp | 1,424 | 2,234 | +22.5 percentage points |
| Corp | Current Runner | 1,366 | 1,895 | +14.7 percentage points |
| Runner | Current Corp | 1,317 | 1,705 | +10.8 percentage points |

These averages hide large differences between lists. With both seats at Architect, AU Co. won 287 of 360, Epiphany 144 and Precision Design 121. Every Runner list improved against the previous Corp in this sample. Some Corps lost ground against the previous Runner. [Per-list breakdown](bench/summit.json) and [paired outcomes](bench/summit.jsonl.gz) include a model ablation. The reference in the breakdown is the current Corp facing the new Runner without the model.

## Unfamiliar decks

For each of 1,620 new deals the evaluator replaced three entire playsets in each seat with Open NSG alternatives. It preserved type, agenda point value and icebreaker status, and validated both decks. Four combinations of policies saw identical lists and opening shuffles. The substitutions can make a list stronger or weaker.

Against the current opponents, changing the Corp raised its wins from 592 to **888**. Changing the Runner raised its wins from 578 to **732**. Against the previous opponents, Corp wins rose from 1,005 to 1,042 and Runner wins from 615 to 1,028. [Per-list breakdown](bench/custom.json) and [paired outcomes](bench/custom.jsonl.gz) are available.

A separate 1,600-game stress test drew both decks from the entire legal Open NSG pool. It completed 449,827 decisions and 77 deterministic restores without errors or stalls. It observed all 611 constructed IDs. Completing these games demonstrates robustness. It does not establish strategic competence with every card.

## Can asset decks score without ice?

We compared Architect with its deliberate bluff enabled and disabled. Two 2025 Worlds lists, AU Co. and Epiphany, played all nine constructed Runners with 55 deals per pairing. Each row represents 990 deals per policy. Scores and steals count cards observed in an uniced remote at the end of a Corp turn and later found under the same handle in a score area. That measure includes other causes of exposure and can miss cards whose handle changed.

| Fixed Runner | Corp wins with bluff disabled | Corp wins with bluff enabled | Exposed agendas scored / stolen with bluff enabled |
| --- | ---: | ---: | ---: |
| Apprentice | 652 | 663 | 161 / 9 |
| Architect without the remote model | 624 | 616 | 2 / 185 |
| Architect | 608 | 609 | 108 / 67 |

**Exposed agendas can score, but more such scores do not reliably translate into more wins.** Runners that check every fresh remote severely punish the bluff. All three approximate paired 95% intervals for the change in wins include zero. The game retains the guarded, varied bluff as one line of play. [All outcomes](bench/tells.jsonl.gz) include the comparison for each deck.

## Learned model

The model predicts whether a facedown remote contains an agenda. It has 18 public inputs, 16 ReLU units and a sigmoid output. Observations include ice, advancement, age since first seen, other remotes and publicly revealed assets. An opaque handle matches earlier observations. Its value never enters the model. Shuffling or renaming secret cards cannot change the prediction.

Only the offline simulator uses the true type of a hidden card to create the training label. The player receives no hidden labels or opponent decklist. A learned score adjusts the Runner's preference for a server. It does not override legality or the separate estimate of lethal damage. The rest of the policy is hand-designed. Training used supervised learning on local self-play, with no human recordings, external model, GPU or online adaptation of weights.

The [training corpus](bench/fit.jsonl.gz) mixes two previous opponents and a development version of the new opponent. The six training Corps and six Runners played 3,888 games. Fit and early stopping used 20,979 and 5,000 observations respectively, split by whole deal. The [held-out corpus](bench/holdout.jsonl.gz) covers four different Corps and three different Runners across 1,296 games. The held-out lists were used in tactical development but were excluded from fitting and early stopping the network.

On the 9,514 held-out observations, mean squared probability error fell from 0.14266 to **0.08878** against a comparator that groups remotes by protection and advancement. All four Corp groups improved. [Scores](bench/scores.json) include a constant-frequency baseline. Observations from the same game are related.

Against the current Corp, turning on the model increased Runner wins from 1,648 to **1,705** of 3,600. That is +1.58 percentage points, with an approximate paired 95% interval from +0.32 to +2.85. Against the previous Corp the gain was 88 wins. It hurt some matchups, including Undertow. Humans can bluff differently. The model and the hand-designed policy both need evaluation against human play.

## Reproduce

Run from the game directory. Fitting requires a local Python environment with PyTorch. We used 2.11.0 with one CPU thread. Refitting the saved data reproduced the [3,131-byte weight file](data/belief.json) exactly. Gameplay and evaluation need only Node and the ordinary offline game dependencies.

```sh
gzip -dc bench/fit.jsonl.gz > /tmp/fit.jsonl
python3 bench/train.py /tmp/fit.jsonl /tmp/refit.json
cmp data/belief.json /tmp/refit.json
gzip -dc bench/holdout.jsonl.gz | node --experimental-strip-types bench/measure.ts
node --experimental-strip-types league.ts evaluate summit 40 guard,guard guard,new guard,0 new,guard new,0 new,new > /tmp/summit.jsonl
python3 bench/summarize.py /tmp/summit.jsonl new,0
PERTURB=1 node --experimental-strip-types league.ts evaluate custom 18
CORP=nrdb92415,nrdb92328 node --experimental-strip-types league.ts evaluate tells 55 new,new safe,new new,easy safe,easy new,0 safe,0
BOT=1 node --experimental-strip-types fuzz.ts 1600 23310
```

The variants give the Corp first. Use `guard` for the previous defensive opponent, `safe` to disable deliberate bluffs, and `0` to disable the learned remote adjustment. The same deal repeats for every policy pair, though later draws can diverge. Optional `SHARD` and `SHARDS` divide repetitions between processes. The summarizer rejects incomplete pairs. Its intervals use variation in paired win differences across deals. They describe these lists and opponents only.

To collect new examples, run `node --experimental-strip-types league.ts collect local-fit 108 mix,mix` and use `SPLIT=test` with a different seed prefix for evaluation. A new collection reflects the current policies and will differ from the archived training records.

## Optional Bun runtime for offline games

Bun can run the simulation commands directly from this directory. Keep the npm lockfile and the normal Node setup for the app. These commands require a local Bun binary and do not run a package install, start a server or access the match database. The fitting step still uses Python.

```sh
SPARRING=hard bun --no-env-file selfplay.ts 40 local
SPARRING=1 OUTCOMES=1 BASELINE=bench/previous.ts bun --no-env-file policyEval.ts 40 local
bun --no-env-file league.ts evaluate local 40 new,new > /tmp/evaluation.jsonl
bun --no-env-file league.ts collect local-fit 108 mix,mix > /tmp/examples.jsonl
```

For larger runs, split a league job across cores. Each worker gets a distinct zero-based `SHARD` and the same `SHARDS`, prefix, repetition count and policy variants. Merge the JSON lines only after all workers succeed. The merge order can change the training data order. For reproducible fits keep the same order as the single-worker run.

### Comparing runtimes

Run the [comparison](bench/runtimes.py) on macOS or Linux with Python 3.9+ and both binaries on the path. Use `--node` and `--bun` for explicit binary paths. The scripts use fixed decks and seeds. The comparison fails if the runtimes produce different results.

```sh
python3 bench/runtimes.py
python3 bench/runtimes.py --only selfplay --scale 5 --rounds 2
python3 bench/runtimes.py --only league --scale 4 --jobs 4 --rounds 2
python3 bench/runtimes.py --only collect --scale 3 --jobs 3 --rounds 2
```

The first run checks every difficulty pairing across all 12 sparring matchups and Architect across all 168 constructed pairings. In these untimed games, `AI_DIGEST=1` hashes each seat's recorded choices, automatic timing decisions and the final board. Different moves can produce the same winner, so a win-rate comparison alone is insufficient. Timed runs use ordinary play and compare outcomes and other deterministic output. League collection also compares the actual training rows. Use `--only verify` to run just the move comparison, or change `--prefix` to try new deals.

### Local results

On an Apple M3 Max running macOS arm64, Bun 1.4.4 processed more games per second than Node 22.23.0. Use Bun for large offline batches on this machine. The browser, production server, npm dependencies and Python fit are unchanged.

Median whole-job throughput includes runtime startup, imports and output. Processes ran in alternating order and wrote to temporary files. The default comparisons used four rounds per runtime. The longer and parallel comparisons used two. See [individual trials](bench/runtimes.txt) for memory, elapsed time and variation.

| Job | Games per round | Workers | Node games/s | Bun games/s | Throughput gain |
| --- | ---: | ---: | ---: | ---: | ---: |
| Architect sparring | 288 | 1 | 48.1 | 60.3 | 25% |
| Architect sparring, longer run | 1,440 | 1 | 53.1 | 66.3 | 25% |
| Constructed league | 336 | 1 | 42.7 | 53.9 | 26% |
| Constructed league | 1,344 | 4 | 139.8 | 182.3 | 30% |
| Training examples, three policy pairs | 270 | 1 | 49.8 | 65.8 | 32% |
| Training examples, all nine policy pairs | 810 | 3 | 110.0 | 146.2 | 33% |
| Paired policy evaluation, all difficulties | 288 | 1 | 64.8 | 82.8 | 28% |

For the 1,440-game batch, elapsed time fell from 27.13 to 21.73 seconds with similar peak resident memory (224 and 226 MiB). Time inside `choose` fell from 12.27 to 11.23 microseconds per decision. Most of the time saved was in the rest of the simulation. The [live server](server.ts) deliberately waits 230–590 milliseconds between public steps, so these measurements give little reason to change its runtime.

On the same 336-game league, a two-round comparison with Node 25.6.1 reduced Bun's advantage to 15% (47.3 versus 54.2 games/s). One trial on each runtime ran about five seconds longer than usual in the Node 22 league comparison. All trials are included. Results can vary with hardware, load, deck and runtime version. Linux performance is unmeasured.

All 62,616 recorded decisions and final boards matched across 276 games. Timed trials also matched their deterministic results, including paired outcomes and training examples. The held-out model report from `bench/measure.ts` was identical. For targeted rules and AI checks use `bun test --no-env-file --isolate tests/ai tests/engine tests/rulings`. All 852 tests passed with file isolation. Three failed when temporary card definitions carried over between files. Keep using `npm test` for the application.

Node 22.23.0 passed all 989 application tests, the TypeScript check and the campaign audio check. In a disposable local PostgreSQL schema, a two-player match resumed across Node → Bun → Node. Private views matched, each runtime committed a new move and both restarts returned WebSocket close code 1012. The existing replica and shutdown tests passed with a Node test client and Bun servers. A production migration would still need Linux image, deployment and authentication checks.

On the Mac used for these trials, the verified Bun executable is in the ignored toolchain directory. To use it only for the current shell, run `export PATH="$PWD/../toolchain/packages/bun-1.4.4-darwin-arm64/bin:$PATH"` from `game/`. Other checkouts need their own binary.

### Production server comparison

The [replica benchmark](bench/serverRuntime.ts) uses two authenticated WebSocket clients, two public-mode server processes on loopback and a disposable PostgreSQL schema. It times a move from submission until its receipt and both private boards arrive. The client chooses the move before the timer starts. Both runtimes play the opening 100 decisions of each of the 12 sparring matchups in alternating order. The benchmark compares a digest of all choices and both players’ views at each revision.

On the same Mac and runtime versions, both Bun configurations passed the 38 checks in the seven suites below. The clients and in-process assertions remained on Node. To repeat the trial with the default WebSocket implementation, use the local test database and run from `game/`.

```sh
TEST_BUN="$(command -v bun)" NODE_ENV=production ./postgres run node --experimental-strip-types bench/serverRuntime.ts
TEST_BUN="$(command -v bun)" NODE_ENV=production ./postgres run node --experimental-strip-types --test tests/server/{auth,hosting,network,recording,puzzles,replicas,shutdown}.test.ts
```

Bun 1.4.4 resolves `ws` to its built-in implementation. Its server upgrade and socket setup forward the 64 KiB payload limit but omit the [configured limits](server/transport.ts) of 128 fragments and 1,024 buffered chunks. Bun’s [native receiver](https://github.com/oven-sh/bun/blob/38afee6c84fcf48c0edb2466aa4b27d287a59c30/packages/bun-uws/src/WebSocketContext.h#L182) checks the cumulative payload size and copies incoming data into [one growable buffer](https://github.com/oven-sh/bun/blob/38afee6c84fcf48c0edb2466aa4b27d287a59c30/packages/bun-uws/src/ReceiveBuffer.h#L44). The npm receiver keeps separate buffers, so the chunk cap protects a different memory layout. The fragment cap also limits how many data frames the server parses per message before the game’s message rate limit applies. We haven't measured the impact of omitting that cap. For a separate trial, a temporary copy of the server imported the npm package's ESM wrapper directly. That implementation forwards all three limits. The trial did not test memory limits under load.

| Bun WebSocket implementation | Node median / p95 (ms) | Bun median / p95 (ms) |
| --- | ---: | ---: |
| Built-in, trial 1 | 2.46 / 7.19 | 2.24 / 19.91 |
| Built-in, trial 2 | 2.37 / 5.36 | 1.89 / 5.44 |
| npm package, trial 1 | 2.28 / 5.32 | 1.94 / 5.27 |
| npm package, trial 2 | 2.53 / 5.81 | 2.09 / 5.67 |

All four trials matched at every revision. The slow tail in the first built-in trial did not repeat. One active table on loopback gives no estimate of capacity under concurrent load, Linux performance or latency through Cloudflare. The production image and CI remain on Node. To evaluate a switch, use the locked WebSocket implementation and test the Linux image under the production CPU and memory limits, including a rolling restart and rollback with live sessions.
