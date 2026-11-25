# Tournament decklists from the Null Signal era

Browse 22 published Standard decks from eight World Championships, 2019–2026. Each year includes the champion’s Corp and Runner lists. Six additional top-cut lists cover other ways to attack the same tournament field. Placements describe the pilot’s overall finish unless the source explicitly gives a side-specific record.

Each deck page has the card counts, identity, publisher, pilot result, a concise game plan, and a check against the November 2026 Standard card pool. NetrunnerDB’s original descriptions are available offline in the raw JSON. Some publications link to external recaps or videos. The strategy summaries identify where the card list supplied context for a short write-up.

| Worlds | Winning pilot | Corp | Runner |
| --- | --- | --- | --- |
| [2019](https://alwaysberunning.net/tournaments/2242/world-championship-2019) | Pinsel | [Asa Group: Security Through Vigilance](decks/57206.md) | [Freedom Khumalo: Crypto-Anarchist](decks/57205.md) |
| [2020](https://alwaysberunning.net/tournaments/2850/nisei-world-championship-2020) | Limes | [Sportsmetal: Go Big or Go Home](decks/62012.md) | [Hoshiko Shiro: Untold Protagonist](decks/62011.md) |
| [2021](https://alwaysberunning.net/tournaments/3082/nisei-world-championship-2021) | RotomAppliance | [Haas-Bioroid: Precision Design](decks/68125.md) | [MaxX: Maximum Punk Rock](decks/68124.md) |
| [2022](https://alwaysberunning.net/tournaments/3301/2022-world-championship) | Sokka234 | [Sportsmetal: Go Big or Go Home](decks/72658.md) | [Lat: Ethical Freelancer](decks/72659.md) |
| [2023](https://alwaysberunning.net/tournaments/3811/2023-world-championship) | Sokka234 | [Weyland Consortium: Built to Last](decks/78105.md) | [Hoshiko Shiro: Untold Protagonist](decks/78108.md) |
| [2024](https://alwaysberunning.net/tournaments/4331/2024-worlds) | aruzan | [NBN: Reality Plus](decks/85573.md) | [Arissana Rocha Nahu: Street Artist](decks/85572.md) |
| [2025](https://alwaysberunning.net/tournaments/5084/2025-world-championship) | ZomZraft | [Epiphany Analytica: Nations Undivided](decks/92415.md) | [Hoshiko Shiro: Untold Protagonist](decks/92519.md) |
| [2026](https://alwaysberunning.net/tournaments/5464/2026-world-championship) | Crunchums | [Haas-Bioroid: Precision Design](decks/99046.md) | [MuslihaT: Multifarious Marketeer](decks/99237.md) |

## Other top-cut lists

| Worlds | Identity | Result |
| --- | --- | --- |
| 2020 | [NBN: Controlling the Message](decks/62032.md) | tf34 finished second of 294. |
| 2021 | [Steve Cambridge: Master Grifter](decks/68082.md) | leachrode finished seventh of 201. |
| 2023 | [Jinteki: Restoring Humanity](decks/78249.md) | Bridgeman placed 7th of 254 players with their Corp/Runner pair. |
| 2023 | [Nyusha "Sable" Sintashta: Symphonic Prodigy](decks/78157.md) | cableCarnage placed 2nd of 254 players with their Corp/Runner pair. |
| 2025 | [AU Co.: The Gold Standard in Clones](decks/92328.md) | Kikai placed fifth of 361 with the published list. The runner-up, davz131, used a one-card variant. |
| 2026 | [Sebastião Souza Pessoa: Activist Organizer](decks/98898.md) | jxue16 led Swiss and finished fifth of 284 overall. |

## Offline files

- [decklists.json](decklists.json) contains all normalized lists and event metadata. Card entries carry the original printing ID, catalog card ID, title, type and quantity. The identity appears separately and is excluded from the deck size.
- Each file in `raw/` is the saved NetrunnerDB public API response. Its `data[0].description` holds the publisher’s original write-up with its HTML formatting. From this directory, `python3 read_notes.py 78105` displays the notes from that record as text. The reader performs no network requests.
- The source URLs and SHA-256 hashes of the saved API responses are in [decklists.json](decklists.json). Printing IDs join to `reference/catalog.json` in the full project. The standalone download includes card names and quantities so it can also be read independently.

## Reading the tournament context

The card-pool label on an event is the latest legal release listed by the tournament. Older events include FFG-era cards that were legal during NSG stewardship. Tournament restrictions, the deck publication’s MWL tag and the November 2026 eligible-card check are recorded independently. A full deck legality audit would also evaluate influence, agenda points and card-specific limits.

The organizers specify Standard 24.09 for the 2024 event and 25.10 for the 2025 event. The 2026 event used the 26.08 list reaffirmed in 26.09. The event records preserve differing Always Be Running labels as published. [2024 announcement](https://nullsignal.games/blog/standard-ban-list-24-09/) · [2025 announcement](https://nullsignal.games/blog/standard-ban-list-25-10/) · [2026 event rules](https://tournaments.nullsignal.games/tournaments/5132/info)

The sample emphasizes tournament finishes. Measuring archetype popularity or matchup win rates would require data from the wider field.
