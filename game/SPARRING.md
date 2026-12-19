# Faction sparring

After the teaching games, open **Skirmish → Faction sparring**. Pick a faction on each side and use **Guide & decklist** to inspect the cards and plan your opening. Switch seats to try the same matchup from the other side. In multiplayer, choose current Standard or Startup and select a faction deck. The workshop can export a list or save your own version.

The seven **Faction sparring** decks use System Gateway and Elevation and meet both [competitive ban lists](FORMATS.md). They play to seven agenda points, with normal flatline and R&D exhaustion rules. Each Runner has 40 cards, each Corp 44 cards and 18 agenda points. These are original teaching lists for the seven main factions. The neutral identities with singleton deck rules are outside this set.

## Advanced sparring

Ready to try another way to play your faction? Switch to **Advanced sparring** in Skirmish. Both seats keep their factions and get new identities. The rules and score target stay the same. Each Runner has 45 cards, each Corp 49 cards and 20 agenda points. The [seven lists](data/advancedSparring.json) use the full Standard card pool and obey the Standard ban list.

Use **All decks** to play across sets, for instance to defend against a mid-run install with a Corp you already know. Both sets have an opening guide and advice on facing the opponent. They’re available in Standard multiplayer rooms with or without the current list. Search for “advanced” in the workshop to find, copy or export these lists.

| Faction | Deck | Try this |
| --- | --- | --- |
| Anarch | Fault Line · Esa Afontov | Install Marrow before taking core damage. Play Finality for sabotage followed by a four-card R&D breach. An agenda the Corp lost to sabotage may still be waiting in Archives. |
| Criminal | Blind Spot · Mercury | Install Swift. Make S-Dobrado your first run event of the turn. At threat 4, spend the click Swift gives you to bypass a second piece of ice. Derez one with Capybara and get an extra access if you broke no subroutines. |
| Shaper | Wet Paint · Arissana | Wait for the encounter, then install Self-modifying Code from the grip with your identity. Trash it to find the breaker you need. The breaker stays after the run. |
| Haas-Bioroid | Fourth Shift · Mirrormorph | Start with 6 credits. Take a credit, install Project Ingatan and play Nanomanagement. Use the identity’s bonus action to advance. Advance twice more and score. |
| Jinteki | Gene Bank · AU Co. | When you rez Anemone on the Runner’s last click, trash Fujii Asset Retrieval from HQ. Score Regenesis on your turn *before* anything else goes to Archives to claim both agendas. |
| NBN | Prime Time · Epiphany Analytica | Arrange R&D with Federal Fundraising. Install Kingmaking from R&D with your identity, then give it three counters with The Holo Man. Score it and add a 1-pointer from HQ. |
| Weyland | Controlled Demolition · Bangun | Install an agenda faceup. A Runner who accesses it takes meat damage and a tag. If you score instead, use Malapert Data Vault to find the missing piece of a tag-and-damage combo. |

## Eternal sparring

Choose **Eternal** in Skirmish. **Faction sparring** switches to Beyoken’s decks and keeps your chosen factions. Pick a faction for each seat, inspect the lists and switch sides to try the same matchup. You can also find the decks in the workshop or select one in any room where it is legal.

Beyoken published these teaching decks in January 2018, before Eternal began. The [bundled lists](data/eternalSparring.json) preserve every identity and card count and use Eternal 26.03 as their saved edition. All seven pass every archived Eternal pool and list, including the early MWLs and the later points limits. They have deck summaries in place of written opening guides.

