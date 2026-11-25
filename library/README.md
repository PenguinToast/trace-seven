# Netrunner local reference library

The downloaded source files remain useful without access to GitHub, NetrunnerDB or Null Signal Games. The card-data archive keeps the repository's own directory structure, schema, translations, errata-related data, formats and copyright notice. All original JSON metadata, including card text and illustrator credits, remains present in the raw files.

For Null Signal’s edition, begin with the publisher and format index in `nsg/README.md` and the locally searchable rulebook at `rules/offline.html`. The unfiltered repository and API downloads also cover historical FFG releases. A card’s design origin, the publisher of a particular printing and its present format legality are separate fields in the lookup.

For a first game, `learn-to-play/` contains the publisher's teaching material and System Gateway starter-deck references.

For competitive examples, the [historical decklist collection](meta-decks/README.md) covers every Standard World Champion’s Corp and Runner lineup from 2019 through 2026, plus six other top-cut decks. Each record includes exact quantities, the original NetrunnerDB write-up, a short strategy summary and tournament sources.

| Path relative to this directory | Contents |
| --- | --- |
| `raw/netrunner-cards-json-dd06164a.tar.gz` | Complete upstream repository snapshot at commit `dd06164a17d19fd798a00c4d6f18d49074f30e61` |
| `raw/netrunnerdb-cards.json` | Full NetrunnerDB English v2 public cards response, one record per printing |
| `raw/netrunnerdb-rulings.json` | Full v2 rulings response including ruling bodies, dates and rules-team verification flags |
| `rules/comprehensive-rules-v26.03.pdf` | Publisher's Comprehensive Rules, 99 pages, effective March 2, 2026 |
| `rules/index.html` | Publisher's original web rules snapshot |
| `rules/offline.html` | Self-contained searchable web edition for local reading |
| `rules/comprehensive-rules-v26.03.txt` | Plain-text extraction for searching the rules in a terminal |
| `nsg/index.json` | NSG printings, card identities, set membership and current format snapshots |
| `sources.json` | Local paths, origin URLs, content types, sizes and checksums for the source snapshots |
| `art/` | Canonical English card faces with per-printing provenance and local paths |

The image manifest covers all 880 NSG-published printing fronts in the pinned snapshot, plus 12 extra faces and 18 narrative illustrations for those printings. Across all publishers it includes 2,460 fronts, 16 extra faces, 18 narrative illustrations and 639 higher-resolution variants. The 3,133 verified image references resolve to 2,961 distinct local files. Coverage refers to images listed by NetrunnerDB’s printing API.

Inside the pinned archive, `v2/cards/` has one file per card identity. `v2/printings/` groups printing records by set. `v2/rulings/` contains 886 structured ruling entries across 653 card files. That upstream collection and the separately captured 1,405-entry NetrunnerDB v2 response use different schemas and coverage. Their counts should not be summed. The same archive carries format, card pool and restriction snapshots, plus translations.

## Look up a printing or ruling

Printing codes are strings, including their leading zeros. Use `../reference/catalog.json` to resolve a card title to a card ID. Join that ID to the `printings` table and use a printing's `id` to find its `code` in the raw cards response or its asset entry in the art manifest. For a ruling, use the exact title in the raw rulings response. One card may have multiple rulings. Preserve each entry's date and verification flag.

For quick lookups, this example uses only the Python standard library. Run it from the workspace root. The argument can be any printing code.

```sh
python3 - 01001 <<'PY'
import json, sys
from pathlib import Path

raw = Path("library/raw")
cards = json.loads((raw / "netrunnerdb-cards.json").read_text())["data"]
rules = json.loads((raw / "netrunnerdb-rulings.json").read_text())["data"]
card = next((item for item in cards if item["code"] == sys.argv[1]), None)
if card is None:
    raise SystemExit("Unknown printing")
print(card["title"], card["code"], card["pack_code"])
print(card.get("stripped_text") or card.get("text") or "")
for item in rules:
    if item["title"] == card["title"]:
        print(item["date_update"], item["nsg_rules_team_verified"], item["ruling"])
PY
```

The catalog covers 2,054 distinct English cards and 2,460 printings in 75 sets. The raw rulings capture contains 1,405 entries for 865 cards. The publisher points to NetrunnerDB for updated card text. Consult the printed face for its original presentation and the updated digital text for subsequent wording. [Rules hub](https://nullsignal.games/rules/comp-rules/) · [NetrunnerDB API docs](https://netrunnerdb.com/api/doc)

The files are preserved for the requested local reference use. Their upstream notices remain applicable. The publisher offers a separate visual-symbol pack under CC BY-ND 4.0 and excludes illustrations, frames and card backs from that grant. [Pinned repository notice](https://github.com/Null-Signal-Games/netrunner-cards-json/blob/dd06164a17d19fd798a00c4d6f18d49074f30e61/COPYRIGHT.md) · [Visual-asset terms](https://nullsignal.games/about/nsg-visual-assets/)
