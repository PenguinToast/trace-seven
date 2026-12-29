# Faction sparring

After the teaching games, open **Skirmish**, select **Standard** and choose **Faction sparring**. Pick a faction on each side. **Guide & decklist** shows your opening plan and the opponent’s cards. Switch seats to try the same matchup from the other side. In Multiplayer, select a deck that meets the room’s rules. The workshop can export a list or save your own version.

| Current format | Shortcuts in Skirmish |
| --- | --- |
| Standard | Faction sparring and [Advanced sparring](#advanced-sparring) |
| Startup | [Startup sparring](#startup-sparring) and Faction sparring |
| Eternal | [Faction sparring with Beyoken’s decks](#eternal-sparring) |
| Reboot | [Reboot preconstructed](REBOOT.md) |

The [format selector](ui/practiceRules.ts) checks the whole set against the chosen pool and list before offering the shortcut. Under [earlier rules](FORMATS.md), an individual list can still be playable when the full set is unavailable. Each sparring set has four Corp and three Runner lists. Difficulty changes how the opponent plays while leaving its deck intact.

The [first Corp decks](data/sparringCorp.json) have 44 cards and 18 agenda points each. The [Runner decks](data/sparringRunner.json) have 40 cards each. These seven teaching lists use System Gateway and Elevation and meet both current competitive ban lists. Play to seven agenda points, with normal flatline and R&D exhaustion rules.

## First matchups

| Faction | Deck | Try this |
| --- | --- | --- |
| Anarch | Wrecking Crew · Loup | Trash a non-agenda on top of R&D with Gourmand. With a fresh card on top, a second run might find an agenda. Save duplicates to pay for Carnivore. |
| Criminal | Duty Free · Zahya | Stack Docklands Pass with Jailbreak on your first HQ breach. Use Red Team on an open central to fund a second run. Claim Zahya’s payout on the HQ or R&D run with the most accesses. |
| Shaper | Sleight of Hand · Tāo | Build a full rig and shift costly ice away from R&D. Start the run from Conduit for extra accesses. Cash out Fermenter before the Corp purges your virus counters. |
| Haas-Bioroid | Overtime · Precision Design | Tax clicks with bioroids and Manegarm Skunkworks. With 7 credits and a fresh turn, use Nanomanagement to install, advance and score Project Ingatan. Recover Nanomanagement with your identity. |
| Jinteki | False Bloom · Restoring Humanity | Make Urtica Cipher and an agenda look alike. Spend cards from HQ on Anoetic Void to stop a run, then collect income for a facedown card in Archives. |
| NBN | On the Record · Reality Plus | The first tag each turn buys money or cards even if the Runner clears it. After a successful run, Public Trail and Retribution can take a breaker out of play on your turn. |
| Weyland | High Rise · Built to Last | Use your first advancement on a fresh card to fund the next one. Grow a Pharos to secure the remote or score Greenmail directly from HQ. |

For a first pairing, try Zahya against Precision Design. You can see why protecting HQ matters even when the Corp has built a scoring remote. To practice reading a bluff, try Loup against Restoring Humanity. Check how many cards will remain in your grip **after** the ice. Net damage equal to your grip empties it. One more card of damage flatlines you.

**Tāo against Reality Plus.** When you can, move costly ice off R&D and make two cheap Conduit runs in the same turn. The second breach can reach a fresh card even if the first showed you nothing worth taking. Budget a click and 2 credits per tag before you commit. Ending untagged protects your breakers from Retribution, though Public Trail can give you another tag on the Corp's turn.

**Zahya against Built to Last.** If Pharos makes HQ expensive, a Red Team run on an open Archives can pay for your attack on the scoring remote. Once either player has 4 points, count your cards and credits *after* your final play. Even an untagged Runner can lose to Measured Response after a successful run. Four cards let you absorb the hit. Eight credits let you prevent it.

## How to defend against Criminal

**Reality Plus.** Consider what Zahya can reach if you trash her fracter. If no barrier stands in her way, removing Docklands Pass may save an agenda instead. After a successful run, play Public Trail before scoring Orbital Superiority. If Zahya takes the tag, scoring deals 4 meat damage. If you need to trash a breaker instead, the 2-credit payout for the first tag can fund Retribution even if Public Trail emptied your bank.

**Restoring Humanity.** Count how many times Zahya can run your remote. Every activation of Anoetic Void takes 2 credits and 2 cards in HQ. Use a spare click to draw a second expendable card before you give the Runner a turn. When you score Longevity Serum, keep your ice and upgrades. You can shuffle surplus agendas back into R&D.

**Both Corps.** An open R&D can supply credits as well as agendas. A second affordable layer can make repeated runs too expensive. Watch for Red Team before committing spare ice to Archives. Wait until the start of your turn to rez Nico Campaign so you keep your credits if the Runner trashes it before the first payout.

## Startup sparring

Choose **Startup** in Skirmish to try [seven decks built for the Vantage Point pool](data/startupSparring.json). Each uses a different identity from the Faction and Advanced decks. The Corps have 49 cards and 20 agenda points each. The Runners have 45 cards each. Switch to **Faction sparring** to keep both factions and use the smaller Gateway and Elevation lists. **All decks** lets you change just one seat. In the workshop, filter by **Startup** or search for **Startup sparring**.

For a first game, try **Vic against LEO**. Run HQ with Tailgate early enough to try again if LEO sacrifices a bioroid. If LEO lets you through, decide whether the extra card from Rotary is worth a tag. Swap sides and see how long you can hold the same server.

| Faction | Deck | What to try |
| --- | --- | --- |
| Anarch | Bad Press · Ryō | Play Take a Dive and let Stick and Poke’s extra subroutine fire. Get through and the Corp loses a card from HQ and takes bad publicity. Check your grip before the encounter. |
| Criminal | Hot Tip · Vic | Use Transfer of Wealth to steal the Corp’s rez money. Take a tag for an extra access with Rotary when you can spare the click and credit to clear it. |
| Shaper | Second Sight · Hiram | Install hardware before choosing a server. If the top card of R&D looks unpromising, spend a Devadatta Drone counter to see the next one too. |
| Haas-Bioroid | Severance Pay · LEO | Let the Runner spend clicks breaking a bioroid, then trash it to end the run. Bring it back with Retirement Plan. |
| Jinteki | Office Hours · Méliès U | Secretly predict the first successful central run. Guess right and you can change the top of R&D before the Runner gets there. |
| NBN | Damage Control · Editorial Division | Use the bad publicity from Vulture Fund to find Luana Campos. She can turn a free credit on every run into income and a card for you. |
| Weyland | Hidden Dividend · The Zwicky Group | Advance a faceup Sacrifice Zone Expansion to fund a four-point turn. After scoring it on a later turn, spend your last click and 10 credits on Myōshu. |

**Vic against Editorial Division.** More ice on HQ makes Tailgate cheaper. Count the tags before taking another one with Rotary. Vic can clear one tag per turn, but a single tag left over lets the Corp play Retribution. As the Corp, consider fetching it with your identity on the Runner’s turn.

**Hiram against Méliès U.** If you spot an agenda on top of R&D, a successful Archives run can flip the identity before you commit to R&D. Watch for Spin Doctor. Drawing two cards can move that agenda to HQ, giving you a reason to change targets.

**Ryō against LEO.** Letting one subroutine fire earns nothing if LEO ends the run. Try the remote early enough to go back after the Corp sacrifices a bioroid. Save a click to steal Méliès City Luxury Line.

## Advanced sparring

Ready to try another way to play your faction? Switch to **Advanced sparring** in Skirmish. Both seats keep their factions and get new identities. The rules and score target stay the same. Each Runner has 45 cards, each Corp 49 cards and 20 agenda points. The [seven lists](data/advancedSparring.json) use the full Standard card pool and obey the Standard ban list.

Use **All decks** to play across sets, for instance to defend against a mid-run install with a Corp you already know. Both sets have an opening guide and advice on facing the opponent. They’re available in Standard multiplayer rooms with or without the current list. Search for “advanced” in the workshop to find, copy or export these lists.

| Faction | Deck | Try this |
| --- | --- | --- |
| Anarch | Fault Line · Esâ Afontov | Install Marrow to take core damage and trigger sabotage. On a later turn, play Finality for another sabotage and a four-card R&D breach. Look for trashed agendas in Archives. |
| Criminal | Blind Spot · Mercury | Install Swift. Make S-Dobrado your first run event of the turn. At threat 4, spend the click Swift gives you to bypass a second piece of ice. Derez one with Capybara. Get an extra access on HQ or R&D if you broke no subroutines. |
| Shaper | Wet Paint · Arissana | Wait for the encounter, then install Self-modifying Code from the grip with your identity. Trash it to find the breaker you need. The breaker stays after the run. |
| Haas-Bioroid | Fourth Shift · MirrorMorph | Start with 6 credits. Take a credit, install Project Ingatan and play Nanomanagement. Use the identity’s bonus action to advance. Advance twice more and score. |
| Jinteki | Gene Bank · AU Co. | When you rez Anemone on the Runner’s last click, trash Fujii Asset Retrieval from HQ. Score Regenesis on your turn *before* anything else goes to Archives to claim both agendas. |
| NBN | Prime Time · Epiphany Analytica | Arrange R&D with Federal Fundraising. Spend a power counter to install Kingmaking from R&D with your identity. Before installing anything from HQ, use The Holo Man to place three counters. Advance once more, score and add a 1-pointer from HQ. |
| Weyland | Controlled Demolition · BANGUN | Install an agenda faceup. A Runner who accesses it takes meat damage and a tag. If you score instead, use Malapert Data Vault to find the missing piece of a tag-and-damage combo. |

## Eternal sparring

Choose **Eternal** in Skirmish. **Faction sparring** switches to Beyoken’s decks and keeps your chosen factions. Pick a faction for each seat, inspect the lists and switch sides to try the same matchup. You can also find the decks in the workshop or select one in any room where it is legal.

Beyoken published these teaching decks in January 2018, before Eternal began. The [bundled lists](data/eternalSparring.json) preserve every identity and card count and use Eternal 26.03 as their saved edition. All seven pass every archived Eternal pool and list, including the early MWLs and the later points limits. They have deck summaries in place of written opening guides.

- **Corp** · [Architects of Tomorrow](https://netrunnerdb.com/en/decklist/3a3e98b7-9aeb-4b86-b82c-58d255e4e443), [Personal Evolution](https://netrunnerdb.com/en/decklist/f1c24200-3f4f-425d-acfb-185da3663bf4), [Controlling the Message](https://netrunnerdb.com/en/decklist/dcbffbf7-eb45-43fd-98cd-501c956a2c78), [Building a Better World](https://netrunnerdb.com/en/decklist/9c3ebdcf-3a99-473e-87a8-061bea9a5cea)
- **Runner** · [Alice Merchant](https://netrunnerdb.com/en/decklist/4050bcea-d383-4aaa-aa5c-0317a1c5076c), [Leela Patel](https://netrunnerdb.com/en/decklist/eb96f868-68d6-41d9-876f-60c429debf8d), [Hayley Kaplan](https://netrunnerdb.com/en/decklist/bdae6ae9-29cc-4834-8e20-970a305aa48a)

## Paired pilot and deck check

When a list changes, update its opening guide, the advice for playing against it and the [translated text](TERMINOLOGY.md#reviewing-a-change). Check the examples against the active printing and count the actions and credits required. Run [the practice selection tests](tests/ui/practiceRules.test.ts) to check format changes, saved copies and both seats.

To replay Startup deals with both Hard pilots, run the [native comparison](rust/AI.md) from `game/rust/` in a POSIX shell. Set `RESULTS_PARENT` to a durable directory outside the checkout. Using the same AI in both seats and both versions gives three copies of each result. Count only the `old` result from each row.

```sh
python3 -B ../bench/scratch.py "${RESULTS_PARENT:?}" sh -ec '
  python3 -B ai/paired/run.py ai --extended --seed startup-verify --rounds 1 \
    --corp startup-hb --corp startup-jinteki --corp startup-nbn --corp startup-weyland \
    --runner startup-anarch --runner startup-criminal --runner startup-shaper \
    --output "$TRACE7_RESULTS/deals.jsonl"
'
```

One round exercises the twelve pairings. The seed includes the round and both preset IDs. For deck comparisons, keep the pilots fixed and compare the same deals across revisions. Reserve fresh deals for checking the selected lists.

### Startup matchup check · December 29, 2026

The table shows **Corp wins**, with **Neural first and Hard second**. Each matchup had 80 Neural games and 400 Hard games. Both seats used the same pilot, Smart play and knowledge of the two decklists. Each pilot saw only its own seat’s view of the game. All games finished. At these sample sizes, a pairing near 50% has a rough 95% margin of ±11 percentage points for Neural and ±5 for Hard.

| Corp | Ryō | Vic | Hiram | All Runners |
| --- | ---: | ---: | ---: | ---: |
| LEO | 65.0 / 53.5 | 51.3 / 45.3 | 45.0 / 47.8 | 53.8 / 48.8 |
| Méliès U | 58.8 / 56.0 | 57.5 / 63.0 | 36.3 / 55.3 | 50.8 / 58.1 |
| Editorial Division | 41.3 / 41.0 | 42.5 / 34.3 | 47.5 / 56.0 | 43.8 / 43.8 |
| The Zwicky Group | 57.5 / 54.5 | 37.5 / 52.3 | 41.3 / 50.0 | 45.4 / 52.3 |
| **All Corps** | **55.6 / 51.3** | **47.2 / 48.7** | **42.5 / 52.3** | **48.4 / 50.7** |

Neural caught a fast LEO build that won 73 of 96 development games, while Hard won 211 of 408. We slowed its scoring, gave Ryō more ways to find breakers and strengthened NBN’s economy and tag punishment. For the Hard results above, use 400 rounds of `startup-verify` without NBN. Run `startup-nbn` alone with `startup-confirm` for its three matchups, which changed last. The separate Medium check found 710 Corp wins in 1,200 games.

We also played the first 24 deals of each pairing twice, switching pilots between games and using the server’s policy sampling on both sides. Neural won 184 of 288 games as Corp and 175 as Runner, for 359 of 576 overall. It won both sides of 107 deals and Hard won both sides of 36.

Human players may find different lines. Neural installed Luana Campos in 230 of its 240 NBN self-play games. Hard never installed her. Neither pilot used Stick and Poke or Retirement Plan in self-play. In two separate scripted games, LEO recovered the same Bumi it had trashed to end a run, and Ryō took damage from Stick and Poke before a successful Take a Dive run on HQ. Those games are excluded from the table.

### Earlier balance studies

The [recorded comparison](bench/sparring-balance-04.csv) measured the two modern sets at `258abc7ea` against `4d23aacb1`. Each matchup had 360 paired Hard deals, with a further 300 per matchup after freezing the lists. The independent check found Corp wins in 49.7% of Faction games and 51.5% of Advanced games. Individual matchups varied. These results describe the pilots tested then and exclude Eternal. They do not establish human balance.

See [the original matchup tables, deck changes and reproduction steps](https://github.com/PenguinToast/trace-seven/blob/f2e521aba761446bb15f295ac18d228adaf603a7/game/SPARRING.md#paired-pilot-and-deck-check) for the full study and earlier trials. The earlier [advanced deck results](bench/advanced-balance-03.csv) and [faction deck results](bench/sparring-02.csv) are also available locally.