- **Corp** · [Architects of Tomorrow](https://netrunnerdb.com/en/decklist/3a3e98b7-9aeb-4b86-b82c-58d255e4e443), [Personal Evolution](https://netrunnerdb.com/en/decklist/f1c24200-3f4f-425d-acfb-185da3663bf4), [Controlling the Message](https://netrunnerdb.com/en/decklist/dcbffbf7-eb45-43fd-98cd-501c956a2c78), [Building a Better World](https://netrunnerdb.com/en/decklist/9c3ebdcf-3a99-473e-87a8-061bea9a5cea)
- **Runner** · [Alice Merchant](https://netrunnerdb.com/en/decklist/4050bcea-d383-4aaa-aa5c-0317a1c5076c), [Leela Patel](https://netrunnerdb.com/en/decklist/eb96f868-68d6-41d9-876f-60c429debf8d), [Hayley Kaplan](https://netrunnerdb.com/en/decklist/bdae6ae9-29cc-4834-8e20-970a305aa48a)

## Paired pilot and deck check

The target is a competitive game in each of the twelve matchups in each set, measured first with both seats on Architect. The mean gap is the average absolute difference between a pairing’s Corp win rate and 50%. All three difficulties play identical lists. These numbers describe self-play. They do not measure human balance.

The [ordered comparison](bench/sparring-balance-04.csv) starts at `4d23aac`, then updates only the Runner, then the Corp, then the decks. Cards, rules and starting resources stayed fixed during the pilot comparisons. Each deal uses the same seed across all arms. Deck changes alter which cards occupy the shuffled positions. The "gains" and "losses" columns compare the Corp outcome to the preceding measured arm, excluding unresolved games in either arm.

| Architect, 360 deals per matchup | Faction Corp wins | Faction mean gap | Advanced Corp wins | Advanced mean gap |
| --- | ---: | ---: | ---: | ---: |
| Previous pilots and lists | 52.8% | 3.54 pts | 54.4% | 5.76 pts |
| Revised Runner only | 52.6% | 3.80 pts | 53.5% | 5.83 pts |
| Both revised pilots, previous lists | 52.5% | 4.17 pts | 55.2% | 5.19 pts |
| Both revised pilots, revised lists | 51.5% | 2.73 pts | 52.8% | 3.68 pts |

Holding the revised Runner and original lists fixed, the Corp changes moved win rates by −0.14 ±0.61 points in Faction and +1.67 ±1.02 points in Advanced (approximate paired 95% intervals). Overdefending R&D against every possible extra access hurt the Corp in the development games. The retained policy reacts to actual charges, funds a transaction when just one credit short, and keeps a scoring lane open when an agenda is waiting. We also found that fully penalizing the price of trashing a known income asset made the Runner too willing to let campaigns pay out. The Runner still checks affordability, then values the future income denied.

### What changed in the lists

- **Overtime (Faction HB)** trades one Nanomanagement and one Manegarm Skunkworks for Spin Doctor and Tithe. Precision Design can still recover Nanomanagement and repeat a score from hand.
- **High Rise (Faction Weyland)** trades two Manegarm Skunkworks for two Tithes. Advancing Pharos still creates the signature scoring server. An early visit is more viable when every route does not also demand two clicks or five credits.
- **Duty Free (Faction Zahya)** trades one Side Hustle for Telework Contract. It gives a predictable way to fund the next HQ raid when runs are already expensive. More copies made HB, Jinteki and NBN too weak in development. Docklands Pass and Jailbreak stay at three each.
- **Blind Spot (Advanced Mercury)** trades two Stowaways and one Fransofia Ward for two Jailbreaks and one Pennyshaver. The two Swifts and all three S-Dobrados stay. Swift pays in clicks, Pennyshaver pays in credits, and only one console can stay installed.
- **Prime Time (Advanced NBN)** trades one Holo Man, two Magistrate Revontulets, both Seamless Launches and one Federal Fundraising for Daily Quest, Nico Campaign, two Tithes and two Predictive Planograms. Epiphany’s Kingmaking combo survives. Its pieces take longer to assemble, and opponents have time to contest the asset economy.

The other nine decks are unchanged. A first pass changing only Epiphany still won roughly two-thirds against Mercury. On the paired 360 deals, both revised pilots on the old lists gave Epiphany 64.7% against Mercury. The two list changes brought it to 55.8%. Mercury against Mirrormorph went the other way, from 50.0% Corp to 44.4%. In Faction, HB against Zahya moved from 56.9% to 51.7%. Weyland against Tāo moved from 45.8% to 54.7%.

| Final Architect Corp wins | Anarch | Criminal | Shaper |
| --- | ---: | ---: | ---: |
| Faction HB | 50.3% | 51.7% | 46.7% |
| Faction Jinteki | 46.4% | 53.1% | 51.4% |
| Faction NBN | 52.8% | 49.7% | 53.9% |
| Faction Weyland | 52.8% | 55.0% | 54.7% |
| Advanced Mirrormorph | 51.1% | 44.4% | 50.0% |
| Advanced AU Co. | 50.6% | 50.0% | 57.2% |
| Advanced Epiphany | 56.1% | 55.8% | 55.0% |
| Advanced Bangun | 59.2% | 52.2% | 51.4% |

The original development prefix was `outposts-scan`. These 360 comparison deals per pairing use `outposts-release`. We revisited Zahya’s list after inspecting this comparison. In 400 additional deals per Corp on `boardwalk-criminal`, a single Telework Contract reduced the four-matchup mean gap from 4.4 to 3.3 points. The Weyland matchup remained 58.0% Corp. One rate near 50% at 360 deals carries about ±5.2 points of 95% sampling uncertainty.

### Lower difficulty checks

Both seats used the indicated pilot. Each set includes 72 deals per matchup. The original Apprentice Epiphany versus Esâ hit the decision limit on two deals. Those two are excluded from the original rate. Every revised deal finished.

| Both seats | Set | Original → final mean gap | Final Corp wins | Flatlines before → after |
| --- | --- | ---: | ---: | ---: |
| Apprentice | Faction | 14.12 → 14.70 pts | 511/864 (59.1%) | 76 → 62 |
| Operator | Faction | 9.26 → 10.42 pts | 372/864 (43.1%) | 67 → 65 |
| Apprentice | Advanced | 11.50 → 12.15 pts | 527/864 (61.0%) | 170 → 162 |
| Operator | Advanced | 9.49 → 9.14 pts | 477/864 (55.2%) | 142 → 128 |

Lower tiers remain uneven. Faction Jinteki against Anarch is the clearest example, with 59/72 Corp wins on Apprentice and 15/72 on Operator. The Apprentice Runner misses remote scoring windows. Operator contests thinner remotes much earlier. I tried giving the Apprentice Runner more urgency against advanced cards and improving HQ and bioroid defense on the Corp side. Some Faction rows improved, but the changes pushed Advanced Epiphany against Mercury down to 25% on Apprentice in one trial. Those experiments are excluded. Keep the same decklists across difficulties so learning a faction carries over. One rate near 50% in this small check has about ±11.5 points of sampling uncertainty.

### Independent Architect check

After freezing all five revised lists, we ran 300 additional deals per matchup for each of the original and final pairs of pilots and decks. These 7,200 matched deals use the separate prefix `final-transit` and the same constructed pairings. See the `audit_` columns of the CSV for the counts. At 300 games, each rate near 50% has about ±5.7 points of sampling uncertainty.

| Set | Original → final mean gap | Original → final Corp win rate | Largest remaining departure from 50% |
| --- | ---: | ---: | --- |
| Faction | 4.19 → 2.58 pts | 52.4% → 49.7% | NBN vs René (42.3%) |
| Advanced | 4.56 → 4.19 pts | 52.2% → 51.5% | Epiphany vs Esâ (60.7%) |

The independent change in the mean gap is −1.61 points for Faction and −0.36 points for Advanced. Approximate 95% paired bootstrap intervals are [−3.28, +0.17] and [−2.06, +1.36] respectively (2,000 resamples of the matched seeds within each matchup, Python seed 902). Both include zero. The direction agrees with the larger development comparison, but the size of the improvement, especially in Advanced, is uncertain. The next human checks should include Epiphany against Esâ and Faction NBN against René.

### Reproducing this pass

From `game/`, use an isolated copy of the old pilot and original lists. Mixed modes name the Corp first (`bn` is original Corp, revised Runner). For each set, score 360 independent indices per pairing. For the two lower levels use `LEVEL='easy medium'`, 72 deals and prefix `outposts-steps` with modes `bb nn`. Set `RECORD_BASELINE_STALLS=1` alongside `OUTCOMES=1` on the archived comparison. The original Apprentice Epiphany runs at indices 6 and 54 against Esâ exceed 4,000 decisions. Their `S` results are excluded from the win denominator. Current or mixed policies still fail on any stall.

```sh
old=$(mktemp -d)
git -C .. archive 4d23aac:game ai engine heist data story puzzles '*.ts' package.json | tar -xf - -C "$old"
node --input-type=module - "$old" <<'JS'
import fs from 'node:fs'
const old = process.argv[2]
const names = ['sparringCorp', 'sparringRunner', 'advancedSparring']
const decks = Object.assign({}, ...names.map(n => JSON.parse(fs.readFileSync(old + '/data/' + n + '.json'))))
fs.writeFileSync(old + '/lists.json', JSON.stringify(decks))
JS
export SPARRING=1 OUTCOMES=1 LEVEL=hard
for set in faction advanced; do
  export SPARRING_SET=$set
  BASELINE="$old/ai.ts" LISTS="$old/lists.json" MODES="bb bn nn" \
    node --experimental-strip-types policyEval.ts 360 outposts-release
  MODES=nn node --experimental-strip-types policyEval.ts 360 outposts-release
done
```

## Historical advanced sparring study

### Earlier balance targets

The goal is a close game in each of the 12 faction pairings. An even split across the whole set can hide several one-sided matchups. We judge balance primarily by how far each pairing’s **Architect** win rate is from 50%. **Apprentice** and **Operator** play the same lists and get their own checks. Human tournament balance remains unmeasured.

We first compared the pilots on unchanged lists. For instance, on 240 development deals against AU Co., Arissana’s flatline rate fell from 25% to 6% as the Runner learned to keep enough cards for damage on rez and on access. Mercury still won over 60% against every Corp in that sample. We then tried deck changes on these deals and checked the finalists on a separate set of 250 deals per affected pairing. We kept four substitutions across two lists.

- **Blind Spot** swaps two Pennyshavers for two Swifts. Mercury can no longer bank a credit on every successful run. Its payoff is now an extra click on the first run event of the turn. All three copies of S-Dobrado stay. The [decision test](tests/ai/advancedSparring.test.ts) plays it on the last click and uses Swift to bypass two pieces of ice and steal twice from HQ.
- **Gene Bank** trades two Urtica Ciphers for one Byte and one Manegarm Skunkworks. Byte threatens damage and a tag during HQ and R&D accesses. Manegarm charges the Runner at the server even if they bypassed all the ice. AU Co. keeps the Regenesis and Fujii combination.

Other changes had trade-offs. Giving Bangun more damage operations helped against some Runners while increasing its edge over Esa. A version of Mercury with Masterwork lost too much ground against Bangun. The other five advanced lists and all beginner lists are unchanged.

### Results for the prior advanced lists

The [paired counts](bench/advanced-balance-03.csv) compare the AI and lists from `5966ae1`, the revised AI on those lists, and the revised AI on the final lists. Each row uses identical shuffle seeds across all three stages. Changing a deck changes which cards occupy the shuffled positions. Later random outcomes may also diverge. Both seats change policy together in the middle stage, so these results measure matchup balance. See [AI evaluation](AI.md) for comparisons against fixed opponents.

**Corp wins with both seats on Architect**, 800 held-out deals per pairing.

| Corp | Esa | Mercury | Arissana |
| --- | ---: | ---: | ---: |
| Mirrormorph | 45.4% | 48.4% | 46.8% |
| AU Co. | 44.4% | 43.3% | 51.9% |
| Epiphany Analytica | 50.1% | 51.0% | 46.5% |
| Bangun | 54.1% | 50.5% | 42.5% |

| Architect stage | Corp wins | Mean gap from 50% | Largest gap | Flatlines |
| --- | ---: | ---: | ---: | ---: |
| Previous AI and decks | 46.9% | 5.19 points | 10.13 points | 899 |
| Revised AI, previous decks | 45.1% | 5.64 points | 16.50 points | 629 |
| Revised AI and decks | 47.9% | 3.38 points | 7.50 points | 657 |

Changing the AI alone made the biggest mismatch **worse**. Both Arissana and Mercury learned to survive AU Co. more often. That brought the Arissana matchup much closer, but Mercury already had an advantage. After the deck edits, AU Co. rose from 33.5% to 43.3% against Mercury. Bangun against Arissana is now the hardest Corp matchup. The final 9,600 games ended in 8,668 wins by points, 657 flatlines and 275 R&D exhaustions. A single win rate near 50% has about ±3.5 points of sampling uncertainty at 800 deals.

Across all four Corps, the deck edits raised the Architect win rate against Mercury by 7.94 points (approximate paired 95% interval +5.69 to +10.19). The corresponding changes against Esa and Arissana were +0.03 and +0.50 points. In the CSV, gains and losses count shuffles where the Corp result switched relative to the preceding stage. We reused the AI-only results for the six pairings whose decks did not change.

More even odds between decks do not guarantee a close finish. With both players on Architect, the losing side finished with at least five agenda points in 28.6% of games on the previous lists and 29.0% on the revised lists. This measure misses close finishes involving damage or an empty R&D.

### Lower difficulty checks

The first pass highlighted avoidable flatlines against Bangun at both lower difficulties and against AU Co. on Operator. In separate trials of 192 deals per row, we adjusted how these Runners respond to a lethal damage threat.

| Corp | Both seats | Runner wins before → after | Flatlines before → after |
| --- | --- | ---: | ---: |
| Bangun | Apprentice | 57 → 70 | 105 → 67 |
| Bangun | Operator | 49 → 75 | 97 → 51 |
| AU Co. | Operator | 69 → 92 | 73 → 44 |

The Worlds review also found that Apprentice could overlook an immediate score. It now considers operations and already-rezzed upgrades that can finish an agenda. On the final lists, Epiphany Analytica won 225 of 450 games on Apprentice, up from 177 before this change.

We replayed the affected lower-level checks on the same 150 deals per pairing. These figures reflect that follow-up tuning. A single rate near 50% has about ±8 points of sampling uncertainty.

| Both seats | Previous mean gap | Final mean gap | Final Corp wins | Flatlines before → after |
| --- | ---: | ---: | ---: | ---: |
| Apprentice | 15.50 points | 10.22 points | 1,070 / 1,800 (59.4%) | 460 → 349 |
| Operator | 10.61 points | 9.94 points | 1,051 / 1,800 (58.4%) | 401 → 290 |

**Balance still depends on the pilot.** On Operator, the AI changes alone narrowed the mean gap to 8.44 points. The deck edits gave back some of that improvement. Arissana wins 57.5% against Bangun on Architect and only 27.3% on Operator. A faceup agenda can look easy to steal until the tag and damage costs leave no safe recovery.

### Reproducing the comparisons

To reproduce the results from `game/`, keep the catalog and engine fixed. The archived lists use the same deck keys. Set `LEVEL='easy medium'` and use 150 deals for the two lower levels. The development prefixes were `balance-study-01` and `balance-study-02`.

```sh
previous=$(mktemp -d)
git archive 5966ae1 ai.ts ai/ | tar xf - -C "$previous"
git show 5966ae1:game/data/advancedSparring.json > "$previous/advanced.json"
for f in catalog.ts registry.ts story data; do ln -s "$PWD/$f" "$previous/$f"; done
./with-bun bun build "$previous/ai.ts" --target bun --outfile "$previous/pilot.js"
export SPARRING=1 SPARRING_SET=advanced OUTCOMES=1 LEVEL=hard
BASELINE="$previous/pilot.js" LISTS="$previous/advanced.json" MODES="bb nn" \
  ./with-bun bun policyEval.ts 800 balance-03
MODES=nn ./with-bun bun policyEval.ts 800 balance-03
```

### Original advanced sparring results at `5966ae1`

We froze the lists and policies, then played 300 fresh shuffles per pairing at Architect difficulty. The table shows the **Corp win rate**. See the [counts by matchup](bench/advanced-sparring.csv) for flatlines, R&D exhaustions and paired results.

| Corp | Esa | Mercury | Arissana |
| --- | ---: | ---: | ---: |
| Mirrormorph | 44.7% | 44.7% | 47.3% |
| AU Co. | 48.0% | 46.3% | 59.0% |
| Epiphany Analytica | 50.7% | 42.0% | 51.3% |
| Bangun | 50.7% | 40.3% | 46.3% |

Corp won 1,714 games (47.6%) and Runner won 1,886. There were 3,147 wins by points, 341 flatlines and 112 R&D exhaustions. **These results measure AI play.** At 300 deals, a single rate near 50% has about ±5.7 percentage points of sampling uncertainty. Human balance is still unmeasured. For a tougher Corp matchup, try Bangun against Mercury. For a tougher Runner matchup, try Arissana against AU Co., which flatlined her in 69 of their 300 games.

### Comparing the AI on the same deals

We replayed each shuffle twice, substituting the AI from `046ee18` in one seat at a time and leaving the opponent on the current policy. The card catalog, rules and starting deck order were identical. Later random outcomes can diverge as the players take different actions. Gains and losses count deals that flipped in favor of or against the updated seat. The 95% intervals use the observed variation in paired win differences. Each Corp faced all three Runners and each Runner faced all four Corps.

| Updated seat | Deals | Change in win rate, percentage points | 95% interval |
| --- | ---: | ---: | ---: |
| Mirrormorph | 900 | −1.89 | −5.78 to +2.00 |
| AU Co. | 900 | +5.33 | +2.27 to +8.40 |
| Epiphany Analytica | 900 | +6.00 | +2.35 to +9.65 |
| Bangun | 900 | +0.44 | −1.60 to +2.49 |
| **Corp overall** | **3,600** | **+2.47** | **+0.85 to +4.10** |
| Esa | 1,200 | +8.25 | +5.14 to +11.36 |
| Mercury | 1,200 | −1.25 | −4.08 to +1.58 |
| Arissana | 1,200 | +9.42 | +6.29 to +12.54 |
| **Runner overall** | **3,600** | **+5.47** | **+3.72 to +7.23** |

The evidence for improved win rates is strongest for Arissana, Esa, Epiphany and AU Co. The intervals include zero for Mirrormorph, Bangun and Mercury. These results measure the full set of policy changes. The [advanced deck tests](tests/ai/advancedSparring.test.ts) and [Mirrormorph tests](tests/ai/mirrormorph.test.ts) also check whether the AI can execute individual combinations when the opportunity arises.

From `game/` at `5966ae1`, this reproduces the original 10,800 games using a temporary copy of the previous AI. To run just the matchup table, omit `BASELINE` and set `MODES=nn`. For a quick check of the seven decks at several difficulty levels, run `SPARRING=all SPARRING_SET=advanced ./with-bun bun selfplay.ts 4`. Both tools use the original seven decks when `SPARRING_SET` is omitted.

```sh
previous=$(mktemp -d)
git archive 046ee18 ai.ts ai/ | tar xf - -C "$previous"
for f in catalog.ts registry.ts story data; do ln -s "$PWD/$f" "$previous/$f"; done
./with-bun bun build "$previous/ai.ts" --target bun --outfile "$previous/pilot.js"
BASELINE="$previous/pilot.js" SPARRING=hard SPARRING_SET=advanced LEVEL=hard \
  MODES="nn bn nb" OUTCOMES=1 ./with-bun bun policyEval.ts 300 adv-pair-02
```

## Faction sparring

| Faction | Deck | Try this |
| --- | --- | --- |
| Anarch | Wrecking Crew · Loup | Trash the top card of R&D with Gourmand. With a fresh card on top, a second run might find an agenda. Save duplicates to pay for Carnivore. |
| Criminal | Duty Free · Zahya | Stack Docklands Pass with Jailbreak on your first HQ breach. Use Red Team on an open central to fund a second run. Claim Zahya’s payout on the run with the most accesses. |
| Shaper | Sleight of Hand · Tāo | Build a full rig and shift costly ice away from R&D. Start the run from Conduit for extra accesses. Cash out Fermenter before the Corp purges your virus counters. |
| Haas-Bioroid | Overtime · Precision Design | Tax clicks with bioroids and Manegarm Skunkworks. With 7 credits and a fresh turn, use Nanomanagement to install, advance and score Project Ingatan. Recover Nanomanagement with your identity. |
| Jinteki | False Bloom · Restoring Humanity | Make Urtica Cipher and an agenda look alike. Spend cards from HQ on Anoetic Void to stop a run, then collect income for a facedown card in Archives. |
| NBN | On the Record · Reality Plus | A tag buys money or cards even if the Runner clears it. After a successful run, Public Trail and Retribution can take a breaker out of play on your turn. |
| Weyland | High Rise · Built to Last | Use your first advancement on a fresh card to fund the next one. Grow a Pharos to secure the remote or score Greenmail directly from HQ. |

For a first pairing, try Zahya against Precision Design. You can see why protecting HQ matters even when the Corp has built a scoring remote. To practice reading a bluff, try Loup against Restoring Humanity. Check how many cards will remain in your grip **after** the ice. Net damage equal to your grip empties it. One more card of damage flatlines you.

**Tāo against Reality Plus.** When you can, move costly ice off R&D and make two cheap Conduit runs in the same turn. The second breach can reach a fresh card even if the first showed you nothing worth taking. Budget a click and 2 credits per tag before you commit. Ending untagged protects your breakers from Retribution, though Public Trail can give you another tag on the Corp's turn.

**Zahya against Built to Last.** If Pharos makes HQ expensive, a Red Team run on an open Archives can pay for your attack on the scoring remote. Once either player has 4 points, count your cards and credits *after* your final play. Even an untagged Runner can lose to Measured Response after a successful run. Four cards let you absorb the hit. Eight credits let you prevent it.

## How to defend against Criminal

**Reality Plus.** Consider what Zahya can reach if you trash her fracter. If no barrier stands in her way, removing Docklands Pass may save an agenda instead. Use Public Trail before scoring Orbital Superiority when you can still afford the score. If Zahya takes your first tag of the turn, the 2-credit payout can fund Retribution even if Public Trail emptied your bank.

**Restoring Humanity.** Count how many times Zahya can run your remote. Every activation of Anoetic Void takes 2 credits and 2 cards in HQ. Use a spare click to draw a second expendable card before you give the Runner a turn. When you score Longevity Serum, keep your ice and upgrades. You can shuffle surplus agendas back into R&D.

**Both Corps.** An open R&D can supply credits as well as agendas. A second affordable layer can make repeated runs too expensive. Watch for Red Team before committing spare ice to Archives. Wait until the start of your turn to rez Nico Campaign so you keep your credits if the Runner trashes it before the first payout.

## Original faction sparring balance study

The following comparisons describe the original seven lists and the AI at the time they were tuned. Later AI and engine changes can change these rates.

After the fixed-deck Corp comparison below, we replaced two copies of N-Pot with Flyswatter in NBN and one in Jinteki. Both keep their agenda mix, ice count and signature plays. Flyswatter is cheap to rez and easy to break with a decoder. Rezzing it during a run against its server purges virus counters, which gives the Corp an answer to a growing Conduit. The five other lists are unchanged.

Each cell shows the **Corp win rate** in 1,500 new Architect games, with both policies and all lists fixed before evaluation.

| Corp | Anarch | Criminal | Shaper |
| --- | ---: | ---: | ---: |
| Haas-Bioroid | 52.8% | 52.9% | 48.3% |
| Jinteki | 53.9% | 48.6% | 49.5% |
| NBN | 53.3% | 54.3% | 49.8% |
| Weyland | 46.9% | 55.1% | 46.2% |

Across [18,000 games](bench/sparring-02.csv), Corp won 9,176 (51.0%) and Runner won 8,824. There were 17,605 wins by points, 345 flatlines and 50 R&D exhaustions. Weyland vs Criminal and NBN vs Criminal still favor the Corp in this sample. At 1,500 deals, a single rate near 50% has about ±2.5 percentage points of sampling uncertainty. **Human balance is still unmeasured.** Seat-swapped games with experienced players are especially useful for testing whether the Runner can exploit the Corp's investment in central defense.

### Isolating the deck changes

The comparison below used the same revised bots and seeds for the original and selected lists. A changed deck can put other cards at different positions in the shuffle. These figures come from a different sample than the AI comparison.

| Corp vs Criminal | Original list | Selected list | Change in Corp win rate, 95% interval |
| --- | ---: | ---: | ---: |
| NBN | 58.0% | 54.3% | −3.7 points [−6.8, −0.7] |
| Jinteki | 54.9% | 48.6% | −6.3 points [−9.3, −3.2] |

In selection trials on `corp-decks-01`, NBN won 58.1% against Criminal with two copies of Whitespace, 55.5% with two Flyswatters, and 54.7% with Flyswatters and a Bigger Picture replacing one Retribution. We chose the simpler ice-only change. Jinteki won 51.4% with a single Flyswatter. We excluded all selection trials from the table above.

To reproduce the [paired deck results](bench/corp-tuning.csv), run the first command from `game/` at `e128250` (revised bots with original lists) and again with the current lists. The second command reproduces the [difficulty comparison](bench/corp-levels.txt) on the current lists. No network or database is required.

```sh
SPARRING=hard LEVEL=hard MODES=nn OUTCOMES=1 node --experimental-strip-types policyEval.ts 1500 spar-release-02
SPARRING=all node --experimental-strip-types selfplay.ts 48 corp-levels-01
```

## Corp AI comparison on the original decks

We held the rules, Runner policy and seven decks at `18fbdce` and changed only the Architect Corp. Each cell shows the original and revised Corp win rates on 1,500 fresh paired shuffles. The decision code gets only the Corp's seat view. Each full game continued until a player won.

| Corp | Anarch | Criminal | Shaper |
| --- | ---: | ---: | ---: |
| Haas-Bioroid | 48.7 → 54.6% | 46.5 → 52.6% | 47.0 → 51.7% |
| Jinteki | 42.4 → 58.3% | 45.5 → 57.4% | 43.3 → 51.9% |
| NBN | 53.6 → 58.7% | 44.0 → 60.7% | 49.3 → 51.3% |
| Weyland | 44.7 → 44.7% | 43.5 → 53.8% | 44.3 → 44.3% |

Corp wins rose from 8,294 to 9,600 of 18,000 deals (46.1% to 53.3%). The [paired counts](bench/corp-lines.csv) include outcomes, changes of winner and approximate 95% intervals. Gains against Criminal were **16.7 points for NBN [13.5, 20.0]** and **11.9 for Jinteki [8.6, 15.2]**. The same comparison on 11 other teaching and constructed pairs yielded 627 → 628 Corp wins on 1,320 deals. Gains were concentrated in decks that use these cards and face these threats.

### Where Criminal got the agendas

These counts are stolen cards across all 1,500 games per pairing. They include losing games. Better central defense redirected attacks toward HQ.

| Defending Corp | R&D | HQ | Archives | Remotes | Corp wins on points | Flatlines |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| NBN | 1,056 → 570 | 1,221 → 1,308 | 0 → 15 | 1,399 → 1,120 | 632 → 888 | 28 → 23 |
| Jinteki | 1,003 → 555 | 1,567 → 2,038 | 349 → 62 | 826 → 656 | 677 → 855 | 6 → 6 |

With improved hand management, asset timing and faction card decisions alone, NBN won 47.8% and Jinteki 54.3%. Adding the central ice changes and correcting N-Pot's value brought them to 60.7% and 57.4%. N-Pot is a toll even against a Runner without a decoder. Anoetic Void buys repeat trips through the ice until the Corp runs out of credits or expendable cards. Both estimates are approximate.

Two training deals illustrate the original errors. In `nbn-dev-spar-nbn-spar-criminal-231` NBN removed Principia while Docklands Pass could expose its entire two-card HQ. In `jin-dev-spar-jinteki-spar-criminal-0` Jinteki scored Longevity Serum and voluntarily trashed Anoetic Void, Palisade and N-Pot. The tests replay these decisions in isolation. The revised policy can diverge earlier in full games.

### Reproduce the Corp comparison

Use the checkout at `e128250` for both runs. `bb` uses the baseline for both seats and `nb` changes just the Corp. The evaluator reports steals by server and optionally records each deal in order. Pair by prefix, matchup and index. Later random outcomes can diverge after different choices. The intervals use the paired changes in Corp wins and exclude uncertainty from policy errors and differences in human play.

```sh
export BASELINE=/path/to/18fbdce/game/ai.ts
SPARRING=hard LEVEL=hard MODES="bb nb" OUTCOMES=1 node --experimental-strip-types policyEval.ts 1500 corp-lines-01
LEVEL=hard MODES="bb nb" OUTCOMES=1 node --experimental-strip-types policyEval.ts 120 corp-transfer-01
```

## Earlier Runner AI comparison at `18fbdce`

We replayed 1,500 fresh deals for each of 12 matchups with the same Architect Corp, rules, initial shuffles and decks from `652cc44`. Only the Runner policy changed. Later draws and random effects can diverge as the players make different decisions. Both bots see only their own seat's view.

| Corp win rate | Original Runner | Better defense and Conduit play | Plus better spending | Runner gain in percentage points, 95% interval |
| --- | ---: | ---: | ---: | ---: |
| NBN vs Shaper | 57.8% | 53.4% | 48.4% | +9.4 [+6.4, +12.4] |
| Weyland vs Criminal | 56.7% | 54.5% | 45.0% | +11.7 [+8.7, +14.7] |

The old Runner left tags on the table with clicks and credits to spare. Now it clears tags before routine setup unless its deck benefits from them. It also presses cheap Conduit runs to reach fresh cards before a purge. Against Weyland, the Runner keeps four cards or eight credits when possible after a successful run at threat 4. It can decline the Manegarm toll when the upgrade is alone and out of reach. It infers Measured Response from the Corp faction or a public copy in Archives, so it can be cautious against a deck that lacks the card.

Even with better defense and Conduit play, both Corps were still ahead. The largest gain for Criminal came when the Runner started valuing credits lost to ice more highly and using Red Team or Clean Getaway on open Archives to rebuild its bank. The middle column omits this Archives incentive and uses the original 0.26 weight per credit spent on a run. NBN flatlines fell from 137 to 57 and Weyland flatlines from 81 to 25. Corp wins on points also fell, by 61 and 120 games respectively.

Across all factions, Corp wins fell from 9,455 to 8,380 of 18,000 (52.5% to 46.6%). On 1,320 paired deals across 11 other teaching and constructed matchups, Runner wins rose from 599 to 731. Replaying the two original 1,000-deal samples below gave 48.2% NBN and 48.4% Weyland. These older deals helped identify mistakes and are excluded from the fresh comparison.

The [paired counts](bench/runner-response.csv) include games that switched winners in each direction. Each interval uses the mean paired change in Runner wins (−1, 0 or +1 per deal) ± 1.96 standard errors. A single faction win rate near 50% in 1,500 games has about ±2.5 points of sampling uncertainty. Neither interval measures policy errors or human skill. There is no evidence here to strengthen Shaper or weaken either Corp.

### Should the decks change?

We kept the seven lists for the Corp review. Here are the Corp win rates with the revised Runner and the earlier Corp AI. Criminal's apparent edge against Jinteki and NBN prompted the study above.

| Corp | Anarch | Criminal | Shaper |
| --- | ---: | ---: | ---: |
| Haas-Bioroid | 47.7% | 46.4% | 48.7% |
| Jinteki | 45.9% | 43.0% | 44.8% |
| NBN | 52.1% | 42.6% | 48.4% |
| Weyland | 48.1% | 45.0% | 45.9% |

Beyoken's 2018 [Hayley](https://netrunnerdb.com/en/decklist/bdae6ae9-29cc-4834-8e20-970a305aa48a/sparring-shaper) could find the right program with Self-modifying Code. [Leela](https://netrunnerdb.com/en/decklist/eb96f868-68d6-41d9-876f-60c429debf8d/sparring-crim) had Special Order for breakers and The Maker's Eye and Sneakdoor Beta for alternative lines of attack. Zahya already has three Mutual Favors. We tested trading some income for a third Sang Kancil, so a new player could find a decoder more often without a search. Both legal variants moved closer to parity in the first sample. Neither showed a clear benefit on fresh deals.

| Criminal list | Corp wins, initial 6,000 deals | Corp wins, fresh 6,000 deals | Fresh change in Corp wins, percentage points |
| --- | ---: | ---: | ---: |
| Unchanged | 2,655 | 2,707 | — |
| Replace one Side Hustle | 2,777 | 2,699 | −0.1 [−1.1, +0.8] |
| Replace one Red Team | 2,796 | 2,745 | +0.6 [−0.5, +1.7] |

These trials use the revised Architect on both sides. Each replacement changes one card in the sorted deck, keeping all other shuffled positions fixed before mulligans. Against Weyland alone, the original list gave the Corp 662 of 1,500 fresh wins, compared with 677 and 670 for the variants. Keeping both Red Teams preserves a useful way to learn when to switch servers.

We also tried letting the Corp install one affordable piece of ice on Archives when Red Team was in play. Across the same 6,000 fresh deals with the original Zahya, this raised Corp wins by 0.8 points [−0.2, +1.7]. NBN gained 3.7 points, Weyland gained 1.1, Jinteki was nearly unchanged and HB lost 1.9. We left this exploratory policy out. The variation suggests that the Corp's ability to exploit a particular ice placement matters too.

### Reproduce the policy comparison

Run from `game/` with the **original** decklists. Set `BASELINE` to the absolute path to `game/ai.ts` at `652cc44`. For a replay, set `TRACE` to a deal such as `runner-response-01-spar-nbn-spar-shaper-0`. The ordered outcomes record C for Corp points, F for flatline, R for Runner points and E for R&D exhaustion. Pair the outcomes by prefix, matchup and index.

```sh
export BASELINE=/path/to/652cc44/game/ai.ts
SPARRING=hard LEVEL=hard MODES="bb bn" OUTCOMES=1 node --experimental-strip-types policyEval.ts 1500 runner-response-01
LEVEL=hard MODES="bb bn" node --experimental-strip-types policyEval.ts 120 response-transfer-01
```

For the deck comparison, use `MODES=nn` and `RUNNER=spar-criminal` with the sparring command above. Run each list on both `runner-response-01` and `criminal-reserve-01`. Reproduce [the revised difficulty table](bench/runner-levels.txt) with `SPARRING=all node --experimental-strip-types selfplay.ts 48 runner-levels-01`.

## Initial sparring evaluation at `652cc44`

Each cell shows Corp wins as a percentage of 1,000 full Architect vs Architect games. Subtract from 100% for Runner wins. The release evaluation used new deals after tuning. No matchup bonuses or scripted openings apply.

| Corp | Anarch | Criminal | Shaper |
| --- | ---: | ---: | ---: |
| Haas-Bioroid | 50.3% | 50.4% | 56.1% |
| Jinteki | 44.7% | 48.2% | 48.7% |
| NBN | 55.1% | 53.5% | 59.3% |
| Weyland | 53.1% | 58.2% | 54.5% |

Corp won 6,321 of 12,000 games (52.7%). The Runner won 5,679. Of the 12,000 games, 11,538 ended on points, 454 by flatline and 8 by R&D exhaustion. All finished without hitting the decision limit. See [the counts by pairing](bench/sparring.csv).

At 1,000 games per pairing, sampling uncertainty near 50% is about ±3 percentage points for a single 95% interval. Policy errors are a separate source of uncertainty. **These are AI results.** Tournament players may sequence turns, bluff, adapt to a known list or exploit a weakness differently. Prioritize NBN against Shaper and Weyland against Criminal in human testing. Swap seats between games and record the winner and cause. Anonymized human results have not been collected.

### Initial AI comparisons

For a separate comparison, each policy pairing played the same 120 deals per faction matchup. The baseline was the Architect policy at `9d9ec20`. Both policies received only the deciding seat’s view, with the same current rules and decklists.

| Corp policy | Runner policy | Corp wins | Runner wins | Runner flatlines |
| --- | --- | ---: | ---: | ---: |
| Baseline | Baseline | 708 | 732 | 106 |
| Revised | Baseline | 777 | 663 | 138 |
| Baseline | Revised | 683 | 757 | 54 |
| Revised | Revised | 730 | 710 | 48 |

The revised Corp reinforces vulnerable central servers and preserves its hand when Anoetic Void has little to protect. The Runner weighs both picks of an ice swap, reserves enough cards to survive ice and possible ambushes, and can risk a bluff at match point when the stack is empty. Against the revised Jinteki, flatlines fell from 93 to 5 in 360 games when switching only the Runner policy.

The [difficulty comparison](bench/sparring-levels.txt) uses the same 48 deals per matchup across nine difficulty pairings. The decks were tuned for the highest level. Lower levels can favor one side more strongly.

### Reproduce the initial measurements

Run from `game/` at `652cc44`. No server, database, user data or network is needed. Set `CORP=spar-hb` or `RUNNER=spar-criminal` to narrow the run. Card IDs are sorted before the shuffle.

```sh
SPARRING=hard node --experimental-strip-types selfplay.ts 1000 spar-release-01
SPARRING=all node --experimental-strip-types selfplay.ts 48 spar-levels-01
```

For a paired comparison, point `BASELINE` at the baseline checkout's `game/ai.ts`.

```sh
SPARRING=hard LEVEL=hard BASELINE=/path/to/baseline/game/ai.ts node --experimental-strip-types policyEval.ts 120 spar-policy-v1
```

See [the Corp lists](data/sparringCorp.json), [the Runner lists](data/sparringRunner.json) and [format maintenance](FORMATS.md) when adding a set or updating a ban list.
