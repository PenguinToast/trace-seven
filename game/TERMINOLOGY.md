# Translation and card terminology

Use the in-game Field Guide to look up [English and translated terms](ui/table/lessonTerms.ts). Keep card identifiers, game events and player text stable across language changes. See [Card translations](README.md#card-translations) for the loading and message APIs and [Interface copy](UX_COPY_AUDIT.md) for choosing what to show.

## Choosing text and card names

| What the player sees | How to supply it |
| --- | --- |
| A label, accessible name, status or tooltip | Reuse a complete key with `t`. Add a short label to the relevant [interface dictionary](ui/i18n/rows.ts) in [locale order](ui/i18n/messages.ts). Put longer text and gameplay templates in all 12 [language files](data/languages/). Avoid duplicate keys across sources. |
| A sentence with changing values | Pass named or numbered slots, preserving each placeholder once per occurrence. Keep counts numeric for plural forms. Use `language.inline` for embedded elements and `phrase` for a short label with multiple meanings. Reserve `catalogKey` for an existing, checked vocabulary. |
| A question, action or match log entry | Build a [message](engine/messages.ts) with `msg` or `named` and the card or server reference visible to that audience. Keep the message intact through recording and replay. Render it with `language.translate`, `language.label` or `language.parts` for links. Never infer a target from translated text. |
| A card title, including alt text and compact labels | Use `language.title(face)` on the projected face or `language.card(card).title` in the catalog. Keep the [LocalizedTitle](ui/i18n/slots.ts) type through helper calls. Use [compactName or identityName](ui/cards/names.ts) for short labels and `cardLabel` at a native text slot. Use `language.hiddenTitle` for an undisclosed card. |
| A player name, deck name or chat line | Preserve it verbatim. Use `opaque` for player text in message slots and `display` for already formatted interface text. Apply `language.names` only to trusted game prose. |

Get the active translator from [useLanguage](ui/i18n/language.tsx). It inherits the match’s naming convention. Pass the format explicitly outside that scope. Resolve labels at display time so a mid-game switch updates the table without losing a move or draft. Keep [language packs and historical text](ui/localeData.ts) out of the [initial board bundle](COLD_LOAD.md).

For example, Spanish prints both Conduit and Pipeline as *Conducto*. The game shows *Conducto (Conduit)* and *Conducto (Pipeline)*. In Reboot, the revised Pipeline takes the familiar label and a displaced original in an invalid deck adds *(FFG)*. Let [card resolution](ui/i18n/cards.ts) supply those qualifiers. Search and export can use `canonicalSpelling` for the original spelling. A printed title alone can be ambiguous.

## Reviewing a change

Check the label, its definition, subtype forms, plurals and longer sentences. Verify costs, symbols, timing, targets and optional effects against the English card. Check words such as *priority*, *AI* and *lockdown* in context before replacing them. Printed and local translations can predate errata. These are unofficial translations with uneven native-speaker review.

From `game/`, run `npm run check`. The [language check](tests/checkLanguages.ts) covers keys, placeholders, zone terms, searchable aliases and consistent card names across the Workshop, table and log. The [interface checks](tests/checkInterface.ts) and [gameplay checks](tests/checkGameplay.ts) guard the typed slots and message sources. These checks cannot verify meaning or identify every reversed role. The following tests exercise translation, terminology, slot checks, search and public pile visibility.

```sh
node --experimental-strip-types --test tests/ui/{language,lessonTerms,interfaceSlots,workshopSearch,publicPileBatches}.test.ts
```

For UI changes, follow the [responsive checks](CHECKS.md#responsive-ui-checks). Switch languages while the affected control is in use. Check the visible text, accessible name and value, compact variants, hidden information and any linked cards.

## Picking the right term

“Hand limit” and “Pass ice” are teaching labels. “Priority event”, “Double subtype” and “Triple subtype” distinguish card subtypes from ordinary words. When sources disagree, use this order.

1. Check the [bundled rules](../library/rules/comprehensive-rules-v26.03.txt), the [current rules](https://rules.nullsignal.games/) and [changes from Android: Netrunner](https://nullsignal.games/players/major-changes/). Check the card's current English text, including errata.
2. Check local terminology in recent NSG printings and player guides. The [print index](data/translatedArtSources.json) records source URLs, checksums and card codes by PDF page. The [card metadata](https://github.com/Null-Signal-Games/netrunner-cards-json/tree/dd06164a17d19fd798a00c4d6f18d49074f30e61/v2/translations) helps with factions and subtypes. Translated titles alone don't establish a translation of the rules text.
3. Consult legacy and community references for gaps. Examples include the [German rulebook](https://www.spiele4us.de/wp-content/uploads/2022/10/android-netrunner-kartenspiel-lcg-starterbox-n006801170.pdf#page=31), [French glossary listing](https://boardgamegeek.com/filepage/83368/anr-glossary-french-translation), [Polish rulebook](https://gramywplanszowki.pl/storage/games/671/files/android-netrunner-lcg-instrukcja.pdf#page=31), [Japanese rules reference](https://www.arclight.co.jp/ag/errata/ADN49%20web%20Rules%20Reference%20JPN.pdf) and [Korean community glossary](https://github.com/castigar/netrunner-glossary/blob/main/data/rule_terms_gold.json). Editions differ. Keep game wording where there's no clear local equivalent.

### Board labels and reference cards

Use the six [board labels](ui/i18n/table.ts) for named zones, including in lessons, logs, puzzle hints and rulings. Keep hand, deck and discard pile for explanations and instructions that apply to either player. Heist Headquarters is a location in the story. Core damage reduces maximum hand size. Discarding to that limit and trashing a card are different actions.

Gateway covers basic actions, runs and access. Elevation adds timing, damage, counters and hand size. Vantage Point explains the bad publicity fund. Links point to the reference inserts by PDF page. A dash means no local insert for that set was reviewed. The [card extractor](data/nativeSheets.py) skips these inserts.

| Language | HQ | R&D | Archives | Grip | Stack | Heap | Gateway | Elevation | Vantage Point |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| English | HQ | R&D | Archives | Grip | Stack | Heap | [10–12](https://access.nullsignal.games/Gateway/English/English/SystemGatewayEnglish-A4%20Printable%20Sheets%201x.pdf#page=10) | [2–3](https://access.nullsignal.games/Sets/PnPs/Elevation/English/Elevation-1x-A4-print-and-play_ENG.pdf#page=2) | [2](https://access.nullsignal.games/Sets/PnPs/Vantage%20Point/English/Vantage-Point-English-A4-PNP-x1.pdf#page=2) |
| Català | SC | R+D | Arxius | Empunyadura | Muntó | Pila | [10–12](https://access.nullsignal.games/Gateway/catalan/Catalan/SystemGatewayCatalan-A4%20Printable%20Sheets%201x.pdf#page=10) | — | — |
| Deutsch | HQ | F&E | Archiv | Griff | Stapel | Ablage | [10–12](https://access.nullsignal.games/Gateway/german/German/SystemGatewayGerman-A4%20Printable%20Sheets%201x.pdf#page=10) | [2–3](https://access.nullsignal.games/Sets/PnPs/Elevation/German/Elevation_PNP_1x-A4_german.pdf#page=2) | [2](https://access.nullsignal.games/Sets/PnPs/Vantage%20Point/German/NSG-PnP-A4x1_VantagePoint_german.pdf#page=2) |
| Español | SC | I+D | Archivos | Empuñadura | Montón | Pila | [1](https://nullsignal.games/wp-content/uploads/2023/02/system-gateway-final-pnp-a4-BUNDLE-SPANISH.pdf#page=1) / [12](https://nullsignal.games/wp-content/uploads/2023/02/system-gateway-final-pnp-a4-BUNDLE-SPANISH.pdf#page=12) | [2–3](https://access.nullsignal.games/Sets/PnPs/Elevation/Spanish/Core-Elevation-PnP-A4-x1-Spanish-v101.pdf#page=2) | — |
| Français | QG | R&D | Archives | Main du Runner | Pile | Tas | [10–12](https://access.nullsignal.games/Gateway/french/French/SystemGatewayFrench-A4%20Printable%20Sheets%201x.pdf#page=10) | [2–3](https://access.nullsignal.games/Elevation/PNP_French/Elevation_PNP_1x-A4_french.pdf#page=2) | — |
| Italiano | QG | R&S | Archivi | Grip | Stack | Heap | [1](https://nullsignal.games/wp-content/uploads/2021/04/system-gateway-final-pnp-a4-BUNDLE-ITALIAN.pdf#page=1) / [12](https://nullsignal.games/wp-content/uploads/2021/04/system-gateway-final-pnp-a4-BUNDLE-ITALIAN.pdf#page=12) | — | — |
| 日本語 | HQ | R&D | アーカイブ | グリップ | スタック | ヒープ | [1](https://nullsignal.games/wp-content/uploads/2023/02/system-gateway-final-pnp-a4-BUNDLE-JAPANESE.pdf#page=1) / [12](https://nullsignal.games/wp-content/uploads/2023/02/system-gateway-final-pnp-a4-BUNDLE-JAPANESE.pdf#page=12) | — | — |
| 한국어 | HQ | R&D | 기록보관소 | 그립 | 스택 | 힙 | [1](https://nullsignal.games/wp-content/uploads/2023/02/system-gateway-final-pnp-a4-BUNDLE-KOREAN.pdf#page=1) / [12](https://nullsignal.games/wp-content/uploads/2023/02/system-gateway-final-pnp-a4-BUNDLE-KOREAN.pdf#page=12) | — | — |
| Polski | KG | DBR | Archiwum | Garść | Stos | Sterta | [1](https://nullsignal.games/wp-content/uploads/2021/07/system-gateway-final-pnp-a4-BUNDLE-POLISH.pdf#page=1) / [12](https://nullsignal.games/wp-content/uploads/2021/07/system-gateway-final-pnp-a4-BUNDLE-POLISH.pdf#page=12) | — | — |
| Português | QG | P&D | Arquivos | Mão | Pilha | Lixeira | [3–4](https://access.nullsignal.games/Gateway/portuguese/Portuguese%20new/NSG-PnP-A4x1_SystemGateway_RE_portuguese_new.pdf#page=3) | [2–3](https://access.nullsignal.games/Sets/PnPs/Elevation/Portuguese/Elevation_PNP_1x-A4_portuguese.pdf#page=2) | — |
| Русский | HQ | R&D | Архивы | Рука Бегущего | Стек | Сброс Бегущего | [10–12](https://access.nullsignal.games/Gateway/russian/Russian/SystemGatewayRussian-A4%20Printable%20Sheets%201x.pdf#page=10) | — | — |
| 简体中文 | 总部 | 研发中心 | 档案库 | 操控器 | 存储栈 | 堆阵 | [1](https://nullsignal.games/wp-content/uploads/2021/04/system-gateway-final-pnp-a4-BUNDLE-SIMPLIFIED-CHINESE.pdf#page=1) / [12](https://nullsignal.games/wp-content/uploads/2021/04/system-gateway-final-pnp-a4-BUNDLE-SIMPLIFIED-CHINESE.pdf#page=12) | [2–3](https://access.nullsignal.games/Elevation/SimpChinese/Core-Elevation-ZHS-PNP-A4-x1.pdf#page=2) | [2](https://access.nullsignal.games/Sets/PnPs/Vantage%20Point/Chinese-Simplified/Vantage-Point-ZHS-A4-PNP-x1.pdf#page=2) |
| 繁體中文 | 總部 | 研發中心 | 檔案庫 | 操作器 | 儲存棧 | 堆陣 | [10–12](https://access.nullsignal.games/Gateway/traditionalchinese/TraditionalChinese/SystemGatewayTraditionalChinese-A4%20Printable%20Sheets%201x.pdf#page=10) | [2–3](https://access.nullsignal.games/Elevation/TradChinese/Core-Elevation-ZHT-PNP-A4-x1.pdf#page=2) | [2](https://access.nullsignal.games/Sets/PnPs/Vantage%20Point/Chinese-Traditional/Vantage-Point-ZHT-A4-PNP-x1.pdf#page=2) |

### Applying the printed terms

Look up the printing codes in the [source index](data/translatedArtSources.json). Some terms have several translations within one set.

- **Catalan** distinguishes *Passa el gel* from *Supera* for bypass. *Obrir bretxa* and *accedir* are separate steps (30013, 34093). *Furtar* a plan is distinct from drawing a card. See 34091 and 34094 for the Runner zones.
- **German** uses *Archiv* in the body and *Archivs* in the genitive. Separate loading ice (*laden*), charging (*auffüllen*, 33021) and loading counters (*aufladen*, 36049). Use *Verdoppeln* for the subtype on 36053, *Substanzschaden* for core damage (35041) and *Belastung* for Liability (36062).
- **Spanish** follows Elevation for *plan* and *habilidad con coste*. Check 30003, 35004, 35006 and 35009 for the Runner zones. Charge and Load share a label in both Spanish and Catalan. Searching the guide returns both definitions.
- **French** uses *fracturer* for the breach and *accéder* for the individual cards under the *Infiltrer* heading (30013). Use *neutraliser* (30006), *mauvaise presse* (33123) and *dégât sévère* (35041). Keep *activer*, *charger* and *recharger* distinct. The operation subtype *Urgence* differs from the Heist deadline (*Verrouillage*). Older prints such as 34117 use *Illicite* for Liability.
- **Italian** preserves the printed ice subtypes. *Materializzare* and *smaterializzare* refer to rez and derez. Use *ottieni* for gaining credits and *epurare* for purging virus counters. Check 30011, 33052, 33067, 33098 and 33108.
- **Japanese** distinguishes 開示 (expose) and 公開 (reveal), and uses 計画ポイント, 非レゾ and 消費型能力 (paid ability). ダブル refers to a named subtype.
- **Korean** distinguishes 발동 for playing a card from 재생 for replaying a recording. 본부 and 연구개발부 are searchable expansions of HQ and R&D. Use 지불 능력 for paid ability. Distinguish 깨기 from 파괴자 and retain 대면, 침투, 파수 and the subtype 더블.
- **Polish** uses *Interakcja z lodem* for the encounter. Preserve case endings and the counted forms of *znacznik namiaru*, *znacznik reakcji* and stealth credits. Check 30013, 33018, 33057 and 33127.
- **Brazilian Portuguese** uses *desconectar* for jacking out and *expurgar* for purging virus counters. Removing one counter is a different instruction. See 35004, 35009 and the [Runner](https://nullsignal.games/pt-br/jogadores/aprenda-a-jogar/aprenda-a-jogar-runner/) and [Corp](https://nullsignal.games/pt-br/jogadores/aprenda-a-jogar/aprenda-a-jogar-corp/) guides where earlier prints such as 33067 differ.
- **Russian** uses Бегущий, роль and развернуть. Preserve case endings and distinguish *забег* (run), *взлом сервера* (breach) and *сломать подпрограмму* (break a subroutine). Check 30006, 30011, 30015, 30039 and 30058.
- **Simplified and Traditional Chinese** use different terms for identity (特性 / 身分), approach (接驳 / 接近), operation (事务 / 指令), net damage (网域伤害 / 網路傷害), paid ability window (付费能力窗口 / 付費能力時機點) and bad publicity fund (负面声誉基金 / 負面聲譽資金). Compare the [NSG beginner guide](https://nullsignal.games/zh-hans/新手指南/) and [run guide](https://nullsignal.games/zh-hans/新手指南/新手指南：潜袭篇/) with the card faces. Check Traditional printings independently. Follow Elevation for the grip.

Aniccam ruling 581 calls the destination of Networking “HQ” in the English answer. Networking returns to the Runner’s grip. The [displayed ruling](build.mjs) marks the correction as `[the grip]`. The source record and game behavior are unchanged.

## Glossary links in translated rules

In Learn to play, Story and the Field Guide, name the card type on first use. The Corp advances and scores **agendas**. The Runner steals them. **Ice** protects a server. The Corp can **rez** ice as the Runner approaches. Icebreakers break **subroutines**. Keep flavorful language in dialogue and preserve printed names in each language, including *projet* in French and *Projekt* in Polish.

Use [LessonText](ui/table/LessonText.tsx) for an English instruction. For [coaching](story/coach.ts) that names a card or server, keep a message with those references until display. Give `LessonContent` the English source and localized text or pass `language.parts(message)` to preserve visible board references. Use passive keyword links inside a button to keep the action available on a tap. A mouse hover or a touch hold shows the definition.

The card reader and Field Guide search share [printed spellings and inflections](ui/i18n/glossaryForms.ts). Add the forms used on cards under the English glossary label. Use complete words or phrases, including case endings. Chinese and Japanese keywords can be followed immediately by a quantity. A number can also precede a keyword without a space in Chinese, Japanese and Korean. In translated rules, the English paragraph determines which meanings are eligible. For example, French *fin du piratage* can describe when something happens or tell the Runner to end the run.

The language audit in `npm run check` looks for missing translations of the Root glossary link on card faces. To review all glossary terms, run the following from `game/`.

```sh
node --experimental-strip-types tests/checkLanguages.ts --glossary
```

For each language and term, the report counts paragraphs on card faces where the English matcher found the term and the translated matcher missed it. Heist systems display separate outcome text and are excluded. Review gaps in context. A translation can express “hosted” as “on this card” or use a word for “hand” that applies to either player. Avoid giving ordinary words a more specific definition than the text supports.

## Chinese card text and printings

F2PDrafer shared the *Translation Glossary for Matecat*, the [Simplified Chinese card catalog](https://gitee.com/chengjianlong1/ringsdb-zh/raw/master/data/nrdb-zh-cards.json) and the [Sneakdoor Beta card images](https://printing.sneakdoorbeta.net/zhCN/xlarge/34005.webp). The December 9, 2026 snapshot covers the 613 stock cards used for this print run. The workbook supplies zh-CN terms on the Everything and Subtypes sheets. Its zh-TW columns are empty.

For future updates, match the catalog by printing code and check the English rules, including the reverse of each identity. Split the Chinese text at the same ability and choice boundaries as the English text. Keep numbers, icons and named card references intact. The packs use individual English rules lines as keys, so a shared line also updates choices and subroutine labels. Check optional payments, mandatory effects, faceup cards and host cards against the current rules. For example, paying for Vasilisa is optional. Once paid, placing the advancement counter is required.

Use the glossary in game instructions. Follow the actual print when a subtype differs. Location and Priority read 场所 and 优先, and Mandate reads 命令. Keep searching a deck (搜寻) distinct from using a search box (搜索). The Traditional text was adapted with OpenCC and the Traditional printings. Keep their card names and terms such as 操作器, 接近, 身分, 指令, 計分區 and 網路傷害.

The [source index](data/translatedArtSources.json) pins individual images for Liberation, remastered Ashes and System Gateway, four Borealis corrections and Dewi’s front in Elevation. Sneakdoor Beta numbers the first reverse `-0`, which corresponds to `/1` in the game. Compare the illustration, title, subtype and rules with the current face before changing an image. Keep the printed name in [printedTitles.json](data/printedTitles.json) and earlier or alternative spellings in [zhHansAliases.json](data/zhHansAliases.json). Regenerate [translations.json](data/translations.json) with `python3 data/translations.py` from the game directory.

Both online resources can change. SHA-256 digests of the reviewed text inputs are recorded here. The original workbook and the full external database are outside Git.

| Input | SHA-256 |
| --- | --- |
| Matecat glossary | `c33881880ea76126d534fd21a0bc641c4800e1c0d65a7a4e0525e3ca2f041423` |
| nrdb-zh-cards.json · December 9, 2026 | `473596cd920193978c8ec2d3aa8bcc9a3aa97be3ec97682c3b6cca43a5342e44` |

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

The Traditional stock print run uses the publisher's illustrations, titles, type lines, stats, flavor text and credits. The [reviewed rules rectangles](data/traditionalPanels.json) include seven alternate identity faces and three [historical templates](data/earlierRules.json). Three other faces use the corrections above. Seven keep the original rules.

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

## Historical printing archive

[historicalTranslations.py](data/historicalTranslations.py) reads the [bundled translation archive](../library/raw/netrunner-cards-json-dd06164a.tar.gz) and the **December 14, 2026** snapshot of the [Chinese community catalog](https://gitee.com/chengjianlong1/ringsdb-zh/raw/master/data/nrdb-zh-cards.json). The script checks a different digest from the December 9 stock source above. It preserves earlier Chinese aliases where available and applies terminology changes after ICU script conversion for Traditional Chinese.

With ICU `uconv` on PATH, run `python3 -B data/historicalTranslations.py /path/to/nrdb-zh-cards.json` from `game/`. The script replaces `print/` keys. Put hand edits in `local/<code>/title` or `local/<code>/text` so they survive a refresh. The inspector and generated SVG read the same fields. Generated faces use the supplied illustration and omit flavor text. Catalog-only cards may fall back to English.

Check the English face and any [errata](https://nullsignal.games/rules/comp-rules/) before reusing an older translation. The verification flags in [rulingUpdates.json](data/rulingUpdates.json) apply to the source ruling.

## Reboot faces

Reboot uses the same locale packs and generated prints as historical cards. [The locale loader](data/rebootTranslations.ts) stores a variant’s original localized title with a ` (Reboot)` suffix. The format determines the displayed title. Reuse the original rules translation only when the English rules on that face match exactly.

Keep new design titles and rules and any revised rules in [the Reboot locale files](data/rebootTranslations/). Keys are design IDs. A reverse matching a standalone card’s English title and text uses that card’s ID. Otherwise append the face number, as in `reboot_jinteki_biotech_life_imagined/3`. The loader rejects missing and unused rows. Review a revised ability in every locale even when the cost and symbols stay the same.
