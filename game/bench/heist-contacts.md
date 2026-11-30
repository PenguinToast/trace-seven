# Safehouse, contracts and loan cards

An invite changes one site, keeps all three loot and system offers, and opens at most one extra card in the six-slot editor. The two original signatures for a supplier still unlock separately. Publishing an Audit first recruits the Journalist and unlocks their loan in one step. Completing a contract and winning Headquarters also records the highest tier won for that contact. Leaving the site alone never awards a loan.

## What changed in playtests

The first prototype asked for an extra server after the primary job. On 240 development deals per contact at III–IV, the pilot got the bonus on only 4.6% of Courier jobs, 3.3% of Technician jobs and 5.8% of Dockworker jobs. The pilot was finishing the ordinary job and walking away because the new target required another breaker. The Fence already had a viable route to Archives.

For the Courier and Technician we moved a matching breaker from the deck to the opening hand, with the usual install cost. We also taught the pilot to factor an in-hand breaker into its exit choice. On the same maps, the bonus rose to 80.8% and 58.3%. Giving the Dockworker a killer in hand reached only 7.9%. The Relay rotates ice types and has only two turns, so the Archives guard now matches the HQ guard for that contract. This improved the value of learning the main ice class and borrowing the right breaker.

## Fresh contract comparison

1,200 new draws, 240 per contact, split across all 12 matchups and III–IV. The pilot plays the contract site first. The standard branch keeps the same three sites, loot, systems and opponent but plays the normal job there. The contract branch plays the new objective. A third branch has earned that loan already and pins one copy in its finale opening grip, dropping the last preset slot. All branches reach for the same second job, use adaptive finale loadouts and include failed prep attempts.

| Contact | Standard bonus | Contract bonus | Win standard | Win contract | Win with loan pinned | Pinned vs contract, points |
|---|---:|---:|---:|---:|---:|---:|
| Courier | 69.6% | 77.5% | 38.3% | 40.4% | 47.1% | +6.7 ± 6.8 |
| Technician | 30.4% | 59.6% | 42.9% | 42.9% | 37.5% | −5.4 ± 6.5 |
| Dockworker | 54.2% | 43.8% | 40.4% | 40.0% | 37.9% | −2.1 ± 6.9 |
| Fence | 34.2% | 83.3% | 41.7% | 49.2% | 45.4% | −3.8 ± 7.4 |
| Journalist | 51.2% | 43.8% | 35.4% | 39.6% | 38.3% | −1.2 ± 6.5 |

The Fence is the easiest bonus and looks strong against its ordinary Lab. The Relay bonus is closer to the Audit in difficulty. Always pinning a loan does not have a reliable advantage. A player can leave the loan in the pool or build around it. A good follow-up test would choose support cards and targets to exploit each loan, especially Window of Opportunity. The pilot was not trained on optimal loan builds. Intervals are 1.96 times the standard error of the paired differences, without multiple-comparison adjustment. These numbers compare jobs and pins on one route, not the value of being able to pick any of five contacts.

## How quickly do the rewards arrive?

60 simulated careers of 28 attempts each. Each keeps one matchup, with five careers per matchup. The planner prioritizes natural Audit when the Journalist is missing, then a supplier without a loan, then new loot. It uses the suggested signature and highest unlocked tier. The first attempt uses Warehouse then Lab. A loss banks any completed contract and one eligible signature. The policy stops inviting after it has every loan, so this trial does not estimate the time required to clear all contracts at IV.

- The median first loan arrived on attempt 4. All 60 careers unlocked all eight signatures, at a median of 10 attempts.
- The median fifth loan arrived between attempts 13 and 14. Fifty of the 60 earned every loan by attempt 28. Ten were still missing at least one. The median treats missing milestones as later than 28.
- During the first ten attempts, 269 of 338 losses (79.6%) earned a new signature or loan. These are bot careers, with no human retention or session-length data.

## Reproduce

Run in the game directory. Each CSV contains raw outcomes and no saved player data.

```sh
node heist/contactBench.ts final-favors-v7 1200 > /tmp/contact.csv
node heist/collectiveBench.ts career-invite 60 28 > /tmp/collective.csv
```

Group contact rows by contact and arm. Pair by i to estimate the lift from pinning a card. Group career rows by i to find the first attempt to hit each unlock threshold. The two development variants are superseded by the current opening and Relay guard settings.
