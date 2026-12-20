# Engine and card interaction audit

## Constructed pool through Vantage Point

Start with the [printed rules](bench/printed-rules.tsv). Each row gives the design ID, face (0 is the front), paragraph (counting nonblank English lines from 1), and the rules that implement it. The 2,025 faces include 11 reverse faces. There are 3,881 text paragraphs and two entries marked `base` for designs whose printed characteristics supply the effect. A reminder or a list of options can share rules with other paragraphs.

All 2,025 English texts matched the [pinned card data](../library/raw/netrunner-cards-json-dd06164a.tar.gz) after the same markup conversion used by the catalog. The [upstream changes through December 16, 2026](https://github.com/Null-Signal-Games/netrunner-cards-json/compare/dd06164a17d19fd798a00c4d6f18d49074f30e61...4b373aee8a6c3afc36e33861b4d98a0352e93068) add five Ante Up previews outside this pool and leave these designs unchanged.

[The outcome table](bench/constructed-outcomes.tsv) names a gameplay test for each measured rule. Filter it by the design ID to find the suite and scenario. The first row for each design includes a digest of its English rules text across all faces. A changed text, a missing ability or a renamed test requires review.

The scope is the 2012 Android: Netrunner core set and all later constructed sets. Reprints count once. The teaching identities, campaign-only cards, draft and NAPD multiplayer are outside this count. [Product coverage](CARD_COVERAGE.md) lists the products. The [Null Signal Games rules](https://nullsignal.games/rules/comp-rules/) baseline is 26.03. Of the 1,403 historical designs, 960 have no record in the [published ruling snapshot](../library/raw/netrunnerdb-rulings.json). A further 189 of the 611 modern designs have none. The table records 2,032 outcomes for those 960 historical designs and 444 for the 189 modern designs. Superseded records are excluded from the inspector.

| Type | Designs | Without a published ruling | Outcomes |
| --- | ---: | ---: | ---: |
| Agenda | 175 | 112 | 311 |
| Asset | 206 | 127 | 391 |
| Event | 222 | 122 | 484 |
| Hardware | 152 | 81 | 408 |
| Ice | 315 | 204 | 964 |
| Identity | 136 | 57 | 199 |
| Operation | 217 | 123 | 455 |
| Program | 251 | 151 | 660 |
| Resource | 222 | 113 | 438 |
| Upgrade | 118 | 59 | 266 |
| **Total** | **2,014** | **1,149** | **4,576** |

### How to verify a result

The whole-rule table covers the original FFG and NSG designs through Vantage Point. The answer table also covers the 87 Reboot-specific questions, with 142 required answers across 67 designs. A Reboot scenario can test the original answer when both use the same registered question. See the [Reboot gameplay and recovery checks](REBOOT.md#card-faces-and-play-checks) for additional coverage.

Run `npm run check:cards` from `game/` with Node 25. The [runner](tests/audit/constructed.mjs) first requires the engine and rulings suites to pass. For each row it changes or suppresses just that rule in the test process, runs the named scenario, restores the rule and repeats the scenario. The changed rule must be reached and cause an assertion failure. An unexpected exception, a stalled prompt or a failure after restoration **does not count**. The result must match the saved table. Every paragraph must reference tested rules and each tested rule must appear in the independently maintained printed map. Production play and normal tests do not load this instrumentation.

To investigate one card, use `node --experimental-strip-types tests/audit/constructed.mjs all /tmp/outcomes.json '^bookmark/'`. To choose new witnesses, run `node --experimental-strip-types tests/audit/constructed.mjs --write` and review the diff. Both commands choose from named gameplay tests. The write requires the full catalog and refuses to publish incomplete evidence.

The [inventory](tests/audit/constructedRules.mjs) separates paid abilities, printed option effects, static modifiers, trace outcomes, individual printed ice subroutines and distinct variable subroutine effects. It includes deck restrictions, Alliance influence, console and region replacement, additional clicks, terminal, current and lockdown rules. It exercises the base values of cards whose only gameplay contributions are their printed characteristics. Repeated variable copies of the same subroutine share a check. Timing conditions, setup metadata, hints and copies of the same effect share the owning rule. For example, the trash-to-break interface on Crowbar is tested as its activated ability.

A row establishes that a named scenario depends on that part of the implementation. It does not prove every combination, threshold or timing order, and the number of rows need not equal the number of paragraphs on the cards. Changes to rules text still require comparison against the rules and review of the tests. The older reports below preserve their original scopes and counts.

### Choices within an ability

The [choice outcomes](bench/choice-outcomes.tsv) identify a test and the specific change that breaks a gameplay assertion for each required answer category. Look up a design in this table alongside its printed paragraphs and whole-rule outcomes. Even if two branches use the same test, each row must independently change an assertion. The 1,400 registered card-specific questions must all be reached. Shared ice choices, card modes and optional rewards are attributed to the original designs using them. Including shared questions, the suites must select and distinguish 2,889 required categories across 1,521 questions on 1,123 designs.

The [second pass of check:cards](tests/audit/choiceOutcomes.mjs) records actual options and answers from the gameplay suites. It changes one answer or its effect at exactly one occurrence during resolution. It requires an assertion failure inside the named suite, rejects exceptions, stalls and failures in external helpers, then reruns the unchanged scenario. A selector that cannot find its answer should throw an ordinary error. Where the substituted answer opens another legal menu, resolve it and assert the result. Use `node --experimental-strip-types tests/audit/choiceOutcomes.mjs --check --locations` to print the first failing assertion's file and line for each row. Use `--write` to update the table after reviewing a change. A newly offered alternative without an assertion blocks the update.

The [required answers](bench/required-answers.tsv) record which categories the scenarios must actually choose, even for mandatory selectors. The review compared the 540 questions initially observed with just one category to their printed instructions. The [categories](tests/audit/answerCategories.mjs) now distinguish outcomes such as playing or installing a card, stealing or trashing, moving inward or outward, choosing HQ or R&D when explicitly restricted to those two, breaking a strength threshold, odd or even wagers, particular subroutines and bounded numeric effects. Hidden types and locations are available only inside the test process.

| Change in the test process | Answer categories |
| --- | ---: |
| Select another legal category in the same decision | 2,250 |
| Select a different legal target within the same category | 344 |
| Omit the effect when every observed offer has only one option | 152 |
| Erroneously start a run when no destination is legal | 1 |

For a picker with one category, the audit tries up to eight other legal options per occurrence. It requires an alternate-target assertion if any observed position offers another target. Examples include picking either of two agendas from Archives, leaving different cards in the grip after paying a cost, and moving the selected ice. An offer with just one option in the tested positions might have alternatives on another board.

[Bravado](tests/engine/auditEventTargets.test.ts) has an empty effect when Front Company bars the only protected server. The audit injects an erroneous fallback to an unprotected HQ. The ordinary test checks the cost, absence of a run and absence of a reward, then runs on a central and plays Bravado again. The protected remote is now eligible, and the Runner steals the agenda and gets the reward.

Compare `node --experimental-strip-types tests/audit/choiceOutcomes.mjs --inventory` with the required answers when the printed rules change. Updating the witness table cannot erase requirements. Yes, no, cancel, finish, shuffle without finding, declared types and distinct effect modes are separate answers. Unbounded quantities generally group by sign. Equivalent names, targets and servers group by purpose. Tests for specific interactions check zones, sequence, balances, counters, payments, broken rows, accesses and information available to each player. Coverage still depends on the correctness of the inventory and the scenarios. It cannot certify every possible combination or timing order.

### Repeated prompts and menu failures

The final pass of `check:cards` runs the [board routing check](tests/audit/interactionRoutes.mjs) on both chosen and unchosen actions in gameplay scenarios. It also inspects a fresh action menu for each of the 2,014 Unlimited designs and 621 additional deck-eligible Reboot designs, including reasons when a card cannot be played. Missing controls, ambiguous choice identities, public targets labeled as hidden and invalid grouping fail the check. These checks use the acting player's view. Browser walks separately exercise layout, hit targets, focus and scrolling.

- The engine rejects duplicate rule identities. Two paid modes on one copy, or two grants with identical costs, could previously look like the same action. Resolving either by button position would make reordering a menu change a save. Distinct modes and private grant sources disambiguate them. A delayed effect can even come from the **same** copy played twice. Test Run now retains each play's identity and shows the play number and affected program.
- Simultaneous abilities can have different outcomes in either order. Deposit and interest resolve separately. Players can choose the order and eligibility is checked again. Different targets, costs or timings must stay distinct.
- [Recurring prompts](tests/audit/repeatedChoices.mjs) are checked by `npm run check`. A new listener in a frequent timing window needs a shared shortcut or a documented reason for separate resolution. Stale exceptions and unclassified new timing windows fail. Review the policy when changing an automatic effect into an optional one.
- Smart timing offers a scoped decline for known faceup Archives cards, eligible copies on one encounter, or identical offers on one source in a simultaneous trash. Break plans can remember a decline for that payment. A count picker handles identical optional counter placements. Each placement and each accepted payment still resolves individually. Preserve choices for unseen cards, opposing abilities, competing effects and later windows. Manual timing keeps the separate prompts.
- The shared chooser, reaction and ordering panels, selection drafts, install confirmation and subroutine rows display these decisions. Zero and decline can have different effects. The board distinguishes a normal HQ breach from replacing it for zero clicks, a skipped search from shuffling only, and an exact pair of breaks from an optional selection.

### What changed in play

- Independent actions on the same asset, upgrade, resource or hardware can coexist in the same paid window. Copied icebreaker abilities carry their source privately, including when two pumps have the same price and different durations.
- Effects count additional tags. Costs that spend tags use removable counters. Mandatory damage prevention can make a damage cost unpayable.
- Waiving additional costs preserves other play requirements. Restricted funding, scoring counters, forfeit restrictions, simultaneous turn-beginning effects, temporary effects and neutral runs have explicit regression cases.
- Project Beale, Domestic Sleepers and Market Research retain counters when exchanged. Their bonus points apply only in the Corp’s score area. See the same distinction in [NSG’s Megaprix Qualifier ruling](https://nullsignal.games/wp-content/uploads/2021/03/Uprising_Release_Notes.pdf#page=49).
- Biased Reporting pays for actual trashes. Loki copies the target restrictions of borrowed subroutines. Sorocaban Blade’s encounter limit belongs to the ice and counts only successful trashes.
- New matches allow all 21 ice subtypes for Pelangi. Earlier pools keep their original choices. The [replay guide](REPLAY.md) describes choice and pool compatibility.
- Unrestricted declarations include all ten types and eligible public titles in the match's format. They do not filter by a private deck or hand. The board retains public choices for Azmari and Targeted Marketing.
- The Corp install quote accounts for removing the last ice and for extra costs that still apply. Searches and install effects distinguish optional instructions from required ones. Paid damage and tag choices require the cost to be payable. Grappling Hook leaves a specified row, Savant selects a pair when available, and variable breakers charge for their declared count.
- The [Elevation rules update](https://nullsignal.games/blog/elevation-rules-update/) removed the general requirement that using an ability change the game state. Street Peddler, Reconstruction Contract and Mumbad Construction Co. let you pay before picking a target. The board warns when there is currently nothing to install or move. A reaction to the payment can create a new eligible target. Severnius Stim Implant can start a run with fewer than two cards in grip.
- End-of-turn effects from Sensor Net Activation and Lightning Laboratory survive a forfeit. Each use has a separate pending effect. New Construction filters destinations and reveals an agenda when the attempted rez fails.

### Board and workshop checks

Each walkthrough passed the [80 responsive configurations](CHECKS.md#responsive-ui-checks). These include 43 Chromium layouts, 35 WebKit layouts and both mixed pointer/touch profiles. They cover short landscape phones and all iPhone Duo configurations.

- The follow-up decision audit routed 150,950 offers across 16,932 decisions without errors. The browser checks used representative positions for the shared controls. They exercised multiple Archives shortcuts in one picker, encounters with duplicate programs, an additional paid break, simultaneous counter rewards and the ability to pass on remaining offers after accepting one. The latter used English for Overseer Matrix and German for Death and Taxes. Short landscape layouts received a second pass after reducing the gaps around the grouped Archives controls.
- Counter Surveillance now uses the same visibility check as ordinary access. German browser walks selected a faceup Archives agenda by title and a rezzed upgrade by title and slot. The unrezzed upgrade showed only its slot. Pre-change access decisions in pools 4 through 7 reopened with the original keys.
- Further walks covered delayed trigger order, [public declarations and private picks](tests/audit/historicalSalem.mjs), zero versus decline, compulsory installs, removal of the last ice, interrupting a numbered break, exact pairs, leaving one row, ice payments, ongoing public choices, and transferring counters. Setup used test positions. Some touch runs needed a pause or a retry between actions to respect the board's double-tap guard.
- Pool 7 walks checked repeated delayed derezzes on two servers and New Construction in German. The [advancement transfers](tests/audit/historicalContract.mjs) checked both empty warnings, both costs, an actual transfer and the opposing seat's view of the unrezzed target. Runner walks checked empty and ordinary Street Peddler payments, private held cards, and Severnius with a short grip.
- [Competing Corp actions](tests/audit/historicalAssets.mjs) exercised the two abilities on each of seven assets, including the costs and resulting counters, with a German left-handed Corp and an English Runner.
- [Payments and ordering](tests/audit/historicalFinance.mjs) checked the additional cost from Student Loans, both orders for C.I. Fund and the two actions on Shell Corporation.
- On the Runner board, the quick menu exposed 15 distinct actions across five resources, Bookmark and Spy Camera. The walkthrough activated each and checked the result. Another walk named NEXT with Pelangi and Panchatantra and used the newly available break.
- Algo Trading offered the deposit and interest triggers separately. Resolving the deposit first left eight credits on the card. Taking interest first left six.
- In Decks, the workshop walk searched for, inspected, added and removed a neutral import in either an Ampère or a Nova deck. It checked influence dots, descriptions and budget totals.

After the following changes, the [board routing audit](tests/audit/interactionRoutes.mjs) found a control for all 151,185 offers across 17,004 decisions, including the paid subroutine rows. The browser walks also passed all 80 configurations.

- The duplicate-card walks followed a copy or repeated play through selection, review, reordering and resolution. The badge stayed on the card icon when the position in the queue changed. Both seats, hosted cards and hand discards were covered.
- The [amount picker](tests/ui/amountChoices.test.ts) exercised the endpoints, steps, an exact selection and separate breach and decline actions. Gameplay checks compared the price and actual result, including Wanton Destruction with fewer cards in HQ than clicks spent. The browser selected native options programmatically. The operating system's picker UI remains untested.
- With Smart timing, the Runner declined one ability, several together or only on selected faceup discards. [Gameplay checks](tests/engine/archivesPlan.test.ts) verified ordinary steals, the next eligible host and rejection of invalid or stale selections. [Mid-breach tests](tests/engine/archivesPrivacy.test.ts) kept newly facedown cards private and checked eligibility after a purge.
- Grappling Hook used the usual break selector and the complementary choice of one unchanged row, including a previously broken row. The Corp inspected the public breaker and prevention source, declined or protected a specific row and checked the resulting breaks.
- E3 Feedback Implants used the ice rows to select and pay for one additional break. German walks exercised both skip scopes and rapid input. One portrait stability timeout passed on retry. [Gameplay and recovery checks](tests/engine/selectiveBreak.test.ts) covered repeated breaks, prevention, separate funding, stale targets and restoring a pending offer. A two-seat recording from before the row controls reopened with the same keys.

The browser operated the changed controls. Setup, some unchanged target and amount selectors and the other seat's intervening actions used the match API. Timed-out layouts passed on repeat after waiting for the matching board revision, dismissing the first-install tip or allowing more time for mixed input. These were headless checks. No physical devices, screen readers or visual sweep of every card in every language were used.

### Archives Quick picks, suggested amounts and repeated breaks

Each of the three board interactions passed on all 80 responsive configurations in English and the 12 language packs, including the short landscape and Duo layouts. These 1,040 combinations per interaction used the game table in Chromium and WebKit. They checked labels, hit targets and the commands sent by the controls. Play tests applied these commands and checked their effects. The larger sweeps used DOM events. Selected layouts also received simulated keyboard, touch and pointer input.

The menu audit checked 152,036 actions across 17,205 decisions for all 2,014 designs with no routing errors. Changing each of 2,747 answers in turn broke a gameplay assertion. All 1,645 scenarios passed with the original answers restored. The Wanton Destruction test also changed the suggestion, removed the preview and reversed the options. The saved offer still matched, and the original signed choice still spent one click and trashed one HQ card.

- [Archives](tests/engine/archivesQuick.test.ts) covered a paid host on a particular copy, a replacement before access, free steals, the ordinary access path and the manual skip controls. A purge, a change in affordability and an additional payment each interrupted the sequence. [Server tests](tests/server/archivesQuick.test.ts) covered a changed price elsewhere in the menu, a stale quote, restart, private replay and rewind. [Puzzle tests](tests/server/puzzleShortcuts.test.ts) checked source copies across different deals. Moving a discard to a host no longer makes it count as an access outside Archives for Maw or Aeneas Informant. Cards installed in the root still qualify.
- [Amount controls](tests/ui/amountChoices.test.ts) exercised separate confirmation, breach and decline, legal values with a gap, exact input, rotation and discounted X. The large wager with 1,000 credits was an English stress case in the game. [Run events](tests/engine/amountCardChoices.test.ts), [breakers](tests/engine/breakerAmounts.test.ts) and [Corp cards](tests/engine/operationAmounts.test.ts) checked the suggested amounts and the resulting payments and effects. A private wager starts blank. No suggestion is used as an automatic answer.
- With E3, [one paid break](tests/audit/browserSequences.mjs) leaves its numbered row in place. A second tap there cannot buy the next row. A deliberate tap on a different row still works. Long lists, wrapped labels, both skip scopes and source inspection were included. WebKit needed the same skip button to remain mounted to preserve the bottom scroll position.

These were emulated layouts and inputs. Physical screens, on-screen keyboards and screen-reader output remain unverified.

### Starting amounts

The [inventory](bench/amount-pickers.tsv) covers 48 decisions on 47 Unlimited designs, plus Rate Hike and the Reboot version of Angel Arena. Sealed Vault has a deposit and a withdrawal. The review covered numeric modes, variable play and install prices, split discounts and repeated counter gains. Short lists of direct actions have no selected default. Traces, psi bids, damage prevention, funding, subroutine numbers and deck positions use their own controls.

| Policy | Decisions | When the picker opens |
| --- | ---: | --- |
| Preferred | 40 | The ability or shared mechanic marks one legal quantity. |
| Context | 6 | The game suggests a useful amount when the current position supports it. Otherwise it uses the shared default. |
| Generic | 2 | Both versions of Angel Arena prefer the largest free X, or the smallest positive X. Further paid uses depend on future draws. |
| Blank | 2 | Push Your Luck and RNG Key require an explicit wager or guess. |

The conditional suggestions are Bug Out Bag, Fawkes, Focus Group, New Angeles City Hall, Paperclip and Psychographics. The inventory explains what each uses. The shared default also handles an offer with only zero. A price threshold based on a credit pool, current strength or grip size is an estimate. It cannot predict other payment sources, later boosts or prevention.

The browser sweep covered all 30 cards changed in this review. On 80 layouts in 13 locales, 31 positions and two extra declines sent the expected action in 34,320 checks. The board used Match projections and DOM events. The corresponding moves were also applied in gameplay tests. Chromium and WebKit passed 186 input checks across a German landscape phone, a Japanese Duo layout and an English desktop. One Chromium session stalled after thousands of repeated board mounts. Its eight remaining layouts passed in a fresh session. Budgets and positions were representative. Physical devices and assistive technology remain untested.

Run `node --experimental-strip-types tests/audit/choiceOutcomes.mjs --routes` in `game/`. The audit checks the actual menu against the inventory and requires a gameplay example of each policy, including a preferred amount for every conditional policy. It rejects newly encountered pickers without a policy, competing suggestions and an initial selection on a deliberate guess. The [Runner](tests/engine/amountRunner.test.ts), [Corp asset](tests/engine/corpAssetAmounts.test.ts), [operation](tests/engine/operationAmounts.test.ts), [ice and breaker](tests/engine/breakerAmounts.test.ts) and [picker](tests/ui/amountChoices.test.ts) scenarios also check payments and outcomes. The inventory covers these decisions, without claiming to enumerate every possible position or future card interaction.

### Motion and repeated choices

The amount, Quick picks and e3 controls each passed across the same 80 layouts and 13 locales. The e3 check included the price, Skip, Tyr’s Hand, stable rows during animation and the actual prevention outcome. Fully prevented breaks no longer play the success cue. Additional Chromium and WebKit exercises covered reduced motion, pointer and keyboard input and repeated edits.

With 1,251 choices, the amount submit control stayed mounted through 200 edits. On a 48-card Archives menu with five sources and 24 picks, a change took 12 title lookups, down from 106. On a short screen with 40 Komainu subroutines, only the five visible rows animated. These are measurements of work on emulated layouts. Device frame rates and network latency were not measured.

## Historical printings

The board uses each registered face’s NetrunnerDB scan. Inspection uses a separately loaded 750 × 1050 enlargement with vector lettering. Both images share the same printed frame and current rules. Explicitly equipped art still takes precedence. Hidden cards never enter the printing lookup. The 36 excluded Workshop designs retain their original scans.

There are 1,409 historical faces including four identity backs and two teaching cards. An earlier comparison identified changes on 668 of the 1,409 English faces. The board now uses the same typeset fields as the HD image on every face. The [comparison](data/historicalOverprints.py) uses [2018 English printing records](https://github.com/Null-Signal-Games/netrunner-cards-json/tree/c40fc39f96e87ea693c83ac5cd2fb19052c031fc/pack), [FFG FAQ 4.2](https://images-cdn.fantasyflightgames.com/filer_public/1f/a4/1fa4d5c6-3f6b-47b6-94e7-ba54c3dd70d5/adn_faq_42_hires.pdf#page=2) and the current catalog. The two post-print uniqueness corrections add the diamond. A change to a printed numeric field requires an explicit review. This comparison does not amount to an independent transcription of every scan.

The printer and inspector use the same titles, subtypes and rules. This revision updates 12,305 historical rules translations, including abbreviated abilities and obsolete printed wording. All 958 historical flavor texts and 100 additional printing-specific entries are available in English and all 12 translated languages. Quotes follow the printing. Designer and illustrator credits remain on the frame. The archive comparison retains edited translations and stops for review when the English flavor changes. Both generators and the renderer reject missing flavor translations.

### Generating images

From `game/`, `node --experimental-strip-types data/historicalPaper.mjs` reconstructs 113 text backgrounds from uninked areas of matching prints. It needs `djpeg` and `cwebp`. Textures and watermark strokes hidden on every matching scan are interpolated. [Corp](server/corpPrintFrame.ts) and [Runner](server/runnerPrintFrame.ts) field boundaries keep the art and badges uncovered.

The [printing index](data/poolPrintings.json) covers 247 reprinted designs and the six Matryoshka copies. The [generator](data/poolPrintings.py) checks the archive against the format history, detects identical scans, verifies numeric badges and separates alternate fronts from gameplay reverses. Run `python3 -B data/poolPrintings.py --check` to verify both the index and [scan sources](data/reprintSources.json). To regenerate, omit `--check`, then run `node --experimental-strip-types data/historicalPaper.mjs --reprints`. Each alternative uses the best supplied scan with scalable, current text in the original frame. The [earlier rules list](data/earlierRules.json) also selects stock translations that need corrected text. The [six copy captions](data/copyCaptions.json) distinguish versions with the same illustration.

The [HD generator](data/historicalHD.mjs) writes enlarged bases to a separate preview directory using Apple’s local VideoToolbox scaler and Lanczos resampling. Of 1,658 printings, 1,636 had only 300-pixel-wide scans. The other 22 use their supplied high-resolution artwork. Each printing has separate board and inspection images.

The [offline compositor](data/historicalDetail.cpp) aligns ImageGen detail with the supplied illustrations at four resolutions. It adds a limited amount of local brightness variation where colors and edges agree. The scan supplies the palette and printed details for this offline step. Early Anarch, Criminal and Shaper Runner emblems receive a faction-specific correction to match later printings. The historical archive derives the board portraits from the finished HD faces. The [image index](data/historicalHD.json) pins source and delivery hashes. Builds and games use the checked-in assets without running a model.

The [frame color profiles](server/frameColor.ts) match shared FFG ink to later prints of the same frame. They apply by printing code, independently of locale and game identity. Both sizes use the same sRGB mapping on the bezel and opaque insignia. The illustration cutouts include equipment that extends over the frame. Portrait edges blend into the frame. Four Corp identities reuse central emblems in Revised Core and share its palette. Rebuild **both** paper files after changing a profile. The paper generator applies the same mapping to each contributor before combining them, so an early scan cannot tint a later card's translated text panel.

The modern print templates use existing marks and trims from the library. From `game/`, use these commands with libjpeg-turbo and libwebp when updating the sources.

- `node data/reprintEmblems.mjs` matches System Update 2021 emblems and influence tracks against compact published examples, verifies the lights and extracts their HD counterparts. [Magnum Opus](server/reprintEmblem.ts) reuses these same marks at its own trim and masks out mismatched backgrounds.
- `node data/boosterThumbnails.mjs` derives the seven compact Midnight Sun Booster images from the published HD trim. Run `node --experimental-strip-types data/historicalPaper.mjs --reprints` to rebuild the corresponding text backgrounds.
- [Offline compact authoring](#updating-the-static-files) derives each board image from its finished zoom. The original scans and engine catalog stay intact.

To prepare an enlargement, run `node --experimental-strip-types data/historicalHD.mjs --preview /tmp/bases 12061` from `game/`. The compositor documents its commands and sheet format. Use original bases and a separate destination. Check the protected frame regions and compare each result with the source before updating the image index. Generated illustration details can differ from the original. Keep lettering and symbols out of the generated area.

The offline printers reject missing game text or plates, unexpected symbols and wrong source hashes. The media export rejects missing faces, changed archive bytes and incomplete staged inventories. The bundle keeps both size digests in language order. Card definitions, replay fingerprints and saved choices do not contain image URLs from that bundle.

### Frame and emblem checks

The color review covered 2,275 distinct face codes. This includes alternate printings, reverses and teaching cards. Three of the 620 modern stock faces also occur among the 1,658 historical and reprint templates. Compare like frames within a print family. Published editions can differ in logo design, illustration, watermark and crop. For localized scans, compare peers in the same edition and honor embedded color profiles before measuring drift.

Across 455 corrected non-identity prints and 40 controls, a Chromium comparison at both native sizes found no changes in 72.7 million illustration-center samples. Mean RGB difference from matching later HD emblems fell from 6.02 to 2.81 channel levels on Corp cards and 5.25 to 1.81 on Runner cards. Chromium and WebKit also compared all 99 English historical identity faces at both sizes. All 53.2 million protected interior samples matched. Illustration edges were spot-checked. Old scans can still differ in trim, texture and fine detail.

The 7,440 translated modern stock faces were checked at representative frame and emblem locations. The 36 replacement HD emblems matched their source interiors exactly. German Midnight Sun Booster checks covered the header, rules, credits and watermark at both sizes. The minimum contrast across the text rectangles of the 64 rebuilt backgrounds was 6.18 to 1.

The renderer matched all 43,102 export digests. Board, printing and zoom checks passed across 45 Chromium and 35 WebKit profiles in all 13 locales, including short landscape phones and every iPhone Duo layout. All 15 modern substitutions resolved at both sizes across the 80 profiles. The checks used emulated pointer hit testing and DOM activation. Physical devices are untested.

### Shared frame details and trim

The [historical printer](server/historicalArt.ts) composes a single image for each size and language. For FFG frames, [shared paths](server/printDetails/index.ts) follow the original contours of the nameplate, dial, faction emblem and influence lights. Translucent highlights and shaded edges preserve variation in the metal and ink. Costs, ice strength, agenda values and influence come from the card. The print geometry distinguishes a missing track from five empty sockets, special X costs, sideways ice, two-digit numbers and full-bleed editions. Silver agenda points in the original Core Set retain their color. These are visual changes only. Surface texture and illustration remain part of the scan. Hand-traced marks can differ in fine detail from the originals.

Compared frame landmarks on 1,546 standard FFG printings, excluding the two full-bleed promos. [Scan fits](server/printDetails/scanFit.ts) correct 22 Runner and 32 Corp images. The inverse mapping also tells the paper generator where to sample. Both sizes and all languages use the same crop. Export checks that all corners lie inside the scan. Compare the edges of the title and footer against a horizontal line and check for lettering beneath the new text after changing a fit. On Satellite Uplink, the estimated rise across 750 pixels fell from 3.64 to 0.14 pixels under the title and from 3.55 to 0.12 above the footer.

Checked 656 Runner costs and 1,172 Corp numerals against the scanned values. All 76 faction emblems and 64 influence tracks in System Update 2021 use matching HD marks. Checked 960 lit and unlit positions in English, Portuguese and Simplified Chinese. On the six Magnum Opus reprints both sizes passed socket, divider and credit checks in all 13 locales in Chromium and WebKit. Four System Update Corp identities have narrower title ribbons. Four Magnum Opus reprints keep their original subtype dividers. Minimum lettering contrast across the 36 revised backgrounds was 5.71 to 1.

Reviewed all 54 adjusted English HD scans for lost content. Relative to the standard frame, the largest horizontal trim is 3.23 pixels at 300 pixels wide. This removes a sliver of outer rail or background. The original illustrations needed no outpainting. A circular radius of 5% of the width on the board, in the reading view and in zoom preserves the corners of Weyland emblems. Across 1,343 non-neutral FFG prints, every emblem pixel at least half opaque fit inside the rounded outline at HD size.

The rendered images and all 43,102 historical media digests agreed. Relative to the preceding color correction, 1,630 printings changed. The median increase per changed image was 4,912 bytes on the board and 4,968 bytes in HD, uncompressed. The board needs no separate badge or frame request. Verified 561 media paths on the local server.

The updated art passed board, alternate printing and zoom checks in all 13 locales on 45 Chromium and 35 WebKit profiles. These include short landscape phones, every iPhone Duo layout and mixed pointer inputs. After the corner adjustment, all 80 profiles also passed English interactions and computed corner checks under all 13 document languages, including the lesson preview and reading view. Five profiles repeated the interactions with Polish and Traditional Chinese text. These checks used emulated pointer hit testing and DOM activation. Physical devices and animation frame rates remain untested.

### HD frames and offline processing

The offline printer restores the shared outlines on 1,548 FFG faces and 88 low-resolution Magnum Opus and System Update reprints. The other 22 historical templates use supplied HD scans. Bevels, divider lines, sockets, circuitry and print-specific numerals follow the original trim. The existing offline ImageGen detail is confined to the illustrations. Neither a model nor a sharpening filter processes an image during play.

- There are 255 FFG trash costs, including printed zeroes, three on ice and six on operations. All values matched their source scans. Checked 191 program printings, 95 identity fronts, four stat-free backs and 170 reprint stat values. Repainted fields respect the absent, variable and two-digit cases. In Chromium and WebKit, all 846 identity digits matched the expected values at both sizes.
- FFG illustrator lines follow the pictured printing, including 54 reprints with different art. Sixteen Corp identities have no illustrator line. Nine designer credits retain the printed English phrasing. Collector numbers, copyright dates, set symbols and Core copy dots follow the edition. The 47 Revised Core numbers that differ from the catalog are display only. Tiny set symbols are hand-traced.
- Two [artist credits](ui/cards/cardArt.ts) follow the scan where the index disagrees. Bio-Modeled Network (12006) uses the credited artist’s current name, Mia Siergiejew. PAD Campaign (31080) credits Zoe Cohen and Alexis Spicer. The blank line on 31077 uses Zoe Cohen from the supplied index. Card IDs and replay metadata are unchanged.

### Static card files

The board loads compact faces. Inspection and zoom load the selected 750 × 1050 printing. The [media build](deploy/stage-media.mjs) reads, hashes and exports existing bytes. It has no card renderer, fonts to download or image processor. Changing rules, text or a frame requires an explicit authoring pass and review of the affected faces.

- Of 7,440 modern translated faces, 36 have corrected historical templates. The other [7,404 zooms](public/translations/hd/) are individual WebPs. The game preserves printing codes and saved choices.
- 4,598 zooms use published translations. Of these, 4,257 use the [pinned print sheets](data/translatedArtSources.json), and 341 use Simplified Chinese originals. The sheets contain rasterized card faces. Most original images are 744–751 pixels wide. The printer normalizes the trim to 750 × 1050 and typesets corrected rules at that density.
- The [Catalan Midnight Sun Letter sheet](https://nullsignal.games/wp-content/uploads/2022/07/MSCatalan-Letter-Printable-Sheets-1x.pdf) supplies 751 × 1046 images where A4 supplies 481 × 669. The two revised slots use the same printing on the board and in zoom. 33048 adds a divider. On 33053, [NSG replaced the artwork and flavor text](https://nullsignal.games/blog/mestnichestvo-and-russian-imperialism/). The crop on Catalan Devil Charm leaves 684 × 955 pixels. The [typesetter](data/devilCharm.py) uses the matching German art, frame and credits. It restores the paper from adjacent printings and renders the original Catalan wording, accents and italics at full resolution. The pinned sheets supply Minion Pro and Orbitron. Fitted Nimbus Roman supplies small capitals and missing characters. The unique symbol and subtype use traced outlines.
- 2,806 locally translated faces use the matching HD English edition with newly typeset titles, types, rules, symbols and flavor. Twenty-two titles omit inspector-only qualifiers. A revision to the Polish wording on Front Company also appears on its compact face.
- The [archive](server/archiveFaces.ts) stores 60,080 completed historical and Reboot SVGs in 2,311 compressed records. It references unchanged images by digest, shares paper and graded scans, and verifies the restored file digest. Export and local play recover the same bytes. Production serves individual static objects. The 168 [Heist faces](heist/ILLUSTRATIONS.md) are separate SVG files.

#### Updating the static files

Run these commands from `game/` only when the corresponding source changes. Keep the source cache and proof folder outside the checkout. For the localized printers, use Python 3.11 or newer with Pillow, PyMuPDF, NumPy, OpenCV, and the game's Node dependencies. Set `CACHE` to a directory for the pinned sources and `PROOFS` to an empty directory. The first command can fetch missing files with `--download`. Without that flag all four commands are offline.

```sh
python3 -B data/nativeSources.py --cache "$CACHE"
python3 -B data/localPrint.py --cache "$CACHE" --native "$PROOFS"
python3 -B data/nativeSheets.py --cache "$CACHE" --out "$PROOFS"
python3 -B data/nativeChinese.py --cache "$CACHE" --out "$PROOFS"
```

Compare with the registered compact edition and the current language pack. Check both identity faces, sideways text, stat badges, reflows and footer credits. Copy only reviewed files into `public/translations/hd/`. The board thumbnail always comes from this reviewed zoom.

After editing stock, historical, Reboot or Heist faces, run the corresponding offline authoring command. Both compact generators use Sharp. The historical printer keeps scratch files in `.print-cache/`. Builds, exports and games need neither Sharp nor that cache.

```sh
npm ci --prefix data/authoring --ignore-scripts
node --experimental-strip-types data/authoring/compact-stock.mjs
node --experimental-strip-types data/authoring/archive-faces.mjs
node --experimental-strip-types data/authoring/heist-faces.mjs
```

The stock command derives 8,024 board WebPs at 450 × 630 from the 620 English and 7,404 translated HD faces. It preserves transparency, framing and typography. Review and commit both sizes and the updated [pair digests](data/stockDigests.json). An unchanged pair is skipped. Use `--all` after changing the encoder. Export and browser builds reject a stale or missing half of a pair. Only the browser substitutes the new English thumbnail URLs. Original scan hashes in saved games and replays stay intact.

The archive command derives 30,040 board SVGs from the finished historical and Reboot zooms. It scales the viewport to 300 × 420 and downsamples embedded images. Both sizes retain identical vector lettering, badges and frame geometry. Their digests and contents share one archive record. Heist uses a single scalable face at both sizes.

#### Matched board and zoom checks

Compared the 7,404 translated HD sources with the previous board images in small overlapping windows and inspected the outliers. Six Chinese printings wrap the same text differently. The HD sources eliminate a translucent seam and two title smudges. The English review covered all 620 image matches and included visual checks of the largest differences. Several Midnight Sun thumbnails had a different crop or credit banner. Only Catalan Devil Charm needed new lettering in the zoom. Repeating the Uprising export reproduced all 64 Catalan HD faces byte for byte.

At 114 × 160 pixels, a desktop board size, all 8,024 new stock board images were closer to their HD faces than the previous board images. Median absolute color error fell from 2.71 to 1.45 levels out of 255, measured by area resampling with transparent pixels composited on dark gray. This measures fidelity to the selected printing. It does not establish how legible small text is or independently verify the translations. The English board images total 32.6 MB, down from 49.0 MB. The translated images total 362.5 MB, up from 358.9 MB. The browser loads individual images as needed.

At 61 × 86 pixels, a phone board size, median error fell from 1.86 to 0.91. Ten pairs had slightly higher error, by at most 0.026 out of 255. Reviewing each of those ten alongside its HD source revealed no visible defect.

All 60,080 archive digests matched. All 30,040 HD files remained byte-identical. The compact vectors and viewports matched the corresponding HD layouts, including sideways ice and identity reverses. Chromium and WebKit each compared 208 representative pairs. Board SVGs use 2.1% fewer bytes overall. Retaining separate reduced rasters adds about 45 MiB to the archive in the checkout.

The export ran with the image processors and card renderers blocked. Negative checks rejected altered and missing halves of stock pairs. In Learn to play, the highlight and tap target on a translated card both follow the lesson and language, independent of the image URL or size.

The board, card details, nested zoom and alternate printing checks passed across 45 Chromium and 35 WebKit profiles in English and 12 translations. They covered all iPhone Duo layouts, short landscape phones, identity reverses, hidden cards, match printing selections and returning from zoom. Tapping or pressing Enter on an English card with a single printing opens the same zoom control. Closing it or pressing Escape returns focus to the same button. Each profile used pointer interaction, then hit testing and scripted activation for the language sweep. Two Chromium timeouts at 594 × 406 and 1114 × 720 passed on retry. Tests used a simulated board, release images and reduced motion. Physical devices, screen readers and live multiplayer were outside the UI sweep.

The separate Sure Gamble and Conduit lesson sweep passed on the same 80 profiles and 13 languages, including 9,360 target activations. Checked the selected note, highlighted region and excerpt against the hit target. Excerpts for the seven other lesson cards also stayed within the panel and clear of active highlights in 1,547 cases across 17 small portrait profiles and 13 languages. Narrow portrait dialogs use space beside the card to keep longer excerpts clear of the type and selected passage. Japanese, Portuguese and Chinese paragraph boundaries were checked against the printed text. The local game served the expected bundle and 1,061 sampled media digests. All 27 file, deck and recording tests passed with Bun and the private PostgreSQL cluster.

#### Previous HD source checks

All 7,404 translated WebPs decoded at 750 × 1050 and matched their registered locale, printing and SHA-256. No clipped glyphs or overlaps with the stat badges were detected in the 2,806 locally typeset faces. Repeating the Catalan Uprising and Midnight Sun exports reproduced all 129 files byte for byte. Relative to the preceding enlargements, median edge contrast increased 31% in text and 40% in credits on the 4,598 published translations. Edge contrast is a proxy for sharpness. The median zoom size increased from 136,350 to 173,227 bytes. The combined size is 1,295,446,234 bytes.

The export ran with imports of the card renderers and Sharp blocked. Only the 7,404 zooms and three compact faces changed. The local and production manifests matched, all 78,368 unique export objects passed the handoff checks, and the restarted local game served the expected build and 933 sampled media digests.

Board, inspector, zoom and workshop checks passed across 45 Chromium and 35 WebKit profiles in English and all 12 translations. They included short landscape phones, every iPhone Duo layout, printing selection, identity backs, hidden cards and returning to the board. Two Chromium transitions to 385 × 609 and 720 × 540 timed out during parallel runs and passed unchanged on retry. The browsers used a simulated table with release assets and reduced motion. Live multiplayer, physical devices and screen readers were not exercised.

#### Previous enlargement checks

All 43,102 historical SVGs were checked for runtime filters. Relative to the preceding frame update, 1,636 printings changed. The median uncompressed increase per changed face was 6,214 bytes on the board and 7,400 bytes in zoom. The 486 pregraded scans use high-quality lossy WebP, so some illustration pixels can differ slightly from the supplied scans. The warm build reused all 972 pregraded images and all 7,404 translated enlargements. Checks with altered inputs, changed settings and missing or corrupt outputs rebuilt the affected image.

All 7,404 stock WebPs decoded at 750 × 1050. Compared to each intended source, the maximum whole-card mean difference in any RGB channel was 0.38 levels out of 255. The maximum difference for any 50 × 50 tile was 2.82 levels. Alpha values matched in all 341 transparent faces. These comparisons check alignment, cropping and gross image defects. They do not establish the accuracy of the translations.

Across 12 representative historical printings, a Chromium canvas check alternated old and new images and measured decode, draw and pixel readback. Median time at 115 pixels wide rose from 2.2 to 2.5 ms. At 750 pixels it rose from 9.9 to 10.8 ms. These timings exclude the network, used 60 samples per version and size on a busy machine, and do not measure game frame rates.

The responsive board, inspector and zoom checks passed in English and all 12 translations across 45 Chromium and 35 WebKit profiles. They covered print selection, identity backs, hidden and explicitly equipped art, short landscape phones and every iPhone Duo layout. Four Chromium profiles timed out and passed on retry. The checks used emulation, pointer hit testing and scripted activation. Physical devices and assistive technology were not tested. The Reboot catalog arrived separately during this pass. All 61,391 existing media entries matched the expanded export exactly. The local server returned the expected build and all 867 sampled media digests on a paced run.

### Printing checks

The full-text pass checked 43,102 compact and large SVGs against their artwork, paper, printed text and symbol references. Every renderer hash matched the export. Median size was 65,171 bytes on the board and 229,355 bytes on inspection. Three remastered English stock printings already have the current text and use their published faces. Negative checks rejected missing flavor text, an unknown language, a swapped compact portrait and the wrong HD reprint. The [language tests](tests/ui/language.test.ts) compare historical credit amounts, memory values and ability symbols with the English rules while allowing translated word order.

Chromium and WebKit checked each distinct text and paper layout at 300 × 419. They found no clipped text, missing glyphs or collisions. A few serifs and italic strokes extend into the unmasked margins. The lowest sampled contrast against the paper was 7.38 to 1. At 750 pixels wide, the smallest historical rules and flavor were about 20 and 17 pixels respectively. The two sideways booster layouts were the tightest reprints, at about 16 and 14 pixels. Visual checks at full resolution included long flavor passages, identity backs, sideways ice and trash costs on operations and ice. An extra inset keeps agenda descenders away from the faction rail.

All 1,636 restored files decoded at 750 × 1050. Comparisons of average RGB in 16 × 16 cells found no misplaced illustrations. The median orange of the Anarch emblem behind Noise shifted from (220, 95, 51) to (204, 90, 55). Alice measured (202, 91, 55). The local gradients and shadows remain. These checks cannot establish identical fine detail or prove every translation is accurate.

The board, inspector and zoom checks covered 80 emulated layouts in English and the 12 translated languages. They included short landscape phones, all iPhone Duo configurations, hidden cards, identity backs and alternate printings. The shared zoom dialog now reserves space above the card for the close button and focus ring whenever they cannot fit beside it. An independent overlap check passed for every combination. A Chromium timeout during rapid overlay changes passed on retry in all languages. Ten representative profiles also passed tap or mouse checks in Polish and Traditional Chinese. The final German text and changed art passed 152 additional checks. French and Spanish glossary interactions passed on all 80 profiles. The server root in a rule opens the definition, while the title of The Root stays unlinked. Physical devices and screen readers remain untested.

### Previous printing checks

All 36,634 historical SVGs matched their prescribed sources and the exported manifest. Negative checks rejected a substituted or missing modern reverse, a missing historical reverse, an unknown locale and an enlargement from the wrong scan. Median SVG size was 64,713 bytes on the board and 163,799 bytes on inspection.

Chromium and WebKit measured each distinct text layout at 300 × 419, sharing results when the fields, ink, symbols and paper were identical. The check included 56,160 HD fields and 854 original emphasis spans on 515 English faces. Minimum sampled text contrast against the paper was 7.81 to 1. A few letter edges extended past their field boundaries by up to five ink pixels in total. They remained visible. Each browser also rendered 14 full-resolution examples. These checks compare the lettering with the catalog and language packs. They do not establish the accuracy of every translation.

On 80 responsive profiles in 13 locales, PAD Campaign loaded the small image on the board and the large image only on inspection. Zoom opened and closed without covering the trash cost. Checks included the active Biotech reverse, hidden Ice Wall, modern Conduit, equipped art and narrow Workshop and install dialogs. Hover or touch hold loaded HD in English and Simplified Chinese on all 80 profiles. A Chromium check that raced lazy loading passed after waiting for the row image to load. The harness used the exported media hashes, language packs without the FAQ and emulated inputs. Physical devices and screen readers remain untested.

## Earlier audits

For the subsequent review of multi-step choices across 63 cards, see the [walkthroughs and follow-up changes](CHOICE_AUDIT.md). The full-pool results below describe the earlier build.

## Choices held across prompts

December 2, 2026 · Recovery schema 4

We scanned all 613 printed definitions across the six cycles, including 644 generator functions, then traced the shared rules and Heist effects. We tested pairs of choices that reached the same pending menu and the same old state digest. The same next answer produced a different outcome for each example below. This was a verification gap. The original move log still replayed the choices correctly under unchanged rules.

| What the generator remembered | Reproduced examples |
| --- | --- |
| An amount, mode or subtype | Focus Group, Predictive Planogram during The Zwicky Group, Meeting of Minds |
| A card, copy or target | Project Yagi-Uda, Colossus, Complete Image during Prāna Condenser, Spree, Hearts and Minds, Burner, Lethe |
| A pending answer, payment or effect | Umbrella, Baker, Valentão, Piranhas, ZATO City Grid |

The updated digest separated all 15 pairs. Shared cases included Jailbreak's destination during the Cold Site Server toll, visited upgrades during an HQ breach and the order of pending discards. The 40 Heist faces use shared effects and payout choices. We found no separate Heist selection requiring special handling. The audit sampled interactions and cannot exhaust all trigger combinations.

The [choice regressions](tests/engine/suspendedChoices.test.ts) exercise a direct selection and a nested trigger. The [resume tests](tests/server/concurrentMatches.test.ts) cover order, prices, stale buttons and rewinds. [Recovery limits](REPLAY.md#an-update-while-someone-is-choosing) explain why changing a calculation behind identical answers still needs a gameplay test.

## Earlier full-pool audit

November 29, 2026 · Rules fingerprint `2-e9de1b755eb7660c`

We reviewed all 613 canonical cards in the [bundled catalog](data/cards.json), including flip sides, against their definitions and shared engine behavior. The rules baseline is [Comprehensive Rules 26.03](../library/rules/comprehensive-rules-v26.03.txt) and the [NetrunnerDB rulings](../library/raw/netrunnerdb-rulings.json) in the November 16 snapshot. The build links 859 gameplay ruling records to passing named tests. The other five records concern etiquette, illustrations or flavor text. One test can cover several records. A reference does not establish that every variant in a ruling was tested.

## Outcomes and controls for the full pool

The [per-card report](bench/card-audit.csv) combines three different checks. Look up a catalog ID to see its set, type, number of tested effects and modifiers, faces inspected, and controls used. An empty follow-up or sampling field means that check did not exercise a further interaction for this card.

| Check | Result | What it establishes |
| --- | ---: | --- |
| [Effect handlers](bench/handler-outcomes.csv) | 985 / 985 | Omitting one handler makes a named assertion fail. |
| [Modifiers and other card properties](bench/modifier-outcomes.csv) | 320 / 320 | Removing one property changes a tested outcome. |
| Deck-only identities | 4 / 4 | [The Catalyst and The Syndicate](tests/engine/outcomesShared.test.ts) and [Ampère and Nova](tests/rulings/corpRulingsIdentities.test.ts) have deck validation tests. |
| Browser inspection | 613 cards + 7 other faces | On both desktop and touch the enlarged scan decodes at the right proportions, the other faces are listed, and inspection spends no action. |
| Browser plays | 563 non-identities + 5 identity actions | Both inputs reach the intended engine action exactly once. The other 45 identities have no action in the starting fixture. |
| Browser follow-ups | 408 cards | 188 rezzes, 59 scores, 42 breaker actions, 30 other installed abilities and 91 choices. Two hosted breakers require both a choice and an encounter action. |

Before the new tests, 895 of 985 handler omissions caused an assertion failure. In 61 cases the tests still passed. The other 29 failed incidentally, for example when a later scripted move no longer existed. The new harness requires an assertion failure. Some handlers group several actions or dynamic subroutines. A witness proves at least one observable consequence, with no claim about every branch or pairing. The [ice tests](tests/engine/iceCardOutcomes.test.ts) and [paid ability tests](tests/engine/paidInterfaces.test.ts) also check the 191 printed subroutines on 93 ice and the type, strength and timing requirements of all 42 icebreakers.

### Changes players can see

- Starlit Knight shows two tag subroutines before any extra end-the-run subroutines. Winchester identifies the installed cards its traces can trash. Biawak explicitly offers **End the run**.
- Banner protects against subroutines on the encountered barrier. Other effects can still end the run during that encounter.
- Cataloguer, Cultivate, Federal Fundraising and Knowledge Seeker show the order chosen so far. Only effects that grant knowledge of the original positions show those positions. Private picks stay private. Madani distinguishes hosting a card from installing it.
- Long lists show progress and keep search and **Done** accessible on short screens. The inspector offers the other faces even when an alternate face is active.
- Bravado, Kompromat, Boomerang, Mitosis, Neurospike, Retribution and Seamless Launch offer a warning in the card menu when there is no useful target or immediate effect. The shortcut and drag avoid accidental spending. Explicit play conditions, costs and timing restrictions still apply.

[Null Signal’s Elevation rules update](https://nullsignal.games/blog/elevation-rules-update/) removed the general requirement that an effect be able to change the game state. We apply the current rules to Mitosis, including zero installs, despite older ruling 690. Our interpretation of Boomerang is that installing it with no ice leaves no valid encounter for its ability. Turning it faceup without resolving its install ability is a separate case. Changes to legal options can affect resuming older games that recorded a different menu. Persisted replay frames do not depend on recomputing these choices.

### Reproduce the checks

The board harness and responsive walkthroughs load [the audio mute script](tests/audit/muteAudio.js) before navigation. Music, effects and lobby alerts still run through the mixer. Campaign clips still decode, play and advance. The game and its saved settings are unchanged.

For a one-off Playwright check from `game/`, run `await context.addInitScript({ path: 'tests/audit/muteAudio.js' })` before opening the game. In Python, use `context.add_init_script(path="tests/audit/muteAudio.js")`. Omit the script for listening checks.

Run from this directory after installing the normal build dependencies. The browser sweep also requires Playwright and Chromium. Use `PLAYWRIGHT_MODULE` and `CHROMIUM` to point at external installations. Pass individual catalog IDs to the browser command for a focused check.

```sh
npm run build
node --experimental-strip-types tests/audit/run.mjs --all-outcomes > /tmp/handlers.csv
node --experimental-strip-types tests/audit/run.mjs --modifiers > /tmp/modifiers.csv
node --experimental-strip-types tests/audit/interactionRoutes.mjs 1200 1 > /tmp/smart.csv
WINDOWS=1 MANUAL=1 node --experimental-strip-types tests/audit/interactionRoutes.mjs 120 4001 > /tmp/manual.csv
node --experimental-strip-types tests/audit/browser.mjs > /tmp/browser.csv
python3 tests/audit/report.py /tmp/browser.csv /tmp/smart.csv /tmp/manual.csv > /tmp/cards.csv
```

Review the two omission reports against the checked-in indexes before replacing them. The Python join reads those indexes from `bench/`. The browser mounts the real table and applies its commands to prepared engine positions in Chromium at 1440 × 900 and 390 × 844 with reduced motion. The route sampler checks the production control mappings and labels across the deterministic suites and seeded matches. See [check results](CHECKS.md) for the separate visual walkthroughs. Automated checks cannot establish that a first-time player understands a choice.

## Earlier engine refactor

The following results were recorded November 25 with fingerprint `2-94f99941cbe6f006`.

All 985 tracked effects run in the deterministic suites. Bankhar’s replacement subroutine now has its own handler on the card. The original 247 omission checks still pass and the effect-to-test index is unchanged. Four new tests cover Hush removing and restoring Rime’s special rez permission, Hákarl reacting to a subtype gained from Pelangi, declining Bellona in Archives without triggering Audrey or Loup, and Wage Workers counting the same action even if its label changes.

To compare versions, point `REFERENCE_GAME` at a trusted local copy of the old game directory. The sampler loads that engine and checks the initial position, every recorded input, the pending rule choices and all three views after every move. It stops a game at the first discrepancy and reports the seed. See [test results](CHECKS.md) for the comparison with `f235f93`.

```sh
export REFERENCE_GAME=/absolute/path/to/previous/game
node --experimental-strip-types fuzz.ts 500 1
WINDOWS=1 MANUAL=1 node --experimental-strip-types fuzz.ts 200 4001
BOT=1 node --experimental-strip-types fuzz.ts 300 5251
unset REFERENCE_GAME
```

## Outcome verification before the refactor

These results use rules fingerprint `2-638031e38550b055`.

The first audit left 247 effects that had run only in randomized games. We added 140 deterministic cases with assertions about choices, targets, costs, destinations and the resulting game state. The [effect-to-test index](bench/effect-outcomes.csv) gives the test file and case name for each effect. Files live in [tests/engine](tests/engine). Some effects run in several cases.

| Previously sampled effects | Targeted | Tested | Assertion failed when effect was omitted |
| --- | ---: | ---: | ---: |
| Corp agendas, assets, upgrades and operations | 91 | 91 | 91 |
| Runner programs, hardware, resources and events | 80 | 80 | 80 |
| Ice and identities | 76 | 76 | 76 |
| **Total** | **247** | **247** | **247** |

The [omission check](tests/audit/sensitivity.mjs) starts with passing tests, then suppresses each target handler in isolation and reruns the files that exercised it. Each omission must produce an assertion failure. Two effects initially escaped detection because Backstitching and Info Bounty can each identify the same mark. They now have independent tests as well as a shared-mark test.

| Issue found | Corrected behavior |
| --- | --- |
| Slap Vandal and Hush | Removing the broken subroutine doesn't give the program a second activation in the same encounter. |
| The Back | A recoverable card must have a trash symbol in an ability cost. A reference to that symbol in the effect is insufficient. |
| F2P and Lethe | When a console returns to the grip, the Runner must free any excess memory. |
| Descent | When it returns to HQ, hosted cards are trashed by the game. |
| Expendable ice and Angelique | Revealing the card as a cost can earn Hyoubu's first reveal credit. |
| Epiphany Analytica | A theft or qualifying trash while the identity is blank still uses the first occurrence of the turn. |
| Lamplighter | The agenda's original server determines which ice is trashed, including when Détente steals from HQ outside a run. |

All 984 recorded handlers now execute in the deterministic suites. Only the 247 new targets received the individual omission check. That check establishes sensitivity to a missing effect. Incorrect amounts, other branches, choices and combinations can still escape detection. The measurement excludes the 42 passive or shared-logic cards described below.

The full suite passed 960 tests. Repeating the three match configurations below completed 6,250 games, 1,730,792 decisions and 312 reversed-menu replays with no detected failures.

```sh
node --experimental-strip-types tests/audit/run.mjs --outcomes > /tmp/effect-outcomes.csv
node --experimental-strip-types tests/audit/run.mjs --omit-each > /tmp/effect-outcomes.csv
```

Both commands read the original CSV as a fixed checklist and fail on missing targets. The second also checks the assertions by omission. Keep the baseline CSV intact when updating the index.

## Initial audit findings

The rest of this report preserves the baseline from rules fingerprint `2-b88729111f895044`.

| Rule or interaction | Example checked |
| --- | --- |
| First occurrence in a turn | Buffer Drive installed after the first qualifying trash must wait until next turn. Two Drives can rescue different cards from the same batch. Cyberdex Sandbox can't collect a second purge bonus by entering play late. |
| Credit and damage costs | Running Hot leaves the grip before payment. Spending Mystic Maemi's credit and taking core damage can trigger The Twinning and Steelskin Scarring together. The Runner chooses their order before the event becomes active. |
| Attribution and order | Zwicky sees credits when an operation or agenda grants them, even when the payment and later effects leave the Corp's balance unchanged. Tranquility Home Grid's income during an operation doesn't count. Nuvem looks at R&D after the operation goes to Archives. |
| Simultaneous effects and choices | Colossus chooses both trash targets before either leaves play. Key Performance Indicators draws and shuffles as one mode. Ásmund selects two distinct titles before hosting either. |
| Counters and lasting effects | Cookbook and a virus's install ability work in either order. Brasília and Thunderbolt stack. Talut's bonus survives losing the resource. Arissana's delayed trash cannot follow a program through reinstallation. |
| Changing or suppressing ice | Hush can remove extra subroutines mid-encounter. A pending break keeps its original targets. Anvil, Unsmiling Tsarevna and Gold Farmer distinguish printed subroutines from added ones. |
| Moving and replacing cards | Yagi swaps ice without moving the Runner. Into the Depths counts the replacement when passed. Swaps also handle hosted cards and install reactions. |
| Suppression and prohibitions | Light the Fire! suppresses root abilities on rez, access and trash. Perfect Recall can stop Whistleblower. Charm Offensive cannot select a protected Kessleroid or prevent the Corp replacing it later. |
| Unusual win conditions and rare plays | Tests exercise Jeitinho's alternate win, Afterimage bypassing Lethe, Sericulture's scoring restriction and Chain Reaction against Hostile Architecture. |

Regressions are grouped by [ice and identities](tests/engine/iceIdentityAudit.test.ts), [Runner installations](tests/engine/runnerCardsAudit.test.ts), [Corp installations and agendas](tests/engine/corpCardsAudit.test.ts), [events and operations](tests/engine/actionCardsAudit.test.ts) and [cross-card interactions](tests/engine/rareInteractions.test.ts). Two checks derive expected outcomes directly from printed text for 86 simple subroutine slots and 25 icebreakers facing three ice types. Other tests exercise specific timing windows, targets and amounts.

## Initial effect coverage

The [per-card CSV](bench/card-effects.csv) lists set, type, card ID and handler. A 1 means the effect started executing in the named source. Offering an action, constructing a generator or drawing a card alone does not count.

| Card type | Cards reviewed | Cards without tracked handlers | Tracked handlers | Entered in tests | Entered only in sampled games |
| --- | ---: | ---: | ---: | ---: | ---: |
| Agenda | 59 | 5 | 85 | 53 | 32 |
| Asset | 60 | 1 | 83 | 51 | 32 |
| Event | 63 | 0 | 110 | 96 | 14 |
| Hardware | 52 | 3 | 83 | 67 | 16 |
| Ice | 93 | 0 | 251 | 188 | 63 |
| Identity | 50 | 5 | 67 | 54 | 13 |
| Operation | 65 | 2 | 70 | 54 | 16 |
| Program | 79 | 21 | 93 | 73 | 20 |
| Resource | 57 | 2 | 96 | 66 | 30 |
| Upgrade | 35 | 3 | 46 | 35 | 11 |
| **Total** | **613** | **42** | **984** | **737** | **247** |

The original combined runs reached all 984 tracked handlers. For 94 cards, all tracked handlers ran only in the sampler. The rows with `test=0` defined the follow-up checklist above.

The 42 cards with a blank handler use passive rules, shared breaker logic or deck restrictions. The recorder also omits static modifiers and legality predicates on cards with other tracked effects. Some of these have independent tests, including Hackerspace's host discount, K2CP Turbine, scoring requirements and the icebreakers above.

Entry can end in a declined choice or a condition that does nothing. Menu options from the same ability provider share one entry, as do dynamically generated subroutines. A test can enter an effect incidentally. These numbers measure execution of registered effects. They cannot establish how many combinations behave correctly.

## Randomized matches and replay

| Configuration | First seed | Games | Decisions | Replays | Failures |
| --- | ---: | ---: | ---: | ---: | ---: |
| Smart timing, sampled legal moves | 552201 | 4,000 | 737,777 | 200 | 0 |
| Always stop, manual payments | 761501 | 1,250 | 730,198 | 62 | 0 |
| Hard AI on both sides | 401001 | 1,000 | 259,170 | 50 | 0 |

All three runs observed the 611 Open-eligible cards. The two starter-only identities fall outside the sampler. Only the first row contributes to the CSV. The sampler checks hand visibility, priority, nonnegative credit pools, finite values, Runner hosts and progress. Every twentieth seed replays recorded decisions with each menu reversed and compares the final frame.

Seed 555531 exposed a crash when a blocked Runner trash left a marker on Kessleroid. A later Corp install tried to pay for ice that should have been removed. The engine now keeps attribution on the trash instruction. Both the reduced test and the original game pass.

## Repeat the checks

Run from `game/`. The recorder loads only in the audit subprocesses. Omit the game count and seed for a report from the engine, ruling and puzzle tests alone.

```sh
npm run check
npm test
npm run build
node --experimental-strip-types tests/audit/run.mjs 4000 552201 > /tmp/card-effects.csv
MANUAL=1 WINDOWS=1 node --experimental-strip-types fuzz.ts 1250 761501
BOT=1 node --experimental-strip-types fuzz.ts 1000 401001
node --experimental-strip-types fuzz.ts 1 555531
```

A change to rules or legal menus can change the sampled line for a given seed. Preserve a reduced scenario for each failure. The highest remaining risk is interaction among multiple nested reactions, especially when effects change source activity, zone or legal targets. Random matches cannot judge the intended outcome of every such sequence.
