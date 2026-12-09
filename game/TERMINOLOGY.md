# Trace Seven terminology audit · December 2026

Use the in-game Field Guide to look up English or translated terms. The [definitions](ui/table/lessonTerms.ts), [language packs](data/languages/), [interface translations](ui/i18n/) and [card labels](ui/cards/labels.ts) supply the displayed wording. The English card identifiers and game events stay the same when switching languages.

## Scope and evidence

This review covered English and all 12 translations. It used the 120 Field Guide concepts, 75 card subtypes, 10 card types, 7 factions and both roles to look for inconsistent names across the board, commands, card details, explanations, lessons, puzzles, rulings and logs. We compared the English labels to the [Comprehensive Rules 26.03](../library/rules/comprehensive-rules-v26.03.txt) and the [669 playable cards](data/cards.json). “Hand limit” and “Pass ice” are teaching labels. “Priority event”, “Double subtype” and “Triple subtype” distinguish a card subtype from an ordinary word.

[Null Signal Games describes its translation process](https://nullsignal.games/blog/translating-elevation/). We found several public glossaries and guides but could not verify a public copy of the publisher's multilingual glossary. The following order helps resolve differences.

1. Establish the mechanic from the [current rules](https://rules.nullsignal.games/) and [changes from Android: Netrunner](https://nullsignal.games/players/major-changes/). Check the card's current English text, including errata.
2. Check local terminology in recent NSG printings and player guides. The [print index](data/translatedArtSources.json) records source URLs, checksums and card codes by PDF page. The [card metadata](https://github.com/Null-Signal-Games/netrunner-cards-json/tree/dd06164a17d19fd798a00c4d6f18d49074f30e61/v2/translations) helps with factions and subtypes. Translated titles alone don't establish a translation of the rules text.
3. Consult legacy and community references for gaps. Examples include the [German rulebook](https://www.spiele4us.de/wp-content/uploads/2022/10/android-netrunner-kartenspiel-lcg-starterbox-n006801170.pdf#page=31), [French glossary listing](https://boardgamegeek.com/filepage/83368/anr-glossary-french-translation), [Polish rulebook](https://gramywplanszowki.pl/storage/games/671/files/android-netrunner-lcg-instrukcja.pdf#page=31), [Japanese rules reference](https://www.arclight.co.jp/ag/errata/ADN49%20web%20Rules%20Reference%20JPN.pdf) and [Korean community glossary](https://github.com/castigar/netrunner-glossary/blob/main/data/rule_terms_gold.json). Editions differ. Keep game wording where there's no clear local equivalent.

## Coverage by language

The counts compare existing English keys at `c5a680e9` with the corrected wording from both passes. Each locale counts a key once, with the bundled UI row taking precedence over the JSON pack. The totals also include the 55 lesson keys per language added in `6ac3e119`, of which 247 translations changed. Release notes and keys introduced by this audit are excluded. “Guide” compares 120 displayed labels across the two versions, including the renamed Lockdown operation. “Prints” counts available localized faces, including alternate printings. English supplies the source keys.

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

## Decisions by language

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
