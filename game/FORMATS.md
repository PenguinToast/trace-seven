# Deck legality

The deck workshop, skirmish and multiplayer use the same offline rules. The server checks both decks before a game starts. A deck keeps its saved card pool and list. Playing under different room rules can require edits. Existing matches and replays keep their original decks.

## Active lists

Checked against [Null Signal Games](https://nullsignal.games/players/supported-formats/) and NetrunnerDB on November 25, 2026.

| Format | Card pool | Restrictions |
| --- | --- | --- |
| First game and Boosted starter | Exact teaching lists, including the teaching identities | None |
| System Gateway | System Gateway | None |
| Core Sets | System Gateway and Elevation | None |
| Startup | Core Sets and Vantage Point | [26.09](https://nullsignal.games/blog/startup-balance-update-26-09/), effective September 21, 2026. 5 bans. |
| Standard | Startup sets plus Ashes, Borealis and Liberation | [26.08](https://nullsignal.games/blog/standard-balance-update-26-09/), effective August 1, 2026. 32 bans. |
| Eternal | All released constructed sets through Vantage Point | [26.03](https://nullsignal.games/blog/eternal-point-list-update-26-03/), effective March 2, 2026. 7 bans and a 7-point budget. |
| Open NSG | NSG constructed pool | None |
| Unlimited | All released constructed sets through Vantage Point, excluding campaign, draft and multiplayer exclusives | None |

The workshop and multiplayer room setup default to **Standard**. Choose **Startup** for the smaller tournament pool. For play with only the introductory boxes, choose **Boxed sets** and select **System Gateway** or **Gateway + Elevation** (Core Sets). The latter includes all seven faction sparring decks. Boxed sets have no tournament bans or Startup agenda cap. The saved format IDs remain `system_gateway` and `core`. Preset teaching games have their own entries.

Under Startup 26.09, a Corp deck may include up to four agendas with a printed value of three or more points. Count each copy. NBN: Reality Plus is legal in both Startup and Standard.

A ban applies to all printings of a card, including identities. A card from a set outside the selected pool is ineligible even if absent from the ban list. The two teaching identities are exclusive to the fixed decks. Open NSG still enforces deck size, copy, influence, faction and agenda requirements. Unlimited uses the same construction rules and expands the pool. Both are house formats. The [Eternal tournament rules](https://nullsignal.games/players/supported-formats/) use a different legality list. See [registration by product](CARD_COVERAGE.md).

## Playing an earlier format

Choose a **card pool** by the release that introduced it. The pool includes earlier sets retained at that rotation. Choose a **list** from the updates used with that pool, or **No list** to play the same cards without tournament restrictions. Selecting a new pool defaults to its latest regular list. Changing either choice preserves the cards in the deck. Check the deck for issues before playing.

| Family | Earliest pool | Pools through Vantage Point | Lists |
| --- | --- | ---: | ---: |
| Standard | Core Set, September 2012 | 70 | 35 |
| Startup | System Gateway, March 2021 | 8 | 7 |
| Eternal | Magnum Opus, November 2018 | 15 | 11 |

A design qualifies if any of its printings was in the selected pool. Use any art for that design. For example, Revised Core retained Sure Gamble but dropped Account Siphon. Adding a reprint can leave the number of eligible designs unchanged. Current Standard with No list gives the Open NSG pool. Current Eternal with No list gives Unlimited. Choosing No list leaves ordinary deck construction rules in force.

Play uses the current game engine, timing rules and card text. The archive covers deck construction. It cannot reproduce every historical erratum, local event date or experimental tournament. Boxed sets and teaching decks keep their own rules. The separate tournament formats Snapshot and Random Access Memories are outside this archive.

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

## Updating a list

1. Check the dated NSG balance announcements and their effective dates. Cross-check the NetrunnerDB restrictions for [Standard](https://api.netrunnerdb.com/api/v3/public/restrictions/standard_balance_update_26_08) and [Startup](https://api.netrunnerdb.com/api/v3/public/restrictions/startup_balance_update_26_09). The dated announcements take precedence. NSG's overview still shows the earlier Startup bans. NetrunnerDB's Standard active flag points to an older snapshot. Standard 26.09 confirmed 26.08 unchanged.
2. Update the pinned [format index](../library/nsg/index.json) and NetrunnerDB archive in `library/raw` for the intended release. Pin the new archive in `data/generate.py`. From `game/`, run `python3 data/generate.py`. The generator checks the ban IDs, effective dates and agenda limits against the archive. Review any new restriction type before enabling it.
3. Inspect `data/banLists.json` for the source, dates and verdicts. The raw `data/cards.json` records constructed pool membership **before** tournament bans. Use `cardLegality` from `catalog.ts` for verdicts and `validate` for deck rules. At runtime, `cards[id].formats` contains the formats where that card is legal.
4. Pin the new archive in `data/formatHistory.py`, check the new sets, rotations and list dates, then run `python3 -B data/formatHistory.py`. The generator checks the active lists against the local format index and refuses to replace a previous list, remove a pairing or change the membership of a saved set or pool. Keep the permanent IDs and the legacy aliases in `catalog.ts` tied to their original editions. Add a new ID for a corrected ruleset. Run `python3 -B data/formatHistory.py --check` to verify the checked-in manifest.
5. Run `npm run check`, `npm test` with a disposable database and `npm run build`. The build validates every bundled list. Keep preset decks playable in an edition where they are legal. Changes to legal format membership currently change the rules fingerprint and trigger replay checks on active games. Recheck the sparring decks and deploy the client and server together on the effective date.

There is no live fetch or clock-based switch. Multiplayer applies the room format to both seats. In skirmish, constructed decks can play across formats and each is checked against its own format.
