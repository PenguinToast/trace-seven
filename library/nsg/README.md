# Null Signal Games edition and format index

**Current through November 16, 2026.** Start with **Core Sets** for System Gateway plus Elevation, **Startup** for those two sets plus Vantage Point, or **Standard** for the current flagship tournament card pool. The [edition index](index.json) identifies each eligible card by its canonical ID. The [local rulebook](../rules/offline.html) covers card interactions and deck construction.

| Format | Distinct cards in repository pool | Banned | Eligible for constructed play | Eligible with an NSG release |
| --- | ---: | ---: | ---: | ---: |
| System Gateway alone | 77 | 0 | 75 | 75 |
| Core Sets | 159 | 0 | 157 | 157 |
| Startup | 225 | 5 | 218 | 218 |
| Standard | 613 | 32 | 579 | 579 |
| Eternal | 2,017 | 7 | 2,007 | 798 |
| Snapshot, historical 2018 format | 1,181 | 17 | 1,164 | 158 |
| Random Access Memories, last published draw | 399 | 0 | 399 | 137 |

Eligible counts include identities. A complete deck must also satisfy side, faction, influence, card-specific copy limits, agenda requirements and any format-specific constraints. **The Catalyst** and **The Syndicate** belong to the fixed starter decks. Rule 1.4.1a excludes them from constructed play. The introductory pool retains both in its printing catalog. [Comprehensive Rules](https://rules.nullsignal.games/) · [Official formats](https://nullsignal.games/players/supported-formats/)

## What counts as an NSG release

The pinned catalog has **880 printing records across 15 sets** with `released_by = null_signal_games`. They represent **800 distinct cards**. The card-level `designed_by` field credits NSG for **606** designs and Fantasy Flight Games for **194**. System Core 2019 contributes 147 records from a curated list, and Salvaged Memories contributes 18 from a digital-only release. The other 13 sets contribute 715 printing records. These totals count the repository's printing IDs, including preview boosters. [Pinned card data](https://github.com/Null-Signal-Games/netrunner-cards-json/tree/dd06164a17d19fd798a00c4d6f18d49074f30e61/v2) · [System Core 2019](https://nullsignal.games/products/system-core-2019/) · [Salvaged Memories](https://nullsignal.games/blog/announcing-salvaged-memories/)

Elevation removed the final FFG-published sets and System Update 2021 from Standard in April 2025 for casual play and May 2025 for competitive play. Seven FFG designs survive in the November 2026 Standard pool through NSG releases. Six remain eligible after the ban on **False Lead**. Core Sets and Startup retain two FFG designs, **Hedge Fund** and **Sure Gamble**. An earlier printing of an eligible card can represent the same card. Vantage Point added to Standard and rotated Liberation out of Startup on March 2, 2026 for casual play and March 13 for competitive play. [Elevation rotation](https://nullsignal.games/products/elevation/) · [Vantage Point legality](https://nullsignal.games/products/vantage-point/) · [Publisher FAQ](https://nullsignal.games/about/frequently-asked-questions/)

## Format rulings applied

- **Standard.** The effective September 19 balance update kept the August 1 ban list. The repository's `active` marker still points to the March list. This index uses `standard_36`, which matches all 32 cards on the publisher's confirmed list. The repository counts two booster sets in addition to the nine sets listed on the publisher's page. Every booster card also appears in its corresponding full release. [Standard Balance Update 26.09](https://nullsignal.games/blog/standard-balance-update-26-09/)
- **Startup.** The September 21 update restored **NBN: Reality Plus**. The overview page still shows the earlier April list. The five current bans match the pinned September restriction. A Corp deck can contain at most four agenda cards with a printed agenda value of three or more, counting copies. [Startup Balance Update 26.09](https://nullsignal.games/blog/startup-balance-update-26-09/)
- **Eternal.** Each side has seven points per deck. Charge the listed cost once per distinct card regardless of copies. Unlisted cards cost zero. The publisher assigns **Ritual** one point, which the pinned JSON omits. The index restores that point and the published ordinary copy limit for **AstroScript Pilot Program**. The database includes **Cyber Bureau: Keeping the Peace** through its NAPD Multiplayer set. The two-player eligible list excludes that identity, which belongs to FFG's separate multiplayer variant and whose set is absent from NSG's Eternal list. Draft and Terminal Directive campaign-only sets are outside the repository pool. [Eternal Point List 26.03](https://nullsignal.games/blog/eternal-point-list-update-26-03/) · [Official formats](https://nullsignal.games/players/supported-formats/) · [FFG NAPD multiplayer rules](https://images-cdn.fantasyflightgames.com/filer_public/90/91/9091ec2a-c219-470f-b5ed-b781a9b077ca/napd_rules_lo.pdf)
- **Historical formats.** Snapshot preserves the November 2018 format with its restricted list. Each deck may use at most one distinct restricted card. Random Access Memories tournaments are on hiatus. The stored draw matches the 14 published set IDs. NSG dates that draw November 22, 2022, while the source snapshot dates it November 12. [Official formats](https://nullsignal.games/players/supported-formats/)

## Look up a card offline

In `index.json`, `sets[].printing_ids` lists printing IDs by NSG release and `cards[].nsg_printing_ids` lists them by canonical card ID. Join to the [full catalog](../../reference/catalog.json) for other printings, the [art manifest](../art/manifest.json) for image files, and [raw cards](../raw/netrunnerdb-cards.json) for official digital card text keyed by printing code. Keep printing IDs as strings to preserve leading zeros.

Under `formats`, each snapshot supplies its card-pool ID, set IDs, ban list, constructed exclusions and eligible canonical IDs. Entries for Startup, Eternal and Snapshot also carry their additional deckbuilding rules. An eligible card can still be unavailable for a particular identity or deck. Source dates and links are recorded alongside the selections.
