# Trace Seven terminology audit · December 2026

Use the in-game Field Guide to look up English or translated terms. The [definitions](ui/table/lessonTerms.ts), [language packs](data/languages/), [interface translations](ui/i18n/) and [card labels](ui/cards/labels.ts) supply the displayed wording. The English card identifiers and game events stay the same when switching languages.

## Chinese card text and printings

F2PDrafer shared the *Translation Glossary for Matecat*, the [Simplified Chinese card catalog](https://gitee.com/chengjianlong1/ringsdb-zh/raw/master/data/nrdb-zh-cards.json) and the [Sneakdoor Beta card images](https://printing.sneakdoorbeta.net/zhCN/xlarge/34005.webp). The December 9, 2026 catalog covers all 613 stock cards. The workbook supplies zh-CN terms on the Everything and Subtypes sheets. Its zh-TW columns are empty.

For future updates, match the catalog by printing code and check the English rules, including the reverse of each identity. Split the Chinese text at the same ability and choice boundaries as the English text. Keep numbers, icons and named card references intact. The packs use individual English rules lines as keys, so a shared line also updates choices and subroutine labels. Check optional payments, mandatory effects, faceup cards and host cards against the current rules. For example, paying for Vasilisa is optional. Once paid, placing the advancement counter is required.

Use the glossary in game instructions. Follow the actual print when a subtype differs. Location and Priority read 场所 and 优先, and Mandate reads 命令. Keep searching a deck (搜寻) distinct from using a search box (搜索). The Traditional text was adapted with OpenCC and the Traditional printings. Keep their card names and terms such as 操作器, 接近, 身分, 指令, 計分區 and 網路傷害.

The [source index](data/translatedArtSources.json) pins individual images for Liberation, remastered Ashes and System Gateway, four Borealis corrections and Dewi’s front in Elevation. Sneakdoor Beta numbers the first reverse `-0`, which corresponds to `/1` in the game. Compare the illustration, title, subtype and rules with the current face before changing an image. Keep the printed name in [printedTitles.json](data/printedTitles.json) and earlier or alternative spellings in [zhHansAliases.json](data/zhHansAliases.json). Regenerate [translations.json](data/translations.json) with `python3 data/translations.py` from the game directory.

Both online resources can change. SHA-256 digests of the reviewed text inputs are recorded here. The original workbook and the full external database are outside Git.

| Input | SHA-256 |
| --- | --- |
| Matecat glossary | `c33881880ea76126d534fd21a0bc641c4800e1c0d65a7a4e0525e3ca2f041423` |
| nrdb-zh-cards.json | `473596cd920193978c8ec2d3aa8bcc9a3aa97be3ec97682c3b6cca43a5342e44` |

### Local corrections on Chinese card faces

The inspector and these three cards use the same rules in both scripts. The [live Simplified catalog](https://gitee.com/chengjianlong1/ringsdb-zh/raw/master/data/nrdb-zh-cards.json) and the images linked below still had the following wording when checked on December 9, 2026.

| Card | Difference from the current rules |
| --- | --- |
| [Envelopment](https://printing.sneakdoorbeta.net/zhCN/large/33060.webp) | The older print places the added subroutines before the printed ones. They go before **all other** subroutines. |
| [Raindrops Cut Stone](https://printing.sneakdoorbeta.net/zhCN/large/33068.webp) | The translation reverses two steps. Draw for the hosted power counters first, then gain 3 credits. |
| [The Wizard’s Chest](https://printing.sneakdoorbeta.net/zhCN/large/34070.webp) | The older print omits **faceup**. The Traditional printing already specifies faceup. Both panels now use the inspector’s full wording. |

Some differences are limited to the catalog. [Vasilisa](https://printing.sneakdoorbeta.net/zhCN/large/33054.webp) has an extra 可以 before placing the counter. [Gachapon](https://printing.sneakdoorbeta.net/zhCN/large/26069.webp) omits **faceup**. [Digital Rights Management](https://printing.sneakdoorbeta.net/zhCN/large/27006.webp) omits **from HQ** and the remote server’s **root**. [La Costa Grid](https://printing.sneakdoorbeta.net/zhCN/large/27005.webp) also omits **root**. [Cataloguer](https://printing.sneakdoorbeta.net/zhCN/large/34088.webp) drops the last character of 研发中心. The linked images and both inspector translations already include the correct wording for these details.

These are local Trace Seven edits. The [source index](data/translatedArtSources.json) marks each affected printing with `corrections`. The [Chinese printer](data/nativeChinese.py) takes the bounds and approved wording from the [saved panels](data/printCorrections/) and typesets the inspector text and icons directly on the HD face. The title, illustration, frame, flavor text and attribution come from the same edition.

To revise a panel, update the language pack and the PNG’s UTF-8 `Rules` field, including line breaks and symbol tokens. The printer checks that the field matches the inspector. Keep the nontransparent bounds aligned with the rules box in the 450 × 630 coordinate system. When a new printing matches the inspector, remove the correction from the source index and retire its PNG.

### Traditional Chinese rules panels

The Traditional deck uses the publisher's illustrations, titles, type lines, stats, flavor text and credits. Of 620 faces, 607 use [reviewed rules rectangles](data/traditionalPanels.json), including all seven alternate identity faces. Three use the corrections above and seven keep the original rules. The remaining three use [historical templates with updated rules](data/earlierRules.json) in both Chinese scripts.

After changing Traditional rules, prepare the cache and staging directory as described in [Updating the static files](CARD_AUDIT.md#updating-the-static-files). From `game/`, run `python3 -B data/nativeChinese.py --cache "$CACHE" --out "$PROOFS" --locale zh-Hant`. The [inspector export](data/printRules.tsx) resolves card names and draws the game's icons. The [printer](data/traditionalPrint.py) uses the pinned Noto Sans CJK TC Medium font, clears the old lettering, fits the translated paragraphs and leaves space for the frame and badges. It scales the rectangles to the 750 × 1050 face. Coordinates are left, top, right and bottom in 450 × 630 units. Right and bottom are exclusive.

Review the changed images, especially line breaks, symbols, and the boundaries with flavor text and corner badges. If one of the seven untouched cards needs new wording, add its rectangle to the index first. Recheck rectangles when replacing a publisher PDF.

## Local card images and flavor text

For stock faces absent from [the translated printings](data/printedTitles.json), [the printer](data/localPrint.py) uses the English HD image pinned in [cardArt.json](data/cardArt.json). It takes the title, type, subtypes, rules and icons from [the inspector export](data/printRules.tsx). The [header rectangles](data/printHeaders.py) and [rules panels](data/printAreas.py) leave illustrations, stats, badges and credits in place. After editing a language pack, run `python3 -B data/localPrint.py --cache "$CACHE" --native "$PROOFS"` from `game/` with the pinned fonts in the cache and an empty proof directory.

For all localized stock, compare the HD proofs with the inspector and the matching edition. Copy approved files into `public/translations/hd/` and run `node --experimental-strip-types data/authoring/compact-stock.mjs` from `game/` to derive the compact WebPs from the finished HD faces. See [Updating the static files](CARD_AUDIT.md#updating-the-static-files) for setup and checks.

[Flavor text](data/printFlavor/) is a Trace Seven translation of the [archived English text](../library/raw/netrunnerdb-cards.json). It appears only on the image. Match the depicted printing, including attribution lines and identity backs. The archive combines some faces in a single entry. Matryoshka uses its first variant, and Méliès U has three different quotes on its backs. Preserve machine code and intentional glitches. Some translations retain the Latin mottos. The printer checks coverage against the archive and stops if text cannot fit or a glyph is missing. Inspect each changed face at full size, especially lines around credits and badges.

When checking rules, compare timing, eligible targets, costs, zones and optional effects with the English card. In Catalan, distinguish passing ice from bypassing it. Use the same subtype names in effects and type lines. French printings use Crime for Job and Relation for Connection. For Japanese Self-modifying Code, prefer the language pack to the older archive text so the shuffle names the stack.

Five other printings have [saved rules panels](data/printCorrections/) that match the inspector. The [source index](data/translatedArtSources.json) marks these as corrections. Run `python3 -B data/nativeSheets.py --cache "$CACHE" --out "$PROOFS"` to rebuild the HD faces. The printer checks the saved text against the inspector before typesetting it.

| Printing | Language | Rule clarified |
| --- | --- | --- |
| Into the Depths · 33023 | Catalan | Count every time the Runner passed ice, including repeated passes. |
| Into the Depths · 33023 | Portuguese | Each option is available once per run. |
| Raindrops Cut Stone · 33068 | Polish | Draw and gain credits when the run ends. |
| Letheia Nisei · 26046 | German | If the Corp trashes the upgrade, the Runner moves to the outermost position and may jack out. |
| Keiko · 26070 | German | Credits must be spent from an installed companion. |

## Reference cards and game text · December 9, 2026

The first review used playable card faces. The [card extractor](data/nativeSheets.py) skips the reference inserts. This follow-up checked the inserts in the four PDFs from the [December 2025 translation update](https://nullsignal.games/blog/december-2025-translation-update/) and the other available print-and-play editions below. The page links use PDF page numbers. A dash means no local insert for that set was reviewed.

Gateway covers basic actions, runs and access. Elevation adds timing, damage, counters and hand size. Vantage Point explains the bad publicity fund. The Field Guide now recognizes *maximum hand size* and *bad publicity fund* in English and translation. Where a local insert was unavailable, the wording follows other local card text, rulings or an editorial translation of the English rules.

The scan compared 141,280 existing translated entries against their English keys at `a2e8e11b`. This includes the 69 historical release strings per language, which were left intact. Each key counts once per language, including interface text that overrides the download. The changed counts include the two rewritten definitions and exclude new keys. They include changes to 38 of the translated guide headings. A separate comparison found 971 changed rules texts among the 676 rendered card faces per language. Card titles and printed images are unchanged.

| Language | HQ | R&D | Archives | Changed entries | Gateway | Elevation | Vantage Point |
| --- | --- | --- | --- | ---: | --- | --- | --- |
| English | HQ | R&D | Archives | — | [10–12](https://access.nullsignal.games/Gateway/English/English/SystemGatewayEnglish-A4%20Printable%20Sheets%201x.pdf#page=10) | [2–3](https://access.nullsignal.games/Sets/PnPs/Elevation/English/Elevation-1x-A4-print-and-play_ENG.pdf#page=2) | [2](https://access.nullsignal.games/Sets/PnPs/Vantage%20Point/English/Vantage-Point-English-A4-PNP-x1.pdf#page=2) |
| Català | SC | R+D | Arxius | 549 | [10–12](https://access.nullsignal.games/Gateway/catalan/Catalan/SystemGatewayCatalan-A4%20Printable%20Sheets%201x.pdf#page=10) | — | — |
| Deutsch | HQ | F&E | Archiv | 297 | [10–12](https://access.nullsignal.games/Gateway/german/German/SystemGatewayGerman-A4%20Printable%20Sheets%201x.pdf#page=10) | [2–3](https://access.nullsignal.games/Sets/PnPs/Elevation/German/Elevation_PNP_1x-A4_german.pdf#page=2) | [2](https://access.nullsignal.games/Sets/PnPs/Vantage%20Point/German/NSG-PnP-A4x1_VantagePoint_german.pdf#page=2) |
| Español | SC | I+D | Archivos | 829 | [1](https://nullsignal.games/wp-content/uploads/2023/02/system-gateway-final-pnp-a4-BUNDLE-SPANISH.pdf#page=1) / [12](https://nullsignal.games/wp-content/uploads/2023/02/system-gateway-final-pnp-a4-BUNDLE-SPANISH.pdf#page=12) | [2–3](https://access.nullsignal.games/Sets/PnPs/Elevation/Spanish/Core-Elevation-PnP-A4-x1-Spanish-v101.pdf#page=2) | — |
| Français | QG | R&D | Archives | 225 | [10–12](https://access.nullsignal.games/Gateway/french/French/SystemGatewayFrench-A4%20Printable%20Sheets%201x.pdf#page=10) | [2–3](https://access.nullsignal.games/Elevation/PNP_French/Elevation_PNP_1x-A4_french.pdf#page=2) | — |
| Italiano | QG | R&S | Archivi | 847 | [1](https://nullsignal.games/wp-content/uploads/2021/04/system-gateway-final-pnp-a4-BUNDLE-ITALIAN.pdf#page=1) / [12](https://nullsignal.games/wp-content/uploads/2021/04/system-gateway-final-pnp-a4-BUNDLE-ITALIAN.pdf#page=12) | — | — |
| 日本語 | HQ | R&D | アーカイブ | 86 | [1](https://nullsignal.games/wp-content/uploads/2023/02/system-gateway-final-pnp-a4-BUNDLE-JAPANESE.pdf#page=1) / [12](https://nullsignal.games/wp-content/uploads/2023/02/system-gateway-final-pnp-a4-BUNDLE-JAPANESE.pdf#page=12) | — | — |
| 한국어 | HQ | R&D | 기록보관소 | 480 | [1](https://nullsignal.games/wp-content/uploads/2023/02/system-gateway-final-pnp-a4-BUNDLE-KOREAN.pdf#page=1) / [12](https://nullsignal.games/wp-content/uploads/2023/02/system-gateway-final-pnp-a4-BUNDLE-KOREAN.pdf#page=12) | — | — |
| Polski | KG | DBR | Archiwum | 459 | [1](https://nullsignal.games/wp-content/uploads/2021/07/system-gateway-final-pnp-a4-BUNDLE-POLISH.pdf#page=1) / [12](https://nullsignal.games/wp-content/uploads/2021/07/system-gateway-final-pnp-a4-BUNDLE-POLISH.pdf#page=12) | — | — |
| Português | QG | P&D | Arquivos | 288 | [3–4](https://access.nullsignal.games/Gateway/portuguese/Portuguese%20new/NSG-PnP-A4x1_SystemGateway_RE_portuguese_new.pdf#page=3) | [2–3](https://access.nullsignal.games/Sets/PnPs/Elevation/Portuguese/Elevation_PNP_1x-A4_portuguese.pdf#page=2) | — |
| Русский | HQ | R&D | Архивы | 226 | [10–12](https://access.nullsignal.games/Gateway/russian/Russian/SystemGatewayRussian-A4%20Printable%20Sheets%201x.pdf#page=10) | — | — |
| 简体中文 | 总部 | 研发中心 | 档案库 | 355 | [1](https://nullsignal.games/wp-content/uploads/2021/04/system-gateway-final-pnp-a4-BUNDLE-SIMPLIFIED-CHINESE.pdf#page=1) / [12](https://nullsignal.games/wp-content/uploads/2021/04/system-gateway-final-pnp-a4-BUNDLE-SIMPLIFIED-CHINESE.pdf#page=12) | [2–3](https://access.nullsignal.games/Elevation/SimpChinese/Core-Elevation-ZHS-PNP-A4-x1.pdf#page=2) | [2](https://access.nullsignal.games/Sets/PnPs/Vantage%20Point/Chinese-Simplified/Vantage-Point-ZHS-A4-PNP-x1.pdf#page=2) |
| 繁體中文 | 總部 | 研發中心 | 檔案庫 | 371 | [10–12](https://access.nullsignal.games/Gateway/traditionalchinese/TraditionalChinese/SystemGatewayTraditionalChinese-A4%20Printable%20Sheets%201x.pdf#page=10) | [2–3](https://access.nullsignal.games/Elevation/TradChinese/Core-Elevation-ZHT-PNP-A4-x1.pdf#page=2) | [2](https://access.nullsignal.games/Sets/PnPs/Vantage%20Point/Chinese-Traditional/Vantage-Point-ZHT-A4-PNP-x1.pdf#page=2) |
| **Total** | | | | **5,012** | **13 PDFs** | **7 PDFs** | **4 PDFs** |

### Applying the printed terms

Use the six [board labels](ui/i18n/table.ts) for named zones, including in lessons, logs, puzzle hints and rulings. Keep hand, deck and discard pile for explanations and instructions that apply to either player. Heist Headquarters is a location in the story. Core damage reduces maximum hand size. Discarding to that limit and trashing a card are different actions.

- **Catalan and Spanish** distinguish passing ice, breaching a server and accessing a card. Spanish uses *plan* and *habilidad con coste* from Elevation where Gateway varies. Catalan keeps *Passa el gel* separate from *Supera* for bypass.
- **German and French** use the instructions on the run cards to resolve ambiguous headings. German uses *Archiv* in the body and *Archivs* in the genitive. French uses *fracturer* for the breach and *accéder* for the individual cards under the *Infiltrer* heading.
- **Italian and Brazilian Portuguese** use *epurare* and *expurgar* for purging virus counters. Removing one counter is a different instruction. Italian uses *ottieni* for gaining credits. Portuguese uses *desconectar* for jacking out, following Gateway and Karunā.
- **Japanese and Korean** use 消費型能力 and 지불 능력 for paid abilities. Korean distinguishes 발동 for playing a card from 재생 for replaying a recording. 본부 and 연구개발부 are searchable expansions of HQ and R&D. The board keeps the abbreviations.
- **Polish and Russian** retain case endings in prose. Polish uses *garść* for the grip and *Interakcja z lodem* for the encounter. Russian distinguishes *забег* (run), *взлом сервера* (breach) and *сломать подпрограмму* (break a subroutine).
- **Simplified and Traditional Chinese** use different terms for the grip (操控器 / 操作器), paid ability window (付费能力窗口 / 付費能力時機點) and bad publicity fund (负面声誉基金 / 負面聲譽資金). Traditional Chinese follows Elevation for the grip.

Aniccam ruling 581 calls the destination of Networking “HQ” in the English answer. Networking returns to the Runner’s grip. The [displayed ruling](build.mjs) marks the correction as `[the grip]`. The source record and game behavior are unchanged.

The [language check](tests/checkLanguages.ts) requires the local name or an accepted inflection for explicit central server references and common phrases naming Runner zones. It checks interface and pack entries and assembled card text. It checks presence, so it cannot detect every swapped role or repeated mention inside a sentence. The broader review also checked terms in context, including uses of *stack* as a verb. See the [browser checks](CHECKS.md#responsive-ui-checks) for coverage.

## Glossary links in translated rules

In Learn to play, Story and the Field Guide, name the card type on first use. The Corp advances and scores **agendas**. The Runner steals them. **Ice** protects a server. The Corp can **rez** ice as the Runner approaches. Icebreakers break **subroutines**. Keep flavorful language in dialogue and preserve printed names in each language, including *projet* in French and *Projekt* in Polish.

Use [LessonText](ui/table/LessonText.tsx) for an English instruction. For [coaching](story/coach.ts) that names a card or server, keep a message with card and server references until display. Give LessonContent the English source and its localized text so it can match inflections and find visible board references. Use passive keyword links inside a button to keep the action available on a tap. A mouse hover or a touch hold shows the definition.

The card reader and Field Guide search share [printed spellings and inflections](ui/i18n/glossaryForms.ts). Add the forms used on cards under the English glossary label. Use complete words or phrases, including case endings. Chinese and Japanese keywords can be followed immediately by a quantity. A number can also precede a keyword without a space in Chinese, Japanese and Korean. In translated rules, the English paragraph determines which meanings are eligible. For example, French *fin du piratage* can describe when something happens or tell the Runner to end the run.

`npm run check` checks that every printed paragraph with an English Root link retains it in translation. To review all glossary terms, run the following from `game/`.

```sh
node --experimental-strip-types tests/checkLanguages.ts --glossary
```

For each language and term, the report counts paragraphs on card faces where the English matcher found the term and the translated matcher missed it. Heist systems display separate outcome text and are excluded. Review gaps in context. A translation can express “hosted” as “on this card” or use a word for “hand” that applies to either player. Avoid giving ordinary words a more specific definition than the text supports.

## Earlier card and glossary review

This review covered English and all 12 translations. It used the 120 Field Guide concepts, 75 card subtypes, 10 card types, 7 factions and both roles to look for inconsistent names across the board, commands, card details, explanations, lessons, puzzles, rulings and logs. We compared the English labels to the [Comprehensive Rules 26.03](../library/rules/comprehensive-rules-v26.03.txt) and the [669 playable cards](data/cards.json). “Hand limit” and “Pass ice” are teaching labels. “Priority event”, “Double subtype” and “Triple subtype” distinguish a card subtype from an ordinary word.

[Null Signal Games describes its translation process](https://nullsignal.games/blog/translating-elevation/). We found several public glossaries and guides but could not verify a public copy of the publisher's multilingual glossary. The following order helps resolve differences.

1. Establish the mechanic from the [current rules](https://rules.nullsignal.games/) and [changes from Android: Netrunner](https://nullsignal.games/players/major-changes/). Check the card's current English text, including errata.
2. Check local terminology in recent NSG printings and player guides. The [print index](data/translatedArtSources.json) records source URLs, checksums and card codes by PDF page. The [card metadata](https://github.com/Null-Signal-Games/netrunner-cards-json/tree/dd06164a17d19fd798a00c4d6f18d49074f30e61/v2/translations) helps with factions and subtypes. Translated titles alone don't establish a translation of the rules text.
3. Consult legacy and community references for gaps. Examples include the [German rulebook](https://www.spiele4us.de/wp-content/uploads/2022/10/android-netrunner-kartenspiel-lcg-starterbox-n006801170.pdf#page=31), [French glossary listing](https://boardgamegeek.com/filepage/83368/anr-glossary-french-translation), [Polish rulebook](https://gramywplanszowki.pl/storage/games/671/files/android-netrunner-lcg-instrukcja.pdf#page=31), [Japanese rules reference](https://www.arclight.co.jp/ag/errata/ADN49%20web%20Rules%20Reference%20JPN.pdf) and [Korean community glossary](https://github.com/castigar/netrunner-glossary/blob/main/data/rule_terms_gold.json). Editions differ. Keep game wording where there's no clear local equivalent.

### Earlier coverage by language

The counts compare existing English keys at `c5a680e9` with the corrected wording at `a6d00605`. Each locale counts a key once, with the bundled UI row taking precedence over the JSON pack. The totals also include the 55 lesson keys per language added in `6ac3e119`, of which 247 translations changed. Release notes and keys introduced by this audit are excluded. “Guide” compares 120 displayed labels across the two versions, including the renamed Lockdown operation. “Prints” counts available localized faces, including alternate printings. English supplies the source keys.

| Language | Existing keys | Changed | Guide | Prints | Runner deck | Runner discards |
| --- | ---: | ---: | ---: | ---: | --- | --- |
| Català | 11,674 | 3,545 | 29 | 467 | Muntó | Pila |
| Deutsch | 11,669 | 2,457 | 30 | 620 | Stapel | Ablage |
| Español | 11,686 | 2,598 | 18 | 289 | Montón | Pila |
| Français | 11,674 | 1,377 | 15 | 486 | Pile | Tas |
| Italiano | 11,676 | 3,554 | 29 | 337 | Stack | Heap |
| 日本語 | 11,708 | 1,373 | 28 | 274 | スタック | ヒープ |
| 한국어 | 11,726 | 1,775 | 13 | 209 | 스택 | 힙 |
| Polski | 11,693 | 4,258 | 25 | 337 | Stos | Sterta |
| Português | 11,691 | 3,959 | 25 | 289 | Pilha | Lixeira |
| Русский | 11,717 | 3,972 | 25 | 77 | Стек | Сброс Бегущего |
| 简体中文 | 11,727 | 1,573 | 29 | 490 | 存储栈 | 堆阵 |
| 繁體中文 | 11,727 | 2,007 | 32 | 620 | 儲存棧 | 堆陣 |
| **Total** | 140,368 | 32,448 | 298 | 4,495 | | |

### Earlier decisions by language

Printing codes below can be looked up in the print index. Some terms have several translations within a single set.

- **Catalan** uses Muntó for the Runner deck and Pila for discards (34091, 34094). Obrir bretxa and accedir are separate steps (30013, 34093). Furtar a plan is distinct from drawing a card.
- **German** separates loading ice (laden), charging (auffüllen, 33021) and loading counters (aufladen, 36049). The subtype on 36053 reads Verdoppeln. The labels for core damage (35041) and the Liability subtype (36062) use Substanzschaden and Belastung.
- **Spanish** uses Montón and Pila (35004, 35006, 35009) and Empuñadura for the hand (30003). The distinction matters when a card retrieves a program from discards. Charge and Load share a label in both Spanish and Catalan. Searching the guide returns both definitions.
- **French** uses QG and fracturer (30013), neutraliser (30006), mauvaise presse (33123) and dégât sévère (35041). Activer, charger and recharger have different meanings. The operation subtype Urgence is distinct from the Heist deadline (Verrouillage). Older French prints such as 34117 use Illicite for cards now classed as Liability.
- **Italian** preserves Grip, Stack, Heap and the printed ice subtypes. Materializzare and smaterializzare refer to rez and derez. Check 30011, 33052, 33067, 33098 and 33108.
- **Japanese** distinguishes 開示 (expose) and 公開 (reveal), and uses 計画ポイント, 非レゾ and 消費型能力. ダブル refers to a named subtype. See the Japanese rules reference above.
- **Korean** distinguishes 깨기 from 파괴자 and uses 대면, 침투 and 파수. 더블 refers to a named subtype. The available prints end with System Gateway.
- **Polish** uses KG, DBR, Archiwum and distinct names for the three Runner zones. The counted forms of znacznik namiaru, znacznik reakcji and stealth credits follow the same terminology as the card text. Check 30013, 33018, 33057 and 33127.
- **Brazilian Portuguese** uses Pilha and Lixeira. See 35004, 35009 and the [Runner](https://nullsignal.games/pt-br/jogadores/aprenda-a-jogar/aprenda-a-jogar-runner/) and [Corp](https://nullsignal.games/pt-br/jogadores/aprenda-a-jogar/aprenda-a-jogar-corp/) guides. The game follows these even where an earlier print such as 33067 differs.
- **Russian** uses Бегущий, роль and развернуть. Check 30006, 30011, 30015, 30039 and 30058. Only System Gateway printings were available.
- **Simplified Chinese** uses 特性, 接驳, 事务, 操控器 and 网域伤害. Compare the [NSG beginner guide](https://nullsignal.games/zh-hans/新手指南/) and [run guide](https://nullsignal.games/zh-hans/新手指南/新手指南：潜袭篇/) with the card faces.
- **Traditional Chinese** uses 身分, 接近, 指令, 操作器 and 網路傷害. Check the Traditional Chinese printings independently when adding terms. Converting characters from Simplified Chinese misses these differences.

## Limits and maintenance

The catalog scan used recurring wording, optical character recognition and targeted visual checks of prints. Coverage varies by set and language. This was a terminology review. No native speaker or publisher reviewed every sentence, and some inflections or paraphrases may still need correction. Card images, historical release entries and recorded moves were left intact.

When changing a term, check the label and its definition, the lowercase subtype, plural forms and uses in longer sentences. Check for overloaded words such as priority, AI and lockdown before replacing them. Keep placeholders, numbers, symbols, named cards and action targets intact. Run `npm run check` and the search, language, Field Guide and pile tests. See [responsive checks](CHECKS.md#responsive-ui-checks) for browser coverage.

## Historical printing archive

The 2012 and later printings use the supplied NetrunnerDB translation archive
and the [Chinese community card catalog](https://gitee.com/chengjianlong1/ringsdb-zh/raw/master/data/nrdb-zh-cards.json).
For the historical catalog that file includes both FFG and NSG titles.
The December 14, 2026 snapshot supplies 1,413 historical names and 1,411 rules
texts. The 28 missing designs are exclusive to the Terminal Directive campaign. Traditional Chinese starts
from ICU script conversion with terminology changes. Prior Chinese names remain
searchable where available.

Run `python3 data/historicalTranslations.py /path/to/nrdb-zh-cards.json` with
ICU uconv on PATH. The script verifies the snapshot digest and only regenerates
the print/ keys. Put revisions in local/<code>/title or local/<code>/text.
The inspector and generated SVG read the same fields. Historical English faces use the
current English wording. Generated faces crop the supplied illustration and omit
flavor text. Catalog-only cards may fall back to English.

English card titles, subtypes, stats and rules come from the bundled printings.
We compared the 2,460 supplied entries with NetrunnerDB's current card data on
2026-12-19. See [NSG's rules and errata](https://nullsignal.games/rules/comp-rules/).
Card rulings reviewed for the inspector use the version and verification flags
in data/rulingUpdates.json where newer than the bundled ruling. Older localized
printings can predate errata. Completeness of the title and text fields alone
does not establish that every localized instruction reflects a later ruling.

## Reboot faces

Reboot uses the same locale packs and generated prints as historical cards.
[The locale loader](data/rebootTranslations.ts) uses a variant’s original
localized title with a ` (Reboot)` suffix. It reuses the original rules
translation only when the English rules on that face match exactly.

Keep new design titles and rules and any revised rules in
[the Reboot locale files](data/rebootTranslations/). Keys are design IDs.
A reverse that can appear as its own card uses that card’s ID. Otherwise
append the face number, as in `reboot_jinteki_biotech_life_imagined/3`.
The loader rejects missing and unused rows. When updating an ability, review
the text in every locale even if the revision leaves the cost and symbols
unchanged. The language checks compare symbols, card titles and zone terms.
The new translations have not had a native-speaker or publisher review.
