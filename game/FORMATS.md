# Deck legality

The deck workshop, skirmish and multiplayer use the same offline rules. The server checks both decks before a game starts. A deck keeps its saved card pool and list. Playing under different room rules can require edits. Existing matches and replays keep their original decks.

## Active lists

The **Current rules** option follows the catalog shipped with the game. Calendar dates alone never switch the active list. The bundled NSG snapshot was checked against [Null Signal Games](https://nullsignal.games/players/supported-formats/) and NetrunnerDB on November 25, 2026.

| Format | Card pool | Restrictions |
| --- | --- | --- |
| First game and Boosted starter | Exact teaching lists, including the teaching identities | None |
| Startup | System Gateway, Elevation and Vantage Point | [26.09](https://nullsignal.games/blog/startup-balance-update-26-09/), effective September 21, 2026. 5 bans. |
| Standard | Startup sets plus Ashes, Borealis and Liberation | [26.08](https://nullsignal.games/blog/standard-balance-update-26-09/), effective August 1, 2026. 32 bans. |
| Eternal | FFG and NSG constructed sets through Vantage Point | [26.03](https://nullsignal.games/blog/eternal-point-list-update-26-03/), effective March 2, 2026. 7 bans and a 7-point budget. |
| Reboot | Rebalanced Core through Data and Destiny plus the releases through New Normal | No additional list. Printed limits still apply. |

New decks, new rooms and Skirmish default to current **Standard**. Choose **Startup** for the smaller tournament pool. **Eternal** includes earlier releases. Open **Other rules** in room or Skirmish setup to choose a preset teaching game.

Hover over a current format, focus it with the arrow keys or press and hold for a short explanation. Select the info button beside the chosen format to see the included sets, number of legal designs, any restrictions and a link to the format guide or Reboot Project. Select a banned or restricted card to inspect it.

The format menu remembers the last successful setup separately for standalone decks (including imports), rooms and Skirmish. Accounts sync these choices. Guests keep their workshop and Skirmish choices in the browser. Opening the menu, cancelling a draft switch, editing a saved deck or building for a seat leaves the standalone preference alone.

Selecting a current format makes future setups follow that family’s newest pool and regular list. **Pin these rules** saves the exact edition, even if it matches today’s rules. Old room preferences also retain their edition until you choose a current format. The [preference](ruleChoice.ts) resolves to an exact format ID for the deck, room or match. No update automatically changes a saved deck, room, game or replay.

Skirmish applies the chosen rules to both seats without editing saved decks. To play across editions, open **Other rules** at the bottom of the format dropdown, select **Each deck’s own format** and apply the change. Cancel leaves the previous rules untouched. **Test** from the workshop uses the selected deck’s edition when a legal opponent is available and otherwise lets each deck use its saved rules. A test leaves the usual Skirmish preference alone unless you explicitly change the rules.

Older decks and rooms may use System Gateway alone (`system_gateway`) or Gateway + Elevation (`core`). Both retain their original pool with no tournament bans or Startup agenda cap. You can keep the original edition when editing these decks. Neither pool is offered for new decks or rooms.

Under Startup 26.09, a Corp deck may include up to four agendas with a printed value of three or more points. Count each copy. NBN: Reality Plus is legal in both Startup and Standard.

A ban applies to all printings of a card, including identities. A design with no printing in the selected pool is ineligible even if absent from the ban list. The two teaching identities are exclusive to the fixed decks. See [registration by product](CARD_COVERAGE.md).

## Playing Reboot

Select **Reboot** in the workshop, Skirmish or room setup. Switching from a sparring deck in Skirmish picks the simplest Reboot deck for that faction when possible. Choose **Reboot preconstructed** or tap either deck name to browse the [Reboot Project's 25 lists](REBOOT.md#preconstructed-decks). **Deck details** shows the game plan and the project's complexity rating from 1 (simplest) to 4 (most complex). Open **Guide & decklist** for more advice. **All decks** always opens the full picker for your side, including any saved decks.

The [Reboot Project](https://sites.google.com/view/netrunner-reboot-project/) rebalances earlier sets and adds new designs. The [New Normal pool](data/rebootPools.json) follows the [Reteki catalog](https://nrdb.reteki.fun/) and includes all six releases from Reflections through New Normal. The edition ID is `history:reboot-new_normal:`. **Other rules** can pin this edition. Null Signal Games rulings take precedence wherever the two rulesets differ. All formats use the same engine.

A patched card has its own design ID. In Reboot, the patch uses the familiar title and the ineligible original is marked **(FFG)**. When browsing the full catalog or playing against another format, **(Reboot)** identifies the patch. Unchanged designs keep their existing IDs and art. Standard, Startup, Eternal and Unlimited exclude Reboot-only cards. Changing a saved deck’s format keeps the exact designs in the deck and flags ineligible ones.

The six Collaboration agendas belong to both of their printed factions. Either faction can include them, unless the identity excludes the other faction. For example, Custom Biotics cannot import a [Haas-Bioroid and Jinteki collaboration](https://nrdb.reteki.fun/en/rulings#52016). Gandiva limits each two-point agenda to two copies, or fewer if the agenda has a stricter limit.

When pasting plain text from RetekiDB, select Reboot so bare names resolve to the eligible designs. A public RetekiDB link or a marked Trace Seven list identifies the edition automatically. Copy a Reboot deck to the [RetekiDB importer](https://nrdb.reteki.fun/en/deck/import) with its English titles and one format footer. See [Sharing Reboot decks](REBOOT.md#sharing-reboot-decks) for printing codes and mixed drafts.

## Playing an earlier format

Open **Other rules** and choose a **Card pool** (**Through** for Eternal) by the release that introduced it. The pool includes earlier sets retained at that rotation. Where restrictions apply, choose a list from the updates used with that pool, or **No list** to play the same cards without tournament restrictions. Selecting a new pool defaults to its latest regular list. Reboot has one edition and no separate list selector. Changing either choice preserves the cards in the deck. Check the deck for issues before playing.

| Family | Earliest pool | Pools through Vantage Point | Distinct lists |
| --- | --- | ---: | ---: |
| Standard | Core Set, September 2012 | 70 | 35 |
| Startup | System Gateway, March 2021 | 8 | 7 |
| Eternal | Magnum Opus, November 2018 | 15 | 11 |

A design qualifies if any of its printings was in the selected pool. Use any art for that design. For example, Revised Core retained Sure Gamble but dropped Account Siphon. Adding a reprint can leave the number of eligible designs unchanged. At **Vantage Point**, **Standard → No list** keeps the Open NSG rules (`open`), and **Eternal → No list** keeps Unlimited (`unlimited`). Choosing No list leaves ordinary deck construction rules in force.

Play uses the current game engine, timing rules and card text. The archive covers deck construction. It cannot reproduce every historical erratum, local event date or experimental tournament. Boxed sets and teaching decks keep their own rules. The separate tournament formats Snapshot and Random Access Memories are outside this archive.

### Ready-made Skirmish matchups

Every selectable pool and list has legal presets for both seats. From Revised Core through Salvaged Memories, Skirmish suggests these [Standard tournament pairs](data/historicalStandard.json). Switching editions moves an intact pair together. If you mix decks or bring a saved deck, each legal selection stays in place. Open either deck name and choose **Historical Standard** to see the other eligible lists. In **Eternal**, the same **Faction sparring** tab offers [Beyoken’s seven decks](SPARRING.md#eternal-sparring).

These are suggested opponents, with links to the original NetrunnerDB publications and their publishers. The [AI tour](AI.md) supplied the identities and card counts. Only the display names and saved edition changed. Each row covers the listed updates where offered. **No list** uses the same pair, with the 2020 Worlds pair for Uprising.

| Pool and list | Corp | Runner | Try this as Runner |
| --- | --- | --- | --- |
| Revised Core through Sovereign Sight · MWL 2.0 | [Stinson CI](https://netrunnerdb.com/en/decklist/7c54fc80-5de7-4372-8f15-cd94d3035123) (chaosjuggler) | [Laguna Hayley](https://netrunnerdb.com/en/decklist/7a533a74-68c0-4d74-8a53-0e424123e7c0) (chaosjuggler) | Clot can stop a score from HQ. |
| Down the White Nile through The Devil and the Dragon · MWL 2.0 or 2.1 | [Temples NEH](https://netrunnerdb.com/en/decklist/538cf6e1-1828-40f0-a39f-00117392a005) (Yukon) | [RNG Key Adam](https://netrunnerdb.com/en/decklist/bacfab60-09dc-4227-ad5b-fac11bb6f3d4) (Yukon) | Look at the top of R&D with Find the Truth before naming a number. |
| Whispers in Nalubaale through Kampala Ascendent · MWL 2.1 | [Palana Scarcity](https://netrunnerdb.com/en/decklist/bfa403e3-d4a9-42ff-970c-d45e87cdb014) (RotomAppliance) | [419 Nexus](https://netrunnerdb.com/en/decklist/0d0a9427-da76-4755-81d1-9f687ad938d1) (SeIverin) | Use Security Nexus to bypass expensive ice. |
| Reign and Reverie · MWL 2.1 or 2.2 | [Trust the Process CtM](https://netrunnerdb.com/en/decklist/27b844d9-9efb-4e3c-b875-7c905446e657) (Nemamiah) | [Gooseberry MaxX](https://netrunnerdb.com/en/decklist/9aebe754-16bd-4cd2-93ac-a5183712e615) (Nemamiah) | Trash assets without letting the Corp turn tags into an agenda swap. |
| System Core 2019 · MWL 3.0 or 3.1 | [Super MWL Tree (Mti)](https://netrunnerdb.com/en/decklist/72c48286-91df-4a28-ac51-d9a2ba5ef34f) (RotomAppliance) | [Scamshop 419](https://netrunnerdb.com/en/decklist/7911fe42-a147-471f-8347-157c1665c90c) (RotomAppliance) | Keep credits for ice Mti can install during a run. |
| Downfall through Magnum Opus Reprint · MWL 3.1–3.3 | [EigenHarpoon Blue Sun](https://netrunnerdb.com/en/decklist/84103d58-eb11-4302-80dd-9a9b256241d0) (Drago) | [Papercut Val](https://netrunnerdb.com/en/decklist/af260ec8-b82c-46d3-ab37-ee033a58488e) (AngelVerve) | Break every subroutine on ice rezzed with Oversight AI before Blue Sun can return it to HQ. |
| Uprising Booster Pack · MWL 3.4 | [Asa](https://netrunnerdb.com/en/decklist/5bf3eb4c-87e0-4800-abe7-f6b475d9cf5a) (Pinsel) | [Trash Panda Freedom](https://netrunnerdb.com/en/decklist/2260285e-7a0d-434e-933b-a2c87dd0037f) (JackMade) | Spend virus counters to trash the Corp’s scoring tools. |
| Uprising · MWL 3.4 or 3.4b | [Daansgebak RP](https://netrunnerdb.com/en/decklist/2c4797ea-f22e-4729-95d7-21c6dff8727f) (percomis) | [OK, BOOMERang Geist](https://netrunnerdb.com/en/decklist/9680cbe2-bb19-4733-87d2-ecfc5e0a3f5d) (Pinsel) | Run a central first, then use disposable breakers to reach a remote. |
| Uprising through Salvaged Memories · Ban List 20.06 or 20.09 | [Sportsmetal](https://netrunnerdb.com/en/decklist/e8c1d85b-137c-49ac-a512-79007e99a7d0) (Limes) | [Imp-pressive Hoshiko](https://netrunnerdb.com/en/decklist/1f69c1b3-a9eb-4af9-b41c-97b3087b96ee) (Limes) | Use Imp on combo pieces before Sportsmetal gains extra clicks. |

Skirmish checks both decks against the selected pool and list before recommending a pair. For example, the 2020 Worlds Runner uses Labor Rights and Paperclip, two distinct restricted designs under MWL 3.4b. The [20.06 ban list](https://nullsignal.games/blog/ban2006/) permits them together. The [server regression test](rust/server/src/native/rooms/deck/presets.rs) enumerates the supported editions and starts each pairing on both sides using only built-in decks.

### What counts against a limit?

- [NAPD MWL 1.0 and 1.1](https://images-cdn.fantasyflightgames.com/filer_public/fa/f6/faf65295-b264-4547-a014-d0da3cbb1e25/adn_tournament_regulations_v111_text_version.pdf#page=16) lower the identity’s influence limit for each listed copy, down to a minimum of 1. [MWL 1.2](https://images-cdn.fantasyflightgames.com/filer_public/c1/06/c1067a80-de92-4c82-bc44-5a90d0cca316/adn_mwl_v12.pdf) adds universal influence for each listed copy, even in faction and in addition to ordinary influence.
- A restricted list allows one distinct restricted design, up to its copy limit. Bans cover every copy and can include identities or a whole subtype. For example, Standard 20.06 through 24.12 ban the Current subtype.
- Startup’s agenda cap depends on the list. Count each copy worth at least 3 printed agenda points. Vantage Point began with a cap of 3 in 26.03. The later 26.04 and 26.09 updates allow 4.
- [Eternal points](https://nullsignal.games/players/supported-formats/) count once per distinct design, including the identity. In 26.03, three Account Siphons together cost 3 points. Adding Rumor Mill costs 4 more and reaches the 7-point limit. The early Eternal MWLs used bans without a points budget.

### Sources and date conventions

The [pinned NetrunnerDB archive](https://github.com/Null-Signal-Games/netrunner-cards-json/tree/dd06164a17d19fd798a00c4d6f18d49074f30e61/v2) supplies the sets, printings, rotations and dated lists. Broad rotation pools sometimes include cards released years later. Each release therefore gets its own fixed set of eligible printings. Standard uses competitive dates where known. Startup and Eternal generally use release dates. Dates identify the edition and may differ from local availability or casual legality.

- Standard uses the first rotation date for Revised Core and adds Magnum Opus at System Core 2019. [Downfall](https://nullsignal.games/products/downfall/), the [Uprising Booster](https://nullsignal.games/blog/mwl34/) and the [Midnight Sun Booster](https://nullsignal.games/products/midnight-sun-booster-pack/) enter before their cycles’ rotations. The cutoffs include the published competitive dates for [Uprising](https://nullsignal.games/blog/uprisingrelease/), [Parhelion](https://nullsignal.games/products/parhelion/), [The Automata Initiative](https://nullsignal.games/products/the-automata-initiative/), [Rebellion Without Rehearsal](https://nullsignal.games/products/rebellion-without-rehearsal/), [Elevation](https://nullsignal.games/products/elevation/) and [Vantage Point](https://nullsignal.games/products/vantage-point/). [Sunset](https://nullsignal.games/blog/introducing-sunset/) was an optional experiment during The Automata Initiative.
- [Startup began with System Gateway](https://nullsignal.games/blog/introducing-startup-format/). The two [24.01 bans](https://nullsignal.games/blog/startup-ban-list-24-01/) rotated out in March 2024. The new [24.09 restrictions](https://nullsignal.games/blog/startup-balance-update-24-09/) began in September. [Startup 26.04](https://nullsignal.games/blog/startup-balance-update-26-04/) keeps NetrunnerDB’s `startup_balance_update_26_05` ID despite its incorrect version label.
- The archive restores Eternal MWLs [1.0](https://nullsignal.games/blog/mwl-3-0/), [1.1](https://nullsignal.games/blog/mwl-3-1/) and [1.2](https://nullsignal.games/blog/mwl32/). Eternal [Points List 1.0](https://nullsignal.games/blog/iterating-on-eternal/) was a playtest. [25.04](https://nullsignal.games/blog/eternal-point-list-update-25-04/) restored the ordinary copy limit for AstroScript Pilot Program with Elevation. The historical one-copy limit follows the list here, including NAPD MWLs 1.1 and 1.2. [26.03](https://nullsignal.games/blog/eternal-point-list-update-26-03/) assigns Ritual one point, missing in the raw data.

## Using the shared rules

- Store a [rule choice](ruleChoice.ts) for a preference. Use `validChoice` for its context and `chosenFormat` to resolve it when creating a deck or room. Keep that exact ID on the saved object. Resolve editions through [`formatSpec` and `formatId`](catalog.ts) so legacy aliases keep working.
- Use [`cardLegality`, `cardRestrictions` and `deckIssues`](catalog.ts) for eligibility, restrictions and complete deck checks. A card’s `formats` array is incomplete for historical editions and shared Reboot designs. A legal card can still put a deck over budget. Preserve structured messages for translation. `validate` renders them in English for scripts.
- Reuse the [format controls](ui/formatRules.tsx) and [localized labels](ui/formatLabel.ts). Keep catalog scans and localized sorting inside the open details panel, cached by format and language. Keep Skirmish selection and seat resolution in [practiceRules.ts](ui/practiceRules.ts). Check [both seats](tests/ui/practiceRules.test.ts) when changing preset selection or eligibility.
- Keep the match’s [card pool version](engine/cardPool.ts) separate from its format. Derive public menus and defense windows from those saved values. Private decks must never determine which options an opponent sees. The [pool tests](tests/engine/cardPool.test.ts) cover old games and mixed tables.

## Updating a list

1. Check dated NSG announcements and their effective dates against the NetrunnerDB restrictions. Prefer the dated announcements when names or active flags differ. For example, the Standard 26.09 announcement kept list 26.08 in effect.
2. Update the [format index](../library/nsg/index.json) and NetrunnerDB archive in `library/raw`. Pin the archive in [generate.py](data/generate.py) and [formatHistory.py](data/formatHistory.py). From `game/`, run `python3 -B data/generate.py`. Review [the active lists](data/banLists.json), effective dates, agenda limits and any new restriction types.
3. Check set membership, rotations and list dates. Run `python3 -B data/formatHistory.py` and then `python3 -B data/formatHistory.py --check`. The generator protects previous lists, pairings, sets and pools. Add an ID for a corrected edition and preserve the legacy aliases in `catalog.ts`. For Reboot, follow [Maintaining the edition](REBOOT.md#maintaining-the-edition).
4. Run `npm run check`, `npm test` with a disposable database and `npm run build`. The build validates bundled lists. Keep each preset in an edition where it is legal. Check [Skirmish starts](rust/server/src/native/rooms/deck/presets.rs) for both seats, then release client and server together on the effective date.
