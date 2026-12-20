# Reboot card pool

**Reboot** uses the [Netrunner Reboot Project's constructed pool](https://sites.google.com/view/netrunner-reboot-project/). The edition through **New Normal** contains 971 deck-eligible designs. It has no ban list. The pool covers the original Core Set through Data and Destiny, the five 30-card Reboot boosters, and the eight cards in New Normal. Draft cards are excluded.

| Releases | Shared designs | Patched designs | New designs |
| --- | ---: | ---: | ---: |
| Core Set through Data and Destiny | 338 | 475 | 0 |
| Reflections through New Normal | 12 | 26 | 120 |
| Total | 350 | 501 | 120 |

An unchanged card keeps its existing ID. Each patched card has a distinct ID beginning with `reboot_` and a canonical title ending in **(Reboot)**. In Reboot decks, games and replays, players see the familiar name. An ineligible original is marked **(FFG)**. The full catalog and games between different formats retain the Reboot qualifier. Even a change to influence or deck limits alone gets a separate design. Selecting another printing of an original card cannot make it eligible in place of its patch. The format also has 14 registered reverses with separate designs for use during play, including the upgrade created by Iris Capital. None can be put in a deck.

Reboot changes which designs you can play and what their abilities do. All formats use the same NSG timing, breach, damage and card movement rules. When an older Reboot ruling conflicts with NSG, NSG takes precedence. For example, abilities referring to brain damage use core damage. The Runner still needs enough cards in their grip to pay a damage cost in full under [NSG rule 1.16.1](../library/rules/comprehensive-rules-v26.03.txt). This applies even after Echo Memvaults flips, despite the [Reboot ruling for Ben Musashi](https://nrdb.reteki.fun/en/rulings#51001). Older wording alone does not make a new design. Where NSG has updated printed subtypes, the Reboot variants retain the current subtypes.

### Card interpretations

- Psychomagnetic Pulse divides the four effects into two nonempty groups. The Runner chooses one group.
- Adaptive Netbranes checks for at least four advancement counters on another installed card.
- If an install restriction prevents Project Genesis from installing its reverse, it stays on its front with no counters and tries again at the beginning of the next Corp turn.
- Rate Hike offers every amount up to the greater of the Runner's credit pool and one more than the Corp can pay. Higher amounts have the same outcome.

### In-game choices

Reboot cards use the [shared board controls](engine/cards/README.md#shared-board-controls). Each offer describes the choice and its consequences. Changing the displayed text or control leaves the underlying action keys intact.

| Card | How the player answers |
| --- | --- |
| Psychomagnetic Pulse | The Corp starts with two effects in each column and can select any effect to move it. Confirming submits one of seven splits with both groups nonempty. The Runner sees the same columns with one row per effect. Selecting either column immediately chooses that whole group. If there is no eligible program, “Nothing to trash” still counts as an effect. |
| Rate Hike | The Runner sets the search price with the amount picker or a short list of buttons. The preview shows the possible loss, capped at the Runner's credits. The picker suggests 1, or the lowest unaffordable price when the Runner has no credits. The Corp decides whether to pay if it can afford the search. |
| Project Genesis | The Corp privately selects the reverse side for all copies using the card picker. Each of the three options can be inspected before choosing. |
| Mako Shuusei | The Runner selects five different sabotage events in the editable card picker. Hosted events stay facedown to the Corp and spectators. A partially completed setup can resume with the remaining choices. |
| The Horde | At six power counters the Runner selects one of five effects. The prompt explains the counter reset and specifies which card the trash effect applies to. |
| Calling Card and Project Oskoreia | The deciding player selects a highlighted server on the board. Neither selection starts a run. |

## Sources

- The [Reboot master spreadsheet](https://docs.google.com/spreadsheets/d/1J2rLDnDd800BjgxKfQffMU2Mg6Fdmzlg5vHuIfGfILs/edit) identifies the core balance changes. They include Jinteki Biotech's Greenhouse reverse. Proposed changes to unreleased sets in the spreadsheet are outside the pool.
- The [RetekiDB card export](https://nrdb.reteki.fun/api/2.0/public/cards), [pack export](https://nrdb.reteki.fun/api/2.0/public/packs) and [Reteki catalog](https://www.reteki.fun/data/cards) give printed values, pack numbers and eligibility. The release date on the edition is the published date of New Normal. Marcus Batty's text and the spreadsheet specify one copy per deck despite the export's numeric limit of three.
- Reteki's [format definition](https://github.com/presheaf/reteki_data/blob/c22be071b2ae1d07c735f252cbfc335a16366701/edn/formats.edn) includes the Limit cycle and the boosters. Its [individual faces](https://github.com/presheaf/reteki_data/tree/c22be071b2ae1d07c735f252cbfc335a16366701/edn/faces) supply reverse values, including Project Genesis's three forms. Consolidation is listed separately by Reteki but is the reverse of Iris Capital.
- The [RetekiDB rulings](https://nrdb.reteki.fun/en/rulings) identify the two factions on collaboration agendas. The catalog stores both factions explicitly, including the NBN and Jinteki combination on Oddly Specific Horoscope.

## Maintaining the edition

[rebootCards.json](data/rebootCards.json) records the extra designs with their printed values and English rules. Patched designs build on the game's existing card wording. Reboot-only designs use locally written ability descriptions. The art and printed credits are indexed separately from the card definitions.

The [pool manifest](data/rebootPools.json) pins membership, maps patched designs to originals for shared abilities, and records RetekiDB printing numbers. Original-set patches have distinct local printing numbers beginning with 7. Boosters retain their source numbers. Extra reverse numbers begin with 59 unless Reteki already assigned one.

Run `python3 -B game/data/rebootPools.py --check` from the repository root to reconstruct and verify the edition offline. To also cross-check all 971 cards against a saved RetekiDB card export, append `--reteki /path/to/cards.json`. This compares membership, type, side, faction, numeric values and uniqueness. It cannot verify ability behavior. Review card text and test effects separately. For a new balance update, preserve this edition's IDs and membership and add a new edition. Saved decks and recordings depend on these identities.

## Sharing Reboot decks

In the workshop, choose **Export → Copy list → Open RetekiDB**. Sign in to [RetekiDB](https://nrdb.reteki.fun/en/deck/import), paste the list and enter your deck name separately. Clipboard and text downloads use RetekiDB’s English titles in every language. Review any alternatives that RetekiDB offers for short names. Its [importer](https://nrdb.reteki.fun/js/nrdb.fuzzy_search.js) ignores the final `(Format: Reboot)` line. Trace Seven uses that line to preserve the patches when you import the list again.

To bring a published deck into Trace Seven, paste its full HTTPS RetekiDB link into **Import deck**. For a private deck, select **Reboot** and paste RetekiDB’s plain text including the identity. [RetekiDB’s plain text](https://nrdb.reteki.fun/js/nrdb.js) can show netrunnerdb.com in the footer, even for Reboot decks. Published Markdown and BBCode lists that link back to RetekiDB identify the edition automatically. A room keeps its selected rules.

RetekiDB reuses some FFG printing numbers for patches. Only a RetekiDB link uses that numbering system. Bare deck numbers refer to NetrunnerDB. Explicit card codes in text, JSON and OCTGN still select the original Trace Seven printing, and older lists with `(Reboot)` still work. Drafts containing an out-of-pool card keep their exact designs in Trace Seven. The workshop hides the RetekiDB link for those drafts because RetekiDB could substitute another card.

## Preconstructed decks

The [Reboot Project's preconstructed collection](https://sites.google.com/view/netrunner-reboot-project/preconstructed) offers 12 Runner and 13 Corp decks to play as published. The [local lists](data/rebootPreconstructed.json) include the last three entries in the [project spreadsheet](https://docs.google.com/spreadsheets/d/12Tqg2pG6F3soIhNmzm9C4kseHV4iuATFLDyXPShhrxQ/edit). All 25 use the same Reboot rules through New Normal.

To reproduce the lists, read the **Decklists** tab in order. Column A supplies the deck name, B links to a RetekiDB decklist and C gives the project's complexity rating from 1 to 4. Keep every row with a decklist link. For each linked number, read `data[0].cards` from the [public decklist API](https://nrdb.reteki.fun/api/2.0/public/decklist/4), replacing the final number with the ID from the link. The local keys are `reboot-precon-4` through `reboot-precon-27` and `reboot-precon-53`.

Resolve the five-digit RetekiDB numbers through `codes` in the [pool manifest](data/rebootPools.json), including leading zeroes. This selects the Reboot design even when the source number also labels an FFG original. The single identity determines the side. Keep all other quantities unchanged. To verify a list, add one copy of the identity back, convert every ID to its source number and compare the full quantity map with the export. All 25 matched and passed `validate` in [catalog.ts](catalog.ts), with 1,168 cards across the decks excluding identities.

The [deck guides](data/rebootGuides.json) adapt the game plans and tips by presheaf and TheBigBoy from each linked decklist's `description`. Each guide links to its author’s original. We expand shorthand, clarify card timing and omit a claim that Indexing is Hayley’s only source of extra accesses. The published list also runs The Maker’s Eye and R&D Interface. The sources have no separate mulligan or opponent guides.

The workshop and Skirmish use the same **Guide & decklist** as sparring. The English templates use card design IDs as slots so translated links open the correct printing, including for opposing cards. The [language check](tests/checkLanguages.ts) requires every template in all 12 additional languages. Guides and ratings stay with the preset when you edit a copy.

The four former Trace Seven presets are [offline benchmark fixtures](bench/rebootFixtures.json). Removing them from the game library leaves saved copies and ongoing matches intact. A workshop draft based on a retired preset can be saved as a personal copy.

## Card faces and play checks

The card inspector, workshop and game use the same localized card catalog. The [translation sheets](data/rebootTranslations) cover new designs and changed abilities in all 12 additional languages. A patch inherits an original translation only when its English ability text still matches. Patched designs use the original local FFG frames and illustrations. All 120 new designs use the published booster prints.

The [legality tests](tests/rebootLegality.test.ts) cover the pool, deck restrictions, collaboration agendas and import/export. The `tests/engine/reboot*.test.ts` suites cover card behavior, including progression through interrupts, changes of face and NSG precedence. A four-game check of the former Trace Seven presets on Hard restored 1,382 decisions from saved state and replayed 1,386 frames. The catalog and translation audits cannot establish that every interaction is correct or replace native-language review.

The [recovery inventory](tests/recovery/coverage.json) includes 119 additional synthetic positions. The first 1,720 positions and their expected outcomes are unchanged. Of the 87 new decision types, 31 are exercised inside matches and 56 in isolation. Of the 43 new resumable abilities, nine are exercised inside matches and 34 at settlement. See the [recovery guide](REPLAY.md) for the limits of each level of evidence.

## Reboot print sources

Each of the 501 patches uses its FFG printing as the base for artwork, paper, frame and credit. The type, rules and numbers come from the patched design. The card face shows the title without an edition qualifier. A patch inherits the original flavor text unless Reboot supplies a different line. [Fly on the Wall](https://nrdb.reteki.fun/en/card/50025) has its own caption under printing 50025. The original 22043 keeps its FFG caption.

The [booster print index](data/rebootPlates.json) records each source JPEG, its SHA-256 digest and the digest of the cleaned plate. The prints come from RetekiDB. For [Rasmin Bridger](https://nrdb.reteki.fun/en/card/53013), the index pins the supplied copy of the Brice Parker print. The [print credits](data/rebootArtists.json) use the visible attribution or, where missing, the catalog credit. Double-sided designs use the [Reboot project's face numbering](https://github.com/presheaf/reteki_data/blob/c22be071b2ae1d07c735f252cbfc335a16366701/proxyserver/proxy_data.py). The additional printing numbers used during play point to the same plates and captions as their corresponding reverses. The Horde uses the version with the full effects below the screen. This makes all six outcomes readable in the selected language.

The [Reboot captions](data/rebootCaptions.json) include English and 12 Trace Seven translations for 96 new fronts, 12 reverses and one patch. For the new designs, the printed face takes precedence over the [catalog](https://nrdb.reteki.fun/api/2.0/public/cards) for flavor text and attribution. For example, Foxtrot’s quote belongs on its reverse. Lamis and Dvesha use the wording on their prints. We corrected spelling and punctuation in the English transcriptions. Repurpose retains its printed dot pattern. Captions are part of the images only and have no effect on rules or saved games.

To reproduce the plates, put the individual source JPEGs named in the index together in a directory. From `game/`, run `node data/authoring/reboot-plates.mjs /path/to/prints` followed by `node --experimental-strip-types data/authoring/archive-faces.mjs` with the print authoring dependencies installed. Only measured lettering regions are cleared. The published illustrations, faction symbols, badges and artist strips remain. Titles, types, rules, flavor text and reverse names are typeset in each language. The archive stores each illustration once per size and derives the board image from the finished inspector face. Builds and matches work offline.

### Print verification · December 19, 2026

After replacing the last placeholder and restoring the captions, we compared all 8,489 Reboot board and inspector image pairs. All 108 captions matched the text in the archived images in all 13 languages. Separately numbered reverses matched their inspector faces. Only the intended booster prints changed.

The workshop, inspector, credits and zoom passed on all 80 [responsive layouts](CHECKS.md#responsive-ui-checks) in Chromium and WebKit, including short landscape phones and every iPhone Duo layout. We checked ten faces per layout in English and repeated one layout per translation. All 644 sampled captions matched the selected language, including short and long passages and all four faces of Project Genesis. We also checked 60 touch rotations and the separately numbered reverse cards on six layouts. Physical devices, screen readers and native-language review were outside these checks.

We compared the English captions of all 501 patches with RetekiDB, ignoring formatting and punctuation. We kept the FFG captions for three blank catalog entries and two catalog typos. Crowdfunding already showed the designer credit in its own field. Only Fly on the Wall needed different wording. After adding its caption, we verified all 109 passages in the archive and checked the updated print across the same 80 layouts and 12 translated samples. The first nine Chromium cases loaded the old URL during the rebuild. They passed when repeated after the build finished.
