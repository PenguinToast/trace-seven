# Twelve ways into New Angeles

The [Runner roster](../HEIST.md#choose-your-runner) adds strategies at two different points. Recruiting a Runner changes their ability, personal card, breaker selection and sideboard. Mastering that Runner lets their faction use a new signature and its support cards. You can keep your favorite Runner and borrow a teammate’s plan.

We used published NetrunnerDB lists as starting points. [Arissana](https://netrunnerdb.com/en/decklist/85572) inspired the Muse, Simulchip and Spree package. [Hoshiko](https://netrunnerdb.com/en/decklist/92519) inspired letting players mix The Twinning, Bling and access payoffs across Anarch identities. [MuslihaT](https://netrunnerdb.com/en/decklist/99237) offered a different way to build around events and icebreakers. Heist has its own 30-card decks and an opening guarantee, so the packages need to work with two fixed cards and three random draws.

## How long does a collection take?

In 72 automated Security I careers, the pilot finished 2,630 heists. It prioritized unfinished mastery and factions with fewer raid wins, picked its Runner before drawing the Corp, and gave new loot extra weight when choosing a route. It used no contact invitations. A loss still counted for recruitment and banked won raids. Each profile was validated after every debrief.

| Milestone | Median heist | Earliest to latest |
| --- | ---: | ---: |
| All three factions | 2 | 2–2 |
| Six Runners | 7 | 6–11 |
| Eight shared loot kits | 7 | 7–9 |
| First mastery kit | 8 | 4–21 |
| Nine Runners | 13 | 11–22 |
| Twelve Runners | 24 | 22–35 |
| Six mastery kits | 25 | 14–35 |
| All twelve mastery kits | 36 | 29–48 |

An earlier 12-raid requirement for the fourth recruit produced a median of 17.5 heists across 24 careers. Raising it to 18 put the last recruits well beyond the shared loot collection while preserving the early unlocks. The final recruit also requires a finale win as the third Runner. These figures measure a pilot deliberately chasing unlocks. They do not predict a new player’s pace. All mastery requires at least 24 finale wins in distinct Runner and Corp matchups.

## Are mastery kits automatic upgrades?

Each of 192 deals per security level ran twice for each Runner, once with a sampled shared starter and once with their own mastery starter. Each pair used the same seed, Corp, Runner and district. Changing the starting signature also changes which loot can appear, so this measures the full heist including route and equipment decisions.

| Security | Shared wins | Mastery wins | Only mastery won | Only shared won |
| --- | ---: | ---: | ---: | ---: |
| I | 1,782/2,304 (77.3%) | 1,743/2,304 (75.7%) | 286 | 325 |
| IV | 885/2,304 (38.4%) | 861/2,304 (37.4%) | 361 | 385 |

On 128 further deals per tier, each Runner tried all four mastery kits in their faction. That gives 12,288 complete attempts. With Hoshiko, Bling won 103 at I and 60 at IV, versus 87 and 53 with The Twinning. Arissana won 108 and 45 with Endurance versus 92 and 36 with Muse. PAN-Weave led all four Criminals at both tiers. A second set of 128 deals per tier repeated the full comparison with a new seed prefix. PAN-Weave led six of the eight Criminal rows. At I, Mercury won 106 with Malandragem against 97 with PAN-Weave. At IV, MuslihaT won 48 with Masterwork against 34 with PAN-Weave. Bling’s advantage for Hoshiko also reversed at I (86 versus 90 with The Twinning). Across both passes, the pilot favored PAN-Weave and Endurance overall. These are useful balance leads, with substantial uncertainty about close rankings and how well the pilot handles complex installations. Human balance remains an open question.

We also tried forcing the original supports into the finale. Sable dropped from 107 to 85 wins in 144 Security I deals. Always pinning Slap Vandal improved Arissana from 92 to 107 at I but fell from 41 to 37 at IV. We kept the ability to pivot, without forcing a personal pin or locking the starter package.

## Repeat the comparisons

Run the [roster benchmark](../heist/rosterBench.ts) from the game directory. Each command writes a CSV to standard output. Use the same seed prefix across difficulties to pair deals. The faction commands below run the second sample. The optional offset starts a new slice of the same seed sequence.

```sh
./with-bun bun heist/rosterBench.ts career nightshift-1 72
./with-bun bun heist/rosterBench.ts base nightshift-1 192
./with-bun bun heist/rosterBench.ts top nightshift-1 192
./with-bun bun heist/rosterBench.ts base family 128 0 faction
./with-bun bun heist/rosterBench.ts top family 128 0 faction
```

In career mode, take each profile’s first debrief reaching each threshold before computing medians. In the paired modes, group by seed and Runner. Each pair in the default mode lists the shared signature first. In faction mode all four starters use the same deal. A flatline can end the attempt before Headquarters. Installation counts track whether the first card was installed during each job, which excludes events. The separate pin and support trials were exploratory variants.
