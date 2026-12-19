# Deck legality

The deck workshop, skirmish and multiplayer use the same offline rules. The server checks both decks before a game starts. A deck saved under an older list can need edits for a new match. Existing matches and replays keep their original decks.

## Active lists

Checked against [Null Signal Games](https://nullsignal.games/players/supported-formats/) and NetrunnerDB on November 25, 2026.

| Format | Card pool | Ban list |
| --- | --- | --- |
| First game and Boosted starter | Exact teaching lists, including the teaching identities | None |
| System Gateway | System Gateway | None |
| Core Sets | System Gateway and Elevation | None |
| Startup | Core Sets and Vantage Point | [26.09](https://nullsignal.games/blog/startup-balance-update-26-09/), effective September 21, 2026. 5 bans. |
| Standard | Startup sets plus Ashes, Borealis and Liberation | [26.08](https://nullsignal.games/blog/standard-balance-update-26-09/), effective August 1, 2026. 32 bans. |
| Open NSG | NSG constructed pool | None |
| Unlimited | All released constructed sets through Vantage Point, excluding campaign, draft and multiplayer exclusives | None |

The workshop and multiplayer room setup default to **Standard**. Choose **Startup** for the smaller tournament pool. For play with only the introductory boxes, choose **Boxed sets** and select **System Gateway** or **Gateway + Elevation** (Core Sets). The latter includes all seven faction sparring decks. Boxed sets have no tournament bans or Startup agenda cap. The saved format IDs remain `system_gateway` and `core`. Preset teaching games have their own entries.

In Startup, a Corp deck may include up to four agendas with a printed value of three or more points. Count each copy. NBN: Reality Plus is legal in both Startup and Standard.

A ban applies to all printings of a card, including identities. A card from a set outside the selected pool is ineligible even if absent from the ban list. The two teaching identities are exclusive to the fixed decks. Open NSG still enforces deck size, copy, influence, faction and agenda requirements. Unlimited uses the same construction rules and expands the pool. Both are house formats. The [Eternal tournament rules](https://nullsignal.games/players/supported-formats/) use a different legality list. See [registration by product](CARD_COVERAGE.md).

## Updating a list

1. Check the dated NSG balance announcements and their effective dates. Cross-check the NetrunnerDB restrictions for [Standard](https://api.netrunnerdb.com/api/v3/public/restrictions/standard_balance_update_26_08) and [Startup](https://api.netrunnerdb.com/api/v3/public/restrictions/startup_balance_update_26_09). The dated announcements take precedence. NSG's overview still shows the earlier Startup bans. NetrunnerDB's Standard active flag points to an older snapshot. Standard 26.09 confirmed 26.08 unchanged.
2. Update the pinned [format index](../library/nsg/index.json) and NetrunnerDB archive in `library/raw` for the intended release. Pin the new archive in `data/generate.py`. From `game/`, run `python3 data/generate.py`. The generator checks the ban IDs, effective dates and agenda limits against the archive. Review any new restriction type before enabling it.
3. Inspect `data/banLists.json` for the source, dates and verdicts. The raw `data/cards.json` records constructed pool membership **before** tournament bans. Use `cardLegality` from `catalog.ts` for verdicts and `validate` for deck rules. At runtime, `cards[id].formats` contains the formats where that card is legal.
4. Run `npm run check`, `npm test` with a disposable database and `npm run build`. The build validates every bundled list. Preserve historical lists in Open NSG when a change makes them illegal. Changes to legal format membership currently change the rules fingerprint and trigger replay checks on active games. Recheck the sparring decks and deploy the client and server together on the effective date.

There is no live fetch or clock-based switch. Multiplayer applies the room format to both seats. In skirmish, constructed decks can play across formats and each is checked against its own format.
