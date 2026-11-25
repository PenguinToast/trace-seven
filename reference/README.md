# Netrunner reference index

Use these offline files to identify a card across printings, look up its set, and check whether NetrunnerDB had a ruling for it at the time of capture. The index records identities and provenance. Implementing an effect or adjudicating a disputed play requires the associated card text and ruling.

| File | Contents |
| --- | --- |
| `catalog.json` | 2,054 distinct English card identities, 2,460 printings, 75 sets and the relevant side, faction, type and cycle tables |
| `rulings-index.json` | One row per published v2 API entry, with its card ID, update date and rules-team verification flag |
| `provenance.json` | Source revision, retrieval URLs, API snapshot timestamp, counts and SHA-256 digests for both sources and both output indexes |

## Identifiers and coverage

Read collection names as keys at the top level of each JSON file. Join `printings.card_id` and `rows.card_id` to `cards.id`. Join `printings.card_set_id` to `card_sets.id`. Keep every printing ID as a string to preserve leading zeros. A reprint has its own printing ID and shares a card ID with earlier releases. The catalogue covers the complete pinned English v2 card and printing tables, including historical releases. Presence in this index makes no claim about legality in a current format. Extra face titles, when present in the source, appear in source order. A null in that array means the source gives that face no distinct title. [Pinned card-data tree](https://github.com/Null-Signal-Games/netrunner-cards-json/tree/dd06164a17d19fd798a00c4d6f18d49074f30e61/v2)

The November 16, 2026 Pacific snapshot returned 1,405 ruling entries across 865 cards. The API marks 1,291 verified by the NSG rules team and 114 unverified. Every title matched exactly one catalog card. The v2 API provides a title for each entry. `source_row` is its one-based position within this particular response and can change on refresh. Multiple entries for one card can share a date and verification flag. A card without an entry simply had no row in this response. [Rulings API documentation](https://netrunnerdb.com/api/doc#get--api-2.0-public-rulings)

The catalog check verified unique IDs in each table, unique card titles, all card-to-printing and printing-to-set links, and the side, faction, type and cycle references. Every card has at least one printing. The number of ruling records matches the API's declared total. `provenance.json` records the raw API response digest and timestamp to identify the precise source of the row numbers.

## Publisher sources

Null Signal's rules hub lists Comprehensive Rules v26.03, effective March 2, 2026. Since v25.04 it directs readers to NetrunnerDB for updated card text. The rulebook, card text, individual ruling explanations and card images are available at their respective publisher sources. [Rules hub](https://nullsignal.games/rules/comp-rules/) · [Current rules](https://rules.nullsignal.games/) · [NetrunnerDB](https://netrunnerdb.com/)

The card-data repository's copyright notice names Fantasy Flight Games and Wizards of the Coast. Null Signal licenses a designated visual-symbol pack under CC BY-ND 4.0 and expressly excludes card illustrations, frames and backs from that grant. Its print-and-play program makes cards available for home printing. [Repository copyright notice](https://github.com/Null-Signal-Games/netrunner-cards-json/blob/dd06164a17d19fd798a00c4d6f18d49074f30e61/COPYRIGHT.md) · [Null Signal visual-asset terms](https://nullsignal.games/about/nsg-visual-assets/) · [Null Signal's publishing and print-and-play program](https://nullsignal.games/about/what-is-null-signal/)
